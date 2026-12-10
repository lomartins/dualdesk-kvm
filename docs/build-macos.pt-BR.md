# Build no macOS

[English](build-macos.md) · [Instalar](install.pt-BR.md) · [Notas do núcleo Rust](rust-core.md)

Isto compila o núcleo Rust (`rust/`, crates `dualdesk-core`, `dualdesk-hidpp`, `dualdesk-cli`) no binário `dualdesk`. É uma prévia: `apply` fica sempre bloqueado e nenhum hardware é aberto.

**Não executado no macOS.** Os comandos abaixo foram escritos no Linux. Só os passos do cargo rodaram lá (veja [Instalar](install.pt-BR.md)); tudo marcado como "não executado no macOS" está sem confirmação num Mac. Os crates usam `rustix` (process, fs, time), que suporta macOS, mas a autora nunca observou um build no macOS. O GitHub Actions testa a CLI Python em runners macOS, não o núcleo Rust.

## Pré-requisitos

1. Xcode Command Line Tools (compilador, linker e `lipo`; o `hdiutil` já vem com o macOS):
   ```sh
   xcode-select --install
   ```
2. Rust via rustup, versão **1.89 ou mais nova** (`rust-version = "1.89"`, edition 2021, em `rust/Cargo.toml`):
   ```sh
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   rustup update stable
   rustc --version
   ```
3. `python3` é opcional; o teste de paridade o usa e pula sem ele.

## Build

```sh
git clone https://github.com/lomartins/dualdesk-kvm.git
cd dualdesk-kvm
git switch feature/rust-core        # o núcleo Rust não está na main
cd rust
cargo build --release
```

O binário é `rust/target/release/dualdesk`, para a arquitetura do seu Mac. Teste:

```sh
./target/release/dualdesk             # plano offline
./target/release/dualdesk apply split # bloqueado, saída 2
```

## Testes

```sh
cd rust
cargo test
```

No Linux todos os binários de teste passaram. Não executado no macOS.

## Binário universal (arm64 + x86_64)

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
lipo -info target/universal/dualdesk   # esperado: x86_64 arm64
```

Saída: `rust/target/universal/dualdesk`. Os binários por alvo ficam em `rust/target/<triple>/release/dualdesk`. Não executado no macOS.

## Gerar um .dmg no macOS (alternativa)

Use se nenhum `.dmg` for publicado ou se o CI no Linux não conseguir gerar um. O `.dmg` depende de ferramentas do macOS, então gere num Mac.

O ponto de entrada previsto é `scripts/macos/build-dmg.sh`. Ele está sendo escrito à parte e **pode não existir no seu checkout ainda**; confira com `ls scripts/macos/build-dmg.sh` antes de depender dele:

```sh
scripts/macos/build-dmg.sh
```

Sem o script, um `.dmg` manual mínimo com o binário da CLI:

```sh
mkdir -p dist/dmg-root
cp rust/target/universal/dualdesk dist/dmg-root/
hdiutil create -volname "DualDesk" -srcfolder dist/dmg-root \
  -ov -format UDZO dist/DualDesk.dmg
shasum -a 256 dist/DualDesk.dmg
```

Com a ferramenta `create-dmg` (`brew install create-dmg`), para um layout de arrastar para Applications quando existir um `.app`:

```sh
create-dmg --volname "DualDesk" dist/DualDesk.dmg dist/DualDesk.app
```

Não executado no macOS. O resultado fica sem assinatura e vai acionar o Gatekeeper; veja [Gatekeeper](install.pt-BR.md#gatekeeper-e-notarização). Hoje não há `.app` neste repositório.
