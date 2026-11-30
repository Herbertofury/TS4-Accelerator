#!/usr/bin/env python3
"""Compare two builds on deterministic mixed DBPF payloads, offline only.

Usage: python tools/benchmark_buffer_verification.py --before OLD_BINARY \
    --after NEW_BINARY --output NEW_DIRECTORY --pairs 4
The output directory must not exist. All mutations target this generated corpus.
Elapsed times cover the CLI process only; audits are outside timed sections.
"""
from __future__ import annotations
import argparse
import hashlib
import json
import os
from pathlib import Path
import random
import re
import statistics
import struct
import subprocess
import time
import zlib
from deep_package_audit import audit_package
from generate_package_corpus import protected_path


def digest(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def inventory(directory: Path) -> dict[str, str]:
    return {str(p.relative_to(directory)): digest(p) for p in sorted(directory.rglob('*.package'))}


def make_package(path: Path, index: int, length: int, compressed: bool) -> dict:
    # Incompressible deterministic bytes exercise stored buffers above 1 MiB,
    # while alternating highly-compressible resources exercise large decoded
    # resources with tiny stored payloads.
    raw = (bytes([index % 251]) * length if index % 2 else random.Random(index).randbytes(length))
    payload = zlib.compress(raw) if compressed else raw
    header = bytearray(96)
    header[:4] = b'DBPF'
    struct.pack_into('<II', header, 4, 2, 1)
    struct.pack_into('<III', header, 36, 1, 0, 36)
    struct.pack_into('<IQ', header, 60, 3, 96)
    entry = struct.pack('<IIIIIIIIHH', 0, 0x54533441, 0xACC30001, 0, index + 1,
                        144, len(payload) | 0x80000000, length, 0x5A42 if compressed else 0, 1)
    path.write_bytes(header + entry + bytes(12) + payload)
    audit_package(path, include_entries=False)
    return {'name': path.name, 'raw_bytes': length, 'stored_bytes': len(payload), 'zlib': compressed}


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--before', type=Path, required=True)
    parser.add_argument('--after', type=Path, required=True)
    parser.add_argument('--output', type=Path, required=True)
    parser.add_argument('--pairs', type=int, default=4)
    parser.add_argument('--packages', type=int, default=64)
    args = parser.parse_args()
    if not 2 <= args.pairs <= 20 or not 16 <= args.packages <= 1024:
        parser.error('pairs must be 2..20 and packages 16..1024')
    binaries = {'before': args.before.resolve(strict=True), 'after': args.after.resolve(strict=True)}
    root = args.output.resolve()
    if root.exists() or protected_path(root):
        parser.error('output must be a new directory outside Sims 4 data')
    root.mkdir(parents=True)
    mods = root / 'inputs' / 'Mods'
    mods.mkdir(parents=True)
    (mods / 'Resource.cfg').write_text('Priority 500\nPackedFile *.package\n')
    sizes = [0, 26, 4096, 65536, 1024*1024-1, 1024*1024, 1024*1024+1, 2*1024*1024+17]
    fixtures = [make_package(mods / f'mixed_{i:05d}.package', i, sizes[i % len(sizes)], bool((i // 8) % 2)) for i in range(args.packages)]
    workspaces = {label: root / f'workspace-{label}' for label in binaries}
    runs = []
    base_args = ['build', '--mods', str(mods), '--max-packages-per-shard', '16',
                 '--stable-boundary-average', '16', '--min-packages-per-shard', '4']

    def run(label: str, scenario: str, pair: int) -> None:
        sources_before = inventory(mods)
        started = time.perf_counter()
        process = subprocess.run([str(binaries[label]), *base_args, '--workspace', str(workspaces[label])], capture_output=True, text=True)
        elapsed = time.perf_counter() - started
        (root / f'{scenario}-{pair}-{label}.log').write_text(process.stdout + process.stderr)
        if process.returncode:
            raise RuntimeError(f'{label} {scenario} failed: {process.stderr}')
        if sources_before != inventory(mods):
            raise AssertionError('build modified generated source corpus')
        match = re.search(r'Reused outputs: (\d+), rebuilt outputs: (\d+)', process.stdout)
        if not match or f'Resources verified: {args.packages}' not in process.stdout:
            raise AssertionError('missing verification proof')
        reused, rebuilt = map(int, match.groups())
        if scenario == 'unchanged' and (rebuilt != 0 or reused == 0):
            raise AssertionError('unchanged output was not reused')
        if scenario == 'changed-source' and (rebuilt == 0 or '1 reparsed' not in process.stdout):
            raise AssertionError('same-size restored-time source mutation was missed')
        if scenario == 'corrupted-output' and (reused != 0 or rebuilt == 0):
            raise AssertionError('corrupted sealed output was reused')
        runs.append({'variant':label, 'scenario':scenario, 'pair':pair, 'seconds':elapsed,
                     'reused':reused, 'rebuilt':rebuilt, 'sources_unchanged_by_build':True})
        print(label, scenario, pair, round(elapsed, 6), flush=True)

    def verify_outputs() -> None:
        trees = [workspaces[label] / 'shadow' / 'Mods' for label in binaries]
        if inventory(trees[0]) != inventory(trees[1]):
            raise AssertionError('before/after generated package bytes differ')
        for path in trees[1].rglob('*.package'):
            audit_package(path, include_entries=False)

    for label in binaries:
        run(label, 'first-build', 0)
    verify_outputs()
    for scenario in ['unchanged', 'changed-source', 'corrupted-output']:
        for pair in range(args.pairs):
            if scenario == 'changed-source':
                target = mods / 'mixed_00001.package'  # 26-byte raw fixture
                stat = target.stat()
                payload = bytearray(target.read_bytes())
                payload[144] ^= 1
                target.write_bytes(payload)
                os.utime(target, ns=(stat.st_atime_ns, stat.st_mtime_ns))
            if scenario == 'corrupted-output':
                for workspace in workspaces.values():
                    target = sorted((workspace / 'shadow' / 'Mods').rglob('*.package'))[0]
                    stat = target.stat()
                    payload = bytearray(target.read_bytes())
                    payload[-1] ^= 1
                    target.write_bytes(payload)
                    os.utime(target, ns=(stat.st_atime_ns, stat.st_mtime_ns))
            for label in (['before','after'] if pair % 2 == 0 else ['after','before']):
                run(label, scenario, pair)
            verify_outputs()
    report = {'method':'offline deterministic mixed raw/zlib/zero/tiny/1MiB-boundary/2MiB+ payloads; AB/BA alternating order; timed process excludes oracle/source hashing; first-build is NOT OS cold-cache',
              'binary_sha256':{label:digest(path) for label,path in binaries.items()},
              'packages': fixtures, 'runs':runs,
              'medians': {scenario:{label:statistics.median(r['seconds'] for r in runs if r['scenario']==scenario and r['variant']==label) for label in binaries} for scenario in ['first-build','unchanged','changed-source','corrupted-output']},
              'verification':'Every run retained full Rust payload/winner verification and source immutability; every pair produced byte-identical packages and passed independent deep zlib/DBPF audit.'}
    (root / 'report.json').write_text(json.dumps(report, indent=2))
    print(json.dumps(report['medians'], indent=2))


if __name__ == '__main__':
    main()
