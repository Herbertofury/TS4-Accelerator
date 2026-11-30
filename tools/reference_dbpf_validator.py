#!/usr/bin/env python3
"""Independent DBPF 2.1 fixture generator/validator for the Rust implementation."""
from __future__ import annotations
import argparse, struct
from pathlib import Path

def require(condition, message):
    """Validation must remain active even when Python is run with -O."""
    if not condition:
        raise ValueError(message)


HEADER_SIZE = 96
EXTENDED = 0x80000000
ENTRY_SIZE = 32

def plausible_index_size(count: int, flags: int, index_size: int) -> bool:
    if flags & ~0x7:
        return False
    constants = (flags & 0x7).bit_count()
    prefix = 4 + constants * 4
    minimum = prefix + count * (28 - constants * 4)
    maximum = prefix + count * (32 - constants * 4)
    return minimum <= index_size <= maximum and (index_size - minimum) % 4 == 0

def make_package(path: Path, count: int = 16) -> None:
    payloads = [f"payload-{i:04d}".encode() * (i % 7 + 1) for i in range(count)]
    index_size = 4 + count * ENTRY_SIZE
    payload_offset = (HEADER_SIZE + index_size + 15) & ~15
    offsets = []
    cursor = payload_offset
    for payload in payloads:
        offsets.append(cursor)
        cursor = (cursor + len(payload) + 3) & ~3
    header = bytearray()
    header += b"DBPF"
    header += struct.pack("<II", 2, 1)
    header += struct.pack("<IIIIII", 0, 0, 0, 0, 0, 0)
    header += struct.pack("<III", count, 0, index_size)
    header += b"\0" * 12
    header += struct.pack("<IQ", 3, HEADER_SIZE)
    header += b"\0" * 24
    require(len(header) == HEADER_SIZE, 'Validation failed: len(header) == HEADER_SIZE')
    index = bytearray(struct.pack("<I", 0))
    for i, (payload, offset) in enumerate(zip(payloads, offsets)):
        index += struct.pack("<IIIIIIIHH", 0x1000+i, 0x2000, 0, i+1, offset, len(payload)|EXTENDED, len(payload), 0, 1)
    data = bytearray(header + index)
    data += b"\0" * (payload_offset - len(data))
    for payload, offset in zip(payloads, offsets):
        require(len(data) == offset, 'Validation failed: len(data) == offset')
        data += payload
        data += b"\0" * (((len(data)+3)&~3)-len(data))
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data)

def make_compact_package(path: Path, count: int = 8) -> None:
    payloads = [f"compact-{i:04d}".encode() for i in range(count)]
    flags = 0x7
    entry_size = ENTRY_SIZE - 12
    index_size = 4 + 12 + count * entry_size
    payload_offset = (HEADER_SIZE + index_size + 15) & ~15
    offsets = []
    cursor = payload_offset
    for payload in payloads:
        offsets.append(cursor)
        cursor = (cursor + len(payload) + 3) & ~3
    header = bytearray()
    header += b"DBPF"
    header += struct.pack("<II", 2, 1)
    header += struct.pack("<IIIIII", 0, 0, 0, 0, 0, 0)
    header += struct.pack("<III", count, 0, index_size)
    header += b"\0" * 12
    header += struct.pack("<IQ", 3, HEADER_SIZE)
    header += b"\0" * 24
    index = bytearray(struct.pack("<IIII", flags, 0x11111111, 0x22222222, 0x33333333))
    for i, (payload, resource_offset) in enumerate(zip(payloads, offsets)):
        index += struct.pack(
            "<IIIIHH", i + 1, resource_offset, len(payload) | EXTENDED,
            len(payload), 0, 1
        )
    data = bytearray(header + index)
    data += b"\0" * (payload_offset - len(data))
    for payload, resource_offset in zip(payloads, offsets):
        require(len(data) == resource_offset, 'Validation failed: len(data) == resource_offset')
        data += payload
        data += b"\0" * (((len(data) + 3) & ~3) - len(data))
    path.write_bytes(data)

def validate(path: Path, minimum_resources: int = 0) -> None:
    data = path.read_bytes()
    require(data[:4] == b"DBPF", 'Validation failed: data[:4] == b"DBPF"')
    major, minor = struct.unpack_from("<II", data, 4)
    require((major, minor) == (2, 1), 'Validation failed: (major, minor) == (2, 1)')
    count, short_offset, index_size = struct.unpack_from("<III", data, 36)
    require(count >= minimum_resources, (count, minimum_resources))
    index_version = struct.unpack_from("<I", data, 60)[0]
    long_offset = struct.unpack_from("<Q", data, 64)[0]
    require(index_version == 3, 'Validation failed: index_version == 3')
    offset = short_offset or long_offset
    require(offset + index_size <= len(data), 'Validation failed: offset + index_size <= len(data)')
    flags = struct.unpack_from("<I", data, offset)[0]
    require(plausible_index_size(count, flags, index_size), 'Validation failed: plausible_index_size(count, flags, index_size)')
    require(not plausible_index_size(1, 0, 16 * 1024 * 1024), 'Validation failed: not plausible_index_size(1, 0, 16 * 1024 * 1024)')
    cursor = offset + 4
    constant_type = constant_group = constant_hi = None
    if flags & 0x1:
        constant_type = struct.unpack_from("<I", data, cursor)[0]
        cursor += 4
    if flags & 0x2:
        constant_group = struct.unpack_from("<I", data, cursor)[0]
        cursor += 4
    if flags & 0x4:
        constant_hi = struct.unpack_from("<I", data, cursor)[0]
        cursor += 4
    keys = set()
    for _ in range(count):
        if constant_type is None:
            type_id = struct.unpack_from("<I", data, cursor)[0]
            cursor += 4
        else:
            type_id = constant_type
        if constant_group is None:
            group_id = struct.unpack_from("<I", data, cursor)[0]
            cursor += 4
        else:
            group_id = constant_group
        if constant_hi is None:
            hi = struct.unpack_from("<I", data, cursor)[0]
            cursor += 4
        else:
            hi = constant_hi
        lo, resource_offset, compressed, raw, compression, committed = struct.unpack_from("<IIIIHH", data, cursor)
        cursor += 20
        require(compressed & EXTENDED, 'Validation failed: compressed & EXTENDED')
        stored = compressed & ~EXTENDED
        require(resource_offset + stored <= len(data), 'Validation failed: resource_offset + stored <= len(data)')
        key = (type_id, group_id, hi, lo)
        require(key not in keys, 'Validation failed: key not in keys')
        keys.add(key)
        require(committed == 1, 'Validation failed: committed == 1')
    require(cursor == offset + index_size, 'Validation failed: cursor == offset + index_size')
    print(f"OK: {path} has {count} resources, index flags 0x{flags:X}, index at {offset}, {len(data)} bytes")

if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("path", type=Path, nargs="?")
    parser.add_argument("--make", action="store_true")
    parser.add_argument("--count", type=int, default=16)
    parser.add_argument("--minimum-resources", type=int, default=0)
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args()
    if args.self_test:
        import tempfile
        with tempfile.TemporaryDirectory() as directory:
            compact = Path(directory) / "compact.package"
            make_compact_package(compact)
            validate(compact, 8)
    if args.path is not None:
        if args.make:
            make_package(args.path, args.count)
        validate(args.path, args.minimum_resources)
    elif not args.self_test:
        parser.error("path is required unless --self-test is used")
