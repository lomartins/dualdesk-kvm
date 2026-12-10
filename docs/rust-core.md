# Núcleo Rust do DualDesk

Prévia. Sem hardware, sem Deskflow/KVM ao vivo, sem DDC, sem rede, sem sudo,
sem pairing, sem autostart. `hardware_confirmed` é sempre `false`.

## Equivalência com o Python

Os 50 cenários de referência foram portados 1:1 como testes Rust:

| Python | Rust |
|---|---|
| test_modes (1) + test_transaction (7) | `core/tests/transaction.rs` (9) |
| test_store (2) | `core/tests/store.rs` (3) |
| test_events (5) + gate de vídeo | `core/tests/events.rs` (7) |
| test_ddc (3) + test_quartz (1) | `core/tests/observe.rs` (4) |
| test_ssh (1) + test_wire_roundtrip (2) | `core/tests/wire.rs` (3) |
| test_cli (5) + test_rehearsal (1) + roundtrip (1) | `cli/tests/cli.rs` (7) |
| test_edge (17, borda 60533b1) | `core/tests/edge.rs` (17) |
| test_hypr (4, borda 60533b1) | `core/tests/hypr.rs` (4) |

`cli/tests/parity.rs` roda a CLI Python e a Rust com os mesmos comandos em
diretórios novos e exige JSON idêntico (15 comparações). Pula se não houver
`python3`.

## Borda

Só dispara vindo do interior: cursor que já começa (ou para) na faixa nunca
dispara; exige `dwell_ms` contínuo; intervalo entre amostras maior que
`max_gap_ms` (80) reinicia o dwell; depois do disparo fica travado até sair
`rearm_px` e passar `cooldown_ms` (3000). Perfil `full` desliga a borda. O
relógio é o `t_ms` das amostras (injetado).

## ChangeHost nativo (0x1814)

- Canal impresso 1..3 (config, Solaar na troca) ↔ host HID++ 0..2 no quadro.
- Índice da feature obtido via IRoot a cada conexão; nunca reaproveitado.
- fn1 não tem resposta: sucesso = quadro enviado (`status: requested`);
  `arrival` fica `unverified`. Queda do link (0x41 com 0x40) só vira
  `departure_observed`, nunca chegada.
- Ordem: mouse, depois teclado (`mouse_to_keyboard_ms` = 150).

## Gate de vídeo (falha fechada)

O KVM legado aplica DDC a cada chegada de teclado, então trocar o canal do
teclado pode mexer no vídeo. `VideoGate` = `unknown` (padrão) |
`concurrent-writer` | `no-concurrent-writer`. Só o último libera; os outros
devolvem `Blocked`, nenhum quadro é enviado e a CLI sai com 2
(`status: blocked-by-gate`). Ninguém detecta o escritor ainda: a casca precisa
provar e declarar.

## API JSON estável

- Estado (`status`, `simulate`, `rpc`): chaves `desk`, `hardware_confirmed`,
  `last`, `mode`, `revision`, `source`, `status` — iguais às do Python
  (`core/tests/api.rs` fixa as chaves).
- Eventos (`edge-replay`): `{"api": "dualdesk-events/v1", "events": [...],
  "frames_sent", "hardware", "hardware_confirmed"}`; tipos `edge-fire`,
  `change-host` (com `frame` e `receipt`), `blocked`, `inactive`.
- `Detector::snapshot()`: `dwell_since`, `edge`, `fired_at`, `last_t`, `state`
  (`wait-interior` | `ready` | `dwelling` | `latched`).

## Sem prova

- Nenhum quadro foi enviado a um receptor Bolt real; o MX Mechanical Mini e o
  MX Master 4 trocarem por 0x1814 sem Solaar não foi observado.
- Não há transporte hidraw; ele precisa de janela assistida aprovada.
- O gate de vídeo é declarado, não detectado.
- Sondas DDC/Quartz reais (`probe-input`, `probe-layout`) seguem só no Python;
  o Rust tem a lógica com executor injetado.
- IPC Hyprland testado só contra compositor falso.
