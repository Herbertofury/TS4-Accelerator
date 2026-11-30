#!/usr/bin/env python3
"""Generate a legal synthetic TS4 DBPF package corpus for scale/load-order tests."""
from __future__ import annotations

import argparse
import os
import struct
from pathlib import Path

HEADER_SIZE = 96
EXTENDED = 0x80000000
ENTRY_SIZE = 32


def protected_path(path: Path) -> bool:
    normalized = str(path.resolve()).replace("/", "\\").casefold()
    protected_fragments = (
        "\\electronic arts\\the sims 4",
        "\\the sims 4\\game\\bin",
    )
    return any(fragment in normalized for fragment in protected_fragments)


def make_package(path: Path, package_id: int, conflict_every: int) -> None:
    conflict_bucket = package_id // conflict_every if conflict_every > 0 else package_id
    instance = conflict_bucket + 1
    payload = f"synthetic-package-{package_id:08d}".encode("ascii")
    index_size = 4 + ENTRY_SIZE
    payload_offset = (HEADER_SIZE + index_size + 15) & ~15

    header = bytearray()
    header += b"DBPF"
    header += struct.pack("<II", 2, 1)
    header += struct.pack("<IIIIII", 0, 0, 0, 0, 0, 0)
    header += struct.pack("<III", 1, 0, index_size)
    header += b"\0" * 12
    header += struct.pack("<IQ", 3, HEADER_SIZE)
    header += b"\0" * 24
    assert len(header) == HEADER_SIZE

    index = bytearray(struct.pack("<I", 0))
    index += struct.pack(
        "<IIIIIIIHH",
        0x54533441,
        0xACC30001,
        (instance >> 32) & 0xFFFFFFFF,
        instance & 0xFFFFFFFF,
        payload_offset,
        len(payload) | EXTENDED,
        len(payload),
        0,
        1,
    )

    data = bytearray(header + index)
    data += b"\0" * (payload_offset - len(data))
    data += payload
    data += b"\0" * (((len(data) + 3) & ~3) - len(data))
    path.write_bytes(data)


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("output", type=Path)
    parser.add_argument("--count", type=int, default=10_000)
    parser.add_argument(
        "--conflict-every",
        type=int,
        default=0,
        help="Make each N adjacent packages share one TGI; zero keeps all TGIs unique.",
    )
    parser.add_argument("--force", action="store_true")
    args = parser.parse_args()

    output = args.output.resolve()
    if protected_path(output):
        raise SystemExit("Refusing to generate a test corpus inside a Sims 4 user/game tree")
    if args.count < 1:
        raise SystemExit("--count must be positive")
    if output.exists() and any(output.iterdir()) and not args.force:
        raise SystemExit("Output is not empty; use --force only for a dedicated test directory")
    output.mkdir(parents=True, exist_ok=True)

    for index in range(args.count):
        make_package(output / f"synthetic_{index:08d}.package", index, args.conflict_every)
    resource_cfg = "\r\n".join(
        [
            "Priority 500",
            "PackedFile *.package",
            "",
        ]
    )
    (output / "Resource.cfg").write_text(resource_cfg, encoding="utf-8", newline="")
    print(f"Generated {args.count} synthetic DBPF packages under {output}")


if __name__ == "__main__":
    main()
