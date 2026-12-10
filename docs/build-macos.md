# Build on macOS

[Português (Brasil)](build-macos.pt-BR.md) · [Install](install.md) · [Rust core notes](rust-core.md)

This builds the Rust core (`rust/`, crates `dualdesk-core`, `dualdesk-hidpp`, `dualdesk-cli`) into the `dualdesk` binary. It is a preview: `apply` is always blocked and no hardware is opened.

**Not executed on macOS.** The commands below were written on Linux. Only the cargo steps were run there (see [Install](install.md)); everything marked "not executed on macOS" is unconfirmed on a Mac. The crates use `rustix` (process, fs, time), which supports macOS, but a macOS build has not been observed by the author. GitHub Actions checks the Python CLI on macOS runners, not the Rust core.

## Prerequisites

1. Xcode Command Line Tools (compiler and linker, `lipo`, `hdiutil` ships with macOS):
   ```sh
   xcode-select --install
   ```
2. Rust through rustup, version **1.89 or newer** (`rust-version = "1.89"`, edition 2021, in `rust/Cargo.toml`):
   ```sh
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   rustup update stable
   rustc --version
   ```
3. `python3` is optional; the parity test uses it and skips without it.

## Build

```sh
git clone https://github.com/lomartins/dualdesk-kvm.git
cd dualdesk-kvm
git switch feature/rust-core        # the Rust core is not on main
cd rust
cargo build --release
```

The binary is `rust/target/release/dualdesk` for your Mac's architecture. Try it:

```sh
./target/release/dualdesk             # offline plan
./target/release/dualdesk apply split # blocked, exit 2
```

## Tests

```sh
cd rust
cargo test
```

On Linux every test binary passed. Not executed on macOS.

## Universal binary (arm64 + x86_64)

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
cd rust
cargo build --release --target aarch64-apple-darwin
cargo build --release --target x86_64-apple-darwin
mkdir -p target/universal
lipo -create \
  target/aarch64-apple-darwin/release/dualdesk \
  target/x86_64-apple-darwin/release/dualdesk \
  -output target/universal/dualdesk
lipo -info target/universal/dualdesk   # expect: x86_64 arm64
```

Output: `rust/target/universal/dualdesk`. Per-target binaries sit in `rust/target/<triple>/release/dualdesk`. Not executed on macOS.

## Build a .dmg on macOS (fallback)

Use this if no `.dmg` is published or CI on Linux cannot produce one. A `.dmg` needs macOS tools, so build it on a Mac.

The intended entry point is `scripts/macos/build-dmg.sh`. It is being written separately and **may not exist in your checkout yet**; check with `ls scripts/macos/build-dmg.sh` before relying on it:

```sh
scripts/macos/build-dmg.sh
```

Without the script, a minimal manual `.dmg` holding the CLI binary:

```sh
mkdir -p dist/dmg-root
cp rust/target/universal/dualdesk dist/dmg-root/
hdiutil create -volname "DualDesk" -srcfolder dist/dmg-root \
  -ov -format UDZO dist/DualDesk.dmg
shasum -a 256 dist/DualDesk.dmg
```

With the `create-dmg` tool (`brew install create-dmg`), for a drag-to-Applications layout once an `.app` bundle exists:

```sh
create-dmg --volname "DualDesk" dist/DualDesk.dmg dist/DualDesk.app
```

Not executed on macOS. The result will be unsigned and will trigger Gatekeeper; see [Gatekeeper](install.md#gatekeeper-and-notarization). There is no `.app` bundle in this repository today.
