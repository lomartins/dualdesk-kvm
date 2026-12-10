import importlib.util
import unittest


class ModeTests(unittest.TestCase):
    def test_three_profiles_use_independent_inputs_and_external_layouts(self):
        self.assertIsNotNone(
            importlib.util.find_spec("dualdesk"), "missing profile planner"
        )
        from dualdesk.core import Simulator, desired, steps

        d = Simulator()
        for mode, hosts in [
            ("all-linux", ("linux", "linux")),
            ("all-mac", ("mac", "mac")),
            ("split", ("linux", "mac")),
        ]:
            final = desired(d.read(), mode)
            for side, host in zip(("left", "right"), hosts):
                self.assertEqual(final[f"{side}.input"], d.inputs[side][host])
                for candidate in ("mac", "linux"):
                    self.assertEqual(final[f"{side}.{candidate}"], candidate == host)
            self.assertEqual(final["internal"], d.read()["internal"])
            self.assertEqual(final["mouse"], "linux" if mode == "split" else hosts[0])
        self.assertNotEqual(d.inputs["left"], d.inputs["right"])
        self.assertEqual(
            [x[0] for x in steps(d.read(), "all-mac")],
            [
                "left.mac",
                "left.input",
                "left.linux",
                "right.mac",
                "right.input",
                "right.linux",
                "keyboard",
                "mouse",
            ],
        )
