# Instalar o DualDesk KVM

[English](install.md) · [Build no macOS](build-macos.pt-BR.md) · [README](pt-BR.md)

O DualDesk KVM é uma **prévia**. Ele planeja e simula transições da mesa. O `apply` está sempre bloqueado (saída 2), nenhum hardware é aberto e nada aqui foi testado numa mesa física. Instalar não altera monitores, teclado nem mouse.

Hoje há duas coisas instaláveis:

| Componente | O que é | Situação |
|---|---|---|
| CLI Python `dualdesk` | Prévia v0.1.0a1, só simulação | Instalável pelo wheel do release ou de um checkout |
| Núcleo Rust `dualdesk` | Mesmos comandos em Rust (`rust/`, branch `feature/rust-core`) | Só a partir do código; sem artefato de release |

Os dois instalam um comando chamado `dualdesk`. Não deixe os dois no `PATH` sem conferir qual roda (`command -v dualdesk`).

## CLI Python (prévia v0.1.0a1)

Exige Python 3.10+. Baixe o wheel do [release v0.1.0a1](https://github.com/lomartins/dualdesk-kvm/releases/tag/v0.1.0a1) (arquivo `dualdesk_kvm-0.1.0a1-py3-none-any.whl`) e rode:

```sh
pipx install ./dualdesk_kvm-0.1.0a1-py3-none-any.whl
# ou, num ambiente virtual:
python3 -m venv .venv && .venv/bin/pip install ./dualdesk_kvm-0.1.0a1-py3-none-any.whl
```

Do checkout, em vez do wheel: `pipx install .`

Confira:

```sh
dualdesk                 # plano split offline; não escreve nada
dualdesk apply split     # sai com 2 e não faz nada
```

Desinstalar: `pipx uninstall dualdesk-kvm` (o ledger simulado fica no lugar).

Verificado no Linux: o wheel foi instalado com `pip install --no-index --no-deps` numa venv nova, o `dualdesk` imprimiu o plano com `"hardware_confirmed": false` e `dualdesk apply` sem modo saiu com 2. Não executado no macOS.

## Núcleo Rust no Linux

Exige Rust 1.89 ou mais novo (`rust-version` em `rust/Cargo.toml`, edition 2021). O núcleo usa `rustix`, então mira Unix.

```sh
cd rust
cargo build --release
./target/release/dualdesk               # plano split offline
./target/release/dualdesk apply split   # imprime status "blocked", saída 2
cargo test
```

O binário fica em `rust/target/release/dualdesk`. Copie para o `PATH` se quiser, por exemplo `install -m 0755 target/release/dualdesk ~/.local/bin/`.

Verificado no Linux (cargo 1.94.1, `--offline` com cache aquecido): o build release terminou, `apply split` saiu com 2 e `"status":"blocked"`, e o `cargo test` passou em todos os binários de teste (21 linhas "ok"). O teste de paridade também roda a CLI Python e pula sozinho sem `python3`.

## macOS

- A partir do código: veja [Build no macOS](build-macos.pt-BR.md).
- Homebrew e `.dmg`: abaixo. **Ainda não estão disponíveis.**

### Instalação via Homebrew (disponível quando a tap existir)

> **Condicional.** Esta seção descreve um plano. Só passa a valer quando a tap `lomartins/dualdesk` e a fórmula/cask forem publicadas. Hoje elas não constam como existentes e os comandos não foram executados.

```sh
brew tap lomartins/dualdesk
brew install --cask dualdesk    # app, quando a cask existir
brew install dualdesk           # fórmula de linha de comando, quando existir
```

### Instalação via .dmg (disponível quando o .dmg existir)

> **Condicional.** Só vale quando houver um `.dmg` anexado a um release. Hoje não existe.

1. Baixe o `.dmg` na página do release.
2. Abra e arraste o app para `/Applications`.
3. Se o macOS recusar abrir, veja Gatekeeper abaixo.

Se nenhum `.dmg` for publicado, gere o seu num Mac: [Gerar um .dmg no macOS](build-macos.pt-BR.md#gerar-um-dmg-no-macos-alternativa).

### Gatekeeper e notarização

Um app sem assinatura Developer ID e sem notarização fica em quarentena no Gatekeeper ao ser baixado. Se o `.dmg` sair sem assinatura, será preciso:

```sh
xattr -dr com.apple.quarantine /Applications/DualDesk.app
```

ou abrir Ajustes do Sistema, Privacidade e Segurança, e usar "Abrir Mesmo Assim" após o primeiro bloqueio. Faça isso só com arquivo de origem e checksum que você confia.

A notarização exige conta paga do Apple Developer Program. A dona do projeto ainda não decidiu se vai assinar e notarizar, então presuma sem assinatura.

### Permissões (não validadas)

Um build futuro para macOS que observe entrada ou fale com dispositivos Bluetooth provavelmente pedirá Monitoramento de Entrada (Input Monitoring), Acessibilidade (Accessibility) e Bluetooth. **Nada disso foi validado**: o código de hoje não abre dispositivos e não pede nada. Leia a lista como expectativa, não como descrição de comportamento.

## Checklist para atualizar quando o empacotamento sair

- [ ] Tap `lomartins/dualdesk` existe e `brew tap` funciona
- [ ] `brew install --cask dualdesk` testado num Mac; remover os avisos de "condicional"
- [ ] `brew install dualdesk` testado num Mac
- [ ] `.dmg` anexado a um release, com checksum
- [ ] Decisão de assinatura/notarização registrada; corrigir o texto do Gatekeeper
- [ ] `scripts/macos/build-dmg.sh` existe; conferir se a seção de alternativa bate com ele
- [ ] Seção de permissões conferida num build real para macOS
