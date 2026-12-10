"""Edge trigger: strict config, Hyprland layout geometry and touch+dwell detector.

Semantics (honest): the compositor IPC only reports a clamped cursor position.
A trigger means "the cursor came from the interior, touched the configured edge
band and stayed there for dwell_ms with continuous samples". It is not a
measurement of outward pressure; a cursor already parked at the edge never fires.
"""

import math
import re
from dataclasses import dataclass

from .core import Blocked

SIDES = ("left", "right", "top", "bottom")
KINDS = ("mouse", "keyboard")


@dataclass(frozen=True)
class Edge:
    id: str
    monitor: str
    side: str
    target: str
    band_px: int
    rearm_px: int
    dwell_ms: int


@dataclass(frozen=True)
class Device:
    kind: str
    serial: str
    channels: dict


@dataclass(frozen=True)
class Config:
    profile: str
    edges: tuple
    devices: dict

    @property
    def active(self):
        return self.profile == "split" and bool(self.edges)

    @property
    def inactive_reason(self):
        if self.profile == "full":
            return "perfil full: o KVM atual continua dono da troca; borda desabilitada"
        if not self.edges:
            return "nenhuma borda configurada (padrão)"
        return None


def _int(value, lo, hi, what):
    if type(value) is not int or not lo <= value <= hi:
        raise Blocked(f"{what} must be an integer in [{lo}, {hi}]")
    return value


def _keys(obj, required, optional=(), what="object"):
    if not isinstance(obj, dict):
        raise Blocked(f"{what} must be an object")
    keys = set(obj)
    if not set(required) <= keys or keys - set(required) - set(optional):
        raise Blocked(f"{what}: unexpected or missing keys")


def load_config(raw):
    _keys(raw, ("version", "profile", "edges", "devices"), (), "config")
    if type(raw["version"]) is not int or raw["version"] != 1:
        raise Blocked("unsupported edge config version")
    if raw["profile"] not in ("split", "full"):
        raise Blocked("profile must be split or full")

    devices = {}
    _keys(raw["devices"], KINDS, (), "devices")
    for kind in KINDS:
        d = raw["devices"][kind]
        _keys(d, ("serial", "kind", "channels"), (), kind)
        if d["kind"] != kind:
            raise Blocked(f"{kind}: kind mismatch")
        if not isinstance(d["serial"], str) or not re.fullmatch(
            r"[0-9A-F]{8}", d["serial"]
        ):
            raise Blocked(f"{kind}: serial must be 8 uppercase hex digits")
        ch = d["channels"]
        _keys(ch, ("linux", "mac"), (), f"{kind}.channels")
        linux = _int(ch["linux"], 1, 3, f"{kind}.channels.linux")
        mac = _int(ch["mac"], 1, 3, f"{kind}.channels.mac")
        if linux == mac:
            raise Blocked(f"{kind}: linux and mac channels must differ")
        devices[kind] = Device(kind, d["serial"], {"linux": linux, "mac": mac})
    if devices["mouse"].serial == devices["keyboard"].serial:
        raise Blocked("mouse and keyboard need distinct serials")

    edges = []
    if not isinstance(raw["edges"], list) or len(raw["edges"]) > 4:
        raise Blocked("edges must be a list with at most 4 entries")
    for e in raw["edges"]:
        _keys(
            e,
            ("id", "monitor", "side", "target"),
            ("band_px", "rearm_px", "dwell_ms"),
            "edge",
        )
        if not isinstance(e["id"], str) or not re.fullmatch(r"[a-z0-9-]{1,40}", e["id"]):
            raise Blocked("edge id must match [a-z0-9-]{1,40}")
        if not isinstance(e["monitor"], str) or not 0 < len(e["monitor"]) <= 128:
            raise Blocked("edge monitor must be the exact Hyprland description")
        if e["side"] not in SIDES:
            raise Blocked("edge side must be left/right/top/bottom")
        if e["target"] != "mac":
            raise Blocked("Linux edges can only hand off to mac")
        band = _int(e.get("band_px", 2), 1, 8, "band_px")
        rearm = _int(e.get("rearm_px", 64), 16, 400, "rearm_px")
        dwell = _int(e.get("dwell_ms", 350), 150, 2000, "dwell_ms")
        edges.append(Edge(e["id"], e["monitor"], e["side"], "mac", band, rearm, dwell))
    if len({e.id for e in edges}) != len(edges):
        raise Blocked("duplicate edge id")
    return Config(raw["profile"], tuple(edges), devices)


@dataclass(frozen=True)
class Geometry:
    side: str
    line: int  # first coordinate outside the monitor (right/bottom) or its origin
    lo: int
    hi: int
    rect: tuple  # x0, y0, x1, y1 in layout coordinates
    fingerprint: tuple


def _rect(m):
    _keys(
        m,
        ("name", "description", "x", "y", "width", "height", "scale", "transform", "disabled"),
        tuple(k for k in m if isinstance(k, str)),
        "monitor",
    )
    for k in ("x", "y", "width", "height", "transform"):
        if type(m[k]) is not int:
            raise Blocked("monitor geometry must be integers")
    if (
        type(m["disabled"]) is not bool
        or not isinstance(m["description"], str)
        or not isinstance(m["name"], str)
        or isinstance(m["scale"], bool)
        or not isinstance(m["scale"], (int, float))
        or not math.isfinite(m["scale"])
        or m["scale"] <= 0
        or m["width"] <= 0
        or m["height"] <= 0
        or not 0 <= m["transform"] <= 7
    ):
        raise Blocked("invalid monitor entry")
    w, h = m["width"], m["height"]
    if m["transform"] % 2:
        w, h = h, w
    w, h = round(w / m["scale"]), round(h / m["scale"])
    return (m["x"], m["y"], m["x"] + w, m["y"] + h)


def locate_edge(edge, monitors):
    if not isinstance(monitors, list) or not 0 < len(monitors) <= 16:
        raise Blocked("monitor list missing or too large")
    rects = [(m, _rect(m)) for m in monitors]
    found = [(m, r) for m, r in rects if m["description"] == edge.monitor]
    if len(found) != 1:
        raise Blocked("edge monitor missing or ambiguous")
    m, r = found[0]
    if m["disabled"]:
        raise Blocked("edge monitor disabled")
    x0, y0, x1, y1 = r
    if edge.side in ("left", "right"):
        line, lo, hi = (x1 if edge.side == "right" else x0), y0, y1
    else:
        line, lo, hi = (y1 if edge.side == "bottom" else y0), x0, x1
    for other, (a0, b0, a1, b1) in rects:
        if other is m or other["disabled"]:
            continue
        if edge.side in ("left", "right"):
            probe = line if edge.side == "right" else line - 1
            touches = a0 <= probe < a1 and b0 < hi and lo < b1
        else:
            probe = line if edge.side == "bottom" else line - 1
            touches = b0 <= probe < b1 and a0 < hi and lo < a1
        if touches:
            raise Blocked("edge is not on the outer layout boundary")
    fp = (
        m["name"],
        m["description"],
        m["x"],
        m["y"],
        m["width"],
        m["height"],
        m["scale"],
        m["transform"],
        tuple(sorted(r for o, r in rects if not o["disabled"])),
    )
    return Geometry(edge.side, line, lo, hi, r, fp)


class Detector:
    """States: wait-interior -> ready -> dwelling -> latched -> (rearm) ready."""

    def __init__(self, edge, geometry, max_gap_ms=80, cooldown_ms=3000):
        self.edge, self.geo = edge, geometry
        self.max_gap, self.cooldown = max_gap_ms, cooldown_ms
        self.state = "wait-interior"
        self.last_t = None
        self.dwell_since = None
        self.fired_at = None

    def _distance(self, x, y):
        """Distance in px from the edge band's outer line, or None if off-span."""
        x0, y0, x1, y1 = self.geo.rect
        if not (x0 <= x < x1 and y0 <= y < y1):
            return None
        return {
            "right": x1 - 1 - x,
            "left": x - x0,
            "bottom": y1 - 1 - y,
            "top": y - y0,
        }[self.geo.side]

    def sample(self, t_ms, x, y):
        if self.last_t is not None and t_ms < self.last_t:
            raise Blocked("non-monotonic sample")
        gap = None if self.last_t is None else t_ms - self.last_t
        self.last_t = t_ms
        d = self._distance(x, y)
        in_band = d is not None and d < self.edge.band_px
        away = d is None or d >= self.edge.rearm_px
        if self.state == "wait-interior":
            if away:
                self.state = "ready"
            return None
        if self.state == "latched":
            if away and t_ms - self.fired_at >= self.cooldown:
                self.state = "ready"
            return None
        if not in_band:
            self.state, self.dwell_since = "ready", None
            return None
        if self.state == "ready" or gap is None or gap > self.max_gap:
            self.state, self.dwell_since = "dwelling", t_ms
            return None
        if t_ms - self.dwell_since >= self.edge.dwell_ms:
            self.state, self.fired_at, self.dwell_since = "latched", t_ms, None
            return "fire"
        return None
