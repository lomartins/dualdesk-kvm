import argparse
import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

from . import ddc, drills, events, quartz, wire
from .core import MODES, SIDES, Blocked
from .ledger import Ledger

GATES = [
    "per-panel DDC write/read/return and image",
    "two-host layout detach/restore with internal unchanged",
    "host session, exclusive writer and assisted recovery",
    "device identity, paired channels and arrival verification",
]


def load(path):
    if not path:
        raise Blocked("provide an explicit private configuration")
    with Path(path).open("rb") as f:
        return wire.decode(f.read(wire.LIMIT + 1))


def dispatch(msg, directory, config):
    schema = {
        "plan": {"mode"},
        "simulate": {"mode"},
        "status": set(),
        "doctor": set(),
        "window": {"host", "boot"},
        "event": {"envelope"},
    }
    if (
        not isinstance(msg, dict)
        or type(msg.get("v")) is not int
        or msg["v"] != 1
        or not isinstance(msg.get("op"), str)
    ):
        raise Blocked("invalid RPC version or operation")
    op = msg["op"]
    if (
        op not in schema
        or set(msg) != {"v", "op"} | schema[op]
        or (
            "mode" in msg
            and (not isinstance(msg["mode"], str) or msg["mode"] not in MODES)
        )
    ):
        raise Blocked("request outside protocol")
    if op == "plan":
        mode = msg["mode"]
        return dict(
            status="planned",
            mode=mode,
            hardware_confirmed=False,
            live="blocked",
            applied=False,
            external_owners=dict(zip(SIDES, MODES[mode])),
            layouts="owner only",
            internal="untouched",
            peripherals="preserve" if mode == "split" else MODES[mode][0],
            requirements=GATES,
        )
    if op == "doctor":
        return dict(
            status="diagnostic",
            platform=sys.platform,
            hardware_confirmed=False,
            live="blocked",
            ddcutil_on_path=bool(shutil.which("ddcutil")),
            requirements=GATES,
            io="no device or endpoint queried",
        )
    with Ledger(directory) as ledger:
        if op == "status":
            return ledger.status()
        if op == "simulate":
            return ledger.simulate(msg["mode"])
        cfg = load(config)
        if op == "window":
            return events.arm(ledger, cfg, msg["host"], msg["boot"])
        return events.consume(ledger, cfg, msg["envelope"])


def main(argv=None):
    p = argparse.ArgumentParser(
        prog="dualdesk",
        description="Two external displays. Default: offline split plan.",
    )
    p.add_argument(
        "--state-dir",
        type=Path,
    )
    p.add_argument("--config", help="coordinator-side arrival channel map (JSON)")
    p.add_argument(
        "--peer", help="opt in to an explicitly pinned SSH coordinator (JSON)"
    )
    sub = p.add_subparsers(dest="op")
    sub.add_parser("rehearse-failure").add_argument(
        "fault", choices=list(drills.FAULTS)
    )
    for op in ("plan", "simulate", "apply"):
        sub.add_parser(op).add_argument("mode", choices=list(MODES))
    for op in ("doctor", "status", "rpc", "event"):
        sub.add_parser(op)
    w = sub.add_parser("window")
    w.add_argument("host", choices=("linux", "mac"))
    w.add_argument("boot")
    q = sub.add_parser("probe-input")
    q.add_argument("--edid-sha256", required=True)
    q.add_argument("--consent-read", action="store_true")
    q = sub.add_parser("probe-layout")
    q.add_argument("--display-sha256", required=True)
    q.add_argument("--consent-read", action="store_true")
    a = p.parse_args(argv)
    directory = (
        a.state_dir
        or Path(os.environ.get("XDG_STATE_HOME", Path.home() / ".local/state"))
        / "dualdesk-kvm"
    )
    op = a.op or "plan"
    try:
        if op == "rpc":
            if a.peer or os.environ.get("SSH_ORIGINAL_COMMAND") != wire.COMMAND:
                raise Blocked("restricted forced-command invocation required")
            msg = wire.decode(sys.stdin.buffer.read(wire.LIMIT + 1))
            result = dispatch(msg, directory, a.config)
            op = msg["op"]
        elif op == "rehearse-failure":
            if a.peer or a.state_dir is None:
                raise Blocked("use a new explicit local --state-dir for drills")
            with Ledger(a.state_dir) as ledger:
                result = drills.rehearse(ledger, a.fault)
        elif op == "apply":
            raise Blocked("hardware apply unavailable; use plan or simulate")
        elif op == "probe-layout":
            if a.peer or not a.consent_read:
                raise Blocked("local explicit consent required for inventory")
            result = dict(
                status="observed-layout",
                source="hardware-read-only",
                hardware_confirmed=False,
                **quartz.observe(a.display_sha256),
            )
        elif op == "probe-input":
            if a.peer or not a.consent_read:
                raise Blocked(
                    "local explicit consent required for a potentially visible GET"
                )
            result = dict(
                status="observed-input",
                input_code=ddc.observe(a.edid_sha256),
                source="hardware-read-only",
                hardware_confirmed=False,
            )
        else:
            msg = {"v": 1, "op": op}
            if op in ("plan", "simulate"):
                msg["mode"] = getattr(a, "mode", "split")
            if op == "window":
                msg.update(host=a.host, boot=a.boot)
            if op == "event":
                msg["envelope"] = wire.decode(sys.stdin.buffer.read(wire.LIMIT + 1))
            result = (
                wire.remote(load(a.peer), msg)
                if a.peer
                else dispatch(msg, directory, a.config)
            )
        print(json.dumps(result, sort_keys=True, allow_nan=False))
        return (
            2
            if result.get("status") in ("recovery-required", "rolled-back")
            and op != "status"
            else 0
        )
    except (
        Blocked,
        ValueError,
        OSError,
        subprocess.SubprocessError,
        TypeError,
        KeyError,
        OverflowError,
        RecursionError,
    ) as e:
        print(
            json.dumps(
                dict(
                    status="blocked",
                    hardware_confirmed=False,
                    reason=str(e)
                    if isinstance(e, Blocked)
                    else "invalid data, inaccessible resource or timeout; no automatic retry",
                )
            )
        )
        return 2


if __name__ == "__main__":
    raise SystemExit(main())
