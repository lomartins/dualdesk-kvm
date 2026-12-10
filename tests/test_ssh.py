import importlib.util
import tempfile
import unittest
from pathlib import Path

from dualdesk.core import Blocked


class Transport(unittest.TestCase):
    def test_explicit_identity_pin_and_fixed_command(self):
        self.assertIsNotNone(
            importlib.util.find_spec("dualdesk.wire"), "missing fixed RPC transport"
        )
        from dualdesk.wire import ssh_args

        with tempfile.TemporaryDirectory() as t:
            k = Path(t) / "identity"
            kh = Path(t) / "hosts"
            for p in (k, kh):
                p.touch(mode=0o600)
            cfg = {
                "host": "desk.example.invalid",
                "user": "preview",
                "identity": str(k),
                "known_hosts": str(kh),
            }
            args = ssh_args(cfg)
            self.assertEqual(args[-1], "dualdesk-preview-v1")
            self.assertIn("StrictHostKeyChecking=yes", args)
            self.assertIn("IdentitiesOnly=yes", args)
            self.assertIn("BatchMode=yes", args)
            self.assertIn("ClearAllForwardings=yes", args)
            for bad in (
                dict(cfg, host="-Fbad"),
                dict(cfg, user="any;command"),
                dict(cfg, known_hosts="/dev/null"),
                dict(cfg, command="other"),
            ):
                with self.assertRaises(Blocked):
                    ssh_args(bad)
            k.chmod(0o644)
            with self.assertRaises(Blocked):
                ssh_args(cfg)
