# Install DualDesk KVM

[Português (Brasil)](install.pt-BR.md) · [macOS from source](build-macos.md) · [README](../README.md)

DualDesk KVM is a **preview**. It plans and simulates desk transitions. `apply` is always blocked (exit 2), no hardware is opened, and nothing here has been tested on a physical desk. Installing it changes nothing on your monitors, keyboard or mouse.

There are two things you can install today:

| Component | What it is | Status |
|---|---|---|
| Python CLI `dualdesk` | The v0.1.0a1 prerelease, simulation only | Installable from the release wheel or a checkout |
| Rust core `dualdesk` | Same commands in Rust (`rust/`, branch `feature/rust-core`) | Build from source only; no release artifact |

Both install a command named `dualdesk`. Do not put both on your `PATH` at once without checking which one runs (`command -v dualdesk`).

## Python CLI (prerelease v0.1.0a1)

Requires Python 3.10+. Download the wheel from the [v0.1.0a1 release](https://github.com/lomartins/dualdesk-kvm/releases/tag/v0.1.0a1) (file `dualdesk_kvm-0.1.0a1-py3-none-any.whl`), then:

```sh
pipx install ./dualdesk_kvm-0.1.0a1-py3-none-any.whl
# or, in a virtual environment:
python3 -m venv .venv && .venv/bin/pip install ./dualdesk_kvm-0.1.0a1-py3-none-any.whl
```

From a checkout instead of the wheel: `pipx install .`

Check it:

```sh
dualdesk                 # offline split plan; writes nothing
dualdesk apply split     # exits 2 and takes no action
```

Uninstall: `pipx uninstall dualdesk-kvm` (the simulated ledger is left in place).

Verified on Linux: the wheel installed with `pip install --no-index --no-deps` into a fresh venv, `dualdesk` printed the plan with `"hardware_confirmed": false`, and `dualdesk apply` without a mode exited 2. Not executed on macOS.

## Rust core on Linux

Requires Rust 1.89 or newer (`rust-version` in `rust/Cargo.toml`, edition 2021). The core uses `rustix`, so it targets Unix.

```sh
cd rust
cargo build --release
./target/release/dualdesk            # offline split plan
./target/release/dualdesk apply split   # prints status "blocked", exit 2
cargo test
```

The binary is `rust/target/release/dualdesk`. Copy it anywhere on your `PATH` if you want it, for example `install -m 0755 target/release/dualdesk ~/.local/bin/`.

Verified on Linux (cargo 1.94.1, `--offline` with a warm cache): the release build finished, `apply split` exited 2 with `"status":"blocked"`, and `cargo test` passed in every test binary (21 "ok" result lines). The parity test runs the Python CLI too and skips itself without `python3`.

## macOS

- From source: see [Build on macOS](build-macos.md).
- Homebrew and `.dmg`: see below. They are **not available yet**.

### Install via Homebrew (available when the tap exists)

> **Conditional.** This section describes a plan. It becomes true only when the tap `lomartins/dualdesk` and its formula/cask are published. As of this writing they are not announced as existing, and the commands have not been run.

```sh
brew tap lomartins/dualdesk
brew install --cask dualdesk    # app bundle, once the cask exists
brew install dualdesk           # command line formula, once it exists
```

### Install via .dmg (available when the .dmg exists)

> **Conditional.** Available only when a `.dmg` is attached to a release. None exists today.

1. Download the `.dmg` from the release page.
2. Open it and drag the app to `/Applications`.
3. If macOS refuses to open it, see Gatekeeper below.

If no `.dmg` is published, build one yourself on a Mac: [Build a .dmg on macOS](build-macos.md#build-a-dmg-on-macos-fallback).

### Gatekeeper and notarization

An app that is not signed with an Apple Developer ID and notarized is quarantined by Gatekeeper when downloaded. If the `.dmg` ships unsigned you will need one of:

```sh
xattr -dr com.apple.quarantine /Applications/DualDesk.app
```

or open System Settings, Privacy & Security, and use "Open Anyway" after the first blocked launch. Only do this for a file whose origin and checksum you trust.

Notarization requires a paid Apple Developer Program account. The owner has not decided whether to sign and notarize, so assume unsigned.

### Permissions (not validated)

A future macOS build that observes input or talks to Bluetooth devices would probably ask for Input Monitoring, Accessibility and Bluetooth. **None of this has been validated**: today's code opens no devices and requests nothing. Treat the list as an expectation, not documentation of behavior.

## Checklist to update when the packaging lands

- [ ] Tap `lomartins/dualdesk` exists and `brew tap` works
- [ ] `brew install --cask dualdesk` tested on a Mac; remove the "conditional" notes
- [ ] `brew install dualdesk` tested on a Mac
- [ ] `.dmg` attached to a release, with a checksum
- [ ] Owner's signing/notarization decision recorded; fix the Gatekeeper text
- [ ] `scripts/macos/build-dmg.sh` exists; confirm the fallback section matches it
- [ ] Permissions section checked against a real macOS build
