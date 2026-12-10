"""Linux DisplayPort AUX input observation; there is intentionally no set function."""

import hashlib
import re
import subprocess
import sys
from pathlib import Path

from .core import Blocked


def route(digest, root):
    if not re.fullmatch("[a-f0-9]{64}", digest):
        raise Blocked("expected a private full EDID SHA-256")
    matches = []
    for conn in root.glob("card*-*"):
        edid = conn / "edid"
        if not edid.exists():
            continue
        raw = edid.read_bytes()
        if hashlib.sha256(raw).hexdigest() == digest:
            if (
                len(raw) < 128
                or raw[:8] != bytes.fromhex("00ffffffffffff00")
                or len(raw) != (1 + raw[126]) * 128
                or any(sum(raw[i : i + 128]) % 256 for i in range(0, len(raw), 128))
            ):
                raise Blocked("invalid EDID")
            matches.append(conn)
    if len(matches) != 1 or not re.fullmatch(r"card[0-9]+-DP-[0-9]+", matches[0].name):
        raise Blocked("need exactly one matching external DisplayPort connector")
    conn = matches[0]
    if (conn / "status").read_text().strip() != "connected":
        raise Blocked("disconnected panel")
    buses = [
        p
        for p in conn.glob("i2c-*")
        if re.fullmatch(r"i2c-[0-9]+", p.name)
        and not p.is_symlink()
        and re.search(r"\baux\b", (p / "name").read_text(), re.I)
    ]
    if len(buses) != 1:
        raise Blocked("missing or ambiguous direct AUX bus")
    p = buses[0]
    return (conn.resolve(), p.stat().st_ino, p.name[4:])


def read_tool(argv):
    p = subprocess.run(
        argv,
        text=True,
        capture_output=True,
        timeout=5,
        env={"PATH": "/usr/bin:/bin", "LC_ALL": "C"},
        check=False,
    )
    if p.returncode or p.stderr.strip():
        raise Blocked("targeted GET failed; no retry")
    return p.stdout


def observe(digest, root=Path("/sys/class/drm"), run=read_tool):
    if run is read_tool and sys.platform != "linux":
        raise Blocked("probe requires Linux DRM")
    before = route(digest, root)
    out = run(
        [
            "/usr/bin/ddcutil",
            "--noconfig",
            "--disable-udf",
            "--disable-usb",
            "--bus",
            before[-1],
            "--brief",
            "getvcp",
            "60",
        ]
    )
    if before != route(digest, root):
        raise Blocked("route changed during read")
    m = re.fullmatch(r"VCP\s+60\s+SNC\s+x([0-9a-fA-F]{1,2})", out.strip())
    if not m:
        raise Blocked("unexpected VCP 60 readback")
    return int(m[1], 16)
