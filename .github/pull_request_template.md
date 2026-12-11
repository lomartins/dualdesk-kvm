<!-- Everything in English: title, description, commits. Title follows Conventional Commits, for example `fix(core): reject stale generation`. -->

## What and why

<!-- What changes, and the reason. Link the issue if there is one. -->

## How it was verified

<!-- Exact commands and results, for example `cd rust && cargo test --workspace --locked` -> N passed. -->

## Checklist

- [ ] Code, comments, docs, commit messages and this PR are in English (user-facing UI strings of the product stay pt-BR)
- [ ] Commits follow Conventional Commits
- [ ] No `Co-Authored-By` trailers
- [ ] Rust or SwiftUI only: no Python or other interpreters added
- [ ] `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo test --workspace --locked` pass in `rust/`
- [ ] No hardware is opened by tests; `apply` still exits 2 with `"status":"blocked"`
- [ ] Docs updated when behavior or commands changed
