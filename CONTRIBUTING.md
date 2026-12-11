# Contributing

DualDesk KVM is a preview. Keep changes small, tested and honest about what has and has not run on real hardware.

## Rules

- **Everything in English**: code, comments, docs, commit messages, PR titles and PR descriptions. The only exception is user-facing UI strings of the product (for example widget tooltips), which stay in Brazilian Portuguese.
- **Conventional Commits** for every commit and PR title: `feat(cli): ...`, `fix(core): ...`, `docs: ...`, `ci: ...`, `chore(release): 0.1.0`.
- **No `Co-Authored-By` trailers** in commits or PR descriptions.
- **Rust + SwiftUI only.** The core, CLI and Linux code are Rust (`rust/`); the macOS app is SwiftUI (`macos/`). Build and release automation is Rust (`rust/crates/dualdesk-release`) and POSIX shell. Do not add Python or another interpreter.

## Before you open a PR

```sh
cd rust
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

Tests use fakes and fixtures. They must not open `/dev/hidraw*`, run DDC or change monitors, and `dualdesk apply` must keep exiting 2 with `"status":"blocked"`. The physical gates in [docs/hid-transport.md](docs/hid-transport.md) and [STATUS.md](STATUS.md) stay in force.

CI details, the release process and local reproduction are in [docs/ci.md](docs/ci.md). Every PR must pass the `ci-gate` check.
