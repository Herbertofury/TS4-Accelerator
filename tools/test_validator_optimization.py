"""Safety checks must not disappear under Python optimized mode."""
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
import reference_dbpf_validator as dbpf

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

if __name__ == '__main__':
    unittest.main()
