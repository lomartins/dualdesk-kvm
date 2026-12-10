"""One owner-only coordinator, with a write-ahead fence and atomic snapshots."""

import fcntl
import json
import os
import stat
import tempfile
from pathlib import Path

from .core import MODES, Blocked, Simulator, desired, transition, valid_world


class Ledger:
    def __init__(self, path):
        self.path = Path(path)

    def __enter__(self):
        self.path.mkdir(mode=0o700, parents=True, exist_ok=True)
        meta = self.path.lstat()
        if (
            not stat.S_ISDIR(meta.st_mode)
            or meta.st_uid != os.getuid()
            or meta.st_mode & 0o077
        ):
            raise Blocked("use an owner-only (0700) state directory")
        self.fd = os.open(
            self.path / "lock", os.O_CREAT | os.O_RDWR | os.O_NOFOLLOW, 0o600
        )
        try:
            try:
                fcntl.flock(self.fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
            except BlockingIOError:
                raise Blocked("coordinator busy") from None
            self.file = self.path / "preview.json"
            try:
                with self.file.open() as f:
                    self.data = json.load(f)
            except FileNotFoundError:
                self.data = dict(
                    version=1,
                    rev=0,
                    status="empty",
                    mode=None,
                    world=Simulator().read(),
                    window=None,
                    seen={},
                )
            s = self.data
            if (
                not isinstance(s, dict)
                or s.get("version") != 1
                or not valid_world(s.get("world"))
                or type(s.get("rev")) is not int
                or s["rev"] < 0
                or not isinstance(s.get("seen"), dict)
                or "window" not in s
                or s.get("status")
                not in (
                    "empty",
                    "pending",
                    "recovery-required",
                    "rolled-back",
                    "simulated-verified",
                )
                or (
                    s["status"] == "simulated-verified"
                    and (
                        s.get("mode") not in MODES
                        or desired(s["world"], s["mode"]) != s["world"]
                    )
                )
            ):
                raise Blocked("invalid preview ledger")
            return self
        except BaseException:
            os.close(self.fd)
            raise

    def __exit__(self, *args):
        os.close(self.fd)

    def save(self):
        with tempfile.NamedTemporaryFile(mode="w", dir=self.path, delete=False) as f:
            try:
                json.dump(self.data, f, allow_nan=False)
                f.flush()
                os.fsync(f.fileno())
                os.replace(f.name, self.file)
                directory = os.open(self.path, os.O_RDONLY)
                try:
                    os.fsync(directory)
                finally:
                    os.close(directory)
            finally:
                Path(f.name).unlink(missing_ok=True)

    def status(self):
        s = self.data
        desk = None
        if s["status"] == "simulated-verified":
            left, right = MODES[s["mode"]]
            desk = {
                "left": left,
                "right": right,
                "keyboard": s["world"]["keyboard"],
                "mouse": s["world"]["mouse"],
            }
        return dict(
            desk=desk,
            source="synthetic",
            hardware_confirmed=False,
            status="recovery-required" if s["status"] == "pending" else s["status"],
            mode=s["mode"] if s["status"] == "simulated-verified" else None,
            revision=s["rev"],
            last=s.get("last"),
        )

    def begin(self):
        if self.status()["status"] in ("recovery-required", "rolled-back"):
            raise Blocked(
                "automation fenced; archive preview ledger and use a new directory"
            )
        self.data.update(
            status="pending", mode=None, rev=self.data["rev"] + 1, window=None
        )
        self.save()

    def simulate(self, mode, *, arrived=None, model=Simulator):
        if mode not in MODES:
            raise Blocked("unknown profile")
        self.begin()
        d = model(self.data["world"])
        if arrived is not None:
            d.world["keyboard"] = (
                arrived  # already physically observed in the modeled event
            )
        result = transition(d, mode)
        self.data.update(
            last=result,
            status=result["status"],
            world=d.read(),
            mode=mode if result["status"] == "simulated-verified" else None,
        )
        self.save()
        return self.status()
