"""Exercise the installed CLI with two synthetic arrivals. No SSH or hardware."""

import json
import subprocess
import tempfile
import time
from pathlib import Path


def main():
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        cfg = root / "channels.json"
        cfg.write_text(
            json.dumps(
                {
                    "enabled": True,
                    "channels": {
                        "keyboard": {"linux": 2, "mac": 3},
                        "mouse": {"linux": 1, "mac": 2},
                    },
                }
            )
        )

        def call(*args, msg=None):
            p = subprocess.run(
                [
                    "dualdesk",
                    "--state-dir",
                    str(root / "state"),
                    "--config",
                    str(cfg),
                    *args,
                ],
                input=json.dumps(msg) if msg else None,
                check=True,
                capture_output=True,
                text=True,
            )
            return json.loads(p.stdout)

        call("simulate", "split")
        for host, kb, mouse in [("mac", 3, 2), ("linux", 2, 1)]:
            token = call("window", host, "test-boot")["window"]
            stamp = time.time()
            e = dict(type="kb_arrived", host=host, kb_channel=kb, mouse_channel=mouse)
            if host == "linux":
                e.update(seq=1, ts=stamp, mouse_online=False)
            else:
                e.update(mouse_present=True)
            r = call(
                "event",
                msg=dict(event=e, window=token, boot="test-boot", seq=1, ts=stamp),
            )
            if (
                r["action"] != "mouse-follow"
                or r["mode"] != "split"
                or r["hardware_confirmed"] is not False
            ):
                raise RuntimeError("unexpected preview receipt")
            print(host, r["action"], r["mode"], r["source"])


if __name__ == "__main__":
    main()
