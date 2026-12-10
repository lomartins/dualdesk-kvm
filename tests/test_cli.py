import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path


class CLI(unittest.TestCase):
    def setUp(self):
        t = tempfile.TemporaryDirectory()
        self.addCleanup(t.cleanup)
        self.path = Path(t.name) / "state"

    def invoke(self, *args, data=None, env=None):
        return subprocess.run(
            [
                sys.executable,
                "-B",
                "-m",
                "dualdesk",
                "--state-dir",
                str(self.path),
                *args,
            ],
            input=data,
            text=True,
            capture_output=True,
            env=dict(os.environ, **(env or {})),
        )

    def test_plan_is_default_and_writes_nothing(self):
        for args in ((), ("plan", "all-linux"), ("plan", "all-mac")):
            p = self.invoke(*args)
            self.assertEqual(p.returncode, 0, p.stderr)
            v = json.loads(p.stdout)
            self.assertFalse(v["hardware_confirmed"])
            self.assertEqual(v["status"], "planned")
            self.assertFalse(self.path.exists())

    def test_doctor_and_apply_never_write(self):
        p = self.invoke("doctor")
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertEqual(json.loads(p.stdout)["live"], "blocked")
        p = self.invoke("apply", "split")
        self.assertEqual(p.returncode, 2, p.stderr)
        self.assertEqual(json.loads(p.stdout)["status"], "blocked")
        self.assertFalse(self.path.exists())

    def test_coordinator_stdio_and_local_cli_share_single_ledger(self):
        cmd = {"SSH_ORIGINAL_COMMAND": "dualdesk-preview-v1"}

        def rpc(req):
            return self.invoke("rpc", data=json.dumps(req), env=cmd)

        req = {"v": 1, "op": "simulate", "mode": "split"}
        p = rpc(req)
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertEqual(json.loads(p.stdout)["mode"], "split")
        status = json.loads(self.invoke("status").stdout)
        self.assertEqual(status, json.loads(rpc({"v": 1, "op": "status"}).stdout))
        for bad in (
            {"v": 1, "op": "apply", "mode": "split"},
            dict(req, command="anything"),
            dict(req, mode="unexpected"),
        ):
            self.assertEqual(rpc(bad).returncode, 2)
        self.assertEqual(
            self.invoke(
                "rpc", data=json.dumps(req), env={"SSH_ORIGINAL_COMMAND": "other"}
            ).returncode,
            2,
        )

    def test_mac_probe_needs_explicit_local_consent(self):
        p = self.invoke("probe-layout", "--display-sha256", "00" * 32)
        self.assertEqual(p.returncode, 2, p.stderr)
        self.assertIn("consent", json.loads(p.stdout)["reason"])

    def test_unconsented_probe_fails_before_hardware(self):
        p = self.invoke("probe-input", "--edid-sha256", "00" * 32)
        self.assertEqual(p.returncode, 2, p.stderr)
        self.assertIn("consent", json.loads(p.stdout)["reason"])
