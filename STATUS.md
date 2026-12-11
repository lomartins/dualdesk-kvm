# Preview status

The version is `[workspace.package] version` in `rust/Cargo.toml`. [Releases](https://github.com/lomartins/dualdesk-kvm/releases) · [CI results](https://github.com/lomartins/dualdesk-kvm/actions/workflows/ci.yml) · [License and origins](ORIGINS.md)

This preview covers simulation and permission/safety modeling. Local checks ran on Linux. The GitHub Actions matrix (`ci.yml`) builds and tests the Rust workspace on Linux, macOS arm64 and macOS Intel; see the run page for results. Neither checks a physical Mac, HID device, DDC GET/SET, compositor, KVM endpoint or Deskflow session. Windows is not supported as an agent. Physical switching is unavailable and hardware latency is unknown.

## Reproduce from a checkout

```sh
cd rust
cargo test --workspace --locked
cargo build --release --locked -p dualdesk-cli
./target/release/dualdesk doctor
./target/release/dualdesk plan split
./target/release/dualdesk --state-dir "$(mktemp -d)" edge-replay examples/edge-replay.json --video-gate no-concurrent-writer
```

Building from source fetches crates from the registry unless you build with `--offline` and a warm cache. The binary and the tests need no runtime packages, devices or network. See the [failure drills](docs/operations.md#failure-and-recovery).

## What the checks cover

- Mode planning, compensation, generation invalidation, locking/crash fence, event freshness and per-device channel maps, both read-only observers with synthetic fixtures, CLI, restricted transport framing and receipts, and operator drills.
- `rehearse-failure lost-ack` ends `rolled-back` (exit 2); `hotplug` ends `recovery-required` (exit 2); a write-ahead `pending` marker fences new work.
- Selecting `split` leaves keyboard and mouse where they are. A subsequent accepted arrival makes the modeled mouse follow the keyboard without changing video. No physical HID delivery was tested.

## Gates before any physical integration

1. Independently identify each external and the built-in screen. Verify inputs visually per panel without transferring numeric mappings between panels.
2. Prove a recoverable round trip on each external with OSD and independent local controls reachable if the image is lost. Do not infer a host from a VCP value alone.
3. On each host, prove selective external layout detach/reattach, geometry, refresh and an unchanged built-in display, including after rollback. There is no macOS detach writer; CoreGraphics observation is not a substitute.
4. Prove KVM origin/arrival identity, device-specific paired channels, session freshness, no competing writers, reauthorization after reconnect and a restricted SSH handshake between two hosts. Any physical driver requires an approved, assisted window.

See the [compatibility matrix](docs/operations.md#capabilities) for the DDC/CoreGraphics scope. No GPU, panel, dock or driver combination has been certified.
