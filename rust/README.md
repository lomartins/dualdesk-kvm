# DualDesk KVM: Rust core

Cargo workspace that is now the **only** implementation of the DualDesk CLI
(the former Python package was removed after every behavior was ported and
covered by Rust tests). It also carries the edge detector from the
`feature/borda-solaar` branch (commit 60533b1) and a native HID++ host switch
(ChangeHost 0x1814) **without Solaar**. Only `dualdesk-transport` knows device
nodes, and no test or command of this preview opens one (`--apply` is blocked).

| crate | contents |
|---|---|
| `dualdesk-core` | fail-closed split/all-linux/all-mac profiles, ledger with lock and pending marker, keyboard/mouse channel map, video gate, edge detector (dwell/gap/latch/rearm, injected clock), read-only Hyprland IPC, DDC/Quartz observation with an injected executor/inventory, SSH wire |
| `dualdesk-hidpp` | pure short/long frame codec, IRoot, 0x1814 fn0/fn1, HID++ 1.0/2.0 errors, events; `Transport` trait with an in-memory fake. No `/dev`, no `std::fs`, no `unsafe` (scan test) |
| `dualdesk-transport` | real transport behind `hidpp::Transport`: Linux `/dev/hidraw` (sysfs-only discovery; opens only an approved Logitech HID++ path; non-blocking, exclusive `flock`, deadlines), macOS IOHIDManager and the read-only CoreGraphics display inventory (`cfg(target_os = "macos")`, hand-written FFI, never run on hardware). Proven on a simulated bench only: fake sysfs, temp files, pty, socketpair |
| `dualdesk-cli` | `dualdesk` binary: `plan`, `simulate`, `status`, `doctor`, `apply` (always blocked), `rpc`, `window`, `event`, `rehearse-failure`, `probe-input` / `probe-layout` (read-only, `--consent-read`), `edge-replay`, `handoff --dry-run` (`--apply` blocked, exit 2), `hid-list`, `wayle status\|toggle` |

## Wayle indicator

`dualdesk wayle status` prints `{"alt","text","tooltip"}` for a Wayle custom
module (`linux`/"PC", `mac`/"Mac", `split`/"Misto", `unknown`/"?"; tooltips are
pt-BR UI text). It runs `kvm-switch status` (JSON with `kb_location` and
`mouse_where`) and is read-only. `dualdesk wayle toggle` runs `kvm-switch mac`
or `kvm-switch linux`; it is the only path here that moves hardware, through
the existing daemon, never through DualDesk's own blocked `apply`.

## Checks

```sh
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked
CARGO_TARGET_DIR=target/macos-check RUSTFLAGS="--cfg dualdesk_macos_check" cargo clippy -p dualdesk-cli -p dualdesk-transport --all-targets -- -D warnings
cargo run -q -p dualdesk-cli -- handoff --dry-run examples/handoff-plan.json
cargo run -q -p dualdesk-cli -- --state-dir /tmp/dd edge-replay examples/edge-replay.json --video-gate no-concurrent-writer
```

## Examples and benchmarks (`crates/dualdesk-cli/examples`)

```sh
cargo run --release -p dualdesk-cli --example bench     # synthetic transition median/p95
cargo run -p dualdesk-cli --example replay              # two synthetic arrivals through the CLI, in process
cargo build --release --examples
target/release/examples/startup target/release/dualdesk 300   # cold-start wall time per command
```

The release profile uses fat LTO, one codegen unit, `panic = "abort"` and
stripped symbols (`rust/Cargo.toml`).

`crates/dualdesk-cli/tests/golden/python-cli.json` holds the exact output of
the retired Python CLI (captured from commit c971263); `tests/parity.rs`
keeps the Rust CLI byte-for-byte compatible with it.

Details, JSON contract and what still has no proof: `../docs/rust-core.md`.
HID transport and the physical-window runbook: `../docs/hid-transport.md`.
RED/GREEN history: `TDD-LOG.md`.
