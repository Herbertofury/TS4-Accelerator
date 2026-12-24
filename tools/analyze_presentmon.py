#!/usr/bin/env python3
"""Read-only, version-pinned PresentMon CSV analysis. Never captures or launches.

Accepts only 2.6.0 console/default MsBetweenPresents in milliseconds. This is
application Present-call pacing, not displayed FPS or simulation tick speed.
"""
from __future__ import annotations

import argparse
import csv
import hashlib
import io
import json
import math
import os
from pathlib import Path
import re
import statistics
import stat
import sys

SCHEMA = 'ts4accel-presentmon-capture-v1'
METRIC = {'column': 'MsBetweenPresents', 'unit': 'ms', 'semantics': 'present-call-interval',
          'timestamp_column': 'CPUStartTimeInMs', 'timestamp_unit': 'ms'}
# All must match exactly; no normalization, guessed defaults or cross-version merge.
CONTEXT_KEYS = (
    'scenario_id', 'scenario_script_sha256', 'profile_sha256', 'content_sha256',
    'game_sha256', 'renderer', 'settings_sha256', 'machine_id', 'os_build',
    'gpu_driver', 'hags', 'cache_condition', 'simulation_speed', 'display_id',
    'measurement_protocol_sha256', 'collector_options_sha256', 'frame_generation',
)
MAX_CSV_BYTES = 64 * 1024 * 1024
MAX_ROWS = 1_000_000


def require(condition, message):
    if not condition:
        raise ValueError(message)


def sha256(raw):
    return hashlib.sha256(raw).hexdigest()


def strict_object(pairs):
    result = {}
    for key, value in pairs:
        require(key not in result, f'Duplicate JSON key: {key}')
        result[key] = value
    return result


def reject_constant(value):
    raise ValueError(f'Nonfinite JSON value: {value}')


def resolve_input(path):
    # Keep selected identity across resolution; a linked leaf is not evidence.
    path = Path(path)
    selected = path.lstat()
    require(stat.S_ISREG(selected.st_mode) and not path.is_symlink(),
            f'Not a regular input file: {path}')
    return path.resolve(), selected


def read_bounded(path, limit, selected):
    # Read one regular descriptor. Nonblocking open prevents a POSIX FIFO
    # replacement from hanging before the descriptor can be examined.
    require(selected.st_size <= limit, f'Input exceeds {limit} byte limit: {path}')

    def bounded_open(name, flags):
        return os.open(name, flags | getattr(os, 'O_NONBLOCK', 0) | getattr(os, 'O_NOFOLLOW', 0))

    with open(path, 'rb', opener=bounded_open) as stream:
        opened = os.fstat(stream.fileno())
        require(stat.S_ISREG(opened.st_mode) and os.path.samestat(selected, opened),
                f'Input changed or is not a regular input file: {path}')
        current = path.lstat()
        require(stat.S_ISREG(current.st_mode) and os.path.samestat(selected, current),
                f'Input changed or is not a regular input file: {path}')
        require(opened.st_size <= limit, f'Input exceeds {limit} byte limit: {path}')
        raw = stream.read(limit + 1)
    require(len(raw) <= limit, f'Input exceeds {limit} byte limit: {path}')
    return raw


def valid_hash(value):
    return isinstance(value, str) and re.fullmatch('[0-9a-f]{64}', value) is not None


def finite_number(text, label, positive=False):
    require(isinstance(text, str) and text.strip() != '', f'Missing {label}')
    try:
        value = float(text)
    except (ValueError, OverflowError) as error:
        raise ValueError(f'Invalid numeric {label}: {text!r}') from error
    require(math.isfinite(value) and (value > 0 if positive else value >= 0), f'Nonfinite/invalid {label}: {text!r}')
    return value


def percentile_type7(sorted_values, probability):
    index = (len(sorted_values) - 1) * probability
    low = math.floor(index)
    high = math.ceil(index)
    return sorted_values[low] + (sorted_values[high] - sorted_values[low]) * (index - low)


def load_capture(manifest_path):
    manifest_path, selected_manifest = resolve_input(manifest_path)
    manifest_raw = read_bounded(manifest_path, 1024 * 1024, selected_manifest)
    manifest = json.loads(manifest_raw.decode('utf-8-sig'), object_pairs_hook=strict_object, parse_constant=reject_constant)
    require(isinstance(manifest, dict) and manifest.get('schema') == SCHEMA, 'Unsupported capture manifest schema')
    required = {'run_id', 'condition', 'evidence_kind', 'collector', 'metric', 'context', 'capture', 'target', 'csv'}
    require(required <= manifest.keys(), 'Incomplete capture manifest')
    require(manifest['evidence_kind'] in ('synthetic', 'external-game-capture'), 'Unknown evidence kind')
    for field in ('run_id', 'condition'):
        require(isinstance(manifest[field], str) and manifest[field].strip(), f'Missing {field}')
    for field in ('collector', 'metric', 'context', 'capture', 'target', 'csv'):
        require(isinstance(manifest[field], dict), f'{field} must be an object')
    collector = manifest['collector']
    require(collector.get('name') == 'PresentMon' and collector.get('version') == '2.6.0'
            and collector.get('format') == 'console-default', 'Only PresentMon 2.6.0 console-default is supported; no metric-version guessing')
    require(valid_hash(collector.get('binary_sha256')), 'Missing exact collector binary SHA-256')
    require(manifest['metric'] == METRIC, 'Unsupported metric, semantics or unit')
    context = manifest['context']
    require(set(context) == set(CONTEXT_KEYS), 'Context keys must match the complete comparison contract')
    for key, value in context.items():
        require(isinstance(value, str) and value.strip() and value.lower() not in ('unknown', 'unspecified', 'n/a'), f'Missing comparison context: {key}')
        if key.endswith('_sha256'):
            require(valid_hash(value), f'Invalid context SHA-256: {key}')
    require(context['hags'] in ('on', 'off'), 'HAGS must be explicitly on/off')
    require(context['frame_generation'] == 'off', 'Frame-generated/repeated CPU-start samples are outside this analyzer contract')
    require(context['renderer'] in ('DX11', 'DX9'), 'Unsupported TS4 renderer identity')
    capture = manifest['capture']
    require(capture.get('completed') is True, 'Capture was not explicitly finalized')
    for field in ('collector_exit_code', 'lost_events'):
        require(type(capture.get(field)) is int and capture[field] == 0, f'Capture {field} must be verified zero')
    for field in ('expected_cpu_start_span_ms', 'span_tolerance_ms'):
        require(type(capture.get(field)) in (int, float) and 0 < capture[field] <= 86400000 and math.isfinite(capture[field]), f'Missing finite positive capture {field}')
    require(capture['span_tolerance_ms'] <= min(1000, capture['expected_cpu_start_span_ms'] * .01), 'Capture span tolerance exceeds 1%/1000ms bound')
    require(capture.get('selection') == 'entire-csv-single-process-single-swapchain', 'Filtered/partial captures are unsupported')
    target = manifest['target']
    require(type(target.get('pid')) is int and target['pid'] > 0, 'Invalid target PID')
    require(target.get('application') in ('TS4_x64.exe', 'TS4_x64_fpb.exe'), 'Unexpected target application')
    for field in ('swapchain', 'present_runtime', 'process_created'):
        require(isinstance(target.get(field), str) and target[field].strip(), f'Missing process identity: {field}')
    require(re.fullmatch(r'0x[0-9a-fA-F]+', target['swapchain']) is not None, 'Invalid swapchain identity')
    require(target['present_runtime'] == {'DX11': 'DXGI', 'DX9': 'D3D9'}[context['renderer']], 'Renderer and presentation runtime conflict')
    evidence = manifest['csv']
    require(isinstance(evidence.get('path'), str) and evidence['path'].strip(), 'Missing raw CSV path')
    require(valid_hash(evidence.get('sha256')), 'Missing raw CSV SHA-256')
    require(type(evidence.get('bytes')) is int and 0 < evidence['bytes'] <= MAX_CSV_BYTES, 'Invalid raw CSV byte count')
    require(type(evidence.get('rows')) is int and 2 <= evidence['rows'] <= MAX_ROWS, 'Capture requires 2..1000000 complete rows')
    csv_path = Path(evidence['path'])
    if not csv_path.is_absolute():
        csv_path = manifest_path.parent / csv_path
    csv_path, selected_csv = resolve_input(csv_path)
    raw = read_bounded(csv_path, MAX_CSV_BYTES, selected_csv)
    require(len(raw) == evidence['bytes'] and sha256(raw) == evidence['sha256'], 'Raw CSV seal mismatch (changed/truncated/wrong file)')
    require(raw.endswith(b'\n'), 'CSV lacks a finalized last record newline')
    reader = csv.reader(io.StringIO(raw.decode('utf-8-sig'), newline=''), strict=True)
    header = next(reader, [])
    require(header and len(set(header)) == len(header) and all(header), 'Empty/duplicate CSV headers')
    columns = ('Application', 'ProcessID', 'SwapChainAddress', 'PresentRuntime', 'CPUStartTimeInMs', METRIC['column'])
    require(set(columns) <= set(header), 'Missing supported PresentMon columns; no header/metric aliases accepted')
    # Resolve headers once and retain only the two timestamps used for span.
    application_col, pid_col, swapchain_col, runtime_col, start_col, interval_col = (header.index(name) for name in columns)
    intervals = []
    first_start = last_start = None
    for number, values in enumerate(reader, 2):
        require(len(values) == len(header), f'Malformed/partial CSV row {number}')
        require(len(intervals) < MAX_ROWS, 'Too many CSV rows')
        require(values[application_col] == target['application'] and values[pid_col] == str(target['pid'])
                and values[swapchain_col] == target['swapchain'] and values[runtime_col] == target['present_runtime'],
                f'Mixed/unexpected process, swapchain or runtime at row {number}')
        start = finite_number(values[start_col], f'CPUStartTimeInMs at row {number}')
        require(last_start is None or start > last_start, f'Duplicate/nonmonotonic CPUStartTimeInMs at row {number}')
        interval = finite_number(values[interval_col], f'MsBetweenPresents at row {number}', positive=True)
        intervals.append(interval)
        if first_start is None:
            first_start = start
        last_start = start
    require(len(intervals) == evidence['rows'], 'Raw CSV row count mismatch (partial/extra input)')
    span = last_start - first_start
    require(abs(span - capture['expected_cpu_start_span_ms']) <= capture['span_tolerance_ms'], 'Capture CPU-start span is incomplete or outside declared protocol')
    try:
        total = math.fsum(intervals)
    except OverflowError as error:
        raise ValueError('Frame interval total overflows') from error
    require(math.isfinite(total) and total > 0, 'Invalid frame interval total')
    ordered = sorted(intervals)
    stats = {'samples': len(intervals), 'interval_sum_ms': total, 'mean_ms': total / len(intervals),
             'median_ms': statistics.median(ordered), 'p95_ms': percentile_type7(ordered, .95),
             'p99_ms': percentile_type7(ordered, .99), 'max_ms': ordered[-1],
             'aggregate_present_rate_fps': 1000 * len(intervals) / total,
             'cpu_start_span_ms': span}
    require(all(math.isfinite(value) for value in stats.values()), 'Derived statistic is nonfinite')
    return {'manifest': manifest, 'manifest_path': str(manifest_path), 'manifest_sha256': sha256(manifest_raw),
            'raw_csv_path': str(csv_path), 'raw_csv_sha256': evidence['sha256'], 'statistics': stats}


def compare(reference, candidate):
    left, right = reference['manifest'], candidate['manifest']
    require(left['run_id'] != right['run_id'], 'Cannot compare a run to itself')
    require(left['condition'] != right['condition'], 'Comparison requires distinct labeled conditions')
    require(reference['raw_csv_sha256'] != candidate['raw_csv_sha256'], 'Identical raw evidence cannot substantiate a comparison')
    for field in ('collector', 'metric', 'context', 'evidence_kind'):
        require(left[field] == right[field], f'Incomparable {field}: identities/semantics differ')
    for field in ('application', 'present_runtime'):
        require(left['target'][field] == right['target'][field], f'Incomparable target {field}')
    for field in ('expected_cpu_start_span_ms', 'span_tolerance_ms'):
        require(left['capture'][field] == right['capture'][field], f'Incomparable capture protocol: {field}')
    deltas = {}
    for field in ('mean_ms', 'median_ms', 'p95_ms', 'p99_ms', 'max_ms', 'aggregate_present_rate_fps'):
        before = reference['statistics'][field]
        after = candidate['statistics'][field]
        change = (after - before) / before * 100
        require(math.isfinite(change), 'Comparison percentage is nonfinite')
        deltas[field] = {'reference': before, 'candidate': after, 'change_percent': change,
                         'lower_is_better': field != 'aggregate_present_rate_fps'}
    return {'schema': 'ts4accel-presentmon-comparison-v1', 'reference': reference, 'candidate': candidate,
            'metric': METRIC, 'percentile_method': 'linear interpolation, Hyndman-Fan type 7',
            'changes': deltas, 'real_game_speedup_verified': False,
            'interpretation': 'Descriptive single-capture comparison only. Present-call rate is not displayed FPS, mean instantaneous FPS, simulation speed, or startup time. Repeated matched runs and validated capture provenance are required for an improvement claim.'}


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('reference', type=Path, help='Sealed capture manifest JSON')
    parser.add_argument('candidate', type=Path, nargs='?', help='Optional comparable candidate manifest')
    parser.add_argument('--output', type=Path, help='Write a NEW JSON report; never overwrite existing files')
    args = parser.parse_args(argv)
    try:
        reference = load_capture(args.reference)
        if args.candidate:
            report = compare(reference, load_capture(args.candidate))
        else:
            report = {'schema': 'ts4accel-presentmon-analysis-v1', 'capture': reference,
                      'percentile_method': 'linear interpolation, Hyndman-Fan type 7',
                      'real_game_speedup_verified': False,
                      'interpretation': 'Present-call intervals only; not displayed FPS or simulation tick speed.'}
        rendered = json.dumps(report, indent=2, allow_nan=False) + '\n'
        if args.output:
            with args.output.open('x', encoding='utf-8') as stream:
                stream.write(rendered)
        else:
            print(rendered, end='')
    except (ValueError, OSError, UnicodeError, csv.Error, RecursionError) as error:
        print(f'Analysis refused: {error}', file=sys.stderr)
        return 1
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
