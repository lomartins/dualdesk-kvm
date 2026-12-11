# Guia: instalar o DualDesk KVM no Mac

[English](mac-guide.md) · [Instalar](install.pt-BR.md) · [Build no macOS](build-macos.pt-BR.md)

Prévia: o `dualdesk` planeja e simula. `apply` sai sempre com 2 e nada abre dispositivo. Instalar não mexe em monitor, teclado nem mouse. Este guia **não foi executado num Mac**; o passo 5 serve para você confirmar e reportar.

## 1. Pré-requisitos (uma vez)

```sh
xcode-select --install                      # compilador, linker, lipo
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source "$HOME/.cargo/env"
rustc --version                             # precisa ser 1.89 ou mais novo
```

## 2. Baixar e compilar

```sh
git clone https://github.com/lomartins/dualdesk-kvm.git
cd dualdesk-kvm/rust
cargo build --release
```

O binário fica em `rust/target/release/dualdesk` (arquitetura do seu Mac).

## 3. Instalar no PATH

```sh
mkdir -p ~/.local/bin
install -m 0755 target/release/dualdesk ~/.local/bin/dualdesk
echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.zshrc && source ~/.zshrc
command -v dualdesk
```

Se instalar o CLI Python também, confira qual roda (`command -v dualdesk`).

## 4. Conferir

```sh
dualdesk                  # plano split offline; JSON com "hardware_confirmed": false
dualdesk apply split; echo $?   # esperado: saída 2, "status":"blocked"
dualdesk handoff --dry-run examples/handoff-plan.json   # só imprime quadros; "opened": []
```

(rode o último de dentro de `rust/`.)

## 5. Testes no Mac (o que falta provar)

```sh
cd rust && cargo test
```

No Linux passam 142 testes, 0 falhas. No Mac o que importa é `tests/macos_pure.rs`, que nunca rodou fora da CI. Mande a linha `test result` de cada binário e qualquer falha.

## 6. Permissões do macOS

Hoje nada é pedido: o binário não abre dispositivos. Quando o transporte HID for exercitado no Mac (`IOHIDDeviceOpen`), espere pedido de **Monitoramento de Entrada** em Ajustes do Sistema, Privacidade e Segurança; se negado, o erro vem como `PermissionDenied`. Não validado.

## 7. Se o macOS bloquear o binário

Binário compilado por você localmente normalmente roda. Se vier de download (`.dmg` ou cópia por rede):

```sh
xattr -d com.apple.quarantine ~/.local/bin/dualdesk
```

## 8. Antes de qualquer janela física

Feche o Logi Options+ (`pgrep -l -i logioptionsplus` vazio) e siga o runbook em [hid-transport.md](hid-transport.md). Sempre com alguém na mesa; `--apply` continua bloqueado.

## Desinstalar

```sh
rm ~/.local/bin/dualdesk
```

## Alternativa: .dmg

Gere no próprio Mac com `scripts/macos/build-dmg.sh --out dist`; veja [macos-dmg.md](macos-dmg.md#português-brasil). Homebrew ainda não existe (a tap não foi criada).
