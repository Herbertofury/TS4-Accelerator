"""Exercise shipping package layout with harmless fixture binaries, never game code."""
import os
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest
import zipfile

SOURCE = Path(__file__).resolve().parents[1]
PWSH = os.environ.get('TS4_TEST_PWSH') or shutil.which('pwsh')

@unittest.skipUnless(PWSH, 'PowerShell is required for actual packaging execution')
class ReleaseLayoutTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix='ts4 packaging spaces ')
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        for directory in ('scripts', 'tools', 'docs'):
            shutil.copytree(SOURCE / directory, self.root / directory,
                            ignore=shutil.ignore_patterns('__pycache__', '*.pyc'))
        for name in ('README.md', 'PROGRESS.md', 'VALIDATION.md', 'BENCHMARKS.md',
                     'CHANGELOG.md', 'LICENSE', 'THIRD_PARTY_NOTICES.md', 'AGENT_FINISH_PROMPT.md'):
            shutil.copyfile(SOURCE / name, self.root / name)
        (self.root / 'out').mkdir()
        for name in ('ts4accel.exe', 'ts4accel_runtime.dll'):
            (self.root / 'out' / name).write_bytes(b'PACKAGING TEST FIXTURE - NOT EXECUTABLE')
        source_manifest = self.root / 'out/SOURCE-SHA256SUMS.txt'
        source_manifest.write_text('synthetic packaging fixture\n', encoding='utf-8')
        receipt = {'schema': 'ts4accel-development-build-v1', 'version': '0.0.0-test',
                   'source_commit': '0' * 40, 'game_qualified': False,
                   'source_manifest_sha256': hashlib.sha256(source_manifest.read_bytes()).hexdigest(),
                   'binaries': {}}
        for name in ('ts4accel.exe', 'ts4accel_runtime.dll'):
            data = (self.root / 'out' / name).read_bytes()
            receipt['binaries']['out/' + name] = {'bytes': len(data), 'sha256': hashlib.sha256(data).hexdigest()}
        (self.root / 'out/BUILD-INFO.json').write_text(json.dumps(receipt), encoding='utf-8')

    def package(self, name):
        return subprocess.run([PWSH, '-NoProfile', '-File',
                               str(self.root / 'scripts/package-release.ps1'), '-Name', name],
                              capture_output=True, text=True, timeout=60)

    def test_scripts_resolve_all_dependencies_from_packaged_layout(self):
        result = self.package('fixture')
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        with zipfile.ZipFile(self.root / 'release/fixture.zip') as archive:
            names = set(archive.namelist())
        for name in ('out/ts4accel.exe', 'out/ts4accel_runtime.dll', 'scripts/start.ps1',
                     'scripts/benchmark-launch.ps1', 'scripts/safety-audit.ps1',
                     'tools/benchmark_unattended.py', 'docs/UNATTENDED_BENCHMARK.md', 'SHA256SUMS.txt',
                     'out/BUILD-INFO.json', 'out/SOURCE-SHA256SUMS.txt'):
            self.assertIn(name, names)
        self.assertFalse(any('__pycache__' in name or name.endswith('.pyc') for name in names))

    def test_existing_output_is_not_removed(self):
        destination = self.root / 'release/fixture'
        destination.mkdir(parents=True)
        marker = destination / 'preserve.txt'
        marker.write_text('preserve', encoding='utf-8')
        self.assertNotEqual(self.package('fixture').returncode, 0)
        self.assertEqual(marker.read_text(), 'preserve')

    def test_path_traversal_name_is_rejected(self):
        self.assertNotEqual(self.package('../outside').returncode, 0)
        self.assertFalse((self.root / 'outside').exists())

    def test_swapped_binary_is_rejected_before_staging(self):
        (self.root / 'out/ts4accel_runtime.dll').write_bytes(b'Different DLL')
        result = self.package('swapped')
        self.assertNotEqual(result.returncode, 0)
        self.assertIn('Build identity verification failed', result.stdout + result.stderr)
        self.assertFalse((self.root / 'release/swapped').exists())

    def test_missing_source_receipt_is_rejected_before_staging(self):
        (self.root / 'out/SOURCE-SHA256SUMS.txt').unlink()
        self.assertNotEqual(self.package('missing').returncode, 0)
        self.assertFalse((self.root / 'release/missing').exists())

@unittest.skipUnless(PWSH, 'PowerShell is required for native-exit gate execution')
class NativeExitGateTests(unittest.TestCase):
    def test_nonzero_native_gate_cannot_report_success(self):
        import sys
        script = r"""
$tokens = $null; $errors = $null
$ast = [System.Management.Automation.Language.Parser]::ParseFile($env:TS4_BUILD_SCRIPT, [ref]$tokens, [ref]$errors)
if ($errors.Count) { throw 'Build script has parser errors' }
$function = $ast.Find({param($node) $node -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -eq 'Invoke-CheckedNative'}, $true)
if (-not $function) { throw 'Missing gate function' }
. ([scriptblock]::Create($function.Extent.Text))
Invoke-CheckedNative $env:TS4_TEST_PYTHON @('-c', 'import sys; sys.exit(0)')
$failed = $false
try { Invoke-CheckedNative $env:TS4_TEST_PYTHON @('-c', 'import sys; sys.exit(7)') }
catch { $failed = $_.Exception.Message -like '*exit 7*' }
if (-not $failed) { throw 'Failed native gate was accepted' }
"""
        env = dict(os.environ, TS4_BUILD_SCRIPT=str(SOURCE / 'scripts/build.ps1'),
                   TS4_TEST_PYTHON=sys.executable)
        result = subprocess.run([PWSH, '-NoProfile', '-Command', script],
                                capture_output=True, text=True, env=env, timeout=30)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)

if __name__ == '__main__':
    unittest.main()
