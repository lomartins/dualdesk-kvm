# CI and release pipeline

Everything here is Rust, SwiftUI (macOS) and shell. No Python runs in CI, in
the release, or on a developer machine.

## Workflows

```
pull_request / push main / merge_group
        |
        v
  ci.yml ---------------------------------------------------------------+
   |- lint          actionlint (+shellcheck on run blocks), shellcheck, bash -n
   |- secrets       gitleaks git (full history) + gitleaks dir
   |- release-meta  dualdesk-release version check (rust/Cargo.toml, SemVer)
   |- rust          uses rust.yml (workflow_call)
   |                  build-test: ubuntu-latest, macos-latest (arm64), macos-15-intel
   |                              fmt --check, clippy -D warnings, test --locked,
   |                              release build, smoke, apply must stay blocked
   |                  msrv: 1.89.0 test --locked (ubuntu)
   +- ci-gate       needs all of the above, if: always()  <== the ONLY required check

pull_request touching scripts/macos or release-macos.yml
  release-macos.yml: macos-dmg (universal CLI .dmg + tarball, artifacts only)

tag v*  |  workflow_dispatch (dry_run=true by default)  |  push release-dry-run/** (always dry)
        |
        v
  release.yml
   meta ......... tag == rust/Cargo.toml version, prerelease flag
   gate ......... ci.yml/ci-gate green for this exact SHA (waits up to 40 min);
                  real release: SHA must be on main
   rust-linux ... x86_64 + aarch64 musl static binaries (native runners)
   macos ........ uses release-macos.yml: universal .dmg + tarball on macos-latest
   cask ......... Casks/dualdesk.rb + install test from a throwaway local tap
   assemble ..... exact asset list, SHA256SUMS, release notes  -> artifact
   attest ....... actions/attest-build-provenance   (skipped in dry run)
   publish ...... gh release create --draft          (skipped in dry run)
```

Permissions: every workflow defaults to `contents: read`. Only `attest`
gets `id-token: write` + `attestations: write`, only `publish` gets
`contents: write`, and `gate` gets `checks: read` + `actions: read`.
All actions are pinned to commit SHAs resolved from the release tag through
the GitHub API; `.github/dependabot.yml` updates actions and cargo weekly.
actionlint, shellcheck and gitleaks are pinned release downloads whose
SHA-256 is checked before use (versions and hashes live in `ci.yml`'s `env`).

### The release helper

`rust/crates/dualdesk-release` builds the `dualdesk-release` binary. The
local composite action `.github/actions/release-tool` installs the pinned
toolchain and builds it; workflows call it as `$REL`.

```sh
dualdesk-release version show|check|github-output [--tag TAG] [--root DIR]
dualdesk-release cask --version V --dmg FILE [--url URL] [--out FILE]
dualdesk-release ci-gate --repo OWNER/NAME --sha SHA40 [--timeout S] [--interval S]
```

Exit codes: 0 ok, 1 mismatch or not green, 2 usage error. `ci-gate` reads the
GitHub API through the `gh` CLI (needs `GH_TOKEN` or `GITHUB_TOKEN`), polls
while the latest `ci-gate` run is queued or in progress, and only counts
check runs created by the GitHub Actions app (id 15368) from
`.github/workflows/ci.yml`. A job named `ci-gate` in any other workflow is
ignored. Its tests are in `rust/crates/dualdesk-release/tests/release.rs` and
run with the rest of the workspace.

### Versioning

One version source: `[workspace.package] version` in `rust/Cargo.toml`
(SemVer). The release tag is `v` plus that version, for example
`v0.1.0-alpha.1` or `v0.1.0`. Accepted shapes are `X.Y.Z` and
`X.Y.Z-alpha.N`, `-beta.N`, `-rc.N`; anything else fails `version check`. A
version with a suffix is published as a GitHub prerelease.

### What each gate covers

| Gate | Catches | Does not catch |
|---|---|---|
| lint | broken workflow syntax/expressions, shell warnings, bash parse errors | logic errors in scripts |
| secrets | committed tokens/keys in any commit or file | secrets in issues, PR text, logs |
| release-meta | invalid version, tag/version drift | |
| rust | fmt, clippy, the workspace tests, MSRV, release build and CLI smoke on Linux, macOS arm64, macOS Intel | real HID++ devices |
| ci-gate | any dependent job failed, was cancelled, timed out or skipped | nothing on its own |
| release meta/gate | tag vs version mismatch, untested or red SHA, tag off main | |
| macos (release) | DMG builds, `hdiutil verify`, mounts, universal `lipo`, minos 11.0, install.sh round trip | Gatekeeper acceptance (not notarized) |

macOS capacity: one CI run uses 2 macOS jobs (rust arm64 and rust Intel) and a
release adds the .dmg job, under the 5 concurrent macOS jobs of a free
account. Standard runners are free for public repositories; larger runners
are not and are not used. Every job has `timeout-minutes`, so a job stuck in
the queue ends as cancelled and `ci-gate` turns red instead of hanging
forever. Re-run it.

## Reproduce locally

```sh
# lint tools: download the pinned releases from ci.yml's env (or use your package manager)
actionlint                                   # lint
git ls-files '*.sh' | xargs -n1 bash -n
git ls-files '*.sh' | xargs shellcheck --severity=warning
gitleaks git --redact . && gitleaks dir --redact .   # secrets (gitleaks 8.30.1)

cd rust                                      # rust (toolchain 1.94.1)
cargo run -q -p dualdesk-release -- version check
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked

cd .. && ./scripts/macos/build-dmg.sh        # macOS only, see docs/macos-dmg.md
```

## Cutting a release

1. Bump `[workspace.package] version` in `rust/Cargo.toml` (for example
   `0.1.0` or `0.2.0-beta.1`), then `cd rust && cargo update -w`.
   `cargo run -q -p dualdesk-release -- version check` must pass.
2. Merge through a PR; wait for `ci-gate` on main.
3. Optional rehearsal: Actions > release > Run workflow on `main` with
   `dry_run` checked, or push the commit to a `release-dry-run/<name>`
   branch (always a dry run; works before `release.yml` is on main). A dry
   run builds the macOS universal CLI `.dmg` and tarball plus the Linux
   binaries, uploads them as workflow artifacts, and creates no release and
   no attestation. Download the `release-dist-*` artifact and inspect it.
4. Tag the merge commit and push the tag:
   `git tag -a v0.2.0-beta.1 -m "DualDesk KVM 0.2.0-beta.1" <sha> && git push origin v0.2.0-beta.1`
5. `release.yml` builds, attests and creates a **draft** release, marked
   prerelease when the version has an `-alpha`, `-beta` or `-rc` suffix.
6. Review the draft (assets, SHA256SUMS, notes), test the .dmg on a Mac,
   then publish it by hand. Verify an asset with
   `gh attestation verify <file> --repo lomartins/dualdesk-kvm`.
7. Homebrew (after publishing): copy `dualdesk.rb` from the release into the
   tap, see below.

Re-running a release for the same tag updates the draft; a published release
is never modified.

### Apple signing and notarization (off by default)

Nothing is signed with a Developer ID today; binaries are ad-hoc signed. To
turn it on later, create repository secrets `APPLE_CERTIFICATE_P12_BASE64`,
`APPLE_CERTIFICATE_PASSWORD`, `APPLE_CODESIGN_IDENTITY` and, for notarization,
`APPLE_NOTARY_API_KEY_P8_BASE64`, `APPLE_NOTARY_API_KEY_ID`,
`APPLE_NOTARY_API_ISSUER_ID`; then set repository variables
`DUALDESK_MACOS_SIGN=true` and `DUALDESK_MACOS_NOTARIZE=true`. Never commit
any of these values.

## Homebrew tap (not created)

`dualdesk-release cask` writes `Casks/dualdesk.rb` with the release URL and
the sha256 of the .dmg; `release.yml` attaches it as `dualdesk.rb`. The tap
repository does not exist yet. If the owner decides to create it:

```
github.com/lomartins/homebrew-dualdesk
  Casks/dualdesk.rb      <- copied from the release asset dualdesk.rb
  README.md
```

```sh
brew tap lomartins/dualdesk
brew install --cask dualdesk
```

## Ruleset for main (prepared, not applied)

`.github/rulesets/main.json` requires a pull request, the `ci-gate` check
from GitHub Actions (integration id 15368, so no other app can satisfy it),
up-to-date branches, linear history (squash or rebase merges), and blocks
force pushes and deletion of the default branch. Approvals required: 0 (single
maintainer). Apply it, after review, with:

```sh
gh api --method POST repos/lomartins/dualdesk-kvm/rulesets --input .github/rulesets/main.json
```

Check with `gh api repos/lomartins/dualdesk-kvm/rulesets`. To change it later
use `--method PUT repos/lomartins/dualdesk-kvm/rulesets/<id>`.
