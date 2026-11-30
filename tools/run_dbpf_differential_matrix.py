#!/usr/bin/env python3
"""Bounded deterministic DBPF contract differential test; disposable files only.

Rust verify is a structural/index parser. The deep Python auditor also decodes
zlib. Those different contracts are explicit, never treated as equivalent.
"""
from __future__ import annotations

import argparse
import contextlib
import hashlib
import io
import json
from pathlib import Path
import random
import sqlite3
import struct
import subprocess
import sys
import zlib

import deep_package_audit as deep
import reference_dbpf_validator as compact
from generate_package_corpus import protected_path

SEED = 0x54A42026


def digest(data):
    return hashlib.sha256(data).hexdigest()


def check(condition, message):
    if not condition:
        raise RuntimeError(message)


def persist(path, value):
    temporary = path.with_suffix('.tmp')
    temporary.write_text(json.dumps(value, indent=2) + '\n', encoding='utf-8')
    temporary.replace(path)


def make_package(flags=0, extended=(True, True), seed=SEED, keys=None, compression=0, committed=1):
    rng = random.Random(seed)
    payloads = [bytes(rng.randrange(256) for _ in range(32)) for _ in extended]
    raw_sizes = [len(payload) for payload in payloads]
    if compression == 0x5A42:
        payloads = [zlib.compress(payload) for payload in payloads]
    keys = keys or [(0x54533441, 0xACC30001, 0x3333333300000000 + i + 1) for i in range(len(extended))]
    index_size = 4 + flags.bit_count() * 4 + sum(28 - flags.bit_count() * 4 + 4 * int(ext) for ext in extended)
    offset = (96 + index_size + 15) & ~15
    header = bytearray(96)
    header[:4] = b'DBPF'
    struct.pack_into('<II', header, 4, 2, 1)
    struct.pack_into('<III', header, 36, len(extended), 0, index_size)
    struct.pack_into('<IQ', header, 60, 3, 96)
    index = bytearray(struct.pack('<I', flags))
    for bit, value in ((1, keys[0][0] if keys else 0), (2, keys[0][1] if keys else 0), (4, keys[0][2] >> 32 if keys else 0)):
        if flags & bit: index += struct.pack('<I', value)
    positions = []
    resources = []
    for i, (key, payload, ext) in enumerate(zip(keys, payloads, extended)):
        for bit, value in ((1, key[0]), (2, key[1]), (4, key[2] >> 32)):
            if not flags & bit: index += struct.pack('<I', value)
        positions.append(96 + len(index))
        index += struct.pack('<IIII', key[2] & 0xFFFFFFFF, offset, len(payload) | (0x80000000 if ext else 0), raw_sizes[i])
        if ext: index += struct.pack('<HH', compression, committed)
        resources.append((offset, payload))
        offset += len(payload)
    data = header + index
    for offset, payload in resources:
        data += b'\0' * (offset - len(data))
        data += payload
    return data, positions


def matrix():
    cases = []
    def add(name, data, rust=True, audit=True, reason='legal structure', reference=False):
        cases.append({'name': name, 'bytes': bytes(data), 'rust_accepts': rust, 'audit_accepts': audit,
                      'contract': reason, 'compact_reference_required': reference})
    for flags in range(8):
        for label, extended in [('extended', (True, True)), ('nonextended', (False, False)), ('mixed', (True, False))]:
            data, _ = make_package(flags, extended)
            add(f'flags-{flags}-{label}', data, reference=label == 'extended')
    base, positions = make_package()
    first, second = positions
    def mutation(name, change, rust=False, audit=False, reason='documented structural invariant violated'):
        data = bytearray(base)
        change(data)
        add(name, data, rust, audit, reason)
    def u32(data, offset, value): struct.pack_into('<I', data, offset, value)
    for length in (0, 3, 95, 99, len(base) - 1):
        add(f'truncated-{length}', base[:length], False, False, 'header/index/payload range truncated')
    mutation('bad-magic', lambda data: data.__setitem__(slice(0, 4), b'NOPE'))
    mutation('unsupported-version', lambda data: u32(data, 8, 0))
    mutation('unsupported-index-version', lambda data: u32(data, 60, 2))
    mutation('unknown-index-flag', lambda data: u32(data, 96, 8))
    mutation('index-overlaps-header', lambda data: struct.pack_into('<Q', data, 64, 92))
    mutation('index-offset-overflow', lambda data: struct.pack_into('<Q', data, 64, 0xFFFFFFFFFFFFFFFF))
    mutation('index-shorter-than-flags', lambda data: u32(data, 44, 3))
    mutation('impossible-count', lambda data: u32(data, 36, 0xFFFFFFFF))
    mutation('index-trailing-words', lambda data: u32(data, 44, 72))
    mutation('payload-overlaps-header', lambda data: u32(data, first + 4, 80))
    mutation('payload-overlaps-index', lambda data: u32(data, first + 4, 100))
    mutation('payload-outside-file', lambda data: u32(data, first + 4, len(data)))
    original_offset = struct.unpack_from('<I', base, first + 4)[0]
    mutation('partial-payload-overlap', lambda data: u32(data, second + 4, original_offset + 1))
    mutation('uncompressed-size-mismatch', lambda data: u32(data, first + 12, 33))
    mutation('exact-shared-payload-range', lambda data: u32(data, second + 4, original_offset), True, True,
             'Different TGIs may share an identical stored payload range')
    mutation('duplicate-tgi', lambda data: u32(data, second, 1), True, True,
             'Parser records duplicate TGIs; scanner must retain byte-identical passthrough')
    mutation('reserved-header-words', lambda data: struct.pack_into('<III', data, 48, 1, 0xFFFFFFFF, 17), True, True,
             'DBPF 2.1 reserved words are not DBPF 1.x hole tables')
    mutation('short-offset-precedence', lambda data: (u32(data, 40, 96), struct.pack_into('<Q', data, 64, 0xFFFFFFFFFFFFFFFF)), True, True,
             'Nonzero short index offset takes precedence over long offset')
    mutation('zero-size-offset-zero', lambda data: (u32(data, first + 4, 0), u32(data, first + 8, 0x80000000), u32(data, first + 12, 0)), True, True,
             'Zero-size resource does not overlap the header')
    for kind in (0x1234, 0xFFE0, 0xFFFE, 0xFFFF):
        data, _ = make_package(compression=kind)
        add(f'preserved-compression-{kind:04x}', data, reason='Opaque/deleted/internal encoding is preserved, not guessed')
    data, _ = make_package(committed=0)
    add('committed-zero', data, reason='Committed metadata is preserved; parser has no committed==1 restriction')
    data, zpositions = make_package(compression=0x5A42)
    add('zlib-valid', data, reference=True)
    damaged = bytearray(data)
    offset = struct.unpack_from('<I', data, zpositions[0] + 4)[0]
    damaged[offset] ^= 0xFF
    add('zlib-corrupt-stream', damaged, True, False,
        'Intentional contract difference: Rust does not decode payloads; deep auditor validates zlib')
    damaged = bytearray(data)
    struct.pack_into('<I', damaged, zpositions[0] + 12, 31)
    add('zlib-decoded-size-mismatch', damaged, True, False,
        'Intentional contract difference: structural metadata parser versus zlib decode oracle')
    for flags in (0, 7):
        empty, _ = make_package(flags, ())
        add(f'empty-flags-{flags}', empty)
    return cases


def run_cli(cli, args, log_dir, label, timeout=20):
    try:
        result = subprocess.run([str(cli), *map(str, args)], capture_output=True, text=True, encoding='utf-8', errors='replace', timeout=timeout)
    except subprocess.TimeoutExpired as error:
        for channel in ('stdout', 'stderr'):
            value = getattr(error, channel) or b''
            if isinstance(value, bytes): value = value.decode('utf-8', errors='replace')
            (log_dir / (label + '.' + channel + '.log')).write_text(value, encoding='utf-8')
        raise RuntimeError(f'Bounded CLI timeout for {label}') from error
    (log_dir / (label + '.stdout.log')).write_text(result.stdout, encoding='utf-8')
    (log_dir / (label + '.stderr.log')).write_text(result.stderr, encoding='utf-8')
    check(result.returncode in (0, 1) and 'panicked at' not in result.stderr, f'CLI crash/panic: {label}')
    return {'exit_code': result.returncode, 'stdout': result.stdout, 'stderr': result.stderr}


def audit_result(path):
    try:
        result = deep.audit_package(path)
        return True, result
    except (deep.AuditError, ValueError, struct.error) as error:
        return False, {'error': str(error)}


def entries_manifest(audit):
    return [(entry['tgi'], entry['stored_size'], entry['uncompressed_size'], entry['compression'],
             entry['committed'], entry['stored_sha256']) for entry in audit['entries']]


def opaque_resource_records(path):
    """Independent byte-copy oracle, not a decoder or validity classifier."""
    data = path.read_bytes()
    count, short_offset, _ = struct.unpack_from('<III', data, 36)
    cursor = short_offset or struct.unpack_from('<Q', data, 64)[0]
    flags = struct.unpack_from('<I', data, cursor)[0]
    cursor += 4
    constants = {}
    for bit in (1, 2, 4):
        if flags & bit:
            constants[bit] = struct.unpack_from('<I', data, cursor)[0]
            cursor += 4
    records = []
    for _ in range(count):
        fields = []
        for bit in (1, 2, 4):
            if bit in constants:
                fields.append(constants[bit])
            else:
                fields.append(struct.unpack_from('<I', data, cursor)[0])
                cursor += 4
        low, offset, stored, raw = struct.unpack_from('<IIII', data, cursor)
        cursor += 16
        compression, committed = 0, 1
        if stored & 0x80000000:
            compression, committed = struct.unpack_from('<HH', data, cursor)
            cursor += 4
        stored &= 0x7FFFFFFF
        check(offset + stored <= len(data), 'Opaque oracle encountered an out-of-range payload')
        tgi = f'{fields[0]:08X}-{fields[1]:08X}-{((fields[2] << 32) | low):016X}'
        records.append((tgi, stored, raw, compression, committed, digest(data[offset:offset + stored])))
    return records


def source_seal(root):
    return {str(p.relative_to(root)): digest(p.read_bytes()) for p in sorted(root.rglob('*')) if p.is_file()}


def generated_order(root):
    order = []
    priority = 500
    for line in (root / 'Resource.cfg').read_text().splitlines():
        parts = line.split(maxsplit=1)
        if not parts: continue
        if parts[0] == 'Priority': priority = int(parts[1])
        elif parts[0] == 'PackedFile':
            relative = parts[1].replace('\\', '/')
            check(not any(char in relative for char in '*?'), 'Generated resource config unexpectedly uses globbing')
            path = (root / relative).resolve()
            check(path.is_relative_to(root.resolve()), 'Generated package escapes disposable shadow')
            order.append((priority, len(order), path))
        else: raise RuntimeError('Unexpected generated Resource.cfg directive')
    return [path for _, _, path in sorted(order)]


def run_case(cli, root, case):
    directory = root / case['name']
    mods, workspace = directory / 'profile/Mods', directory / 'workspace'
    mods.mkdir(parents=True)
    package = mods / 'fixture.package'
    package.write_bytes(case['bytes'])
    (mods / 'Resource.cfg').write_text('Priority 500\nPackedFile *.package\n')
    before = source_seal(mods)
    result = {key: value for key, value in case.items() if key != 'bytes'}
    result.update(file_sha256=digest(case['bytes']), file_bytes=len(case['bytes']))
    rust = run_cli(cli, ['verify', '--package', package], directory, 'verify')
    accepted, audit = audit_result(package)
    result.update(rust=rust, audit_accepted=accepted, audit=audit)
    try:
        with contextlib.redirect_stdout(io.StringIO()): compact.validate(package)
        result['compact_reference_accepted'] = True
    except (ValueError, struct.error) as error:
        result['compact_reference_accepted'] = False
        result['compact_reference_error'] = str(error)
    check((rust['exit_code'] == 0) == case['rust_accepts'], f"Rust contract mismatch: {case['name']}")
    check(accepted == case['audit_accepts'], f"Deep audit contract mismatch: {case['name']}")
    if case['compact_reference_required']:
        check(result['compact_reference_accepted'], f"Compact fixture validator rejected supported case: {case['name']}")
    build = run_cli(cli, ['build', '--mods', mods, '--workspace', workspace, '--full-hash'], directory, 'build')
    check(build['exit_code'] == 0, f"Build failed instead of preserving input: {case['name']}")
    with sqlite3.connect((workspace / 'state/manifest.sqlite').resolve().as_uri() + '?mode=ro', uri=True) as database:
        records = database.execute('SELECT safety_class FROM packages').fetchall()
    expected_class = 'passthrough-unparsed' if not case['rust_accepts'] else ('passthrough-duplicate-tgi' if case['name'] == 'duplicate-tgi' else 'merge-safe')
    check(records == [(expected_class,)], f"Scanner classification mismatch: {case['name']}: {records}")
    result['scanner_class'] = expected_class
    outputs = generated_order(workspace / 'shadow/Mods')
    if expected_class.startswith('passthrough'):
        check(len(outputs) == 1 and outputs[0].read_bytes() == case['bytes'], f"Passthrough bytes changed: {case['name']}")
        result['passthrough_byte_identity'] = True
    elif accepted:
        observed = []
        for output in outputs:
            output_audit = deep.audit_package(output)
            check(not output_audit['duplicate_tgis'], 'Generated shard contains duplicate TGIs')
            if all(entry['committed'] == 1 for entry in output_audit['entries']):
                with contextlib.redirect_stdout(io.StringIO()): compact.validate(output)
            else:
                result['output_compact_reference'] = 'outside narrow validator contract: committed metadata is not 1'
            observed.extend(entries_manifest(output_audit))
        check(observed == entries_manifest(audit), f"Resource metadata/payload changed: {case['name']}")
        result['independent_resource_identity'] = True
    else:
        # Invalid zlib stays an invalid opaque stream; verify exact metadata and
        # stored bytes without claiming it is decoded, repaired or game-safe.
        observed = [entry for output in outputs for entry in opaque_resource_records(output)]
        check(observed == opaque_resource_records(package), f"Opaque resource bytes changed: {case['name']}")
        result['independent_resource_identity'] = 'exact opaque bytes/metadata retained; zlib remains invalid'
    check(source_seal(mods) == before, f"Disposable source was modified: {case['name']}")
    result['source_unchanged'] = True
    return result


def winner_scenario(cli, root, name, duplicate=False, priorities=False):
    directory = root / name
    mods, workspace = directory / 'profile/Mods', directory / 'workspace'
    mods.mkdir(parents=True)
    sources = []
    cfg = []
    for index, priority in enumerate([100, 100, 600] if priorities else [500, 500, 500]):
        file = mods / f'{index:02d}.package'
        keys = [(1, 2, 3), (1, 2, 3 if duplicate and index == 1 else 100 + index)]
        data, _ = make_package(seed=SEED + index, keys=keys)
        file.write_bytes(data)
        cfg.extend([f'Priority {priority}', f'PackedFile {file.name}'])
        sources.append(file)
    (mods / 'Resource.cfg').write_text('\n'.join(cfg) + '\n')
    before = source_seal(mods)
    result = run_cli(cli, ['build', '--mods', mods, '--workspace', workspace, '--full-hash'], directory, 'build')
    check(result['exit_code'] == 0, f'Winner scenario build failed: {name}')
    source_entries = [entry for file in sources for entry in entries_manifest(deep.audit_package(file))]
    output_entries = [entry for file in generated_order(workspace / 'shadow/Mods') for entry in entries_manifest(deep.audit_package(file))]
    check(source_entries == output_entries, f'Ordered resource occurrences changed: {name}')
    source_winners = {entry[0]: entry for entry in source_entries}
    output_winners = {entry[0]: entry for entry in output_entries}
    check(source_winners == output_winners, f'Last-occurrence winner mismatch: {name}')
    if duplicate:
        units = json.loads((workspace / 'state/last-plan.json').read_text())['units']
        copies = [workspace / 'shadow/Mods' / unit['output_relative'] for unit in units if unit['kind'] == 'passthrough']
        check(len(copies) == 1 and copies[0].read_bytes() == sources[1].read_bytes(), 'Duplicate-TGI barrier was not byte-preserved')
    check(source_seal(mods) == before, 'Winner scenario source changed')
    return {'name': name, 'source_unchanged': True, 'ordered_occurrences': len(source_entries), 'winner_count': len(source_winners),
            'resource_sequence_sha256': digest(json.dumps(source_entries).encode()), 'build': result,
            'note': 'Occurrence/winner equivalence under declared order, not evidence of actual game behavior'}


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--cli', required=True, type=Path)
    parser.add_argument('--output', required=True, type=Path, help='New dedicated directory; must not exist')
    args = parser.parse_args(argv)
    cli, root = args.cli.resolve(), args.output.resolve()
    check(cli.is_file(), 'Release CLI not found')
    check(not protected_path(root), 'Refusing a Sims 4 original user/game tree')
    check(not root.exists(), 'Output must be a new dedicated disposable directory')
    root.mkdir(parents=True)
    binary_hash = digest(cli.read_bytes())
    report = {'schema': 'ts4accel-dbpf-differential-v1', 'seed': SEED, 'cli': str(cli), 'cli_sha256': binary_hash,
              'synthetic_only': True, 'real_game_speedup_verified': False, 'status': 'running', 'cases': [], 'winner_scenarios': [],
              'oracle_sha256': {p.name: digest(p.read_bytes()) for p in [Path(deep.__file__), Path(compact.__file__), Path(__file__)]}}
    path = root / 'report.json'
    persist(path, report)
    try:
        for case in matrix():
            report['active_case'] = case['name']
            persist(path, report)
            report['cases'].append(run_case(cli, root / 'matrix', case))
            persist(path, report)
        for name, duplicate, priorities in [('cross-file-conflicts', False, False), ('priority-boundary', False, True), ('duplicate-tgi-barrier', True, False)]:
            report['active_case'] = name
            report['winner_scenarios'].append(winner_scenario(cli, root / 'winners', name, duplicate, priorities))
            persist(path, report)
        check(digest(cli.read_bytes()) == binary_hash, 'CLI binary changed during the experiment')
        report['status'] = 'passed'
        report.pop('active_case', None)
    except Exception as error:
        report['status'] = 'failed'
        report['error'] = f'{type(error).__name__}: {error}'
    finally:
        persist(path, report)
    print(f"{report['status']}: {len(report['cases'])} structural cases, {len(report['winner_scenarios'])} winner scenarios; {path}")
    if report.get('error'): print(report['error'], file=sys.stderr)
    return 0 if report['status'] == 'passed' else 1


if __name__ == '__main__':
    raise SystemExit(main())
