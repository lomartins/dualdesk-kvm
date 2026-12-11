# DualDesk Rust core

Preview. No hardware, no live Deskflow/KVM, no DDC, no network, no sudo, no
pairing, no autostart. `hardware_confirmed` is always `false`.

## Test coverage by area

The reference scenarios of the first implementation were ported one to one
as Rust tests, and the Rust tests are now the executable specification:

| Area | Rust tests |
|---|---|
| Transactions, rollback, mode planning | `core/tests/transaction.rs` |
| Ledger store, lock, pending marker | `core/tests/store.rs` |
| Arrival events, video gate | `core/tests/events.rs` |
| DDC / Quartz observation (injected executor) | `core/tests/observe.rs` |
| SSH wire envelope | `core/tests/wire.rs` |
| Edge detector (from branch commit 60533b1) | `core/tests/edge.rs` |
| Hyprland IPC against a fake compositor | `core/tests/hypr.rs` |
| Stable JSON API keys | `core/tests/api.rs` |
| CLI commands and exit codes | `cli/tests/` |
| HID++ codec, ChangeHost, errors/events | `hidpp/tests/` |
| HID transport on a simulated bench | `transport/tests/` |
| Release helper (version, cask, ci-gate) | `release/tests/release.rs` |

Run them all with `cd rust && cargo test --workspace --locked`.

## Edge

Fires only from the interior: a cursor that starts (or stops) in the strip
never fires; it needs a continuous `dwell_ms`; a gap between samples larger
than `max_gap_ms` (80) restarts the dwell; after firing it stays latched
until the cursor leaves by `rearm_px` and `cooldown_ms` (3000) passes. The
`full` profile turns the edge off. The clock is the `t_ms` of the samples
(injected).

## Native ChangeHost (0x1814)

- Printed channel 1..3 (config, Solaar when switching) maps to HID++ host
  0..2 in the frame.
- The feature index comes from IRoot on every connection; it is never reused.
- fn1 has no reply: success = frame sent (`status: requested`); `arrival`
  stays `unverified`. A link drop (0x41 with 0x40) is only a
  `departure_observed`, never an arrival.
- Order: mouse, then keyboard (`mouse_to_keyboard_ms` = 150).

## Video gate (fails closed)

The legacy KVM applies DDC on every keyboard arrival, so switching the
keyboard channel can touch the video. `VideoGate` = `unknown` (default) |
`concurrent-writer` | `no-concurrent-writer`. Only the last one lets a switch
through; the others return `Blocked`, no frame is sent and the CLI exits 2
(`status: blocked-by-gate`). Nothing detects the writer yet: the shell has to
prove it and declare it.

## Stable JSON API

- State (`status`, `simulate`, `rpc`): keys `desk`, `hardware_confirmed`,
  `last`, `mode`, `revision`, `source`, `status` (`core/tests/api.rs` pins the
  keys).
- Events (`edge-replay`): `{"api": "dualdesk-events/v1", "events": [...],
  "frames_sent", "hardware", "hardware_confirmed"}`; types `edge-fire`,
  `change-host` (with `frame` and `receipt`), `blocked`, `inactive`.
- `Detector::snapshot()`: `dwell_since`, `edge`, `fired_at`, `last_t`, `state`
  (`wait-interior` | `ready` | `dwelling` | `latched`).

## Platform matrix (proven by CI)

Workflow `.github/workflows/rust.yml`, Rust toolchain `1.94.1` pinned,
`--locked` everywhere. Result of run 48676349564 (commit fe24310); the "Proof"
column says only what the runner executed, not what to expect elsewhere. The
test count is from that run; the workspace has more tests today, so read the
current run page for the live number.

| Target | Runner | fmt | clippy `-D warnings` | `cargo test --workspace` | `build --release` + binary smoke |
|---|---|---|---|---|---|
| Linux x86_64 (`x86_64-unknown-linux-gnu`) | `ubuntu-latest` | ok | ok | 88 of 88 | ok (ELF x86-64) |
| macOS arm64 (`aarch64-apple-darwin`) | `macos-latest` | ok | ok | 88 of 88 | ok (Mach-O arm64) |
| macOS Intel (`x86_64-apple-darwin`) | `macos-15-intel` | ok | ok | 88 of 88 | ok (Mach-O x86_64) |
| Linux, MSRV `1.89.0` (`rust-version`) | `ubuntu-latest` | n/a | n/a | 88 of 88 | n/a |

- The same tests run in all four environments, with no per-platform `cfg` and
  no ignored tests. That includes Hyprland IPC against a fake compositor
  (Unix socket).
- The smoke test runs `doctor`, `plan all-mac`, `simulate split`, `status`
  and requires `apply all-linux` to exit with an error. `doctor` on macOS
  does not find `ddcutil`.
- Each job uploads the `dualdesk` binary and its `.sha256` as an artifact
  (`dualdesk-linux-x86_64`, `dualdesk-macos-aarch64`, `dualdesk-macos-x86_64`,
  14 days). They are CI binaries, unsigned and not notarized.
- `macos-13` was retired by GitHub; Intel uses `macos-15-intel`.

What this does **not** prove: no access to hardware, DDC, the real Quartz,
hidraw or a real Hyprland, on any platform. "Builds and passes the offline
tests" is not "works on the desktop". Windows and Linux aarch64 are not
tested.

## Not proven

- No frame has been sent to a real Bolt receiver; the MX Mechanical Mini and
  MX Master 4 switching over 0x1814 without Solaar has not been observed.
- The hidraw transport exists (see [hid-transport.md](hid-transport.md)) but
  has only run on a simulated bench; opening a real device needs an approved,
  assisted window.
- The video gate is declared, not detected.
- Real DDC/Quartz probes (`probe-input`, `probe-layout`) need their own
  authorized on-device validation; the logic runs with an injected executor.
- Hyprland IPC was tested only against a fake compositor.
