# Preview status: 0.1.0a1

[GitHub prerelease](https://github.com/lomartins/dualdesk-kvm/releases/tag/v0.1.0a1) · [CI results](https://github.com/lomartins/dualdesk-kvm/actions/workflows/ci.yml) · [License and origins](ORIGINS.md) · [Guia em português](docs/pt-BR.md)

This preview covers simulation and permission/safety modeling. Local checks ran on Linux. The GitHub Actions matrix (`ci.yml`) exercises the offline Python CLI on Ubuntu with Python 3.10 to 3.14 and on macOS with 3.10 and 3.14, and the Rust core on Linux, macOS arm64 and macOS Intel; see the run page for results. Neither checks a physical Mac, HID device, DDC GET/SET, compositor, KVM endpoint or Deskflow session. Windows is not supported as an agent. Physical switching is unavailable and hardware latency is unknown.

## Reproduce from a checkout

```sh
python3 -B -m unittest discover -s tests -v
python3 -m venv .venv
.venv/bin/python -m pip install .
.venv/bin/dualdesk doctor
.venv/bin/dualdesk plan split
PATH="$PWD/.venv/bin:$PATH" .venv/bin/python tools/replay.py
```

Building from source can fetch setuptools. The installed CLI and replay need no runtime packages, devices or network for these checks. See the [failure drills](docs/operations.md#failure-and-recovery).

## What the checks cover

- Mode planning, compensation, generation invalidation, locking/crash fence, event freshness and per-device channel maps, both read-only observers with synthetic fixtures, CLI, restricted transport framing and receipts, and operator drills.
- `rehearse-failure lost-ack` ends `rolled-back` (exit 2); `hotplug` ends `recovery-required` (exit 2); a write-ahead `pending` marker fences new work.
- Selecting `split` leaves keyboard and mouse where they are. A subsequent accepted arrival makes the modeled mouse follow the keyboard without changing video. No physical HID delivery was tested.
- `tools/bench.py` times only the in-memory model. It excludes startup, fsync, transport, DDC and layout settling.

## Gates before any physical integration

1. Independently identify each external and the built-in screen. Verify inputs visually per panel without transferring numeric mappings between panels.
2. Prove a recoverable round trip on each external with OSD and independent local controls reachable if the image is lost. Do not infer a host from a VCP value alone.
3. On each host, prove selective external layout detach/reattach, geometry, refresh and an unchanged built-in display, including after rollback. There is no macOS detach writer; CoreGraphics observation is not a substitute.
4. Prove KVM origin/arrival identity, device-specific paired channels, session freshness, no competing writers, reauthorization after reconnect and a restricted SSH handshake between two hosts. Any physical driver requires an approved, assisted window.

See the [compatibility matrix](docs/operations.md#capabilities) for the DDC/CoreGraphics scope. No GPU, panel, dock or driver combination has been certified.
