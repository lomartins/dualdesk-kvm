# DualDesk KVM: núcleo Rust (prévia)

Workspace Cargo que porta a prévia Python (`../dualdesk`) e a borda da branch
`feature/borda-solaar` (commit 60533b1) para Rust, com troca de host HID++
nativa (ChangeHost 0x1814) **sem Solaar**. Só `dualdesk-transport` conhece nós de
dispositivo, e nenhum teste nem comando desta prévia abre um (`--apply` bloqueado).

| crate | conteúdo |
|---|---|
| `dualdesk-core` | perfis split/all-linux/all-mac com falha fechada, ledger com lock e pending marker, mapa de canais teclado/mouse, gate de vídeo, detector de borda (dwell/gap/latch/rearm, relógio injetado), IPC Hyprland só leitura, observação DDC/Quartz com executor injetado, wire SSH |
| `dualdesk-hidpp` | codec puro de quadros curto/longo, IRoot, 0x1814 fn0/fn1, erros HID++ 1.0/2.0, eventos; `Transport` trait com fake em memória. Sem `/dev`, sem `std::fs`, sem `unsafe` (teste de varredura) |
| `dualdesk-transport` | transporte real do `hidpp::Transport`: Linux `/dev/hidraw` (descoberta só por sysfs; abrir só caminho aprovado, Logitech, HID++; não bloqueante, `flock` exclusivo, prazos) e macOS IOHIDManager (`cfg(target_os = "macos")`, FFI manual, nunca executado). Provado só em bancada simulada: sysfs falso, arquivos temporários, pty, socketpair |
| `dualdesk-cli` | binário `dualdesk`: `plan`, `simulate`, `status`, `doctor`, `apply` (sempre bloqueado), `rpc`, `rehearse-failure`, `edge-replay`, `handoff --dry-run` (`--apply` bloqueado, exit 2), `hid-list` |

```sh
cargo test --offline --workspace
cargo clippy --offline --workspace --all-targets -- -D warnings
cargo fmt --all --check
CARGO_TARGET_DIR=target/macos-check RUSTFLAGS="--cfg dualdesk_macos_check" cargo clippy --offline -p dualdesk-transport --all-targets -- -D warnings
cargo run -q -p dualdesk-cli -- handoff --dry-run examples/handoff-plan.json
cargo run -q -p dualdesk-cli -- --state-dir /tmp/dd edge-replay examples/edge-replay.json --video-gate no-concurrent-writer
```

Detalhes, contrato JSON e o que ainda não tem prova: `../docs/rust-core.md`.
Transporte HID e runbook da janela física: `../docs/hid-transport.md`.
Histórico RED/GREEN: `TDD-LOG.md`.
