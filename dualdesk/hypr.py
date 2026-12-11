"""Read-only Hyprland IPC: only `j/cursorpos` and `j/monitors`, fresh socket per query."""

import json
import math
import os
import re
import socket
import stat
from pathlib import Path

from .core import Blocked

READ_ONLY = ("cursorpos", "monitors")
LIMIT = 65536


def socket_path(env=None, uid=None):
    env = os.environ if env is None else env
    run, sig = env.get("XDG_RUNTIME_DIR"), env.get("HYPRLAND_INSTANCE_SIGNATURE")
    if not run or not os.path.isabs(run):
        raise Blocked("XDG_RUNTIME_DIR must be absolute")
    if not sig or not re.fullmatch(r"[A-Za-z0-9_]{1,128}", sig):
        raise Blocked("HYPRLAND_INSTANCE_SIGNATURE missing or invalid")
    path = Path(run) / "hypr" / sig / ".socket.sock"
    try:
        meta = path.lstat()
    except OSError as e:
        raise Blocked("Hyprland socket not found") from e
    if not stat.S_ISSOCK(meta.st_mode) or meta.st_uid != (
        os.getuid() if uid is None else uid
    ):
        raise Blocked("Hyprland socket is not a socket owned by this user")
    return path


def _strict(raw):
    def unique(items):
        d = dict(items)
        if len(d) != len(items):
            raise Blocked("duplicate JSON key")
        return d

    def invalid(_):
        raise Blocked("non-finite JSON number")

    try:
        return json.loads(raw, object_pairs_hook=unique, parse_constant=invalid)
    except (ValueError, RecursionError) as e:
        raise Blocked("invalid compositor reply") from e


class Hypr:
    def __init__(self, path, timeout=0.5):
        self.path, self.timeout = str(path), timeout

    def query(self, cmd):
        if cmd not in READ_ONLY:
            raise Blocked("only read-only compositor queries are allowed")
        chunks, size = [], 0
        try:
            with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as s:
                s.settimeout(self.timeout)
                s.connect(self.path)
                s.sendall(b"j/" + cmd.encode())
                while True:
                    part = s.recv(8192)
                    if not part:
                        break
                    size += len(part)
                    if size > LIMIT:
                        raise Blocked("compositor reply too large")
                    chunks.append(part)
        except OSError as e:
            raise Blocked("compositor IPC unavailable or timed out") from e
        return _strict(b"".join(chunks))

    def cursor(self):
        v = self.query("cursorpos")
        if not isinstance(v, dict) or set(v) != {"x", "y"}:
            raise Blocked("unexpected cursorpos reply")
        out = []
        for k in ("x", "y"):
            n = v[k]
            if isinstance(n, bool) or not isinstance(n, (int, float)) or not math.isfinite(n):
                raise Blocked("unexpected cursorpos reply")
            out.append(math.floor(n))
        return tuple(out)

    def monitors(self):
        v = self.query("monitors")
        if not isinstance(v, list):
            raise Blocked("unexpected monitors reply")
        return v
