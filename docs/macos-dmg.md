# macOS .dmg

[English](#english) · [Português (Brasil)](#português-brasil)

## English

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
| `README.txt`, `LICENSE.txt` | short guide (en + pt-BR) and MIT license |

Output names: `DualDesk-KVM-<version>-macos-universal.dmg` and
`DualDesk-KVM-<version>-macos-universal.dmg.sha256` (`<sha256>  <file>`, the
format `shasum -a 256 -c` reads). In CI and releases `<version>` is the PEP 440
version from `pyproject.toml` (`0.1.0a1` today, checked against `rust/Cargo.toml`
by `scripts/release/version.py`). A local `build-dmg.sh` run without
`--version` or `DUALDESK_VERSION` uses the SemVer from `rust/Cargo.toml`
(`0.1.0-alpha.1`).

### Route 1: GitHub Actions (official)

`.github/workflows/release-macos.yml` runs on `macos-latest` for pull requests
that touch `scripts/macos/**`, `scripts/linux/**` or the workflow itself, by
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
started by a tag `v<version>` that matches `pyproject.toml` and
`rust/Cargo.toml`, attaches the `.dmg` to a **draft** release; publishing is a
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
git switch feature/macos-dmg           # until it is merged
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

### Route 3: from Linux (experimental)

`scripts/linux/cross-dmg-experimental.sh` builds the same volume folder without
a Mac:

- **Binary:** `cargo zigbuild --target universal2-apple-darwin` (zig from the
  `ziglang` wheel, `cargo-zigbuild`). Works: a Mach-O universal file with
  `arm64` + `x86_64`, `minos 11.0`, and the linker's ad-hoc signature on the
  `arm64` slice (`LC_CODE_SIGNATURE`).
- **Image:** `xorriso -as mkisofs` (ISO 9660 + Rock Ridge, the layout Bitcoin
  Core used for its Linux-built images, or `--fs hfsplus` for an HFS+ hybrid),
  then `dmg` from [libdmg-hfsplus](https://github.com/fanquake/libdmg-hfsplus)
  (GPL-3, build tool only, pinned commit `1cc791e`) wraps it as UDZO. `file`
  reports `Apple DMG, version 4` and `7z l` lists the files.
- **Not available on Linux:** `hdiutil`, real HFS+/APFS formatting
  (`mkfs.hfsplus`, `genisoimage -hfs`, `dmg2img` were not installed here),
  `codesign` with a Developer ID, notarization.

Files are named `*-linux-experimental-rr.dmg` / `*-hfsplus.dmg` and are never
attached to a release. The jobs `linux-cross-experimental` and
`linux-cross-verify-on-macos` rebuild them on Ubuntu and let a macOS runner
judge them. First result (run 48677114307, macOS 26.7.2 arm64): both images
pass `hdiutil verify` (checksum VALID), mount read-only (`rr` as `cd9660`,
`hfsplus` as `hfs` with an Apple partition map), `SHA256SUMS` matches,
`lipo` shows `x86_64 arm64`, `codesign -dv` shows `Signature=adhoc`, and the
CLI runs and installs. But `hdiutil imageinfo` ends with `internal error` on
both, and `DualDesk.app` in them carries no bundle signature. So: usable for
testing, not a release artifact. The macOS route stays the official one.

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

`scripts/release/make-cask.py` generates `Casks/dualdesk.rb` (cask
`dualdesk`, PEP 440 version, sha256 of the release `.dmg`) and `release.yml`
attaches it to the draft release as `dualdesk.rb`, after installing it from a
throwaway local tap on a macOS runner. The tap `lomartins/homebrew-dualdesk`
does not exist yet; see [docs/ci.md](ci.md#homebrew-tap-not-created). Unsigned
casks are also subject to Gatekeeper.

---

## Português (Brasil)

O `.dmg` leva a prévia de linha de comando `dualdesk` (Rust) como um binário
universal (Apple Silicon `arm64` + Intel `x86_64`, macOS 11 ou mais novo). Ele
planeja e simula; não troca monitores, teclados nem mouses, e `dualdesk apply`
sempre sai com 2. Ainda não existe app gráfico: o `DualDesk.app` dentro da
imagem é uma casca pequena que diz isso e pode rodar o instalador. Não tem
ícone.

### Conteúdo do volume

| Arquivo | Para quê |
|---|---|
| `dualdesk` | CLI universal (assinatura ad-hoc, salvo build com `--codesign`) |
| `install.sh` | copia `dualdesk` para `/usr/local/bin` se você puder escrever lá, senão `~/.local/bin`; sem sudo. Opções: `--prefix DIR`, `--dry-run`, `--keep-quarantine`, `--uninstall` |
| `SHA256SUMS` | hash do `dualdesk`; o `install.sh` recusa cópia que não bate |
| `DualDesk.app` | só um diálogo: "Install CLI", "Open README", "Close" |
| `README.txt`, `LICENSE.txt` | guia curto (en + pt-BR) e licença MIT |

Nomes de saída: `DualDesk-KVM-<versão>-macos-universal.dmg` e
`DualDesk-KVM-<versão>-macos-universal.dmg.sha256` (`<sha256>  <arquivo>`, o
formato que `shasum -a 256 -c` lê). Na CI e nos releases a versão é a PEP 440
do `pyproject.toml` (`0.1.0a1` hoje, conferida contra o `rust/Cargo.toml` por
`scripts/release/version.py`). Um `build-dmg.sh` local sem `--version` nem
`DUALDESK_VERSION` usa o SemVer do `rust/Cargo.toml` (`0.1.0-alpha.1`).

### Rota 1: GitHub Actions (oficial)

`.github/workflows/release-macos.yml` roda em `macos-latest` em pull requests
que mexem em `scripts/macos/**`, `scripts/linux/**` ou no próprio workflow,
manualmente (`workflow_dispatch`) e dentro do `release.yml` (`workflow_call`):

1. `cargo test --workspace --locked`;
2. `scripts/macos/build-dmg.sh` (dois `cargo build --release`, `lipo`, teste
   de fumaça, `hdiutil create -format UDZO`);
3. confere a imagem: `shasum -c`, `file`, `hdiutil imageinfo`,
   `hdiutil verify`, montagem só leitura, `lipo -archs`, macOS mínimo via
   `vtool`, `codesign --verify`, `spctl` (rejeição esperada sem assinatura),
   roda a CLI, instala num prefixo temporário e desinstala;
4. sobe `.dmg` e `.sha256` como artifact `dualdesk-macos-dmg-<commit>`
   (guardado 14 dias).

Primeira execução (48677114307, macOS 26.7.2 arm64, rustc 1.100.1): testes
todos verdes, `Format: UDZO`, `hdiutil verify` VALID, volume HFS+ montado, as
duas fatias com `minos 11.0`, assinaturas ad-hoc válidas, `spctl` rejeitou
(esperado), a fatia `x86_64` rodou no Rosetta, instalar/desinstalar ok,
1 809 495 bytes.

Este workflow nunca cria nem edita release do GitHub. Só o `release.yml`,
disparado por uma tag `v<versão>` igual à do `pyproject.toml` e do
`rust/Cargo.toml`, anexa o `.dmg` a um release em **rascunho**; publicar é
passo manual (veja [docs/ci.md](ci.md#pt-br)). Para baixar um artifact:

```sh
gh run download <run-id> -R lomartins/dualdesk-kvm -n dualdesk-macos-dmg-<commit>
shasum -a 256 -c DualDesk-KVM-*-macos-universal.dmg.sha256
```

### Rota 2: num Mac, passo a passo

```sh
xcode-select --install                 # Command Line Tools: lipo, codesign, hdiutil
curl https://sh.rustup.rs -sSf | sh    # ou um rustup que já exista
rustup target add aarch64-apple-darwin x86_64-apple-darwin
git clone https://github.com/lomartins/dualdesk-kvm.git && cd dualdesk-kvm
git switch feature/macos-dmg           # enquanto não houver merge
(cd rust && cargo test --workspace --locked)
./scripts/macos/build-dmg.sh           # -> dist/macos/DualDesk-KVM-<v>-macos-universal.dmg
shasum -a 256 -c dist/macos/*.dmg.sha256
hdiutil imageinfo dist/macos/*.dmg | head
```

Opções: `--out DIR`, `--version V`, `--no-app`, `--binary CAMINHO` (pula o
cargo), `--stage-only` (para antes do `hdiutil`). `MACOSX_DEPLOYMENT_TARGET`
padrão `11.0`.

**Assinatura (opcional, desligada).** Nada secreto fica no repositório; o
script lê variáveis de ambiente:

```sh
export DUALDESK_CODESIGN_IDENTITY="Developer ID Application: Nome (TEAMID)"
export DUALDESK_CODESIGN_KEYCHAIN=~/Library/Keychains/build.keychain-db   # opcional
./scripts/macos/build-dmg.sh --codesign
```

`--codesign` assina binário e app com hardened runtime e timestamp e depois
assina o `.dmg`. A **notarização** está documentada mas só roda quando pedida,
e exige `--codesign`:

```sh
xcrun notarytool store-credentials dualdesk-notary --apple-id … --team-id …  # uma vez, interativo
export DUALDESK_NOTARY_PROFILE=dualdesk-notary
./scripts/macos/build-dmg.sh --codesign --notarize   # submit --wait, staple, validate
```

O workflow de CI não assina nem notariza. Para isso seria preciso um
certificado Developer ID e uma chave do App Store Connect como secrets do
repositório; nada disso está configurado.

### Rota 3: a partir do Linux (experimental)

`scripts/linux/cross-dmg-experimental.sh` monta a mesma pasta de volume sem Mac:

- **Binário:** `cargo zigbuild --target universal2-apple-darwin` (zig do wheel
  `ziglang`, `cargo-zigbuild`). Funciona: Mach-O universal com `arm64` +
  `x86_64`, `minos 11.0` e assinatura ad-hoc do linker na fatia `arm64`
  (`LC_CODE_SIGNATURE`).
- **Imagem:** `xorriso -as mkisofs` (ISO 9660 + Rock Ridge, o layout que o
  Bitcoin Core usava nas imagens feitas no Linux, ou `--fs hfsplus` para um
  híbrido HFS+), e o `dmg` do
  [libdmg-hfsplus](https://github.com/fanquake/libdmg-hfsplus) (GPL-3, só
  ferramenta de build, commit fixo `1cc791e`) embrulha em UDZO. O `file`
  mostra `Apple DMG, version 4` e o `7z l` lista os arquivos.
- **Sem equivalente no Linux:** `hdiutil`, formatação HFS+/APFS de verdade
  (`mkfs.hfsplus`, `genisoimage -hfs`, `dmg2img` não estavam instalados aqui),
  `codesign` com Developer ID, notarização.

Os arquivos se chamam `*-linux-experimental-rr.dmg` / `*-hfsplus.dmg` e nunca
vão para release. Os jobs `linux-cross-experimental` e
`linux-cross-verify-on-macos` refazem a imagem no Ubuntu e deixam um runner
macOS julgar. Primeiro resultado (run 48677114307, macOS 26.7.2 arm64): as
duas imagens passam no `hdiutil verify` (checksum VALID), montam só leitura
(`rr` como `cd9660`, `hfsplus` como `hfs` com mapa de partição Apple), o
`SHA256SUMS` bate, `lipo` mostra `x86_64 arm64`, `codesign -dv` mostra
`Signature=adhoc` e a CLI roda e instala. Mas o `hdiutil imageinfo` termina
com `internal error` nas duas, e o `DualDesk.app` delas não tem assinatura de
bundle. Ou seja: serve para teste, não como artifact de release. A rota macOS
continua sendo a oficial.

### Gatekeeper e builds sem assinatura

Enquanto não houver assinatura Developer ID e notarização, o macOS pode
recusar abrir o `DualDesk.app` ou rodar o `dualdesk` vindo de imagem baixada
("não pode ser aberto" / "a Apple não pôde verificar"). Opções, da mais
estreita para a mais ampla:

- `install.sh` (padrão) confere o SHA-256 e tira `com.apple.quarantine` só da
  cópia instalada;
- à mão: `xattr -d com.apple.quarantine ~/.local/bin/dualdesk`;
- para o app: Ajustes do Sistema → Privacidade e Segurança → Abrir Mesmo
  Assim, ou `xattr -dr com.apple.quarantine /Applications/DualDesk.app`.

Faça isso só com arquivos cujo SHA-256 bate com o `.sha256` publicado no
release. Nada aqui foi testado com monitores, receptores ou uma mesa física
com Mac; os runners de CI não têm esse hardware.

### Cask do Homebrew

O `scripts/release/make-cask.py` gera o `Casks/dualdesk.rb` (cask `dualdesk`,
versão PEP 440, sha256 do `.dmg` do release) e o `release.yml` anexa o arquivo
ao release em rascunho como `dualdesk.rb`, depois de instalá-lo a partir de um
tap local descartável num runner macOS. O tap `lomartins/homebrew-dualdesk`
ainda não existe; veja [docs/ci.md](ci.md#pt-br). Casks sem assinatura também
passam pelo Gatekeeper.
