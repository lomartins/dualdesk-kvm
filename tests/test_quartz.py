import importlib.util
import unittest

from dualdesk.core import Blocked


class MacInventory(unittest.TestCase):
    def test_unique_external_and_stable_second_inventory_required(self):
        self.assertIsNotNone(
            importlib.util.find_spec("dualdesk.quartz"),
            "missing Mac external observation",
        )
        import hashlib
        import struct

        from dualdesk.quartz import observe

        fp = hashlib.sha256(struct.pack(">III", 11, 22, 33)).hexdigest()
        rows = [
            (1, True, 11, 22, 44, True, False, 1440, 900),
            (2, False, 11, 22, 33, True, False, 1920, 1080),
        ]
        got = observe(fp, lambda: rows)
        self.assertEqual(got, dict(active=True, asleep=False, pixels=[1920, 1080]))
        for bad in (
            rows[:1],
            rows + rows[-1:],
            [(2, True, *rows[1][2:])],
            [(2, False, 11, 22, 0, *rows[1][5:])],
        ):
            with self.assertRaises(Blocked):
                observe(fp, lambda: bad)
        it = iter([rows, rows[:1]])
        with self.assertRaises(Blocked):
            observe(fp, lambda: next(it))
