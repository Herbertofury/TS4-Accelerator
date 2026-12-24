#!/usr/bin/env python3
"""Independent structural validator for TS4 Accelerator resource-map v2.

This deliberately does not import project code. It verifies the binary contract
shared by the Rust compiler and the injected Windows runtime. BLAKE3 checksum
verification is performed when the optional ``blake3`` Python module is present;
otherwise callers must explicitly allow a structural-only check.
"""

from __future__ import annotations

import argparse
import struct
import tempfile
from dataclasses import dataclass
from pathlib import Path

MAGIC = b"TS4ARSN\0"
VERSION = 2
HEADER_SIZE = 128
SOURCE_SIZE = 64
RESOURCE_SIZE = 48
CHAIN_SIZE = 32
FLAG_EXACT_CHAINS = 0x1
FLAG_UTF16 = 0x2
FLAG_UTF8 = 0x4


class SnapshotError(ValueError):
    pass


@dataclass(frozen=True, order=True)
class Tgi:
    type_id: int
    group_id: int
    instance_id: int


def u16(data: bytes, offset: int) -> int:
    return struct.unpack_from("<H", data, offset)[0]


def u32(data: bytes, offset: int) -> int:
    return struct.unpack_from("<I", data, offset)[0]


def u64(data: bytes, offset: int) -> int:
    return struct.unpack_from("<Q", data, offset)[0]


def checked_range(name: str, offset: int, count: int, record_size: int, total: int) -> tuple[int, int]:
    if offset < HEADER_SIZE or offset % 8:
        raise SnapshotError(f"{name} table offset is invalid: {offset}")
    size = count * record_size
    end = offset + size
    if end > total:
        raise SnapshotError(f"{name} table exceeds file size")
    return offset, end


def read_tgi(data: bytes, offset: int) -> Tgi:
    return Tgi(u32(data, offset), u32(data, offset + 4), u64(data, offset + 8))


def verify_checksum(data: bytes, allow_missing_blake3: bool) -> str:
    try:
        import blake3  # type: ignore
    except ImportError:
        if allow_missing_blake3:
            return "not checked (optional Python blake3 module unavailable)"
        raise SnapshotError(
            "BLAKE3 checksum was not checked because the Python blake3 module is unavailable; "
            "pass --allow-missing-blake3 only for an independent structural check"
        )
    expected = blake3.blake3(data[HEADER_SIZE:]).digest(length=16)
    actual = data[112:128]
    if actual != expected:
        raise SnapshotError("snapshot BLAKE3 checksum mismatch")
    return "verified"


def validate_snapshot(path: Path, allow_missing_blake3: bool = False) -> dict[str, int | str]:
    data = path.read_bytes()
    if len(data) < HEADER_SIZE:
        raise SnapshotError("snapshot is truncated")
    if data[:8] != MAGIC:
        raise SnapshotError("invalid snapshot magic")
    version = u32(data, 8)
    header_size = u32(data, 12)
    flags = u32(data, 16)
    if version != VERSION or header_size != HEADER_SIZE:
        raise SnapshotError(f"unsupported format: version={version}, header={header_size}")
    if not flags & FLAG_EXACT_CHAINS:
        raise SnapshotError("exact conflict-chain flag is missing")
    path_encoding = flags & (FLAG_UTF16 | FLAG_UTF8)
    if path_encoding not in (FLAG_UTF16, FLAG_UTF8):
        raise SnapshotError("source path encoding flags are invalid")

    source_count = u64(data, 24)
    resource_count = u64(data, 32)
    chain_count = u64(data, 40)
    source_offset = u64(data, 48)
    resource_offset = u64(data, 56)
    chain_offset = u64(data, 64)
    string_offset = u64(data, 72)
    string_size = u64(data, 80)
    source_size = u32(data, 88)
    resource_size = u32(data, 92)
    chain_size = u32(data, 96)
    total_size = u64(data, 104)

    if (source_size, resource_size, chain_size) != (SOURCE_SIZE, RESOURCE_SIZE, CHAIN_SIZE):
        raise SnapshotError("record-size contract mismatch")
    if total_size != len(data):
        raise SnapshotError(f"file-size mismatch: header={total_size}, actual={len(data)}")

    _, source_end = checked_range("source", source_offset, source_count, source_size, len(data))
    _, resource_end = checked_range("resource", resource_offset, resource_count, resource_size, len(data))
    _, chain_end = checked_range("chain", chain_offset, chain_count, chain_size, len(data))
    if source_end > resource_offset or resource_end > chain_offset or chain_end > string_offset:
        raise SnapshotError("tables overlap or are out of order")
    if string_offset + string_size != len(data):
        raise SnapshotError("string table is not terminal")

    for index in range(source_count):
        record = source_offset + index * source_size
        path_offset = u64(data, record)
        path_length = u32(data, record + 8)
        if path_offset + path_length > string_size:
            raise SnapshotError(f"source {index} path points outside string table")
        if path_encoding == FLAG_UTF16 and (path_offset % 2 or path_length % 2):
            raise SnapshotError(f"source {index} UTF-16 path is unaligned")
        path_bytes = data[
            string_offset + path_offset : string_offset + path_offset + path_length
        ]
        try:
            decoded = path_bytes.decode("utf-16-le" if path_encoding == FLAG_UTF16 else "utf-8")
        except UnicodeDecodeError as error:
            raise SnapshotError(f"source {index} path encoding is invalid: {error}") from error
        if not decoded:
            raise SnapshotError(f"source {index} path is empty")

    previous_key: Tgi | None = None
    previous_source = 0
    previous_entry = 0
    for index in range(resource_count):
        record = resource_offset + index * resource_size
        key = read_tgi(data, record)
        source_index = u32(data, record + 16)
        source_entry = u32(data, record + 20)
        stored_size = u32(data, record + 28)
        uncompressed_size = u32(data, record + 32)
        _compression_type = u16(data, record + 36)
        _committed = u16(data, record + 38)
        if source_index >= source_count:
            raise SnapshotError(f"resource {index} has invalid source index {source_index}")
        if stored_size > uncompressed_size and uncompressed_size != 0:
            # This is legal for a badly-compressing block, so this remains only
            # a parsed invariant rather than an error.
            pass
        if previous_key is not None:
            if key < previous_key:
                raise SnapshotError("resource table is not sorted by TGI")
            if key == previous_key and (source_index, source_entry) < (previous_source, previous_entry):
                raise SnapshotError("override chain is not weakest-to-strongest")
        previous_key = key
        previous_source = source_index
        previous_entry = source_entry

    next_expected = 0
    previous_chain_key: Tgi | None = None
    conflict_count = 0
    for index in range(chain_count):
        record = chain_offset + index * chain_size
        key = read_tgi(data, record)
        first_resource = u64(data, record + 16)
        count = u32(data, record + 24)
        if previous_chain_key is not None and key <= previous_chain_key:
            raise SnapshotError("chain table is not strictly sorted")
        if count == 0 or first_resource != next_expected:
            raise SnapshotError("chain table has a gap or empty chain")
        end = first_resource + count
        if end > resource_count:
            raise SnapshotError("chain points outside resource table")
        # Resources were already proven sorted by TGI. Equal keys at both
        # endpoints imply every key between them is equal, without retaining
        # a Python object for every resource or slicing a whole conflict chain.
        first_record = resource_offset + first_resource * resource_size
        last_record = resource_offset + (end - 1) * resource_size
        chain_key_bytes = data[record:record + 16]
        if (data[first_record:first_record + 16] != chain_key_bytes
                or data[last_record:last_record + 16] != chain_key_bytes):
            raise SnapshotError("chain key does not match its resource range")
        if count > 1:
            conflict_count += 1
        previous_chain_key = key
        next_expected = end
    if next_expected != resource_count:
        raise SnapshotError("chain table does not cover every resource")

    checksum_status = verify_checksum(data, allow_missing_blake3)
    return {
        "sources": source_count,
        "resources": resource_count,
        "unique_tgis": chain_count,
        "conflicts": conflict_count,
        "bytes": len(data),
        "checksum": checksum_status,
    }


def align8(value: int) -> int:
    return (value + 7) & ~7


def build_self_test_fixture(path: Path) -> None:
    paths = [r"C:\Mods\A.package", r"C:\Mods\B.package"]
    strings = b""
    path_ranges: list[tuple[int, int]] = []
    for value in paths:
        encoded = value.encode("utf-16-le")
        path_ranges.append((len(strings), len(encoded)))
        strings += encoded

    source_offset = HEADER_SIZE
    resource_offset = align8(source_offset + len(paths) * SOURCE_SIZE)
    resources = [
        (Tgi(1, 2, 3), 0, 0, 96, 8, 8, 0, 1),
        (Tgi(1, 2, 3), 1, 0, 104, 8, 8, 0, 1),
        (Tgi(9, 8, 7), 1, 1, 112, 4, 4, 0, 1),
    ]
    chains = [(Tgi(1, 2, 3), 0, 2), (Tgi(9, 8, 7), 2, 1)]
    chain_offset = align8(resource_offset + len(resources) * RESOURCE_SIZE)
    string_offset = align8(chain_offset + len(chains) * CHAIN_SIZE)
    total_size = string_offset + len(strings)
    data = bytearray(total_size)

    for index, (path_offset, path_length) in enumerate(path_ranges):
        record = source_offset + index * SOURCE_SIZE
        struct.pack_into(
            "<QIiIIQQQ16s",
            data,
            record,
            path_offset,
            path_length,
            500,
            0,
            0,
            index,
            1234 + index,
            5678 + index,
            bytes([index + 1]) * 16,
        )
    for index, (key, source, entry, offset, stored, unpacked, compression, committed) in enumerate(resources):
        record = resource_offset + index * RESOURCE_SIZE
        struct.pack_into(
            "<IIQIIIIIHHII",
            data,
            record,
            key.type_id,
            key.group_id,
            key.instance_id,
            source,
            entry,
            offset,
            stored,
            unpacked,
            compression,
            committed,
            0,
            0,
        )
    for index, (key, first, count) in enumerate(chains):
        record = chain_offset + index * CHAIN_SIZE
        struct.pack_into(
            "<IIQQII",
            data,
            record,
            key.type_id,
            key.group_id,
            key.instance_id,
            first,
            count,
            0,
        )
    data[string_offset:] = strings
    struct.pack_into(
        "<8sIIIIQQQQQQQQIIIIQ16s",
        data,
        0,
        MAGIC,
        VERSION,
        HEADER_SIZE,
        FLAG_EXACT_CHAINS | FLAG_UTF16,
        0,
        len(paths),
        len(resources),
        len(chains),
        source_offset,
        resource_offset,
        chain_offset,
        string_offset,
        len(strings),
        SOURCE_SIZE,
        RESOURCE_SIZE,
        CHAIN_SIZE,
        0,
        total_size,
        bytes(16),
    )
    try:
        import blake3  # type: ignore
    except ImportError:
        pass  # Structural-only self-tests remain available without the module.
    else:
        data[112:128] = blake3.blake3(data[HEADER_SIZE:]).digest(length=16)
    path.write_bytes(data)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("snapshot", type=Path, nargs="?")
    parser.add_argument("--allow-missing-blake3", action="store_true")
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args()

    if args.self_test:
        with tempfile.TemporaryDirectory() as temp:
            fixture = Path(temp) / "synthetic-resource-map.bin"
            build_self_test_fixture(fixture)
            report = validate_snapshot(fixture, allow_missing_blake3=True)
            assert report["sources"] == 2
            assert report["resources"] == 3
            assert report["unique_tgis"] == 2
            assert report["conflicts"] == 1
            if report["checksum"] == "verified":
                # Change a source timestamp: structurally legal, but the body
                # checksum must reject it rather than silently accepting it.
                damaged = bytearray(fixture.read_bytes())
                damaged[HEADER_SIZE + 40] ^= 1
                fixture.write_bytes(damaged)
                try:
                    validate_snapshot(fixture)
                except SnapshotError as error:
                    assert "checksum mismatch" in str(error), error
                else:
                    raise AssertionError("corrupted body passed checksum verification")
            print(f"snapshot validator self-test passed: {report}")
        return 0

    if args.snapshot is None:
        parser.error("snapshot path is required unless --self-test is used")
    report = validate_snapshot(args.snapshot, args.allow_missing_blake3)
    print(f"snapshot valid: {args.snapshot}: {report}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
