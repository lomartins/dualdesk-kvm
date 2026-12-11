# Guide: install DualDesk KVM on a Mac

[Português (Brasil)](guia-mac.pt-BR.md) · [Install](install.md) · [Build on macOS](build-macos.md)

Preview: `dualdesk` plans and simulates. `apply` always exits 2 and nothing opens a device. Installing does not touch monitors, keyboard or mouse. This guide has **not been run on a Mac**; step 5 is for confirming and reporting.

## 1. Prerequisites (once)

```sh
xcode-select --install                      # compiler, linker, lipo
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source "$HOME/.cargo/env"
rustc --version                             # must be 1.89 or newer
```

## 2. Get and build

```sh
git clone https://github.com/lomartins/dualdesk-kvm.git
cd dualdesk-kvm/rust
cargo build --release
```

The binary is `rust/target/release/dualdesk` (your Mac's architecture).

## 3. Put it on PATH

```sh
mkdir -p ~/.local/bin
install -m 0755 target/release/dualdesk ~/.local/bin/dualdesk
echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.zshrc && source ~/.zshrc
command -v dualdesk
```

If you also install the Python CLI, check which one runs (`command -v dualdesk`).

## 4. Verify

```sh
dualdesk                  # offline split plan; JSON with "hardware_confirmed": false
dualdesk apply split; echo $?   # expected: exit 2, "status":"blocked"
dualdesk handoff --dry-run examples/handoff-plan.json   # prints frames only; "opened": []
```

(run the last one from inside `rust/`.)

## 5. Tests on the Mac (what is still unproven)

```sh
cd rust && cargo test
```

On Linux 142 tests pass, 0 fail. On the Mac the interesting one is `tests/macos_pure.rs`, which has only run on CI. Send the `test result` line of each binary and any failure.

## 6. macOS permissions

Nothing is requested today: the binary opens no devices. Once the HID transport is exercised on a Mac (`IOHIDDeviceOpen`), expect an **Input Monitoring** prompt under System Settings, Privacy & Security; if denied the error is `PermissionDenied`. Not validated.

## 7. If macOS blocks the binary

A binary you built locally normally runs. If it came from a download (`.dmg` or network copy):

```sh
xattr -d com.apple.quarantine ~/.local/bin/dualdesk
```

## 8. Before any physical window

Quit Logi Options+ (`pgrep -l -i logioptionsplus` empty) and follow the runbook in [hid-transport.md](hid-transport.md). Always with a person at the desk; `--apply` stays blocked.

## Uninstall

```sh
rm ~/.local/bin/dualdesk
```

## Alternative: .dmg

Build it on the Mac with `scripts/macos/build-dmg.sh --out dist`; see [macos-dmg.md](macos-dmg.md). Homebrew does not exist yet (the tap was not created).
