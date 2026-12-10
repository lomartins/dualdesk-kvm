import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path


class FailureDrill(unittest.TestCase):
    def test_two_faults_fence_persistent_state_and_do_not_claim_partial_success(self):
        with tempfile.TemporaryDirectory() as t:
            for fault, expected in [
                ("lost-ack", "rolled-back"),
                ("hotplug", "recovery-required"),
            ]:
                with self.subTest(fault=fault):
                    cmd = [
                        sys.executable,
                        "-B",
                        "-m",
                        "dualdesk",
                        "--state-dir",
                        str(Path(t) / fault),
                    ]
                    p = subprocess.run(
                        [*cmd, "rehearse-failure", fault],
                        capture_output=True,
                        text=True,
                    )
                    self.assertTrue(p.stdout.strip(), "missing failure drill receipt")
                    self.assertEqual(p.returncode, 2)
                    result = json.loads(p.stdout)
                    self.assertEqual(result["status"], expected)
                    self.assertIsNone(result["mode"])
                    self.assertFalse(result["hardware_confirmed"])
                    status = json.loads(
                        subprocess.check_output([*cmd, "status"], text=True)
                    )
                    self.assertEqual(status, result)
                    if fault == "lost-ack":
                        self.assertIn("left.input", status["last"]["restored"])
                    else:
                        self.assertEqual(status["last"]["restored"], [])
                    self.assertEqual(
                        subprocess.run(
                            [*cmd, "simulate", "split"], capture_output=True
                        ).returncode,
                        2,
                    )
                    self.assertEqual(
                        subprocess.run(
                            [*cmd, "rehearse-failure", fault], capture_output=True
                        ).returncode,
                        2,
                    )
                    self.assertEqual(
                        json.loads(
                            subprocess.check_output([*cmd, "status"], text=True)
                        ),
                        result,
                    )
