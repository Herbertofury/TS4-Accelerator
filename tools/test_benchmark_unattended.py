#!/usr/bin/env python3
"""Synthetic contract and subprocess tests. No Sims 4 launch/speed proof."""
import copy
from datetime import datetime, timedelta, timezone
import importlib.util
import json
import os
from pathlib import Path
import signal
import shutil
import subprocess
import sys
import tempfile
import threading
import time
import types
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import benchmark_unattended as bench

MOCK = r'''
import hashlib, json, os, pathlib, subprocess, sys, time
workspace, mode, behavior = pathlib.Path(sys.argv[1]), sys.argv[2], sys.argv[3]
if mode == 'launcher':
    if behavior == 'launcher-failure':
        print('synthetic launcher failure', file=sys.stderr)
        sys.exit(7)
    if behavior == 'launcher-timeout':
        time.sleep(30)
        sys.exit(0)
    game = subprocess.Popen([sys.executable, __file__, str(workspace), 'game', behavior, str(os.getpid())])
    while not (workspace.parent / f'process-{game.pid}.json').exists(): time.sleep(.005)
    print(f'Launched TS4 Accelerator process PID {game.pid} with runtime hooks confirmed', flush=True)
    sys.exit(0)
(workspace.parent / f'process-{os.getpid()}.json').write_text(json.dumps({'parent_pid': int(sys.argv[4]) if len(sys.argv) > 4 else os.getppid()}))
if behavior == 'early-exit':
    sys.exit(9)
while True:
    requests = list(workspace.glob('benchmarks/*/*/request.json'))
    active = next((p for p in requests if json.loads(p.read_text())['pid'] == os.getpid()), None)
    if active:
        break
    time.sleep(.005)
request = json.loads(active.read_text())
if behavior == 'no-evidence':
    time.sleep(30)
    sys.exit(0)
from datetime import datetime, timezone
value = {k: request[k] for k in ('schema', 'run_id', 'nonce', 'pid', 'process_created', 'executable')}
artifact = pathlib.Path(request['evidence_directory']) / 'synthetic.txt'
artifact.write_text('SYNTHETIC fixture evidence; not game proof')
value.update(endpoint='interactive-main-menu', observed_utc=datetime.now(timezone.utc).isoformat(),
             detector='synthetic fixture v1', artifact=str(artifact),
             artifact_sha256=hashlib.sha256(artifact.read_bytes()).hexdigest())
if behavior == 'wrong-nonce': value['nonce'] = 'old-run'
ready = pathlib.Path(request['ready_file'])
temporary = ready.with_suffix('.tmp')
temporary.write_text(json.dumps(value))
temporary.replace(ready)
while not (active.parent / 'accepted.json').exists():
    time.sleep(.005)
if behavior == 'exit-timeout': time.sleep(30)
if behavior == 'source-mutation': (workspace.parent / 'Mods' / 'source.package').write_text('changed')
sys.exit(12 if behavior == 'bad-exit' else 0)
'''


class LinuxMockProcesses:
    """Linux-only fixture inspector. Never used by the production CLI."""
    def __init__(self, root, existing=()):
        self.root = root
        self.existing = list(existing)
        self.owned = set()
        self.exits = {}

    def games(self):
        return self.existing

    def identity(self, pid):
        self.owned.add(pid)
        try:
            values = Path(f'/proc/{pid}/stat').read_text().split(') ', 1)[1].split()
            if values[0] == 'Z':
                self.exits[pid] = int(values[49]) >> 8
                return None
            executable = str(Path(f'/proc/{pid}/exe').resolve())
            receipt = self.root / f'process-{pid}.json'
            parent_pid = json.loads(receipt.read_text())['parent_pid'] if receipt.exists() else int(values[1])
            return bench.ProcessIdentity(pid, values[19], executable, parent_pid)
        except FileNotFoundError:
            return None

    def retain(self, identity):
        if self.identity(identity.pid) != identity:
            raise RuntimeError('Mock process identity changed')

    def alive(self, identity):
        return self.identity(identity.pid) == identity

    def exit_code(self, identity):
        return self.exits.get(identity.pid, 0)

    def release(self):
        pass

    def cleanup(self):
        for pid in self.owned:
            try:
                os.kill(pid, signal.SIGTERM)
            except ProcessLookupError:
                pass
            try:
                os.waitpid(pid, 0)
            except ChildProcessError:
                pass
        for child in bench.ACTIVE_LAUNCHERS:
            child.poll()
        bench.ACTIVE_LAUNCHERS.clear()


class Contracts(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix='TS4 contract spaces ')
        # Match the production CLI's canonical path contract. Windows TEMP can
        # use a short account name (RUNNER~1) that resolve() expands below.
        self.root = Path(self.temp.name).resolve()
        self.addCleanup(self.temp.cleanup)
        self.artifact = self.root / 'evidence.txt'
        self.artifact.write_text('synthetic image substitute')
        self.request = {'schema': bench.SCHEMA, 'run_id': 'run-one', 'nonce': 'unguessable-test',
                        'pid': 72, 'process_created': '13373443454345344', 'executable': 'C:\\Game Path\\TS4_x64.exe',
                        'issued_utc': (datetime.now(timezone.utc) - timedelta(seconds=1)).isoformat(),
                        'evidence_directory': str(self.root)}
        self.evidence = dict(self.request)
        self.evidence.update(endpoint='interactive-main-menu', observed_utc=bench.utc_now(),
                             detector='synthetic v1', artifact=str(self.artifact), artifact_sha256=bench.sha256(self.artifact))
        self.ready = self.root / 'ready.json'

    def validate(self, value):
        bench.atomic_json(self.ready, value)
        return bench.validate_evidence(self.ready, self.request)

    def test_valid(self):
        self.assertEqual(self.validate(self.evidence)['pid'], 72)

    def test_identity_contract_rejects_every_mismatch(self):
        for field in ('schema', 'run_id', 'nonce', 'pid', 'process_created', 'executable'):
            with self.subTest(field=field):
                value = dict(self.evidence, **{field: 'wrong'})
                with self.assertRaises(ValueError): self.validate(value)

    def test_pid_boolean_is_not_integer(self):
        request = dict(self.request, pid=1)
        value = dict(self.evidence, pid=True)
        bench.atomic_json(self.ready, value)
        with self.assertRaises(ValueError): bench.validate_evidence(self.ready, request)

    def test_process_presence_is_not_menu(self):
        with self.assertRaises(ValueError): self.validate(dict(self.evidence, endpoint='process-started'))

    def test_stale_future_and_naive_times_rejected(self):
        for when in ('2000-01-01T00:00:00+00:00', '2100-01-01T00:00:00+00:00', '2026-01-01T00:00:00'):
            with self.subTest(when=when), self.assertRaises(ValueError): self.validate(dict(self.evidence, observed_utc=when))

    def test_artifact_escape_empty_and_corruption_rejected(self):
        with self.assertRaises(ValueError): self.validate(dict(self.evidence, artifact=str(self.root.parent / 'outside.txt')))
        self.artifact.write_text('changed')
        with self.assertRaises(ValueError): self.validate(self.evidence)
        self.artifact.write_text('')
        with self.assertRaises(ValueError): self.validate(self.evidence)

    def test_missing_detector(self):
        with self.assertRaises(ValueError): self.validate(dict(self.evidence, detector=''))

    def test_malformed_or_oversized_json(self):
        for raw in ('{', 'x' * 65537, '[]'):
            self.ready.write_text(raw)
            with self.assertRaises(ValueError): bench.validate_evidence(self.ready, self.request)

    @unittest.skipIf(os.name == 'nt', 'Symlink creation needs permissions on Windows')
    def test_symlink_artifact_and_source_rejected(self):
        link = self.root / 'linked'
        link.symlink_to(self.artifact)
        with self.assertRaises(ValueError): self.validate(dict(self.evidence, artifact=str(link)))
        with self.assertRaises(ValueError): bench.source_snapshot([self.root])

    def test_partial_report_has_no_medians(self):
        report = {'status': 'failed', 'source_audit': 'passed', 'modes': ['baseline'], 'results': [{'mode': 'baseline', 'status': 'completed', 'elapsed_ms': 1}]}
        bench.summarize(report)
        self.assertFalse(report['comparison_valid'])
        self.assertEqual(report['medians_ms'], {})

    def test_missing_detector_handshake_fails_before_launch(self):
        config = types.SimpleNamespace(detector_name='verified detector v1', detector_timeout=.02, poll=.005)
        with self.assertRaisesRegex(TimeoutError, 'detector handshake'):
            bench.wait_for_detector(config, self.root)
        self.assertTrue((self.root / 'detector-request.json').exists())

    def test_fresh_detector_handshake(self):
        config = types.SimpleNamespace(detector_name='verified detector v1', detector_timeout=1, poll=.005)
        def detector():
            request = self.root / 'detector-request.json'
            while not request.exists(): time.sleep(.005)
            value = json.loads(request.read_text())
            value['observed_utc'] = bench.utc_now()
            bench.atomic_json(self.root / 'detector-ready.json', value)
        worker = threading.Thread(target=detector)
        worker.start()
        result = bench.wait_for_detector(config, self.root)
        worker.join()
        self.assertEqual(result['detector'], config.detector_name)

    def test_stale_detector_handshake_rejected(self):
        config = types.SimpleNamespace(detector_name='verified detector v1', detector_timeout=.02, poll=.005)
        bench.atomic_json(self.root / 'detector-ready.json', {'schema': 'ts4accel-detector-handshake-v1', 'nonce': 'stale'})
        with self.assertRaisesRegex(ValueError, 'handshake mismatch'):
            bench.wait_for_detector(config, self.root)

    def test_isolation_requires_current_separate_account_and_exact_roots(self):
        documents = self.root / 'Test Documents'
        mods = documents / 'Electronic Arts' / 'The Sims 4' / 'Mods'
        mods.mkdir(parents=True)
        original = self.root / 'Original User Data'
        original.mkdir()
        installation = self.root / 'Game Install'
        installation.mkdir()
        game = installation / 'TS4_x64.exe'
        game.write_text('synthetic executable')
        path = self.root / 'isolation.json'
        config = types.SimpleNamespace(isolation_evidence=path, game=game, mods=mods,
                                       workspace=self.root / 'Workspace', protected_trees=[mods])
        value = {'schema': 'ts4accel-isolated-profile-v1', 'method': 'dedicated-disposable-windows-account',
                 'test_account_sid': 'S-1-5-21-111', 'original_account_sid': 'S-1-5-21-222',
                 'test_documents': str(documents), 'original_user_data': str(original),
                 'game_install_root': str(installation), 'game': str(game), 'mods': str(mods),
                 'verified_no_profile_redirection': True, 'reviewed_by': 'synthetic test'}
        profile = {'account_sid': 'S-1-5-21-111', 'documents': documents}
        bench.atomic_json(path, value)
        bench.validate_isolation(config, profile)
        self.assertIn(original, config.protected_trees)
        self.assertIn(installation, config.protected_trees)
        # Regression: isolation/overlap checks must happen before creating reports
        # even for roots unknown until the isolation contract is loaded.
        for protected in (original, installation):
            config.workspace = protected / 'must-not-be-created'
            with self.assertRaisesRegex(ValueError, 'overlaps'):
                bench.execute(config, types.SimpleNamespace(profile=lambda: profile))
            self.assertFalse(config.workspace.exists())
        config.workspace = self.root / 'Workspace'
        if os.name != 'nt':
            linked_documents = self.root / 'linked-documents'
            linked_documents.symlink_to(documents, target_is_directory=True)
            with self.assertRaisesRegex(ValueError, 'reparse'):
                bench.validate_isolation(config, dict(profile, documents=linked_documents))
        for field, bad in [('test_account_sid', 'S-1-5-21-333'), ('original_account_sid', profile['account_sid']),
                           ('verified_no_profile_redirection', False), ('original_user_data', str(mods.parent)),
                           ('test_documents', str(original)), ('method', 'guessed-command-line-switch')]:
            with self.subTest(field=field), self.assertRaises(ValueError):
                bench.atomic_json(path, dict(value, **{field: bad}))
                bench.validate_isolation(config, profile)

    def test_direct_execute_rejects_overlap_without_writing(self):
        source = self.root / 'protected'
        source.mkdir()
        workspace = source / 'must-not-be-created'
        config = types.SimpleNamespace(workspace=workspace, protected_trees=[source])
        with self.assertRaisesRegex(ValueError, 'overlaps'):
            bench.execute(config, object(), lambda mode: [])
        self.assertFalse(workspace.exists())

    def test_rotation(self):
        modes = ['baseline', 'observe', 'normalize']
        self.assertEqual([bench.run_order(i, modes)[0] for i in range(1, 4)], modes)
        self.assertEqual(bench.run_order(4, modes), modes)

    def test_timeout(self):
        with self.assertRaises(TimeoutError): bench.wait_until(lambda: False, .02, 'synthetic fixture', .005)


@unittest.skipUnless(sys.platform.startswith('linux'), 'Real mock subprocess integration currently uses /proc on Linux')
class MockSubprocesses(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix='TS4 mock paths with spaces ')
        self.addCleanup(self.temp.cleanup)
        root = Path(self.temp.name)
        (root / 'Mods').mkdir()
        (root / 'Mods' / 'source.package').write_text('original synthetic data')
        self.script = root / 'mock game.py'
        self.script.write_text(MOCK)
        self.config = types.SimpleNamespace(game=Path(sys.executable).resolve(), accelerator=Path(sys.executable).resolve(),
                                           runtime_dll=root / 'mock.dll', mods=root / 'Mods', workspace=root / 'work space',
                                           detector_name='synthetic fixture v1', detector_timeout=.1, runs=2, cache_policy='compare', launch_timeout=1, menu_timeout=.8,
                                           exit_timeout=.5, poll=.005, cooldown=0, protected_trees=[root / 'Mods', root / 'Saves', root / 'Tray'])
        self.processes = LinuxMockProcesses(root)
        self.addCleanup(self.processes.cleanup)

    def execute(self, behavior='ok', first_mode=None):
        def command(mode):
            kind = 'game' if mode == 'baseline' else 'launcher'
            action = behavior if first_mode is None or mode == first_mode else 'ok'
            return [sys.executable, str(self.script), str(self.config.workspace), kind, action]
        return bench.execute(self.config, self.processes, command)

    def test_complete_rotating_subprocess_experiment_with_spaces(self):
        report, directory = self.execute()
        self.assertEqual(report['status'], 'completed', report)
        self.assertEqual(len(report['results']), 6)
        self.assertEqual(report['source_audit'], 'passed')
        self.assertEqual(report['evidence_kind'], 'synthetic-mock')
        self.assertTrue(report['comparison_valid'])
        self.assertEqual(json.loads((directory / 'report.json').read_text()), report)
        self.assertEqual(len((directory / 'runs.csv').read_text().splitlines()), 7)
        self.assertTrue(all(r['menu_evidence']['detector'] == 'synthetic fixture v1' for r in report['results']))

    def test_existing_game_is_never_launched_or_touched(self):
        self.processes.existing = [12345]
        report, _ = self.execute()
        self.assertEqual(report['status'], 'failed')
        self.assertFalse(self.processes.owned)
        self.assertIn('Existing TS4', report['error'])

    def test_existing_benchmark_lock_is_preserved_without_launch(self):
        state = self.config.workspace / 'benchmarks'
        state.mkdir(parents=True)
        lock = state / '.unattended.lock'
        lock.write_text('existing unrelated experiment')
        report, _ = self.execute()
        self.assertEqual(report['status'], 'failed')
        self.assertFalse(self.processes.owned)
        self.assertEqual(lock.read_text(), 'existing unrelated experiment')

    def test_menu_timeout_persists_and_leaves_process_alive(self):
        report, directory = self.execute('no-evidence')
        self.assertIn('fresh interactive-menu', report['error'])
        self.assertEqual(report['source_audit'], 'passed')
        self.assertEqual(len(report['results']), 1)
        self.assertTrue(Path(report['recovery_lock']).exists())
        self.assertIsNotNone(self.processes.identity(report['results'][0]['pid']))
        self.assertEqual(json.loads((directory / 'report.json').read_text())['status'], 'failed')

    def test_launcher_timeout_preserves_partial_baseline_and_logs(self):
        report, directory = self.execute('launcher-timeout', 'accelerated-observe')
        self.assertEqual([r['status'] for r in report['results']], ['completed', 'failed'])
        self.assertIn('launch timed out', report['error'])
        self.assertEqual(report['medians_ms'], {})
        row = report['results'][-1]
        self.assertIsNotNone(self.processes.identity(row['launcher_pid']))
        self.assertTrue((directory / row['run_id'] / 'launcher.stderr.log').exists())

    def test_launcher_failure_preserves_diagnostics(self):
        report, directory = self.execute('launcher-failure', 'accelerated-observe')
        self.assertIn('exit code 7', report['error'])
        row = report['results'][-1]
        self.assertIn('synthetic launcher failure', (directory / row['run_id'] / 'launcher.stderr.log').read_text())

    def test_exit_timeout_preserves_accepted_evidence(self):
        report, directory = self.execute('exit-timeout')
        self.assertIn('normal game exit', report['error'])
        self.assertIsNotNone(report['results'][0]['elapsed_ms'])
        self.assertEqual(report['medians_ms'], {})
        self.assertTrue((directory / report['results'][0]['run_id'] / 'accepted.json').exists())

    def test_wrong_nonce_fails_closed(self):
        report, _ = self.execute('wrong-nonce')
        self.assertIn('nonce', report['error'])
        self.assertIsNone(report['results'][0]['elapsed_ms'])

    def test_nonzero_game_exit_is_failure(self):
        report, _ = self.execute('bad-exit')
        self.assertIn('nonzero code 12', report['error'])
        self.assertFalse(report['comparison_valid'])

    def test_source_mutation_invalidates_experiment(self):
        report, _ = self.execute('source-mutation')
        self.assertEqual(report['source_audit'], 'failed')
        self.assertEqual(report['status'], 'failed')
        self.assertFalse(report['comparison_valid'])
        self.assertEqual(len(report['results']), 1)


PWSH = os.environ.get('TS4ACCEL_PWSH') or shutil.which('pwsh')


@unittest.skipUnless(PWSH, 'PowerShell executable unavailable')
class PowerShellWrapper(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix='TS4 wrapper spaces ')
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        (self.root / 'scripts').mkdir()
        (self.root / 'tools').mkdir()
        source = Path(__file__).resolve().parents[1] / 'scripts' / 'benchmark-launch.ps1'
        shutil.copyfile(source, self.root / 'scripts' / source.name)
        (self.root / 'tools' / 'benchmark_unattended.py').write_text(
            'import json, os, pathlib, sys\n'
            'pathlib.Path(os.environ["TS4_CAPTURE"]).write_text(json.dumps(sys.argv[1:]))\n'
            'sys.exit(int(os.environ.get("TS4_MOCK_EXIT", "0")))\n')
        self.capture = self.root / 'capture.json'
        self.environment = dict(os.environ, TS4_CAPTURE=str(self.capture))
        self.command = [PWSH, '-NoProfile', '-File', str(self.root / 'scripts' / 'benchmark-launch.ps1'),
                        '-Unattended', '-Game', str(self.root / 'Game Path' / 'TS4_x64.exe'),
                        '-Mods', str(self.root / 'Mods With Spaces'), '-Workspace', str(self.root / 'Work Space'),
                        '-Python', sys.executable, '-IsolationEvidence', str(self.root / 'reviewed isolation.json')]

    def run_wrapper(self, extra):
        return subprocess.run(self.command + extra, env=self.environment, capture_output=True, text=True, timeout=15)

    def test_argument_boundaries_with_spaces_and_quotes(self):
        result = self.run_wrapper(['-DetectorName', 'verified "menu" detector v1'])
        self.assertEqual(result.returncode, 0, result.stderr)
        args = json.loads(self.capture.read_text())
        self.assertEqual(args[args.index('--game') + 1], str(self.root / 'Game Path' / 'TS4_x64.exe'))
        self.assertEqual(args[args.index('--mods') + 1], str(self.root / 'Mods With Spaces'))
        self.assertEqual(args[args.index('--detector-name') + 1], 'verified "menu" detector v1')

    def test_absent_detector_and_disabled_audit_fail_before_launch(self):
        for extra in ([], ['-DetectorName', 'verified detector v1', '-SkipSourceSafetyAudit']):
            with self.subTest(extra=extra):
                result = self.run_wrapper(extra)
                self.assertNotEqual(result.returncode, 0)
                self.assertFalse(self.capture.exists())

    def test_child_failure_is_not_reported_as_success(self):
        self.environment['TS4_MOCK_EXIT'] = '7'
        result = self.run_wrapper(['-DetectorName', 'verified detector v1'])
        self.assertNotEqual(result.returncode, 0)
        self.assertIn('exit 7', result.stderr)


if __name__ == '__main__':
    unittest.main(verbosity=2)
