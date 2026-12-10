import unittest

from dualdesk import core


class Transfers(unittest.TestCase):
    def tx(self, d, mode="all-mac"):
        self.assertTrue(hasattr(core, "transition"), "missing verified transition")
        return core.transition(d, mode)

    def test_second_screen_failure_reverts_first_and_ambiguous_write(self):
        class Cable(core.Simulator):
            def write(self, key, value):
                super().write(key, value)
                if key == "right.input" and value == self.inputs["right"]["mac"]:
                    raise OSError("lost ack")

        d = Cable()
        old = d.read()
        result = self.tx(d)
        self.assertEqual(result["status"], "rolled-back")
        self.assertEqual(old, d.read())
        self.assertNotIn("mouse", result["attempted"])

    def test_hotplug_during_write_does_not_compensate_new_device(self):
        class Replug(core.Simulator):
            def write(self, key, value):
                super().write(key, value)
                self.epoch += 1

        result = self.tx(Replug())
        self.assertEqual(result["status"], "recovery-required")
        self.assertEqual(result["attempted"], ["left.mac"])
        self.assertEqual(result["restored"], [])

    def test_silent_write_not_success(self):
        class Silent(core.Simulator):
            def write(self, key, value):
                pass

        self.assertEqual(self.tx(Silent())["status"], "rolled-back")

    def test_full_verification_checks_other_fields_too(self):
        class Drift(core.Simulator):
            def write(self, key, value):
                super().write(key, value)
                self.world["internal"] = "unexpected"

        self.assertEqual(self.tx(Drift())["status"], "recovery-required")

    def test_reject_unknown_snapshot_and_capabilities_even_on_noop(self):
        d = core.Simulator()
        d.world["right.input"] = None
        with self.assertRaises(core.Blocked):
            self.tx(d, "all-linux")
        for missing in (
            "rollback",
            "layout",
            "identity",
            "hosts",
            "authorization",
            "driver",
        ):
            d = core.Simulator()
            d.proofs = d.proofs - {missing}
            with self.subTest(missing=missing), self.assertRaises(core.Blocked):
                self.tx(d, "all-linux")

    def test_success_is_simulated_and_explicit_split_does_not_move_hid(self):
        d = core.Simulator()
        self.assertEqual(self.tx(d)["status"], "simulated-verified")
        result = self.tx(d, "split")
        self.assertEqual(d.world["keyboard"], "mac")
        self.assertFalse(set(result["attempted"]) & {"mouse", "keyboard", "internal"})

    def test_incoherent_snapshot_or_float_input_refuses_before_write(self):
        for key, value in [
            ("right.linux", False),
            ("left.input", 101.0),
            ("left.mac", True),
        ]:
            d = core.Simulator()
            d.world[key] = value
            with self.subTest(key=key), self.assertRaises(core.Blocked):
                self.tx(d)
