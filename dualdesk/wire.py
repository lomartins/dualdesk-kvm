"""Fixed SSH command, explicit key and known_hosts; no new listener or shell API."""

import json
import os
import re
import stat
import subprocess
from pathlib import Path

from .core import MODES, Blocked

COMMAND = "dualdesk-preview-v1"
LIMIT = 8192


def decode(raw):
    def unique(items):
        d = dict(items)
        if len(d) != len(items):
            raise Blocked("duplicate JSON key")
        return d

    def invalid(_):
        raise Blocked("non-finite JSON number")

    if len(raw) > LIMIT:
        raise Blocked("message too large")
    return json.loads(raw, object_pairs_hook=unique, parse_constant=invalid)


def ssh_args(cfg):
    if (
        not isinstance(cfg, dict)
        or set(cfg) != {"host", "user", "identity", "known_hosts"}
        or not all(isinstance(v, str) for v in cfg.values())
    ):
        raise Blocked("invalid peer settings")
    host, user = cfg["host"], cfg["user"]
    if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9.-]{0,252}", host) or not re.fullmatch(
        r"[a-z_][a-z0-9_-]{0,30}", user
    ):
        raise Blocked("invalid peer address")
    for name in ("identity", "known_hosts"):
        p = Path(cfg[name])
        if not p.is_absolute() or not re.fullmatch(r"/[A-Za-z0-9_./-]+", str(p)):
            raise Blocked("use absolute SSH file paths without expansions")
        meta = p.lstat()
        if (
            not stat.S_ISREG(meta.st_mode)
            or meta.st_uid != os.getuid()
            or meta.st_mode & (0o077 if name == "identity" else 0o022)
        ):
            raise Blocked("unsafe identity or known_hosts file")
    options = [
        "BatchMode=yes",
        "StrictHostKeyChecking=yes",
        "UpdateHostKeys=no",
        "IdentitiesOnly=yes",
        "IdentityAgent=none",
        "PreferredAuthentications=publickey",
        "ClearAllForwardings=yes",
        "ForwardAgent=no",
        "ControlMaster=no",
        "GlobalKnownHostsFile=/dev/null",
        "ConnectTimeout=4",
        "ConnectionAttempts=1",
        "UserKnownHostsFile=" + cfg["known_hosts"],
    ]
    return [
        "/usr/bin/ssh",
        "-F",
        "/dev/null",
        "-T",
        "-i",
        cfg["identity"],
        *(arg for opt in options for arg in ("-o", opt)),
        user + "@" + host,
        COMMAND,
    ]


def remote(cfg, msg):
    p = subprocess.run(
        ssh_args(cfg),
        input=json.dumps(msg, allow_nan=False),
        capture_output=True,
        text=True,
        timeout=8,
        check=False,
    )
    if p.returncode not in (0, 2):
        raise Blocked("SSH unavailable or outcome unknown; do not retry, query status")
    data = decode(p.stdout)
    if not isinstance(data, dict) or data.get("hardware_confirmed") is not False:
        raise Blocked("invalid coordinator reply")
    if p.returncode:
        raise Blocked("coordinator refused; check current profile and window")
    op, state = msg["op"], data.get("status")
    if op in ("status", "simulate", "event"):
        ok = (
            data.get("source") == "synthetic"
            and type(data.get("revision")) is int
            and (
                (state == "simulated-verified" and data.get("mode") in MODES)
                or (
                    op == "status"
                    and state in ("empty", "rolled-back", "recovery-required")
                    and data.get("mode") is None
                )
            )
        )
        if op == "simulate":
            ok = ok and data.get("mode") == msg["mode"]
        if op == "event":
            ok = ok and data.get("action") in (
                "already-here",
                "mouse-follow",
                "follow-profile",
            )
    elif op == "plan":
        ok = (
            state == "planned"
            and data.get("mode") == msg["mode"]
            and data.get("applied") is False
        )
    elif op == "doctor":
        ok = state == "diagnostic" and data.get("live") == "blocked"
    elif op == "window":
        ok = (
            data.get("source") == "synthetic"
            and isinstance(data.get("window"), str)
            and bool(re.fullmatch("[A-Za-z0-9_-]{32}", data["window"]))
        )
    else:
        ok = False
    if not ok:
        raise Blocked("unexpected coordinator receipt; check status")
    return data
