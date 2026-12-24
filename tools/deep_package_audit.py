#!/usr/bin/env python3
"""Deep, read-only Sims 4 DBPF 2.1 package auditor.

This tool never rewrites a package. It validates structural ranges, exact index
consumption, duplicate TGIs, compression metadata, zlib stream integrity, and
payload hashes. Unknown compression kinds are reported and preserved rather
than guessed.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import struct
import tempfile
import zlib
from collections import Counter, defaultdict
from dataclasses import dataclass, asdict
from pathlib import Path

HEADER_SIZE = 96
EXTENDED = 0x80000000
KNOWN_TYPES = {
    0x015A1849: "GEOM",
    0x034AEECB: "CASP",
    0x2BC04EDF: "LRLE",
    0x3C1AF1F2: "THUM",
    0xAC16FBEC: "GEOM_REF",
}
COMPRESSION_NAMES = {
    0x0000: "uncompressed",
    0x5A42: "zlib",
    0xFFE0: "deleted",
    0xFFFE: "streamable",
    0xFFFF: "internal",
}


class AuditError(RuntimeError):
    pass


@dataclass(frozen=True)
class Entry:
    ordinal: int
    type_id: int
    group_id: int
    instance_id: int
    offset: int
    stored_size: int
    uncompressed_size: int
    compression: int
    committed: int
    extended: bool
    stored_sha256: str
    decoded_sha256: str | None
    decoded_magic_hex: str | None

    @property
    def tgi(self) -> str:
        return f"{self.type_id:08X}-{self.group_id:08X}-{self.instance_id:016X}"


def u32(data: bytes, offset: int) -> int:
    if offset + 4 > len(data):
        raise AuditError(f"truncated u32 at {offset}")
    return struct.unpack_from("<I", data, offset)[0]


def u64(data: bytes, offset: int) -> int:
    if offset + 8 > len(data):
        raise AuditError(f"truncated u64 at {offset}")
    return struct.unpack_from("<Q", data, offset)[0]


def sha256(data: bytes | memoryview) -> str:
    return hashlib.sha256(data).hexdigest()


def ranges_overlap(a_start: int, a_end: int, b_start: int, b_end: int) -> bool:
    return a_start < b_end and b_start < a_end


def decode_zlib_exact(payload: bytes | memoryview, expected_size: int) -> tuple[str, str]:
    decoder = zlib.decompressobj()
    output_hash = hashlib.sha256()
    produced = 0
    magic = bytearray()
    position = 0
    input_chunk_size = 1024 * 1024
    output_chunk_size = 1024 * 1024

    def consume(decoded: bytes) -> None:
        nonlocal produced
        if not decoded:
            return
        produced += len(decoded)
        if produced > expected_size:
            raise AuditError("zlib stream exceeded declared uncompressed size")
        if len(magic) < 16:
            magic.extend(decoded[: 16 - len(magic)])
        output_hash.update(decoded)

    while position < len(payload) and not decoder.eof:
        chunk = payload[position : position + input_chunk_size]
        position += len(chunk)
        pending = chunk
        while pending and not decoder.eof:
            remaining = expected_size - produced
            decoded = decoder.decompress(
                pending,
                min(output_chunk_size, remaining + 1),
            )
            pending = decoder.unconsumed_tail
            consume(decoded)

    # Drain any output buffered by max_length without permitting an unbounded
    # allocation. A valid complete stream reaches EOF after all input is fed.
    while not decoder.eof:
        remaining = expected_size - produced
        decoded = decoder.decompress(
            b"",
            min(output_chunk_size, remaining + 1),
        )
        if not decoded:
            break
        consume(decoded)

    if not decoder.eof:
        raise AuditError("zlib stream did not reach EOF")
    if decoder.unused_data or position != len(payload):
        raise AuditError("zlib payload contains trailing bytes after stream EOF")
    if produced != expected_size:
        raise AuditError(
            f"zlib decoded size {produced} does not match declared {expected_size}"
        )
    return output_hash.hexdigest(), bytes(magic).hex().upper()


def audit_package(path: Path, include_entries: bool = True) -> dict:
    data = path.read_bytes()
    # The immutable input snapshot is already resident. Slice its view rather
    # than creating a second allocation for each stored resource or index.
    data_view = memoryview(data)
    size = len(data)
    if size < HEADER_SIZE:
        raise AuditError("file is smaller than the 96-byte DBPF header")
    if data[:4] != b"DBPF":
        raise AuditError("missing DBPF magic")

    major, minor = struct.unpack_from("<II", data, 4)
    if (major, minor) != (2, 1):
        raise AuditError(f"unsupported DBPF version {major}.{minor}")

    index_count = u32(data, 36)
    short_index_offset = u32(data, 40)
    index_size = u32(data, 44)
    reserved_48 = u32(data, 48)
    reserved_52 = u32(data, 52)
    reserved_56 = u32(data, 56)
    index_version = u32(data, 60)
    long_index_offset = u64(data, 64)
    if index_version != 3:
        raise AuditError(f"unsupported DBPF index version {index_version}")
    index_offset = short_index_offset or long_index_offset
    index_end = index_offset + index_size
    if index_offset < HEADER_SIZE or index_end > size or index_end < index_offset:
        raise AuditError("declared index range is outside the file or overlaps the header")
    if index_size < 4:
        raise AuditError("index is smaller than its flags word")

    flags = u32(data, index_offset)
    if flags & ~0x7:
        raise AuditError(f"unsupported index flags 0x{flags:08X}")
    constants = (flags & 0x7).bit_count()
    minimum = 4 + constants * 4 + index_count * (28 - constants * 4)
    maximum = 4 + constants * 4 + index_count * (32 - constants * 4)
    if not (minimum <= index_size <= maximum and (index_size - minimum) % 4 == 0):
        raise AuditError(
            f"impossible index size {index_size} for {index_count} entries and flags 0x{flags:X}"
        )

    cursor = index_offset + 4
    constant_type = constant_group = constant_hi = None
    if flags & 0x1:
        constant_type = u32(data, cursor)
        cursor += 4
    if flags & 0x2:
        constant_group = u32(data, cursor)
        cursor += 4
    if flags & 0x4:
        constant_hi = u32(data, cursor)
        cursor += 4

    entries: list[Entry] = []
    seen_tgis: dict[tuple[int, int, int], int] = {}
    duplicate_tgis: list[str] = []
    ranges: list[tuple[int, int, int]] = []
    compression_counts: Counter[str] = Counter()
    type_counts: Counter[str] = Counter()
    stored_hash_to_ordinals: defaultdict[str, list[int]] = defaultdict(list)
    decoded_hash_to_ordinals: defaultdict[str, list[int]] = defaultdict(list)

    for ordinal in range(index_count):
        type_id = constant_type if constant_type is not None else u32(data, cursor)
        if constant_type is None:
            cursor += 4
        group_id = constant_group if constant_group is not None else u32(data, cursor)
        if constant_group is None:
            cursor += 4
        instance_hi = constant_hi if constant_hi is not None else u32(data, cursor)
        if constant_hi is None:
            cursor += 4
        instance_lo = u32(data, cursor)
        resource_offset = u32(data, cursor + 4)
        compressed_field = u32(data, cursor + 8)
        uncompressed_size = u32(data, cursor + 12)
        cursor += 16
        extended = bool(compressed_field & EXTENDED)
        stored_size = compressed_field & ~EXTENDED
        if extended:
            if cursor + 4 > index_end:
                raise AuditError(f"entry {ordinal} extended metadata is truncated")
            compression, committed = struct.unpack_from("<HH", data, cursor)
            cursor += 4
        else:
            compression, committed = 0, 1

        resource_end = resource_offset + stored_size
        if resource_end > size or resource_end < resource_offset:
            raise AuditError(f"entry {ordinal} points outside the file")
        if stored_size:
            if resource_offset < HEADER_SIZE:
                raise AuditError(f"entry {ordinal} payload overlaps the DBPF header")
            if ranges_overlap(resource_offset, resource_end, index_offset, index_end):
                raise AuditError(f"entry {ordinal} payload overlaps the DBPF index")
            ranges.append((resource_offset, resource_end, ordinal))

        if compression == 0 and stored_size != uncompressed_size:
            raise AuditError(
                f"entry {ordinal} is marked uncompressed but stored/raw sizes differ"
            )
        if not extended and (stored_size != uncompressed_size or compression != 0):
            raise AuditError(f"entry {ordinal} has contradictory nonextended metadata")

        key = (type_id, group_id, (instance_hi << 32) | instance_lo)
        if key in seen_tgis:
            duplicate_tgis.append(
                f"{type_id:08X}-{group_id:08X}-{key[2]:016X}"
            )
        else:
            seen_tgis[key] = ordinal

        payload = data_view[resource_offset:resource_end]
        stored_digest = sha256(payload)
        decoded_digest = None
        decoded_magic = None
        if compression == 0:
            decoded_digest = stored_digest
            decoded_magic = payload[:16].hex().upper()
        elif compression == 0x5A42:
            try:
                decoded_digest, decoded_magic = decode_zlib_exact(payload, uncompressed_size)
            except (zlib.error, AuditError) as error:
                raise AuditError(f"entry {ordinal} has invalid zlib payload: {error}") from error
        elif compression == 0xFFE0:
            # Deletion markers carry override semantics. Their bytes, if any,
            # are preserved but never interpreted as a normal resource.
            decoded_magic = None
        # 0xFFFE, 0xFFFF, and unknown values are reported, never guessed.

        entry = Entry(
            ordinal=ordinal,
            type_id=type_id,
            group_id=group_id,
            instance_id=key[2],
            offset=resource_offset,
            stored_size=stored_size,
            uncompressed_size=uncompressed_size,
            compression=compression,
            committed=committed,
            extended=extended,
            stored_sha256=stored_digest,
            decoded_sha256=decoded_digest,
            decoded_magic_hex=decoded_magic,
        )
        entries.append(entry)
        type_counts[KNOWN_TYPES.get(type_id, f"0x{type_id:08X}")] += 1
        compression_counts[COMPRESSION_NAMES.get(compression, f"0x{compression:04X}")] += 1
        stored_hash_to_ordinals[stored_digest].append(ordinal)
        if decoded_digest:
            decoded_hash_to_ordinals[decoded_digest].append(ordinal)

    if cursor != index_end:
        raise AuditError(
            f"index was not consumed exactly: parsed through {cursor}, declared end {index_end}"
        )

    ranges.sort()
    shared_range_ordinals: defaultdict[tuple[int, int], list[int]] = defaultdict(list)
    for start, end, ordinal in ranges:
        shared_range_ordinals[(start, end)].append(ordinal)
    for previous, current in zip(ranges, ranges[1:]):
        exact_alias = previous[:2] == current[:2]
        if current[0] < previous[1] and not exact_alias:
            raise AuditError(
                "resource payloads partially overlap: "
                f"entries {previous[2]} and {current[2]}"
            )

    payload_regions = [[start, end] for start, end, _ in ranges]
    shared_payload_range_groups = [
        ordinals
        for ordinals in shared_range_ordinals.values()
        if len(ordinals) > 1
    ]
    duplicate_stored_payloads = [
        ordinals
        for ordinals in stored_hash_to_ordinals.values()
        if len(ordinals) > 1
    ]
    duplicate_decoded_payloads = [
        ordinals
        for ordinals in decoded_hash_to_ordinals.values()
        if len(ordinals) > 1
    ]
    tgi_manifest = b"".join(
        struct.pack(
            "<IIQIIIHH",
            e.type_id,
            e.group_id,
            e.instance_id,
            e.stored_size,
            e.uncompressed_size,
            e.offset,
            e.compression,
            e.committed,
        )
        for e in entries
    )

    sorted_ranges = sorted(ranges)
    layout_gaps: list[list[int]] = []
    occupied = [(0, HEADER_SIZE, "header")]
    occupied.extend((start, end, f"resource-{ordinal}") for start, end, ordinal in sorted_ranges)
    occupied.append((index_offset, index_end, "index"))
    occupied.sort()
    cursor_end = 0
    for start, end, _ in occupied:
        if start > cursor_end:
            layout_gaps.append([cursor_end, start])
        cursor_end = max(cursor_end, end)
    if cursor_end < size:
        layout_gaps.append([cursor_end, size])

    zlib_entries = [entry for entry in entries if entry.compression == 0x5A42]
    zlib_stored = sum(entry.stored_size for entry in zlib_entries)
    zlib_decoded = sum(entry.uncompressed_size for entry in zlib_entries)
    header_words = [
        {"offset": offset, "value": u32(data, offset)}
        for offset in range(4, HEADER_SIZE, 4)
        if u32(data, offset) != 0
    ]

    result = {
        "path": str(path),
        "filename": path.name,
        "file_size": size,
        "file_sha256": sha256(data),
        "header_sha256": sha256(data[:HEADER_SIZE]),
        "header_hex": data[:HEADER_SIZE].hex().upper(),
        "nonzero_header_u32_words": header_words,
        "dbpf_version": f"{major}.{minor}",
        "index_version": index_version,
        "index_count": index_count,
        "index_offset": index_offset,
        "index_size": index_size,
        "index_flags": flags,
        "index_sha256": sha256(data_view[index_offset:index_end]),
        "reserved_header_u32_48": reserved_48,
        "reserved_header_u32_52": reserved_52,
        "reserved_header_u32_56": reserved_56,
        "type_counts": dict(sorted(type_counts.items())),
        "compression_counts": dict(sorted(compression_counts.items())),
        "committed_counts": dict(sorted(Counter(entry.committed for entry in entries).items())),
        "extended_entry_counts": dict(sorted(Counter(entry.extended for entry in entries).items())),
        "group_counts": dict(sorted(Counter(f"0x{entry.group_id:08X}" for entry in entries).items())),
        "unique_instance_high_count": len({entry.instance_id >> 32 for entry in entries}),
        "unknown_resource_type_count": sum(1 for entry in entries if entry.type_id not in KNOWN_TYPES),
        "unknown_compression_count": sum(1 for entry in entries if entry.compression not in COMPRESSION_NAMES),
        "zlib_stored_bytes": zlib_stored,
        "zlib_decoded_bytes": zlib_decoded,
        "zlib_ratio": (zlib_stored / zlib_decoded) if zlib_decoded else None,
        "payload_offsets_follow_index_order": all(
            left.offset + left.stored_size <= right.offset
            for left, right in zip(entries, entries[1:])
        ),
        "layout_gaps": layout_gaps,
        "trailing_bytes_after_index": size - index_end,
        "duplicate_tgis": duplicate_tgis,
        "duplicate_stored_payload_groups": duplicate_stored_payloads,
        "duplicate_decoded_payload_groups": duplicate_decoded_payloads,
        "resource_manifest_sha256": sha256(tgi_manifest),
        "payload_regions": payload_regions,
        "shared_payload_range_groups": shared_payload_range_groups,
        "structurally_valid": True,
        "entries": [asdict(entry) | {"tgi": entry.tgi} for entry in entries]
        if include_entries
        else None,
    }
    return result


def write_roundtrip_shard(source_paths: list[Path], output: Path) -> dict:
    """Independently reproduce the accelerator's front-indexed, byte-copy shard.

    This is a test oracle, not the production writer. Every stored resource byte
    and every index semantic field must compare exactly after reparsing.
    """
    source_blobs = [path.read_bytes() for path in source_paths]
    source_reports = [audit_package(path, include_entries=True) for path in source_paths]
    ordered_entries: list[tuple[dict, bytes]] = []
    for report, blob in zip(source_reports, source_blobs):
        for entry in report["entries"]:
            start = entry["offset"]
            end = start + entry["stored_size"]
            ordered_entries.append((entry, blob[start:end]))

    if not ordered_entries:
        raise AuditError("cannot round-trip an empty package set")
    if len({entry["tgi"] for entry, _ in ordered_entries}) != len(ordered_entries):
        raise AuditError("round-trip merge input contains duplicate TGIs")

    first = ordered_entries[0][0]
    same_type = all(entry["type_id"] == first["type_id"] for entry, _ in ordered_entries)
    same_group = all(entry["group_id"] == first["group_id"] for entry, _ in ordered_entries)
    same_hi = all(
        (entry["instance_id"] >> 32) == (first["instance_id"] >> 32)
        for entry, _ in ordered_entries
    )
    flags = int(same_type) | (int(same_group) << 1) | (int(same_hi) << 2)
    constants = flags.bit_count()
    index_size = 4 + constants * 4 + len(ordered_entries) * (32 - constants * 4)
    payload_cursor = (HEADER_SIZE + index_size + 15) & ~15
    offsets: list[int] = []
    for entry, _ in ordered_entries:
        offsets.append(payload_cursor)
        payload_cursor = (payload_cursor + entry["stored_size"] + 3) & ~3
        if payload_cursor > 0xFFFFFFFF:
            raise AuditError("round-trip shard exceeds DBPF 32-bit offset range")

    header = bytearray(HEADER_SIZE)
    header[:4] = b"DBPF"
    struct.pack_into("<II", header, 4, 2, 1)
    struct.pack_into("<III", header, 36, len(ordered_entries), 0, index_size)
    struct.pack_into("<IQ", header, 60, 3, HEADER_SIZE)
    index = bytearray(struct.pack("<I", flags))
    if flags & 0x1:
        index += struct.pack("<I", first["type_id"])
    if flags & 0x2:
        index += struct.pack("<I", first["group_id"])
    if flags & 0x4:
        index += struct.pack("<I", first["instance_id"] >> 32)
    for offset, (entry, _) in zip(offsets, ordered_entries):
        if not flags & 0x1:
            index += struct.pack("<I", entry["type_id"])
        if not flags & 0x2:
            index += struct.pack("<I", entry["group_id"])
        if not flags & 0x4:
            index += struct.pack("<I", entry["instance_id"] >> 32)
        index += struct.pack(
            "<IIIIHH",
            entry["instance_id"] & 0xFFFFFFFF,
            offset,
            entry["stored_size"] | EXTENDED,
            entry["uncompressed_size"],
            entry["compression"],
            entry["committed"],
        )
    if len(index) != index_size:
        raise AuditError("round-trip writer computed the wrong index size")

    blob = bytearray(header + index)
    blob += b"\0" * (offsets[0] - len(blob))
    for offset, (entry, payload) in zip(offsets, ordered_entries):
        if len(blob) != offset:
            raise AuditError("round-trip writer payload alignment drifted")
        blob += payload
        blob += b"\0" * (((len(blob) + 3) & ~3) - len(blob))
    output.parent.mkdir(parents=True, exist_ok=True)
    output.write_bytes(blob)

    generated = audit_package(output, include_entries=True)
    if generated["index_count"] != len(ordered_entries):
        raise AuditError("round-trip resource count changed")
    for ordinal, (actual, (expected, _)) in enumerate(zip(generated["entries"], ordered_entries)):
        fields = (
            "tgi",
            "stored_size",
            "uncompressed_size",
            "compression",
            "committed",
            "stored_sha256",
            "decoded_sha256",
        )
        for field in fields:
            if actual[field] != expected[field]:
                raise AuditError(
                    f"round-trip resource {ordinal} changed {field}: "
                    f"{expected[field]!r} -> {actual[field]!r}"
                )
    return {
        "source_packages": [path.name for path in source_paths],
        "source_resource_count": len(ordered_entries),
        "generated_file_size": generated["file_size"],
        "generated_index_flags": generated["index_flags"],
        "generated_index_size": generated["index_size"],
        "generated_file_sha256": generated["file_sha256"],
        "byte_exact_payloads": True,
        "metadata_exact": True,
        "ordered_tgis_exact": True,
        "duplicate_tgis": generated["duplicate_tgis"],
    }

def make_self_test_package(path: Path, *, raw: bytes | None = None, decoded: bytes | None = None) -> None:
    if raw is None:
        raw = b"LRLEV002" + b"A" * 24
    if decoded is None:
        decoded = b"\xFF\xD8\xFF\xE0" + b"JPEG-test" * 8
    compressed = zlib.compress(decoded)
    resources = [
        (0x2BC04EDF, 0, 1, raw, len(raw), 0x0000, 1),
        (0x3C1AF1F2, 0, 2, compressed, len(decoded), 0x5A42, 1),
        (0xDEADBEEF, 0, 3, b"", 0, 0xFFE0, 1),
    ]
    index_size = 4 + len(resources) * 32
    payload_cursor = (HEADER_SIZE + index_size + 15) & ~15
    offsets: list[int] = []
    for _, _, _, payload, _, _, _ in resources:
        offsets.append(payload_cursor)
        payload_cursor = (payload_cursor + len(payload) + 3) & ~3
    header = bytearray(HEADER_SIZE)
    header[:4] = b"DBPF"
    struct.pack_into("<II", header, 4, 2, 1)
    struct.pack_into("<III", header, 36, len(resources), 0, index_size)
    struct.pack_into("<IQ", header, 60, 3, HEADER_SIZE)
    index = bytearray(struct.pack("<I", 0))
    for offset, (
        type_id,
        group_id,
        instance,
        payload,
        raw_size,
        compression,
        committed,
    ) in zip(offsets, resources):
        index += struct.pack(
            "<IIIIIIIHH",
            type_id,
            group_id,
            instance >> 32,
            instance & 0xFFFFFFFF,
            offset,
            len(payload) | EXTENDED,
            raw_size,
            compression,
            committed,
        )
    blob = bytearray(header + index)
    blob += b"\0" * (offsets[0] - len(blob))
    for offset, resource in zip(offsets, resources):
        payload = resource[3]
        if len(blob) < offset:
            blob += b"\0" * (offset - len(blob))
        blob += payload
        blob += b"\0" * (((len(blob) + 3) & ~3) - len(blob))
    path.write_bytes(blob)


def self_test() -> None:
    # The large synthetic fixture has an immutable snapshot, one sizeable raw
    # extent and a compressed extent crossing the input/output chunk bounds.
    # No actual game resources or filesystem package are needed for this case.
    import random
    from unittest.mock import patch

    class MemoryPackage:
        name = "large-synthetic.package"

        def __str__(self):
            return self.name

        def write_bytes(self, data):
            self.raw = bytes(data)

        def read_bytes(self):
            return self.raw

    source = MemoryPackage()
    raw = b"synthetic resource" * 300000
    decoded = random.Random(20261224).randbytes(2 * 1024 * 1024 + 57)
    make_self_test_package(source, raw=raw, decoded=decoded)
    original_hash = sha256
    original_decode = decode_zlib_exact
    observed_raw_view = False
    observed_zlib_view = False

    def observe_hash(payload):
        nonlocal observed_raw_view
        if isinstance(payload, memoryview) and len(payload) == len(raw) and payload.obj is source.raw:
            observed_raw_view = True
        return original_hash(payload)

    def observe_decode(payload, expected_size):
        nonlocal observed_zlib_view
        observed_zlib_view = isinstance(payload, memoryview) and payload.obj is source.raw
        return original_decode(payload, expected_size)

    with patch.dict(globals(), {"sha256": observe_hash, "decode_zlib_exact": observe_decode}):
        large_report = audit_package(source)
    if not observed_raw_view or not observed_zlib_view:
        raise AssertionError("stored resources were copied instead of viewed")
    if (large_report["entries"][0]["stored_sha256"] != original_hash(raw)
            or large_report["entries"][0]["decoded_sha256"] != original_hash(raw)
            or large_report["entries"][1]["decoded_sha256"] != original_hash(decoded)
            or large_report["entries"][1]["decoded_magic_hex"] != decoded[:16].hex().upper()):
        raise AssertionError("view-based audit changed exact payload evidence")

    with tempfile.TemporaryDirectory() as directory:
        root = Path(directory)
        valid = root / "valid.package"
        make_self_test_package(valid)
        report = audit_package(valid)
        assert report["index_count"] == 3
        assert report["compression_counts"] == {
            "deleted": 1,
            "uncompressed": 1,
            "zlib": 1,
        }

        data = bytearray(valid.read_bytes())
        # First entry offset is at index offset + flags + T/G/I-hi/I-lo.
        struct.pack_into("<I", data, HEADER_SIZE + 20, 32)
        bad_header = root / "header-overlap.package"
        bad_header.write_bytes(data)
        try:
            audit_package(bad_header)
        except AuditError:
            pass
        else:
            raise AssertionError("header-overlap fixture was accepted")

        data = bytearray(valid.read_bytes())
        # Corrupt one byte in the zlib resource.
        second_offset = struct.unpack_from("<I", data, HEADER_SIZE + 4 + 32 + 16)[0]
        data[second_offset] ^= 0xFF
        bad_zlib = root / "bad-zlib.package"
        bad_zlib.write_bytes(data)
        try:
            audit_package(bad_zlib)
        except AuditError:
            pass
        else:
            raise AssertionError("corrupt zlib fixture was accepted")

        data = bytearray(valid.read_bytes())
        first_offset = struct.unpack_from("<I", data, HEADER_SIZE + 20)[0]
        first_stored = struct.unpack_from("<I", data, HEADER_SIZE + 24)[0]
        first_raw = struct.unpack_from("<I", data, HEADER_SIZE + 28)[0]
        second_entry = HEADER_SIZE + 4 + 32
        struct.pack_into("<I", data, second_entry + 16, first_offset)
        struct.pack_into("<I", data, second_entry + 20, first_stored)
        struct.pack_into("<I", data, second_entry + 24, first_raw)
        struct.pack_into("<H", data, second_entry + 28, 0)
        shared = root / "shared-range.package"
        shared.write_bytes(data)
        shared_report = audit_package(shared)
        assert shared_report["shared_payload_range_groups"] == [[0, 1]]

        data = bytearray(valid.read_bytes())
        first_offset = struct.unpack_from("<I", data, HEADER_SIZE + 20)[0]
        struct.pack_into("<I", data, HEADER_SIZE + 4 + 32 + 16, first_offset + 1)
        overlapping = root / "overlap.package"
        overlapping.write_bytes(data)
        try:
            audit_package(overlapping)
        except AuditError:
            pass
        else:
            raise AssertionError("overlapping payload fixture was accepted")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("paths", nargs="*", type=Path)
    parser.add_argument("--json", type=Path)
    parser.add_argument("--no-entries", action="store_true")
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("--roundtrip-merge", type=Path)
    args = parser.parse_args()
    if args.self_test:
        self_test()
        print("OK: deep DBPF audit self-test passed")
    if not args.paths:
        if args.self_test:
            return 0
        parser.error("at least one package path is required")
    reports = []
    failed = False
    for path in args.paths:
        try:
            report = audit_package(path, include_entries=not args.no_entries)
            reports.append(report)
            print(
                f"OK: {path.name}: {report['index_count']} resources, "
                f"flags=0x{report['index_flags']:X}, types={report['type_counts']}, "
                f"compression={report['compression_counts']}"
            )
        except (OSError, AuditError) as error:
            failed = True
            reports.append({"path": str(path), "structurally_valid": False, "error": str(error)})
            print(f"ERROR: {path}: {error}")
    roundtrip = None
    if args.roundtrip_merge and not failed:
        try:
            roundtrip = write_roundtrip_shard(args.paths, args.roundtrip_merge)
            print(
                f"OK: byte-exact round-trip shard: {roundtrip['source_resource_count']} resources, "
                f"flags=0x{roundtrip['generated_index_flags']:X}, "
                f"{roundtrip['generated_file_size']} bytes"
            )
        except (OSError, AuditError) as error:
            failed = True
            roundtrip = {"structurally_valid": False, "error": str(error)}
            print(f"ERROR: round-trip shard: {error}")
    if args.json:
        args.json.parent.mkdir(parents=True, exist_ok=True)
        payload = {"packages": reports, "roundtrip_merge": roundtrip}
        args.json.write_text(json.dumps(payload, indent=2), encoding="utf-8")
    return 1 if failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
