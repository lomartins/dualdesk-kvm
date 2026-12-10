"""A preview-only adapter for a legacy keyboard-arrival observation; no binding."""

import hashlib
import math
import re
import secrets
import subprocess
import sys
import time
from pathlib import Path

from .core import HOSTS, Blocked

TTL = 5


def clocks():
    if sys.platform.startswith("linux"):
        boot = Path("/proc/sys/kernel/random/boot_id").read_text().strip()
    elif sys.platform == "darwin":
        boot = subprocess.check_output(
            ["/usr/sbin/sysctl", "-n", "kern.bootsessionuuid"], text=True, timeout=2
        ).strip()
    else:
        raise Blocked("unsupported coordinator OS")
    if not re.fullmatch(r"[0-9A-Fa-f-]{36}", boot):
        raise Blocked("missing coordinator boot identity")
    return time.time(), time.monotonic(), hashlib.sha256(boot.encode()).hexdigest()


def channels(cfg):
    if not isinstance(cfg, dict) or cfg.get("enabled") is not True:
        raise Blocked("arrival hook disabled")
    c = cfg.get("channels")
    if not isinstance(c, dict) or set(c) != {"mouse", "keyboard"}:
        raise Blocked("missing device maps")
    for m in c.values():
        if (
            not isinstance(m, dict)
            or not set(HOSTS) <= m.keys() <= {"linux", "mac", "windows"}
            or any(type(ch) is not int or not 1 <= ch <= 3 for ch in m.values())
            or len(set(m.values())) != len(m)
        ):
            raise Blocked("each device needs explicit unique paired channels")
    return c


def arm(ledger, cfg, host, boot, *, clock=None):
    c = channels(cfg)
    if (
        not ledger.status()["mode"]
        or host not in HOSTS
        or not isinstance(boot, str)
        or not re.fullmatch(r"[A-Za-z0-9_-]{1,64}", boot)
    ):
        raise Blocked("verified preview profile and known source session required")
    wall, mono, local = clock or clocks()
    token = secrets.token_urlsafe(24)
    ledger.data["window"] = dict(
        token=token,
        host=host,
        boot=boot,
        local=local,
        wall=wall,
        mono=mono,
        rev=ledger.data["rev"],
        channels=c,
    )
    ledger.save()
    return dict(
        window=token, ttl_seconds=TTL, source="synthetic", hardware_confirmed=False
    )


def consume(ledger, cfg, msg, *, clock=None):
    c = channels(cfg)
    wall, mono, local = clock or clocks()
    w = ledger.data["window"]
    mode = ledger.status()["mode"]
    if (
        not mode
        or not isinstance(w, dict)
        or not isinstance(msg, dict)
        or set(msg) != {"event", "ts", "seq", "window", "boot"}
        or msg["window"] != w["token"]
        or msg["boot"] != w["boot"]
        or local != w["local"]
        or w["channels"] != c
        or w["rev"] != ledger.data["rev"]
        or not 0 <= mono - w["mono"] < TTL
        or not 0 <= wall - w["wall"] < TTL
    ):
        raise Blocked("stale or mismatched window")
    ts, seq, ev = msg["ts"], msg["seq"], msg["event"]
    host = w["host"]
    source = host + ":" + w["boot"]
    if (
        type(ts) not in (int, float)
        or not math.isfinite(ts)
        or not w["wall"] <= ts <= wall
        or type(seq) is not int
        or not 0 < seq <= 2**63 - 1
        or seq <= ledger.data["seen"].get(source, 0)
        or not isinstance(ev, dict)
        or ev.get("type") != "kb_arrived"
        or ev.get("host") != host
        or ("seq" in ev and ev["seq"] != seq)
        or ("ts" in ev and ev["ts"] != ts)
    ):
        raise Blocked("untrusted, old or repeated arrival")
    for field, device in [("kb_channel", "keyboard"), ("mouse_channel", "mouse")]:
        if type(ev.get(field)) is not int or ev[field] != c[device][host]:
            raise Blocked("unknown channel; no fallback")
    ledger.data["seen"][source] = seq
    ledger.data["window"] = None
    if ledger.data["world"]["keyboard"] == host:
        ledger.save()
        return dict(ledger.status(), action="already-here")
    if mode != "split":
        return dict(
            ledger.simulate("all-" + host, arrived=host), action="follow-profile"
        )
    # Arrival observes the keyboard. This branch has no video backend.
    ledger.begin()
    ledger.data["world"].update(keyboard=host, mouse=host)
    ledger.data.update(
        status="simulated-verified",
        mode="split",
        last={"action": "mouse-follow", "channel": c["mouse"][host]},
    )
    ledger.save()
    return dict(ledger.status(), action="mouse-follow")
