import importlib.util
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from dualdesk.core import Blocked
from dualdesk.ledger import Ledger

CFG = {
    "enabled": True,
    "channels": {"keyboard": {"linux": 2, "mac": 3}, "mouse": {"linux": 1, "mac": 2}},
}


class Events(unittest.TestCase):
    def setUp(self):
        self.assertIsNotNone(
            importlib.util.find_spec("dualdesk.events"), "missing guarded arrival hook"
        )
        from dualdesk import events

        self.events = events
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.l = Ledger(Path(tmp.name) / "desk").__enter__()
        self.addCleanup(self.l.__exit__)
        self.l.simulate("split")

    def arm(self, host="mac"):
        return self.events.arm(
            self.l, CFG, host, "source-boot", clock=(100.0, 10.0, "local-boot")
        )["window"]

    def envelope(self, host="mac", seq=1):
        e = {
            "type": "kb_arrived",
            "host": host,
            "kb_channel": CFG["channels"]["keyboard"][host],
            "mouse_channel": CFG["channels"]["mouse"][host],
        }
        if host == "linux":
            e.update(
                mouse_online=False,
                monitor_input=255,
                monitor_confirmed=True,
                seq=seq,
                ts=101.0,
            )
        else:
            e.update(mouse_present=True)
        return dict(
            window=self.arm(host), boot="source-boot", seq=seq, ts=101.0, event=e
        )

    def send(self, e, clock=(101.0, 11.0, "local-boot")):
        return self.events.consume(self.l, CFG, e, clock=clock)

    def test_split_both_directions_never_calls_video(self):
        with patch.object(self.l, "simulate", side_effect=AssertionError("video path")):
            for host in ("mac", "linux"):
                r = self.send(self.envelope(host))
                self.assertEqual(r["action"], "mouse-follow")
                self.assertEqual(self.l.data["world"]["mouse"], host)
                self.assertEqual(self.l.status()["mode"], "split")

    def test_totals_follow_only_explicitly_mapped_peer(self):
        self.l.simulate("all-linux")
        r = self.send(self.envelope())
        self.assertEqual(r["mode"], "all-mac")

    def test_duplicate_sequence_rejected_even_in_new_window(self):
        self.send(self.envelope())
        with self.assertRaises(Blocked):
            self.send(self.envelope())

    def test_stale_before_window_and_new_revision_fail(self):
        for clock in (
            (120.0, 30.0, "local-boot"),
            (101.0, 11.0, "other-boot"),
            (99.0, 11.0, "local-boot"),
        ):
            with self.subTest(clock=clock), self.assertRaises(Blocked):
                self.send(self.envelope(), clock)
        e = self.envelope()
        self.l.simulate("split")
        with self.assertRaises(Blocked):
            self.send(e)
        e = self.envelope()
        e["ts"] = 99.0
        with self.assertRaises(Blocked):
            self.send(e)

    def test_unknown_mismatched_unmapped_or_disabled_refused(self):
        for keys in (
            {"type": "want"},
            {"host": "windows"},
            {"kb_channel": 1},
            {"mouse_channel": None},
            {"kb_channel": True},
        ):
            e = self.envelope()
            e["event"].update(keys)
            with self.assertRaises(Blocked):
                self.send(e)
        with self.assertRaises(Blocked):
            self.events.arm(self.l, dict(CFG, enabled=False), "mac", "boot")
