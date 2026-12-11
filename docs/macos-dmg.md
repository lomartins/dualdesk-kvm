# macOS .dmg

The SwiftUI menu bar app is developed on branch `feat/swiftui-menubar` and is not part of this image yet.

The `.dmg` carries the Rust `dualdesk` command line preview as one universal
binary (Apple Silicon `arm64` + Intel `x86_64`, macOS 11 or later). It plans and
simulates; it does not switch monitors, keyboards or mice, and `dualdesk apply`
always exits 2. There is no graphical app yet: `DualDesk.app` inside the image
is a small shell that says so and can run the installer. It has no icon.

### Volume contents

| File | Purpose |
|---|---|
| `dualdesk` | universal CLI (ad-hoc signature unless built with `--codesign`) |
| `install.sh` | copies `dualdesk` to `/usr/local/bin` if you can write there, else `~/.local/bin`; no sudo. Flags: `--prefix DIR`, `--dry-run`, `--keep-quarantine`, `--uninstall` |
| `SHA256SUMS` | hash of `dualdesk`; `install.sh` refuses a copy that does not match |
| `DualDesk.app` | dialog only: "Install CLI", "Open README", "Close" |
| `README.txt`, `LICENSE.txt` | short guide and MIT license |

Output names: `DualDesk-KVM-<version>-macos-universal.dmg` and
`DualDesk-KVM-<version>-macos-universal.dmg.sha256` (`<sha256>  <file>`, the
format `shasum -a 256 -c` reads). In CI and releases `<version>` is the SemVer
version from `rust/Cargo.toml` (checked by `dualdesk-release version check`,
see [docs/ci.md](ci.md#versioning)). A local `build-dmg.sh` run without
`--version` or `DUALDESK_VERSION` reads the same `rust/Cargo.toml` version.

### Route 1: GitHub Actions (official)

`.github/workflows/release-macos.yml` runs on `macos-latest` for pull requests
that touch `scripts/macos/**` or the workflow itself, by
hand (`workflow_dispatch`), and inside `release.yml` (`workflow_call`):

1. `cargo test --workspace --locked`;
2. `scripts/macos/build-dmg.sh` (two `cargo build --release` runs, `lipo`,
   smoke test, `hdiutil create -format UDZO`);
3. checks the image: `shasum -c`, `file`, `hdiutil imageinfo`, `hdiutil verify`,
   mount read-only, `lipo -archs`, `vtool` minimum OS, `codesign --verify`,
   `spctl` (rejection expected while unsigned), runs the CLI, installs it into a
   temp prefix and uninstalls;
4. uploads the `.dmg` and `.sha256` as the artifact
   `dualdesk-macos-dmg-<commit>` (kept 14 days).

First run (48677114307, macOS 26.7.2 arm64, rustc 1.100.1): all tests green,
`Format: UDZO`, `hdiutil verify` VALID, HFS+ volume mounted, both slices
`minos 11.0`, ad-hoc signatures valid, `spctl` rejected (expected), the
`x86_64` slice ran under Rosetta, install/uninstall ok, 1 809 495 bytes.

This workflow never creates or edits a GitHub release. Only `release.yml`,
started by a tag `v<version>` that matches the `rust/Cargo.toml`
version, attaches the `.dmg` to a **draft** release; publishing is a
manual step (see [docs/ci.md](ci.md#cutting-a-release)). Download an artifact
with:

```sh
gh run download <run-id> -R lomartins/dualdesk-kvm -n dualdesk-macos-dmg-<commit>
shasum -a 256 -c DualDesk-KVM-*-macos-universal.dmg.sha256
```

### Route 2: on a Mac, step by step

```sh
xcode-select --install                 # Command Line Tools: lipo, codesign, hdiutil
curl https://sh.rustup.rs -sSf | sh    # or an existing rustup
rustup target add aarch64-apple-darwin x86_64-apple-darwin
git clone https://github.com/lomartins/dualdesk-kvm.git && cd dualdesk-kvm
(cd rust && cargo test --workspace --locked)
./scripts/macos/build-dmg.sh           # -> dist/macos/DualDesk-KVM-<v>-macos-universal.dmg
shasum -a 256 -c dist/macos/*.dmg.sha256
hdiutil imageinfo dist/macos/*.dmg | head
```

Options: `--out DIR`, `--version V`, `--no-app`, `--binary PATH` (skip cargo),
`--stage-only` (stop before `hdiutil`). `MACOSX_DEPLOYMENT_TARGET` defaults to
`11.0`.

**Signing (optional, off by default).** Nothing secret lives in the repo; the
script reads the environment:

```sh
export DUALDESK_CODESIGN_IDENTITY="Developer ID Application: Name (TEAMID)"
export DUALDESK_CODESIGN_KEYCHAIN=~/Library/Keychains/build.keychain-db   # optional
./scripts/macos/build-dmg.sh --codesign
```

`--codesign` signs the binary and the app with the hardened runtime and a
timestamp, then signs the `.dmg`. **Notarization** is documented but never
runs unless asked, and it requires `--codesign`:

```sh
xcrun notarytool store-credentials dualdesk-notary --apple-id … --team-id …  # once, interactive
export DUALDESK_NOTARY_PROFILE=dualdesk-notary
./scripts/macos/build-dmg.sh --codesign --notarize   # submit --wait, staple, validate
```

The CI workflow does not sign or notarize. Doing it in CI needs a Developer ID
certificate and an App Store Connect key stored as repository secrets; that is
not set up.

### Gatekeeper and unsigned builds

Until there is a Developer ID signature and notarization, macOS may refuse to
open `DualDesk.app` or run `dualdesk` from a downloaded image ("cannot be
opened" / "Apple could not verify"). Options, from narrowest to broadest:

- `install.sh` (default) verifies the SHA-256 and removes
  `com.apple.quarantine` from the installed copy only;
- by hand: `xattr -d com.apple.quarantine ~/.local/bin/dualdesk`;
- for the app: System Settings → Privacy & Security → Open Anyway, or
  `xattr -dr com.apple.quarantine /Applications/DualDesk.app`.

Only do this for files whose SHA-256 matches the `.sha256` published with the
release. Nothing here has been tested with real monitors, receivers or a
physical Mac desk; the CI runners have no such hardware.

### Homebrew cask

`dualdesk-release cask` generates `Casks/dualdesk.rb` (cask
`dualdesk`, SemVer version, sha256 of the release `.dmg`) and `release.yml`
attaches it to the draft release as `dualdesk.rb`, after installing it from a
throwaway local tap on a macOS runner. The tap `lomartins/homebrew-dualdesk`
does not exist yet; see [docs/ci.md](ci.md#homebrew-tap-not-created). Unsigned
casks are also subject to Gatekeeper.

