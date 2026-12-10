import hashlib
import importlib.util
import tempfile
import unittest
from pathlib import Path

from dualdesk.core import Blocked


class Probe(unittest.TestCase):
    def setUp(self):
        self.assertIsNotNone(
            importlib.util.find_spec("dualdesk.ddc"), "missing read-only probe"
        )
        from dualdesk import ddc

        self.ddc = ddc
        t = tempfile.TemporaryDirectory()
        self.addCleanup(t.cleanup)
        self.root = Path(t.name)
        edid = bytearray(128)
        edid[:8] = bytes.fromhex("00ffffffffffff00")
        edid[12:16] = b"TEST"
        edid[-1] = (-sum(edid)) % 256
        self.blob = bytes(edid)
        self.digest = hashlib.sha256(edid).hexdigest()
        self.add("card0-DP-1")

    def add(self, name):
        p = self.root / name
        (p / "i2c-42").mkdir(parents=True)
        (p / "edid").write_bytes(self.blob)
        (p / "i2c-42/name").write_text("GPU AUX channel")
        (p / "status").write_text("connected")

    def get(self, run):
        return self.ddc.observe(self.digest, self.root, run)

    def test_exact_brief_vcp_and_only_targeted_get(self):
        calls = []

        def get(args):
            calls.append(args)
            return "VCP 60 SNC x11\n"

        self.assertEqual(self.get(get), 17)
        self.assertEqual(len(calls), 1)
        self.assertIn("--bus", calls[0])
        self.assertIn("42", calls[0])
        self.assertEqual(calls[0][-2:], ["getvcp", "60"])
        for text in [
            "VCP 60 SNC x11\nVCP 60 SNC x10",
            "VCP 62 SNC x11",
            "VCP 60 SNC x1234",
            "",
            "warning: bad",
        ]:
            with self.assertRaises(Blocked):
                self.get(lambda _: text)

    def test_duplicate_including_internal_never_runs_tool(self):
        self.add("card0-eDP-1")
        with self.assertRaises(Blocked):
            self.get(lambda _: self.fail("ambiguous identity"))

    def test_hotplug_invalidates_read_and_ambiguous_aux_refused(self):
        def get(_):
            (self.root / "card0-DP-1" / "status").write_text("disconnected")
            return "VCP 60 SNC x0f"

        with self.assertRaises(Blocked):
            self.get(get)
        p = self.root / "card0-DP-1"
        (p / "status").write_text("connected")
        (p / "i2c-43").mkdir()
        (p / "i2c-43/name").write_text("other aux")
        with self.assertRaises(Blocked):
            self.get(lambda _: self.fail("ambiguous bus"))
