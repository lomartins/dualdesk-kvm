# Build no macOS

[English](build-macos.md) · [Instalar](install.pt-BR.md) · [Notas do núcleo Rust](rust-core.md)

Isto compila o núcleo Rust (`rust/`, crates `dualdesk-core`, `dualdesk-hidpp`, `dualdesk-cli`) no binário `dualdesk`. É uma prévia: `apply` fica sempre bloqueado e nenhum hardware é aberto.

**Não executado no macOS.** Os comandos abaixo foram escritos no Linux. Só os passos do cargo rodaram lá (veja [Instalar](install.pt-BR.md)); tudo marcado como "não executado no macOS" está sem confirmação num Mac. Os crates usam `rustix` (process, fs, time), que suporta macOS, mas a autora nunca observou um build no macOS. O GitHub Actions (`rust.yml`, chamado pelo `ci.yml`) compila e testa o workspace Rust em runners macOS arm64 e Intel, e o `release-macos.yml` gera o `.dmg` universal; ninguém rodou ainda num Mac de verdade.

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

No Linux todos os binários de teste passaram. No macOS só os runners da CI rodaram.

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

Use se nenhum `.dmg` for publicado. O `.dmg` depende de ferramentas do macOS (`lipo`, `hdiutil`), então gere num Mac. O script compila o binário universal sozinho:

```sh
scripts/macos/build-dmg.sh --out dist
```

Ele grava `dist/DualDesk-KVM-<versão>-macos-universal.dmg` e `dist/DualDesk-KVM-<versão>-macos-universal.dmg.sha256`, com assinatura ad-hoc e sem notarização. Conteúdo do volume, opções (`--codesign`, `--notarize`, `--version`) e a rota experimental pelo Linux estão em [docs/macos-dmg.md](macos-dmg.md#português-brasil). O resultado aciona o Gatekeeper; veja [Gatekeeper](install.pt-BR.md#gatekeeper-e-notarização).
