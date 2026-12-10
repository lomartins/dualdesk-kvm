import importlib.util
import tempfile
import unittest
from pathlib import Path

from dualdesk.core import Blocked


class LedgerTests(unittest.TestCase):
    def test_lock_crash_fence_and_verified_persistence(self):
        self.assertIsNotNone(
            importlib.util.find_spec("dualdesk.ledger"), "missing coordinator lock"
        )
        from dualdesk.ledger import Ledger

        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "state"
            with Ledger(path) as a:
                with self.assertRaises(Blocked), Ledger(path):
                    pass
                self.assertIsNone(a.status()["mode"])
                self.assertEqual(a.simulate("split")["status"], "simulated-verified")
            with Ledger(path) as a:
                self.assertEqual(a.status()["mode"], "split")
                self.assertEqual(
                    a.status().get("desk"),
                    {
                        "left": "linux",
                        "right": "mac",
                        "keyboard": "linux",
                        "mouse": "linux",
                    },
                )
                a.begin()  # interruption before a verified final observation
            with Ledger(path) as a:
                self.assertIsNone(a.status()["mode"])
                self.assertEqual(a.status()["status"], "recovery-required")
                with self.assertRaises(Blocked):
                    a.simulate("all-linux")

    def test_untrusted_directory_refused(self):
        self.assertIsNotNone(importlib.util.find_spec("dualdesk.ledger"))
        from dualdesk.ledger import Ledger

        with tempfile.TemporaryDirectory() as tmp:
            p = Path(tmp) / "shared"
            p.mkdir()
            p.chmod(0o755)
            with self.assertRaises(Blocked), Ledger(p):
                pass
