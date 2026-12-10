import copy
import unittest

from dualdesk.core import Blocked
from dualdesk.edge import Detector, load_config, locate_edge

MONITORS = [
    {
        "name": "SYN-L",
        "description": "Synthetic Panel SYN0001",
        "x": 0,
        "y": 0,
        "width": 1920,
        "height": 1080,
        "scale": 1,
        "transform": 0,
        "disabled": False,
    },
    {
        "name": "SYN-R",
        "description": "Synthetic Panel SYN0002",
        "x": 1920,
        "y": 0,
        "width": 1920,
        "height": 1080,
        "scale": 1,
        "transform": 0,
        "disabled": False,
    },
]

CONFIG = {
    "version": 1,
    "profile": "split",
    "edges": [
        {
            "id": "linux-right-to-mac",
            "monitor": "Synthetic Panel SYN0002",
            "side": "right",
            "target": "mac",
            "band_px": 2,
            "rearm_px": 64,
            "dwell_ms": 300,
        }
    ],
    "devices": {
        "mouse": {"serial": "5A1E0001", "kind": "mouse", "channels": {"linux": 1, "mac": 2}},
        "keyboard": {
            "serial": "5A1E0002",
            "kind": "keyboard",
            "channels": {"linux": 2, "mac": 3},
        },
    },
}


def cfg(**changes):
    c = copy.deepcopy(CONFIG)
    c.update(changes)
    return c


class Config(unittest.TestCase):
    def test_default_has_no_edge(self):
        c = load_config(cfg(edges=[]))
        self.assertEqual(c.edges, ())
        self.assertFalse(c.active)

    def test_full_profile_disables_edge(self):
        c = load_config(cfg(profile="full"))
        self.assertFalse(c.active)
        self.assertIn("full", c.inactive_reason)

    def test_rejects_ambiguous_or_unsafe_maps(self):
        bad = []
        c = cfg()
        c["devices"]["mouse"]["channels"] = {"linux": 1, "mac": 1}
        bad.append(c)
        c = cfg()
        c["devices"]["keyboard"]["serial"] = c["devices"]["mouse"]["serial"]
        bad.append(c)
        c = cfg()
        c["devices"]["mouse"]["serial"] = "mouse"
        bad.append(c)
        c = cfg()
        c["devices"]["mouse"]["channels"]["mac"] = True
        bad.append(c)
        c = cfg()
        c["devices"]["mouse"]["channels"]["mac"] = 4
        bad.append(c)
        c = cfg()
        c["edges"][0]["target"] = "linux"
        bad.append(c)
        c = cfg()
        c["edges"][0]["extra"] = 1
        bad.append(c)
        c = cfg()
        c["edges"][0]["dwell_ms"] = 20
        bad.append(c)
        c = cfg()
        del c["devices"]["keyboard"]
        bad.append(c)
        bad.append(cfg(profile="maybe"))
        for item in bad:
            with self.subTest(item=item), self.assertRaises(Blocked):
                load_config(item)


class Layout(unittest.TestCase):
    def test_edge_on_outer_boundary(self):
        edge = load_config(cfg()).edges[0]
        geo = locate_edge(edge, MONITORS)
        self.assertEqual(geo.line, 3840)
        self.assertEqual((geo.lo, geo.hi), (0, 1080))

    def test_shared_edge_is_rejected(self):
        c = cfg()
        c["edges"][0]["monitor"] = "Synthetic Panel SYN0001"
        with self.assertRaisesRegex(Blocked, "boundary"):
            locate_edge(load_config(c).edges[0], MONITORS)

    def test_missing_duplicate_or_disabled_monitor_is_rejected(self):
        edge = load_config(cfg()).edges[0]
        dup = MONITORS + [dict(MONITORS[1], name="SYN-X", x=4000)]
        off = [MONITORS[0], dict(MONITORS[1], disabled=True)]
        for monitors in ([MONITORS[0]], dup, off):
            with self.subTest(monitors=monitors), self.assertRaises(Blocked):
                locate_edge(edge, monitors)

    def test_scaled_and_rotated_logical_extent(self):
        edge = load_config(cfg()).edges[0]
        mons = [MONITORS[0], dict(MONITORS[1], scale=1.5, transform=1)]
        geo = locate_edge(edge, mons)
        self.assertEqual(geo.line, 1920 + 720)
        self.assertEqual((geo.lo, geo.hi), (0, 1280))


class Detection(unittest.TestCase):
    def setUp(self):
        self.edge = load_config(cfg()).edges[0]
        self.geo = locate_edge(self.edge, MONITORS)

    def run_path(self, det, points):
        out = []
        for t, x, y in points:
            r = det.sample(t, x, y)
            if r:
                out.append((t, r))
        return out

    def test_entry_from_interior_then_dwell_fires_once(self):
        det = Detector(self.edge, self.geo)
        path = [(0, 3000, 500)] + [(20 * i, 3839, 500) for i in range(1, 30)]
        fired = self.run_path(det, path)
        self.assertEqual(fired, [(320, "fire")])

    def test_cursor_already_parked_at_edge_never_fires(self):
        det = Detector(self.edge, self.geo)
        path = [(20 * i, 3839, 500) for i in range(0, 200)]
        self.assertEqual(self.run_path(det, path), [])

    def test_short_touch_debounced(self):
        det = Detector(self.edge, self.geo)
        path = [(0, 3000, 500)]
        for k in range(5):
            base = 1000 * k
            path += [(base + 20 * i, 3839, 500) for i in range(1, 10)]
            path += [(base + 200, 3830, 500)]
        self.assertEqual(self.run_path(det, path), [])

    def test_sample_gap_restarts_dwell(self):
        det = Detector(self.edge, self.geo)
        path = [(0, 3000, 500), (20, 3839, 500), (40, 3839, 500), (400, 3839, 500)]
        self.assertEqual(self.run_path(det, path), [])
        fired = self.run_path(det, [(400 + 20 * i, 3839, 500) for i in range(1, 16)])
        self.assertEqual(fired, [(700, "fire")])

    def test_latch_requires_interior_rearm_and_cooldown(self):
        det = Detector(self.edge, self.geo)
        t = [0]

        def at(x, step=20):
            t[0] += step
            return det.sample(t[0], x, 500)

        at(3000)
        fired = [at(3839) for _ in range(20)]
        self.assertEqual(fired.count("fire"), 1)
        # cursor wiggles near the edge only: no rearm, no second fire
        for x in [3830, 3839] * 50:
            self.assertIsNone(at(x))
        # leaving beyond rearm_px rearms only after cooldown
        at(3700)
        for _ in range(20):
            self.assertIsNone(at(3839))
        at(3700, step=3000)
        fired = [at(3839) for _ in range(20)]
        self.assertEqual(fired.count("fire"), 1)

    def test_outside_span_or_other_monitor_does_not_fire(self):
        det = Detector(self.edge, self.geo)
        path = [(0, 3000, 500)] + [(20 * i, 3839, 1200) for i in range(1, 40)]
        path += [(900 + 20 * i, 1919, 500) for i in range(1, 40)]
        self.assertEqual(self.run_path(det, path), [])

    def test_out_of_order_sample_resets(self):
        det = Detector(self.edge, self.geo)
        self.assertIsNone(det.sample(0, 3000, 500))
        self.assertIsNone(det.sample(100, 3839, 500))
        with self.assertRaises(Blocked):
            det.sample(50, 3839, 500)


class OtherSides(unittest.TestCase):
    """Escrito depois do código (não houve RED): cobre left/top/bottom."""

    MONS = [
        dict(MONITORS[0], x=0, y=0),
        dict(MONITORS[1], x=1920, y=0),
    ]

    def edge(self, monitor, side):
        c = cfg()
        c["edges"][0].update(monitor=monitor, side=side)
        return load_config(c).edges[0]

    def test_geometry_per_side(self):
        cases = [
            ("Synthetic Panel SYN0001", "left", 0, (0, 1080)),
            ("Synthetic Panel SYN0001", "top", 0, (0, 1920)),
            ("Synthetic Panel SYN0002", "bottom", 1080, (1920, 3840)),
        ]
        for mon, side, line, span in cases:
            with self.subTest(side=side):
                geo = locate_edge(self.edge(mon, side), self.MONS)
                self.assertEqual(geo.line, line)
                self.assertEqual((geo.lo, geo.hi), span)

    def test_shared_right_left_edges_rejected(self):
        for mon, side in (("Synthetic Panel SYN0002", "left"), ("Synthetic Panel SYN0001", "right")):
            with self.subTest(side=side), self.assertRaises(Blocked):
                locate_edge(self.edge(mon, side), self.MONS)

    def test_dwell_fires_on_each_side(self):
        cases = [
            ("Synthetic Panel SYN0001", "left", (900, 500), (0, 500)),
            ("Synthetic Panel SYN0001", "top", (900, 500), (900, 0)),
            ("Synthetic Panel SYN0002", "bottom", (2500, 500), (2500, 1079)),
        ]
        for mon, side, inner, at_edge in cases:
            with self.subTest(side=side):
                e = self.edge(mon, side)
                det = Detector(e, locate_edge(e, self.MONS))
                det.sample(0, *inner)
                fired = [det.sample(20 * i, *at_edge) for i in range(1, 30)]
                self.assertEqual(fired.count("fire"), 1)
                self.assertEqual(fired.index("fire"), 15)  # t=320 ms


if __name__ == "__main__":
    unittest.main()
