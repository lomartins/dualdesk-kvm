# CI and release pipeline

English first, [Português (Brasil)](#pt-br) below.

## Workflows

```
pull_request / push main / merge_group
        |
        v
  ci.yml ---------------------------------------------------------------+
   |- lint      actionlint (+shellcheck on run blocks), shellcheck, bash -n
   |- secrets   gitleaks git (full history) + gitleaks dir
   |- python    unittest + pip install + CLI smoke + version check
   |              ubuntu-latest: 3.10 3.11 3.12 3.13 3.14
   |              macos-latest:  3.10 3.14
   |- rust      uses rust.yml (workflow_call)
   |              build-test: ubuntu-latest, macos-latest (arm64), macos-15-intel
   |                          fmt --check, clippy -D warnings, test --locked,
   |                          release build, smoke, apply must stay blocked
   |              msrv: 1.89.0 test --locked (ubuntu)
   +- ci-gate   needs all of the above, if: always()  <== the ONLY required check

pull_request touching scripts/macos, scripts/linux or release-macos.yml
  release-macos.yml: macos-dmg (+ experimental Linux-built images, never shipped)

tag v*  |  workflow_dispatch (dry_run=true by default)  |  push release-dry-run/** (always dry)
        |
        v
  release.yml
   meta ......... tag == pyproject.toml == rust/Cargo.toml, prerelease flag
   gate ......... ci.yml/ci-gate green for this exact SHA (waits up to 40 min);
                  real release: SHA must be on main
   python-dist .. wheel + sdist, twine check --strict, wheel smoke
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
the GitHub API; `.github/dependabot.yml` updates actions, cargo and pip weekly.

### What each gate covers

| Gate | Catches | Does not catch |
|---|---|---|
| lint | broken workflow syntax/expressions, shell warnings, bash parse errors | logic errors in scripts |
| secrets | committed tokens/keys in any commit or file | secrets in issues, PR text, logs |
| python | regressions in `dualdesk/` on 3.10 to 3.14, Linux and macOS arm64; packaging; version drift | hardware behaviour (none is exercised) |
| rust | fmt, clippy, 88 tests, MSRV, release build and CLI smoke on Linux, macOS arm64, macOS Intel | real HID++ devices |
| ci-gate | any dependent job failed, was cancelled, timed out or skipped | nothing on its own |
| release meta/gate | tag vs versions mismatch, untested or red SHA, tag off main | |
| macos (release) | DMG builds, `hdiutil verify`, mounts, universal `lipo`, minos 11.0, install.sh round trip | Gatekeeper acceptance (not notarized) |

macOS capacity: one CI run uses 4 macOS jobs (python 3.10, 3.14, rust arm64,
rust Intel), under the 5 concurrent macOS jobs of a free account. Standard
runners are free for public repositories; larger runners are not and are not
used. Every job has `timeout-minutes`, so a job stuck in the queue ends as
cancelled and `ci-gate` turns red instead of hanging forever. Re-run it.

## Reproduce locally

```sh
# tools (no sudo), same pins as CI
uv venv ~/.cache/dualdesk-ci && uv pip install --python ~/.cache/dualdesk-ci/bin/python \
  --require-hashes -r .github/requirements/lint.txt
export PATH=~/.cache/dualdesk-ci/bin:$PATH

actionlint                                   # lint
git ls-files '*.sh' | xargs -n1 bash -n
git ls-files '*.sh' | xargs shellcheck --severity=warning
gitleaks git --redact . && gitleaks dir --redact .   # secrets (gitleaks 8.30.1)

python3 -m unittest discover -s tests -v     # python
python3 scripts/release/version.py check

cd rust                                      # rust (toolchain 1.94.1)
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked

./scripts/macos/build-dmg.sh                 # macOS only, see docs/macos-dmg.md
```

## Cutting a release

1. Bump the version in **both** `pyproject.toml` (PEP 440, `0.2.0b1`) and
   `rust/Cargo.toml` `[workspace.package]` (SemVer, `0.2.0-beta.1`), then
   `cd rust && cargo update -w`. `python3 scripts/release/version.py check`
   must pass. Mapping: `aN` = `-alpha.N`, `bN` = `-beta.N`, `rcN` = `-rc.N`.
2. Merge through a PR; wait for `ci-gate` on main.
3. Optional rehearsal: Actions > release > Run workflow on `main` with
   `dry_run` checked, or push the commit to a `release-dry-run/<name>`
   branch (always a dry run; works before `release.yml` is on main).
   Download the `release-dist-*` artifact and inspect it.
4. Tag the merge commit and push the tag:
   `git tag -a v0.2.0b1 -m "DualDesk KVM 0.2.0b1" <sha> && git push origin v0.2.0b1`
5. `release.yml` builds, attests and creates a **draft** release, marked
   prerelease when the version has `a`, `b` or `rc`.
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

`scripts/release/make-cask.py` writes `Casks/dualdesk.rb` with the release
URL and the sha256 of the .dmg; `release.yml` attaches it as `dualdesk.rb`.
The tap repository does not exist yet. If Luisa decides to create it:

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

---

<a id="pt-br"></a>

# Pipeline de CI e release (pt-BR)

## Workflows

O diagrama acima vale igual. Resumo:

- `ci.yml` roda em PR, push na main e merge queue. Jobs: `lint`
  (actionlint, shellcheck, `bash -n`), `secrets` (gitleaks no histórico
  inteiro e na árvore), `python` (unittest 3.10 a 3.14 no Ubuntu, 3.10 e 3.14
  no macOS arm64), `rust` (chama `rust.yml`: fmt, clippy `-D warnings`,
  `cargo test --locked`, build release e fumaça no Ubuntu, macOS arm64 e
  macOS Intel, mais MSRV 1.89). O job `ci-gate` depende de todos, roda com
  `if: always()` e falha se algum falhou, foi cancelado, estourou o tempo ou
  foi pulado. É o **único** check obrigatório.
- `release.yml` roda em tag `v*`, manualmente (`dry_run=true` por padrão) ou
  em push para `release-dry-run/**` (sempre dry run).
  Confere tag = `pyproject.toml` = `rust/Cargo.toml`, exige `ci-gate` verde
  para o mesmo SHA (espera até 40 min), constrói wheel e sdist, binários
  Linux musl (x86_64 e aarch64), o .dmg universal (chamando
  `release-macos.yml`), gera o cask, `SHA256SUMS` e notas. Fora do dry run,
  gera attestations de proveniência e cria o release **em rascunho**,
  marcado como prerelease quando a versão tem `a`, `b` ou `rc`.
- `release-macos.yml` também roda sozinho em PR que mexe no empacotamento,
  com as imagens experimentais feitas no Linux (nunca vão para release).

Permissões mínimas: tudo `contents: read`; só `attest` recebe
`id-token: write` e `attestations: write`; só `publish` recebe
`contents: write`. Actions pinadas por SHA; Dependabot semanal para
github-actions, cargo e pip.

Capacidade macOS: cada run usa 4 jobs macOS (limite gratuito: 5 simultâneos).
Runners padrão são gratuitos em repositório público; larger runners não são
usados. Todo job tem `timeout-minutes`: se ficar preso na fila, vira
cancelado e o `ci-gate` fica vermelho. Basta rodar de novo.

## Reproduzir localmente

Os mesmos comandos da seção em inglês: `actionlint`, `shellcheck
--severity=warning`, `bash -n`, `gitleaks git` e `gitleaks dir`,
`python3 -m unittest discover -s tests -v`,
`python3 scripts/release/version.py check` e, em `rust/`, `cargo fmt --all --
--check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`,
`cargo test --workspace --locked`. O .dmg só sai num Mac
(`scripts/macos/build-dmg.sh`, ver `docs/macos-dmg.md`).

## Como cortar um release

1. Subir a versão em `pyproject.toml` (PEP 440, ex. `0.2.0b1`) **e** em
   `rust/Cargo.toml` `[workspace.package]` (SemVer, ex. `0.2.0-beta.1`), rodar
   `cd rust && cargo update -w` e conferir com
   `python3 scripts/release/version.py check`.
2. Fazer merge por PR e esperar o `ci-gate` verde na main.
3. Ensaio opcional: Actions > release > Run workflow na `main`, com
   `dry_run` marcado, ou empurrar o commit para uma branch
   `release-dry-run/<nome>` (sempre dry run; funciona antes de o
   `release.yml` estar na main). Baixar o artifact `release-dist-*` e conferir.
4. Criar a tag anotada no commit do merge e empurrar:
   `git tag -a v0.2.0b1 -m "DualDesk KVM 0.2.0b1" <sha> && git push origin v0.2.0b1`.
5. O `release.yml` cria o release em rascunho.
6. Revisar o rascunho, testar o .dmg num Mac e publicar à mão. Verificar um
   arquivo com `gh attestation verify <arquivo> --repo lomartins/dualdesk-kvm`.
7. Homebrew: depois de publicar, copiar `dualdesk.rb` para a tap.

Rodar de novo para a mesma tag atualiza o rascunho; release publicado nunca é
alterado.

### Assinatura e notarização Apple (desligadas)

Hoje os binários têm só assinatura ad hoc. Para ligar no futuro: criar os
secrets `APPLE_CERTIFICATE_P12_BASE64`, `APPLE_CERTIFICATE_PASSWORD`,
`APPLE_CODESIGN_IDENTITY` (e, para notarizar, `APPLE_NOTARY_API_KEY_P8_BASE64`,
`APPLE_NOTARY_API_KEY_ID`, `APPLE_NOTARY_API_ISSUER_ID`) e as variáveis
`DUALDESK_MACOS_SIGN=true` e `DUALDESK_MACOS_NOTARIZE=true`. Nenhum desses
valores vai para o repositório.

## Tap do Homebrew (não criada)

O release traz `dualdesk.rb` (gerado por `scripts/release/make-cask.py`, com
URL do release e sha256 do .dmg). A Luisa decide se cria
`github.com/lomartins/homebrew-dualdesk` com `Casks/dualdesk.rb`. Depois:
`brew tap lomartins/dualdesk` e `brew install --cask dualdesk`.

## Ruleset da main (preparado, não aplicado)

`.github/rulesets/main.json` exige PR, o check `ci-gate` vindo do GitHub
Actions (integration id 15368), branch atualizada, histórico linear (merge
por squash ou rebase) e bloqueia force push e exclusão da branch padrão.
Aprovações exigidas: 0. Para aplicar, depois de revisar:

```sh
gh api --method POST repos/lomartins/dualdesk-kvm/rulesets --input .github/rulesets/main.json
```
