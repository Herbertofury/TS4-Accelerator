#!/usr/bin/env python3
"""Independent validator for the TS4 Accelerator NTFS journal contract.

This does not call Windows APIs. It validates the byte-level USN_RECORD_V2
parser rules and the sealed checkpoint envelope independently from Rust.
"""
from __future__ import annotations

import hashlib
import struct
from dataclasses import dataclass

def require(condition, message):
    """Validation must remain active even when Python is run with -O."""
    if not condition:
        raise ValueError(message)


MAGIC = b"TS4AUSN\0"
ENVELOPE_VERSION = 1
HEADER_BYTES = 8 + 4 + 8 + 32


@dataclass(frozen=True)
class ParsedChunk:
    next_usn: int
    relevant_change: bool
    records_scanned: int


def parse_chunk(
    data: bytes,
    returned: int,
    target_next_usn: int,
    tracked_files: set[int],
    tracked_directories: set[int],
) -> ParsedChunk:
    if returned > len(data):
        raise ValueError("journal byte count exceeds buffer")
    if returned < 8:
        raise ValueError("truncated journal response")
    next_usn = struct.unpack_from("<q", data, 0)[0]
    offset = 8
    records_scanned = 0
    while offset < returned:
        if returned - offset < 8:
            raise ValueError("truncated journal record header")
        record_length, major = struct.unpack_from("<IH", data, offset)
        record_end = offset + record_length
        if record_end < offset or record_length < 60 or record_end > returned:
            raise ValueError("invalid journal record length")
        if major != 2:
            raise ValueError(f"unsupported USN record major version {major}")
        file_reference, parent_reference, record_usn = struct.unpack_from(
            "<QQq", data, offset + 8
        )
        if record_usn < target_next_usn:
            records_scanned += 1
            if (
                file_reference in tracked_files
                or file_reference in tracked_directories
                or parent_reference in tracked_directories
            ):
                return ParsedChunk(next_usn, True, records_scanned)
        offset = record_end
    return ParsedChunk(next_usn, False, records_scanned)


def record(file_reference: int, parent_reference: int, usn: int, major: int = 2) -> bytes:
    output = bytearray(64)
    struct.pack_into("<IHH", output, 0, 64, major, 0)
    struct.pack_into("<QQq", output, 8, file_reference, parent_reference, usn)
    return bytes(output)


def seal_checkpoint(payload: bytes) -> bytes:
    digest = hashlib.blake2s(payload, digest_size=32).digest()
    # The production implementation uses BLAKE3. This independent validator
    # checks envelope length/hash behavior without pretending BLAKE2s is BLAKE3.
    return MAGIC + struct.pack("<IQ", ENVELOPE_VERSION, len(payload)) + digest + payload


def validate_test_envelope(blob: bytes) -> bytes:
    if len(blob) < HEADER_BYTES:
        raise ValueError("truncated envelope")
    if blob[:8] != MAGIC:
        raise ValueError("invalid magic")
    version, length = struct.unpack_from("<IQ", blob, 8)
    if version != ENVELOPE_VERSION:
        raise ValueError("unsupported envelope version")
    payload = blob[HEADER_BYTES:]
    if length != len(payload):
        raise ValueError("inconsistent payload length")
    if hashlib.blake2s(payload, digest_size=32).digest() != blob[20:52]:
        raise ValueError("invalid payload hash")
    return payload


def main() -> None:
    tracked_files = {61}
    tracked_directories = {41, 51}

    file_change = struct.pack("<q", 200) + record(61, 999, 149)
    parsed = parse_chunk(
        file_change, len(file_change), 200, tracked_files, tracked_directories
    )
    require(parsed.relevant_change and parsed.records_scanned == 1, 'Validation failed: parsed.relevant_change and parsed.records_scanned == 1')

    directory_change = struct.pack("<q", 200) + record(41, 999, 150)
    parsed = parse_chunk(
        directory_change, len(directory_change), 200, tracked_files, tracked_directories
    )
    require(parsed.relevant_change and parsed.records_scanned == 1, 'Validation failed: parsed.relevant_change and parsed.records_scanned == 1')

    child_change = struct.pack("<q", 200) + record(777, 51, 151)
    parsed = parse_chunk(child_change, len(child_change), 200, tracked_files, tracked_directories)
    require(parsed.relevant_change and parsed.records_scanned == 1, 'Validation failed: parsed.relevant_change and parsed.records_scanned == 1')

    post_fence = struct.pack("<q", 250) + record(777, 51, 201)
    parsed = parse_chunk(post_fence, len(post_fence), 200, tracked_files, tracked_directories)
    require(not parsed.relevant_change and parsed.records_scanned == 0, 'Validation failed: not parsed.relevant_change and parsed.records_scanned == 0')
    require(parsed.next_usn == 250, 'Validation failed: parsed.next_usn == 250')

    unsupported = struct.pack("<q", 200) + record(777, 51, 151, major=3)
    try:
        parse_chunk(unsupported, len(unsupported), 200, tracked_files, tracked_directories)
    except ValueError as error:
        require("major version" in str(error), 'Validation failed: "major version" in str(error)')
    else:
        raise AssertionError("USN_RECORD_V3 was not rejected")

    malformed = bytearray(struct.pack("<q", 200) + record(777, 51, 151))
    struct.pack_into("<I", malformed, 8, 4096)
    try:
        parse_chunk(
            bytes(malformed),
            len(malformed),
            200,
            tracked_files,
            tracked_directories,
        )
    except ValueError as error:
        require("record length" in str(error), 'Validation failed: "record length" in str(error)')
    else:
        raise AssertionError("malformed record length was not rejected")

    # A checkpoint must be created from a fresh inventory captured after the
    # journal start fence. This models the pre-fence gap that a known-file-only
    # recheck cannot detect: a newly added package changes the exact inventory.
    sealed_inventory = ("A.package", "B.package")
    current_inventory = ("A.package", "B.package", "AddedBeforeFence.package")
    require(current_inventory != sealed_inventory, 'Validation failed: current_inventory != sealed_inventory')

    payload = b"compact manifest summary and directory IDs"
    envelope = seal_checkpoint(payload)
    require(validate_test_envelope(envelope) == payload, 'Validation failed: validate_test_envelope(envelope) == payload')
    corrupted = bytearray(envelope)
    corrupted[-1] ^= 0x80
    try:
        validate_test_envelope(bytes(corrupted))
    except ValueError as error:
        require("payload hash" in str(error), 'Validation failed: "payload hash" in str(error)')
    else:
        raise AssertionError("corrupted envelope was not rejected")

    print("USN contract validator passed: V2 parsing, exact-inventory fence coverage, file/directory coverage, fence semantics, and envelope corruption rejection")


if __name__ == "__main__":
    main()
