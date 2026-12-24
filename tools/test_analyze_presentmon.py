#!/usr/bin/env python3
"""Synthetic-only PresentMon evidence tests; no capture or game proof."""
import contextlib
import copy
import csv
import io
import json
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import analyze_presentmon as tool


class PresentMonAnalysis(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix='PresentMon synthetic spaces ')
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.header = ['Application', 'ProcessID', 'SwapChainAddress', 'PresentRuntime', 'CPUStartTimeInMs', 'MsBetweenPresents', 'DisplayedTime']
        self.rows = [['TS4_x64.exe', '42', '0x1234', 'DXGI', str(i * 10), str(value), 'NA'] for i, value in enumerate([10, 10, 10, 100])]
        self.metadata = {
            'schema': tool.SCHEMA, 'evidence_kind': 'synthetic', 'run_id': 'synthetic-baseline-1', 'condition': 'baseline',
            'collector': {'name': 'PresentMon', 'version': '2.6.0', 'format': 'console-default', 'binary_sha256': 'a' * 64},
            'metric': dict(tool.METRIC), 'context': {key: 'b' * 64 if key.endswith('_sha256') else 'synthetic fixture' for key in tool.CONTEXT_KEYS},
            'capture': {'completed': True, 'collector_exit_code': 0, 'lost_events': 0,
                        'selection': 'entire-csv-single-process-single-swapchain', 'expected_cpu_start_span_ms': 30, 'span_tolerance_ms': .1},
            'target': {'application': 'TS4_x64.exe', 'pid': 42, 'swapchain': '0x1234', 'present_runtime': 'DXGI', 'process_created': 'synthetic-start-1'},
        }
        self.metadata['context'].update(hags='off', renderer='DX11', frame_generation='off')

    def fixture(self, name='capture', rows=None, metadata=None, raw=None, header=None):
        value = copy.deepcopy(metadata or self.metadata)
        if raw is None:
            stream = io.StringIO(newline='')
            writer = csv.writer(stream)
            writer.writerow(header or self.header)
            writer.writerows(self.rows if rows is None else rows)
            raw = stream.getvalue().encode()
        csv_path = self.root / (name + '.csv')
        csv_path.write_bytes(raw)
        value['csv'] = {'path': csv_path.name, 'sha256': tool.sha256(raw), 'bytes': len(raw), 'rows': len(self.rows if rows is None else rows)}
        manifest = self.root / (name + '.json')
        manifest.write_text(json.dumps(value))
        return manifest

    def candidate(self, change=None):
        metadata = copy.deepcopy(self.metadata)
        metadata.update(run_id='synthetic-candidate-1', condition='accelerated-observe')
        if change:
            change(metadata)
        rows = copy.deepcopy(self.rows)
        for row in rows:
            row[5] = str(float(row[5]) / 2)
        return self.fixture('candidate', rows=rows, metadata=metadata)

    def test_statistics_and_fps_are_distinct(self):
        result = tool.load_capture(self.fixture())
        stats = result['statistics']
        self.assertEqual(stats['median_ms'], 10)
        self.assertAlmostEqual(stats['p95_ms'], 86.5)
        self.assertAlmostEqual(stats['p99_ms'], 97.3)
        self.assertAlmostEqual(stats['aggregate_present_rate_fps'], 4000 / 130)
        self.assertNotAlmostEqual(stats['aggregate_present_rate_fps'], sum(1000 / float(r[5]) for r in self.rows) / 4)
        self.assertEqual(result['manifest']['csv']['sha256'], result['raw_csv_sha256'])

    def test_reordered_wide_csv_preserves_exact_statistics_and_identity_checks(self):
        # The collector may supply unused columns in any order. Resolve named
        # fields without assuming column positions, and preserve the full span.
        rows = [['TS4_x64.exe', '42', '0x1234', 'DXGI', str(i * 10),
                 str(8 + i % 41), 'NA'] for i in range(20001)]
        metadata = copy.deepcopy(self.metadata)
        metadata['capture']['expected_cpu_start_span_ms'] = (len(rows) - 1) * 10
        expected = tool.load_capture(self.fixture('ordered', rows=rows, metadata=metadata))['statistics']
        order = list(reversed(range(len(self.header))))
        header = [self.header[i] for i in order] + ['UnusedA', 'UnusedB']
        reordered = [[r[i] for i in order] + ['arbitrary,x', 'extra'] for r in rows]
        observed = tool.load_capture(self.fixture('reordered', rows=reordered, metadata=metadata, header=header))['statistics']
        self.assertEqual(observed, expected)
        self.assertEqual(observed['samples'], 20001)
        self.assertEqual(observed['cpu_start_span_ms'], 200000)
        bad = copy.deepcopy(reordered)
        bad[-1][header.index('CPUStartTimeInMs')] = bad[-2][header.index('CPUStartTimeInMs')]
        with self.assertRaisesRegex(ValueError, 'Duplicate/nonmonotonic CPUStartTimeInMs'):
            tool.load_capture(self.fixture('duplicate-end', rows=bad, metadata=metadata, header=header))
        bad = copy.deepcopy(reordered)
        bad[-1][header.index('ProcessID')] = '43'
        with self.assertRaisesRegex(ValueError, 'Mixed/unexpected process'):
            tool.load_capture(self.fixture('wrong-process-end', rows=bad, metadata=metadata, header=header))

    def test_comparison_preserves_evidence_and_direction(self):
        result = tool.compare(tool.load_capture(self.fixture()), tool.load_capture(self.candidate()))
        self.assertAlmostEqual(result['changes']['p99_ms']['change_percent'], -50)
        self.assertAlmostEqual(result['changes']['aggregate_present_rate_fps']['change_percent'], 100)
        self.assertTrue(result['changes']['p99_ms']['lower_is_better'])
        self.assertFalse(result['real_game_speedup_verified'])

    def test_refuses_incomparable_every_context_field(self):
        reference = tool.load_capture(self.fixture())
        for field in tool.CONTEXT_KEYS:
            with self.subTest(field=field):
                candidate = tool.load_capture(self.candidate())
                candidate['manifest']['context'][field] += '-changed'
                with self.assertRaisesRegex(ValueError, 'Incomparable context'):
                    tool.compare(reference, candidate)

    def test_metric_version_unit_and_component_rejected(self):
        for section, field, value in [('collector', 'version', '2.5.1'), ('collector', 'format', 'capture-app'),
                                      ('metric', 'column', 'DisplayedTime'), ('metric', 'unit', 'seconds'),
                                      ('metric', 'semantics', 'displayed-frame-duration')]:
            with self.subTest(field=field):
                metadata = copy.deepcopy(self.metadata)
                metadata[section][field] = value
                with self.assertRaises(ValueError): tool.load_capture(self.fixture(metadata=metadata))

    def test_collector_binary_hash_cannot_differ(self):
        reference = tool.load_capture(self.fixture())
        candidate = tool.load_capture(self.candidate(lambda m: m['collector'].update(binary_sha256='c' * 64)))
        with self.assertRaisesRegex(ValueError, 'Incomparable collector'): tool.compare(reference, candidate)

    def test_incomplete_lost_or_failed_capture_rejected(self):
        for field, value in [('completed', False), ('collector_exit_code', 7), ('lost_events', 1), ('lost_events', False),
                             ('selection', 'trimmed-best-frames'), ('span_tolerance_ms', 1000)]:
            with self.subTest(field=field):
                metadata = copy.deepcopy(self.metadata)
                metadata['capture'][field] = value
                with self.assertRaises(ValueError): tool.load_capture(self.fixture(metadata=metadata))

    def test_nonfinite_zero_negative_missing_and_na_metrics_rejected(self):
        for bad in ('NaN', 'inf', '-inf', '1e999', '0', '-2', '', 'NA'):
            with self.subTest(value=bad):
                rows = copy.deepcopy(self.rows)
                rows[1][5] = bad
                with self.assertRaises(ValueError): tool.load_capture(self.fixture(rows=rows))

    def test_mixed_identity_and_nonmonotonic_time_rejected(self):
        for index, bad in [(0, 'other.exe'), (1, '43'), (2, '0x5678'), (3, 'Other'), (4, '0'), (4, 'NaN')]:
            with self.subTest(index=index, bad=bad):
                rows = copy.deepcopy(self.rows)
                rows[1][index] = bad
                with self.assertRaises(ValueError): tool.load_capture(self.fixture(rows=rows))

    def test_changed_truncated_and_extra_raw_bytes_rejected(self):
        for transformation in (lambda raw: raw[:-10], lambda raw: raw + b'junk', lambda raw: raw.replace(b'100', b'101')):
            path = self.fixture()
            raw_path = path.with_suffix('.csv')
            raw_path.write_bytes(transformation(raw_path.read_bytes()))
            with self.assertRaisesRegex(ValueError, 'seal mismatch'): tool.load_capture(path)

    def test_resealed_partial_rows_and_capture_span_still_rejected(self):
        path = self.fixture(rows=self.rows[:-1])
        with self.assertRaisesRegex(ValueError, 'span'): tool.load_capture(path)
        rows = copy.deepcopy(self.rows)
        rows[-1].pop()
        with self.assertRaisesRegex(ValueError, 'partial CSV row'): tool.load_capture(self.fixture(rows=rows))

    def test_missing_final_newline_rejected(self):
        path = self.fixture()
        raw = path.with_suffix('.csv').read_bytes().rstrip(b'\r\n')
        with self.assertRaisesRegex(ValueError, 'newline'): tool.load_capture(self.fixture(raw=raw))

    def test_duplicate_header_and_malformed_csv_rejected(self):
        header = self.header + ['MsBetweenPresents']
        with self.assertRaisesRegex(ValueError, 'duplicate'): tool.load_capture(self.fixture(header=header))
        with self.assertRaises(csv.Error): tool.load_capture(self.fixture(raw=b'"unterminated\n'))

    def test_row_count_mismatch_rejected(self):
        path = self.fixture()
        data = json.loads(path.read_text())
        data['csv']['rows'] = 5
        path.write_text(json.dumps(data))
        with self.assertRaisesRegex(ValueError, 'row count'): tool.load_capture(path)

    def test_json_duplicate_keys_nonfinite_missing_fields_rejected(self):
        path = self.fixture()
        for raw in ('{"schema":"x","schema":"y"}', '{"value":NaN}', '{}', '[]'):
            path.write_text(raw)
            with self.assertRaises(ValueError): tool.load_capture(path)

    def test_legacy_timestamp_alias_is_not_silently_reinterpreted(self):
        header = [name.replace('CPUStartTimeInMs', 'CPUStartTime') for name in self.header]
        with self.assertRaisesRegex(ValueError, 'Missing supported'):
            tool.load_capture(self.fixture(header=header))

    def test_synthetic_and_game_evidence_cannot_mix(self):
        reference = tool.load_capture(self.fixture())
        candidate = tool.load_capture(self.candidate(lambda m: m.update(evidence_kind='external-game-capture')))
        with self.assertRaisesRegex(ValueError, 'Incomparable evidence_kind'):
            tool.compare(reference, candidate)

    def test_self_comparison_and_identical_evidence_rejected(self):
        reference = tool.load_capture(self.fixture())
        with self.assertRaises(ValueError): tool.compare(reference, reference)
        duplicate = copy.deepcopy(reference)
        duplicate['manifest'].update(run_id='other-run', condition='candidate')
        with self.assertRaisesRegex(ValueError, 'Identical raw'): tool.compare(reference, duplicate)

    def test_capture_protocol_length_must_match(self):
        reference = tool.load_capture(self.fixture())
        candidate = tool.load_capture(self.candidate())
        candidate['manifest']['capture']['span_tolerance_ms'] = .2
        with self.assertRaisesRegex(ValueError, 'capture protocol'): tool.compare(reference, candidate)

    def test_linked_capture_manifest_and_csv_are_rejected(self):
        manifest = self.fixture()
        csv_path = manifest.with_suffix('.csv')
        manifest_link = self.root / 'linked.json'
        csv_link = self.root / 'linked.csv'
        try:
            manifest_link.symlink_to(manifest)
            csv_link.symlink_to(csv_path)
        except (OSError, NotImplementedError) as error:
            self.skipTest(f'Symbolic links unavailable in this environment: {error}')
        before = manifest.read_bytes(), csv_path.read_bytes()
        with self.assertRaisesRegex(ValueError, 'Not a regular input file'):
            tool.load_capture(manifest_link)
        data = json.loads(before[0])
        data['csv']['path'] = csv_link.name
        manifest.write_text(json.dumps(data))
        with self.assertRaisesRegex(ValueError, 'Not a regular input file'):
            tool.load_capture(manifest)
        self.assertEqual(csv_path.read_bytes(), before[1])
        self.assertTrue(manifest_link.is_symlink())
        self.assertTrue(csv_link.is_symlink())
        manifest.write_bytes(before[0])
        self.assertEqual(tool.load_capture(manifest)['statistics']['samples'], len(self.rows))

    def test_manifest_or_csv_replacement_between_selection_and_open_refused(self):
        for suffix in ('.json', '.csv'):
            with self.subTest(suffix=suffix):
                manifest = self.fixture('swap-' + suffix[1:])
                selected = manifest.with_suffix(suffix).resolve()
                replacement = selected.with_name(selected.name + '.replacement')
                original = selected.read_bytes()
                # Same bytes and length, different selected file identity.
                replacement.write_bytes(original)
                saved = selected.with_name(selected.name + '.original')
                actual_open = os.open
                swapped = False

                def swap(name, flags):
                    nonlocal swapped
                    if Path(name) == selected and not swapped:
                        selected.rename(saved)
                        replacement.rename(selected)
                        swapped = True
                    return actual_open(name, flags)

                with patch.object(tool.os, 'open', side_effect=swap):
                    with self.assertRaisesRegex(ValueError, 'Input changed'):
                        tool.load_capture(manifest)
                self.assertTrue(swapped)
                self.assertEqual(saved.read_bytes(), original)
                self.assertEqual(selected.read_bytes(), original)
                self.assertEqual(tool.load_capture(manifest)['statistics']['samples'], len(self.rows))

    @unittest.skipUnless(hasattr(os, 'mkfifo') and hasattr(os, 'O_NONBLOCK'), 'POSIX FIFO only')
    def test_fifo_replacement_refused_without_waiting_for_writer(self):
        manifest = self.fixture('fifo-swap')
        selected = manifest.resolve()
        saved = selected.with_name(selected.name + '.original')
        original = selected.read_bytes()
        actual_open = os.open
        swapped = False

        def swap(name, flags):
            nonlocal swapped
            if Path(name) == selected and not swapped:
                # Assert before creating the FIFO so a broken candidate cannot hang CI.
                self.assertTrue(flags & os.O_NONBLOCK)
                selected.rename(saved)
                os.mkfifo(selected)
                swapped = True
            return actual_open(name, flags)

        with patch.object(tool.os, 'open', side_effect=swap):
            with self.assertRaisesRegex(ValueError, 'not a regular input file'):
                tool.load_capture(manifest)
        self.assertTrue(swapped)
        self.assertEqual(saved.read_bytes(), original)
        selected.unlink()
        saved.rename(selected)
        self.assertEqual(tool.load_capture(manifest)['statistics']['samples'], len(self.rows))

    def test_cli_writes_only_new_report_and_preserves_inputs(self):
        reference = self.fixture()
        candidate = self.candidate()
        before = {p: p.read_bytes() for p in self.root.iterdir()}
        output = self.root / 'report.json'
        self.assertEqual(tool.main([str(reference), str(candidate), '--output', str(output)]), 0)
        result = json.loads(output.read_text())
        self.assertFalse(result['real_game_speedup_verified'])
        with contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(tool.main([str(reference), '--output', str(reference)]), 1)
            self.assertEqual(tool.main([str(reference), '--output', str(output)]), 1)
        for path, raw in before.items(): self.assertEqual(path.read_bytes(), raw)


if __name__ == '__main__':
    unittest.main(verbosity=2)
