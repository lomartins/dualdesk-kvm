"""Execute both CLIs across a stdio stand-in for an authenticated SSH channel."""

import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from dualdesk import wire
from dualdesk.core import Blocked
from dualdesk.ledger import Ledger


class RoundTrip(unittest.TestCase):
    def setUp(self):
        t = tempfile.TemporaryDirectory()
        self.addCleanup(t.cleanup)
        self.root = Path(t.name)
        self.state = self.root / "ledger"
        k = self.root / "id"
        h = self.root / "known_hosts"
        for p in (k, h):
            p.touch(mode=0o600)
        self.cfg = dict(
            host="desk.example.invalid",
            user="preview",
            identity=str(k),
            known_hosts=str(h),
        )

    def test_client_to_server_and_recovery_status(self):
        native_run = subprocess.run

        def channel(args, **kwargs):
            self.assertEqual(args[-1], wire.COMMAND)
            return native_run(
                [
                    sys.executable,
                    "-B",
                    "-m",
                    "dualdesk",
                    "--state-dir",
                    str(self.state),
                    "rpc",
                ],
                env={**os.environ, "SSH_ORIGINAL_COMMAND": args[-1]},
                **kwargs,
            )

        with patch.object(wire.subprocess, "run", side_effect=channel):
            result = wire.remote(self.cfg, dict(v=1, op="simulate", mode="split"))
            self.assertEqual(result["mode"], "split")
            with Ledger(self.state) as local:
                self.assertEqual(local.status(), result)
                local.begin()
            self.assertEqual(
                wire.remote(self.cfg, dict(v=1, op="status"))["status"],
                "recovery-required",
            )

    def test_mismatched_receipts_not_accepted(self):
        request = dict(v=1, op="simulate", mode="all-mac")
        for reply in (
            {},
            {"hardware_confirmed": False},
            {
                "status": "simulated-verified",
                "mode": "split",
                "source": "synthetic",
                "hardware_confirmed": False,
            },
        ):
            res = subprocess.CompletedProcess([], 0, stdout=json.dumps(reply))
            with (
                self.subTest(reply=reply),
                patch.object(wire.subprocess, "run", return_value=res),
                self.assertRaises(Blocked),
            ):
                wire.remote(self.cfg, request)

    def test_real_openssh_parses_restricted_arguments_offline(self):
        if not Path("/usr/bin/ssh").exists():
            self.skipTest("OpenSSH client not installed")
        cmd = wire.ssh_args(self.cfg)
        cmd.insert(1, "-G")  # print effective configuration and exit; no connection
        proc = subprocess.run(cmd, check=True, capture_output=True, text=True)
        cfg = proc.stdout.lower().splitlines()
        self.assertIn("batchmode yes", cfg)
        self.assertIn("clearallforwardings yes", cfg)
        self.assertTrue(
            {"stricthostkeychecking true", "stricthostkeychecking yes"}.intersection(
                cfg
            )
        )
