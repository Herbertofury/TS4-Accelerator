"""Safety checks must not disappear under Python optimized mode."""
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
import reference_dbpf_validator as dbpf
import reference_snapshot_validator as snapshot
import struct

TOOLS = Path(__file__).resolve().parent

class OptimizedValidationTests(unittest.TestCase):
    def test_bad_magic_is_rejected_with_and_without_optimization(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / 'corrupt.package'
            dbpf.make_package(path, 3)
            data = bytearray(path.read_bytes())
            data[:4] = b'BAD!'
            path.write_bytes(data)
            for flags in ([], ['-O'], ['-OO']):
                with self.subTest(flags=flags):
                    result = subprocess.run([sys.executable, *flags, str(TOOLS / 'reference_dbpf_validator.py'), str(path)],
                                            capture_output=True, text=True, timeout=10)
                    self.assertNotEqual(result.returncode, 0)
                    self.assertIn('Validation failed', result.stderr)
                    self.assertNotIn('OK:', result.stdout)

    def test_journal_require_is_not_stripped(self):
        result = subprocess.run([sys.executable, '-O', '-c',
                                 "import reference_usn_contract_validator as v; v.require(False, 'rejected')"],
                                cwd=TOOLS, capture_output=True, text=True, timeout=10)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn('rejected', result.stderr)


class SnapshotChainValidationTests(unittest.TestCase):
    class MemoryPath:
        def write_bytes(self, data):
            self.data = bytes(data)
        def read_bytes(self):
            return self.data

    def test_exact_chain_endpoints_and_earlier_guards(self):
        path = self.MemoryPath()
        snapshot.build_self_test_fixture(path)
        original = path.read_bytes()
        expected = snapshot.validate_snapshot(path, allow_missing_blake3=True)
        self.assertEqual((expected["resources"], expected["unique_tgis"], expected["conflicts"]), (3, 2, 1))
        resource = snapshot.u64(original, 56)
        chain = snapshot.u64(original, 64)
        cases = [
            ("first key", resource, "<I", 0, "chain key does not match its resource range"),
            ("last key", resource + snapshot.RESOURCE_SIZE, "<I", 2, "chain key does not match its resource range"),
            ("unsorted resources", resource, "<I", 2, "resource table is not sorted by TGI"),
            ("first source order", resource + 16, "<I", 2, "resource 0 has invalid source index 2"),
            ("override order", resource + 16, "<II", (1, 1), "override chain is not weakest-to-strongest"),
            ("chain gap", chain + 16, "<Q", 1, "chain table has a gap or empty chain"),
            ("outside resources", chain + 24, "<I", 4, "chain points outside resource table"),
            ("empty chain", chain + 24, "<I", 0, "chain table has a gap or empty chain"),
            ("chain order", chain + snapshot.CHAIN_SIZE, "<IIQ", (1, 2, 3), "chain table is not strictly sorted"),
            ("uncovered resource", 40, "<Q", 1, "chain table does not cover every resource"),
        ]
        for label, offset, fmt, values, diagnostic in cases:
            with self.subTest(label=label):
                damaged = bytearray(original)
                struct.pack_into(fmt, damaged, offset, *(values if isinstance(values, tuple) else (values,)))
                path.write_bytes(damaged)
                with self.assertRaises(snapshot.SnapshotError) as raised:
                    snapshot.validate_snapshot(path, allow_missing_blake3=True)
                self.assertEqual(str(raised.exception), diagnostic)
        path.write_bytes(original)
        self.assertEqual(snapshot.validate_snapshot(path, allow_missing_blake3=True), expected)

if __name__ == '__main__':
    unittest.main()
