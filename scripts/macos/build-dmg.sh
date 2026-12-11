#!/usr/bin/env bash
# Build a universal (arm64 + x86_64) DualDesk KVM CLI preview and pack it into
# a compressed .dmg (UDZO) plus a .sha256 file.
#
# Runs on macOS with Xcode Command Line Tools and rustup. Written for the
# bash 3.2 that ships with macOS (no associative arrays, no mapfile).
#
#   ./scripts/macos/build-dmg.sh                    # unsigned (ad-hoc) image
#   ./scripts/macos/build-dmg.sh --codesign         # Developer ID, needs env
#   ./scripts/macos/build-dmg.sh --codesign --notarize
#   ./scripts/macos/build-dmg.sh --binary PATH --stage-only   # any OS, no hdiutil
#
# Signing is opt-in and reads everything from the environment; no identity,
# password or key lives in this repository:
#   DUALDESK_CODESIGN_IDENTITY   e.g. "Developer ID Application: Name (TEAMID)"
#   DUALDESK_CODESIGN_KEYCHAIN   optional keychain path passed to codesign
#   DUALDESK_NOTARY_PROFILE      keychain profile created with
#                                `xcrun notarytool store-credentials`
#
# Other knobs:
#   DUALDESK_VERSION             overrides the version from rust/Cargo.toml
#   MACOSX_DEPLOYMENT_TARGET     minimum macOS, default 11.0

set -euo pipefail

usage() {
  sed -n '2,26p' "$0" | sed 's/^# \{0,1\}//'
  cat <<'EOF'

Options:
  --out DIR        output directory (default: dist/macos)
  --version V      version string used in file and volume names
  --binary PATH    skip cargo and lipo; use this universal Mach-O binary
  --stage-only     stop after building the volume folder (works on Linux)
  --no-app         do not add the informational DualDesk.app shell
  --codesign       sign binary, app and image with DUALDESK_CODESIGN_IDENTITY
  --notarize       submit to Apple notary service and staple (needs --codesign)
  -h, --help       show this help
EOF
}

die() { printf 'build-dmg: error: %s\n' "$*" >&2; exit 1; }
log() { printf 'build-dmg: %s\n' "$*" >&2; }

SCRIPT_DIR=$(cd "$(dirname "$0")" && pwd)
REPO_ROOT=$(cd "$SCRIPT_DIR/../.." && pwd)
RUST_DIR="$REPO_ROOT/rust"

OUT_DIR="$REPO_ROOT/dist/macos"
VERSION="${DUALDESK_VERSION:-}"
BINARY=""
STAGE_ONLY=0
WITH_APP=1
CODESIGN=0
NOTARIZE=0

while [ $# -gt 0 ]; do
  case "$1" in
    --out) [ $# -ge 2 ] || die "--out needs a value"; OUT_DIR=$2; shift 2 ;;
    --version) [ $# -ge 2 ] || die "--version needs a value"; VERSION=$2; shift 2 ;;
    --binary) [ $# -ge 2 ] || die "--binary needs a value"; BINARY=$2; shift 2 ;;
    --stage-only) STAGE_ONLY=1; shift ;;
    --no-app) WITH_APP=0; shift ;;
    --codesign) CODESIGN=1; shift ;;
    --notarize) NOTARIZE=1; shift ;;
    -h|--help) usage; exit 0 ;;
    *) die "unknown option: $1 (see --help)" ;;
  esac
done

if [ -z "$VERSION" ]; then
  VERSION=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version *= *"\(.*\)"/\1/p' "$RUST_DIR/Cargo.toml" | head -n 1)
fi
[ -n "$VERSION" ] || die "could not read version from rust/Cargo.toml"
case "$VERSION" in
  *[!A-Za-z0-9._+-]*) die "version has unsupported characters: $VERSION" ;;
esac

export MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-11.0}"
TARGETS="aarch64-apple-darwin x86_64-apple-darwin"
NAME="DualDesk-KVM-${VERSION}-macos-universal"
VOLNAME="DualDesk KVM ${VERSION}"
WORK_DIR="$OUT_DIR/work"
STAGE="$WORK_DIR/$NAME"
DMG="$OUT_DIR/$NAME.dmg"
IS_DARWIN=0
[ "$(uname -s)" = "Darwin" ] && IS_DARWIN=1

if [ "$NOTARIZE" = 1 ] && [ "$CODESIGN" = 0 ]; then
  die "--notarize requires --codesign (Apple rejects unsigned or ad-hoc code)"
fi
if [ "$CODESIGN" = 1 ]; then
  [ -n "${DUALDESK_CODESIGN_IDENTITY:-}" ] || die "--codesign needs DUALDESK_CODESIGN_IDENTITY"
fi
if [ "$NOTARIZE" = 1 ]; then
  [ -n "${DUALDESK_NOTARY_PROFILE:-}" ] || die "--notarize needs DUALDESK_NOTARY_PROFILE"
fi
if [ "$STAGE_ONLY" = 0 ] && [ "$IS_DARWIN" = 0 ]; then
  die "hdiutil only exists on macOS; use --stage-only here (see docs/macos-dmg.md)"
fi
if [ -z "$BINARY" ] && [ "$IS_DARWIN" = 0 ]; then
  die "building Mach-O needs macOS; on other systems pass --binary (see docs/macos-dmg.md)"
fi

need() { command -v "$1" >/dev/null 2>&1 || die "missing tool: $1 ($2)"; }

sha256_of() {
  if command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$1" | awk '{print $1}'
  else
    sha256sum "$1" | awk '{print $1}'
  fi
}

# ---------------------------------------------------------------- build ----
build_universal() {
  need cargo "install rustup from https://rustup.rs"
  need rustup "install rustup from https://rustup.rs"
  need lipo "run: xcode-select --install"
  need xcrun "run: xcode-select --install"
  local installed t
  installed=$(rustup target list --installed)
  for t in $TARGETS; do
    printf '%s\n' "$installed" | grep -qx "$t" || die "missing Rust target $t; run: rustup target add $t"
  done
  for t in $TARGETS; do
    log "cargo build --release --locked --target $t (macOS >= $MACOSX_DEPLOYMENT_TARGET)"
    (cd "$RUST_DIR" && cargo build --release --locked -p dualdesk-cli --target "$t")
  done
  local target_dir="${CARGO_TARGET_DIR:-$RUST_DIR/target}"
  BINARY="$WORK_DIR/dualdesk-universal"
  lipo -create \
    "$target_dir/aarch64-apple-darwin/release/dualdesk" \
    "$target_dir/x86_64-apple-darwin/release/dualdesk" \
    -output "$BINARY"
}

check_binary() {
  [ -f "$BINARY" ] || die "binary not found: $BINARY"
  local info=""
  if command -v lipo >/dev/null 2>&1; then
    info=$(lipo -archs "$BINARY")
  elif command -v llvm-lipo >/dev/null 2>&1; then
    info=$(llvm-lipo -archs "$BINARY")
  fi
  if [ -n "$info" ]; then
    log "architectures: $info"
    case " $info " in *" arm64 "*) ;; *) die "arm64 slice missing" ;; esac
    case " $info " in *" x86_64 "*) ;; *) die "x86_64 slice missing" ;; esac
  else
    log "warning: no lipo/llvm-lipo, architecture check skipped"
  fi
}

smoke_binary() {
  # Only on macOS: run the native slice with a throwaway state dir.
  [ "$IS_DARWIN" = 1 ] || return 0
  local tmp rc
  tmp=$(mktemp -d)
  "$BINARY" doctor >/dev/null || die "smoke: dualdesk doctor failed"
  "$BINARY" plan all-mac >/dev/null || die "smoke: dualdesk plan failed"
  "$BINARY" --state-dir "$tmp/state" simulate split >/dev/null || die "smoke: simulate failed"
  rc=0
  "$BINARY" --state-dir "$tmp/state" apply all-mac >/dev/null 2>&1 || rc=$?
  [ "$rc" = 2 ] || die "smoke: apply must stay blocked (exit 2), got $rc"
  rm -rf "$tmp"
  log "smoke ok (doctor, plan, simulate; apply blocked with exit 2)"
}

# ---------------------------------------------------------------- stage ----
write_readme() {
  cat >"$STAGE/README.txt" <<EOF
DualDesk KVM ${VERSION} for macOS (command line preview)

What this is
  A universal (Apple Silicon + Intel) build of the \`dualdesk\` command line
  tool. It plans and simulates how two external monitors and shared
  peripherals would move between Linux and macOS. It does not switch any
  hardware: \`dualdesk apply\` always exits 2 without acting.
  There is no graphical interface yet. DualDesk.app only explains this and
  can copy the CLI for you.

Install (no sudo)
  Open Terminal and run:
      /Volumes/"${VOLNAME}"/install.sh
  It copies \`dualdesk\` to /usr/local/bin when that folder is writable by
  you, otherwise to ~/.local/bin. Use --prefix DIR to choose, --dry-run to
  preview, --uninstall to remove.

Try it
      dualdesk doctor
      dualdesk plan all-mac
      dualdesk simulate split
      dualdesk status

Unsigned build
  Unless the release notes say otherwise, this image is not signed with a
  Developer ID nor notarized, so Gatekeeper may block it. install.sh checks
  the SHA-256 of the copy and then removes the quarantine flag from that one
  installed file only. To do it by hand:
      xattr -d com.apple.quarantine ~/.local/bin/dualdesk

Source, license and checks: https://github.com/lomartins/dualdesk-kvm (MIT)

----------------------------------------------------------------------------
DualDesk KVM ${VERSION} para macOS (prévia de linha de comando)

Binário universal (Apple Silicon + Intel) da CLI \`dualdesk\`. Planeja e
simula; não troca hardware (\`dualdesk apply\` sempre sai com 2). Ainda não há
interface gráfica: DualDesk.app só explica isso e pode instalar a CLI.
Instalação sem sudo: /Volumes/"${VOLNAME}"/install.sh
Build não assinada: o Gatekeeper pode bloquear; o install.sh confere o
SHA-256 e tira a quarentena só do arquivo instalado.
EOF
}

write_installer() {
  cat >"$STAGE/install.sh" <<'EOF'
#!/bin/bash
# DualDesk KVM CLI installer. No sudo, no network, no background service.
#   install.sh [--prefix DIR] [--dry-run] [--keep-quarantine] [--uninstall]
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
PREFIX=""
DRY=0
KEEP_Q=0
UNINSTALL=0
while [ $# -gt 0 ]; do
  case "$1" in
    --prefix) [ $# -ge 2 ] || { echo "--prefix needs a value" >&2; exit 1; }; PREFIX=$2; shift 2 ;;
    --dry-run) DRY=1; shift ;;
    --keep-quarantine) KEEP_Q=1; shift ;;
    --uninstall) UNINSTALL=1; shift ;;
    -h|--help) sed -n '2,3p' "$0"; exit 0 ;;
    *) echo "unknown option: $1" >&2; exit 1 ;;
  esac
done
if [ "$(id -u)" = 0 ]; then
  echo "Refusing to run as root; DualDesk installs per user without sudo." >&2
  exit 1
fi
if [ -z "$PREFIX" ]; then
  if [ -d /usr/local/bin ] && [ -w /usr/local/bin ]; then
    PREFIX=/usr/local/bin
  else
    PREFIX="$HOME/.local/bin"
  fi
fi
DEST="$PREFIX/dualdesk"
run() { echo "+ $*"; [ "$DRY" = 1 ] || "$@"; }

if [ "$UNINSTALL" = 1 ]; then
  if [ -e "$DEST" ]; then run rm -f "$DEST"; else echo "Nothing at $DEST"; fi
  echo "The DualDesk ledger (state directory) is left in place."
  exit 0
fi

SRC="$HERE/dualdesk"
[ -f "$SRC" ] || { echo "dualdesk binary not found next to install.sh" >&2; exit 1; }
EXPECTED=$(awk '$2 == "dualdesk" || $2 == "*dualdesk" {print $1}' "$HERE/SHA256SUMS" 2>/dev/null || true)
[ -n "$EXPECTED" ] || { echo "SHA256SUMS with an entry for dualdesk not found next to install.sh" >&2; exit 1; }

run mkdir -p "$PREFIX"
run cp "$SRC" "$DEST.tmp.$$"
if [ "$DRY" = 0 ]; then
  GOT=$(shasum -a 256 "$DEST.tmp.$$" | awk '{print $1}')
  if [ "$GOT" != "$EXPECTED" ]; then
    rm -f "$DEST.tmp.$$"
    echo "SHA-256 mismatch: got $GOT, expected $EXPECTED" >&2
    exit 1
  fi
  echo "SHA-256 $GOT (matches SHA256SUMS)"
fi
run chmod 0755 "$DEST.tmp.$$"
if [ "$KEEP_Q" = 0 ] && command -v xattr >/dev/null 2>&1; then
  echo "Removing com.apple.quarantine from the installed copy only (unsigned build)."
  if [ "$DRY" = 1 ]; then
    echo "+ xattr -d com.apple.quarantine $DEST.tmp.$$"
  else
    xattr -d com.apple.quarantine "$DEST.tmp.$$" 2>/dev/null || true
  fi
fi
run mv -f "$DEST.tmp.$$" "$DEST"
echo "Installed $DEST"
case ":$PATH:" in
  *":$PREFIX:"*) ;;
  *) echo "Add it to PATH, e.g.: echo 'export PATH=\"$PREFIX:\$PATH\"' >> ~/.zprofile" ;;
esac
if [ "$DRY" = 0 ] && "$DEST" doctor >/dev/null; then
  echo "dualdesk doctor ok (no device opened)"
fi
EOF
  chmod 0755 "$STAGE/install.sh"
}

write_app() {
  # A minimal, honest bundle: no UI framework, just a dialog that says this
  # is a CLI preview and can run the bundled installer. No icon yet.
  local app="$STAGE/DualDesk.app"
  mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
  cat >"$app/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key><string>en</string>
  <key>CFBundleExecutable</key><string>DualDesk</string>
  <key>CFBundleIdentifier</key><string>io.github.lomartins.dualdesk-kvm.cli-preview</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>CFBundleName</key><string>DualDesk</string>
  <key>CFBundleDisplayName</key><string>DualDesk (CLI preview)</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>${VERSION}</string>
  <key>CFBundleVersion</key><string>${VERSION}</string>
  <key>LSMinimumSystemVersion</key><string>${MACOSX_DEPLOYMENT_TARGET}</string>
  <key>NSHumanReadableCopyright</key><string>MIT License. Preview without hardware control.</string>
</dict>
</plist>
EOF
  cat >"$app/Contents/MacOS/DualDesk" <<EOF
#!/bin/bash
# DualDesk.app is an informational shell around the CLI. It has no GUI.
RES="\$(cd "\$(dirname "\$0")/../Resources" && pwd)"
MSG="DualDesk KVM ${VERSION} is a command line preview. There is no graphical interface yet and nothing here switches hardware (apply stays blocked).

Install the dualdesk command for your user (no sudo)?"
CHOICE=\$(/usr/bin/osascript -e 'on run argv' -e 'button returned of (display dialog (item 1 of argv) with title "DualDesk (CLI preview)" buttons {"Close", "Open README", "Install CLI"} default button "Install CLI")' -e 'end run' "\$MSG" 2>/dev/null) || exit 0
case "\$CHOICE" in
  "Install CLI")
    if OUT=\$("\$RES/install.sh" 2>&1); then
      /usr/bin/osascript -e 'on run argv' -e 'display dialog (item 1 of argv) with title "DualDesk" buttons {"OK"} default button "OK"' -e 'end run' "\$OUT" >/dev/null 2>&1
    else
      /usr/bin/osascript -e 'on run argv' -e 'display alert "DualDesk install failed" message (item 1 of argv)' -e 'end run' "\$OUT" >/dev/null 2>&1
    fi ;;
  "Open README") /usr/bin/open -e "\$RES/README.txt" ;;
esac
EOF
  chmod 0755 "$app/Contents/MacOS/DualDesk"
  cp "$STAGE/dualdesk" "$STAGE/install.sh" "$STAGE/README.txt" "$STAGE/SHA256SUMS" "$app/Contents/Resources/"
  printf 'APPL????' >"$app/Contents/PkgInfo"
}

stage_volume() {
  rm -rf "$STAGE"
  mkdir -p "$STAGE"
  cp "$BINARY" "$STAGE/dualdesk"
  chmod 0755 "$STAGE/dualdesk"
  if [ "$IS_DARWIN" = 1 ]; then
    if [ "$CODESIGN" = 1 ]; then
      sign "$STAGE/dualdesk" --options runtime
    else
      # Re-apply an ad-hoc signature after lipo; this is not a Developer ID.
      codesign --force --sign - "$STAGE/dualdesk"
    fi
  fi
  cp "$REPO_ROOT/LICENSE" "$STAGE/LICENSE.txt"
  write_readme
  write_installer
  (cd "$STAGE" && printf '%s  %s\n' "$(sha256_of dualdesk)" dualdesk >SHA256SUMS)
  if [ "$WITH_APP" = 1 ]; then
    write_app
    if [ "$IS_DARWIN" = 1 ]; then
      if [ "$CODESIGN" = 1 ]; then
        sign "$STAGE/DualDesk.app" --options runtime
      else
        codesign --force --sign - "$STAGE/DualDesk.app"
      fi
    fi
  fi
  log "staged volume folder: $STAGE"
}

sign() {
  local target=$1; shift
  local kc=""
  [ -n "${DUALDESK_CODESIGN_KEYCHAIN:-}" ] && kc="--keychain ${DUALDESK_CODESIGN_KEYCHAIN}"
  # shellcheck disable=SC2086 # $kc is intentionally split into two words
  codesign --force --timestamp $kc --sign "$DUALDESK_CODESIGN_IDENTITY" "$@" "$target"
  codesign --verify --strict --verbose=2 "$target"
}

# ------------------------------------------------------------------ dmg ----
make_dmg() {
  need hdiutil "macOS only"
  rm -f "$DMG" "$DMG.sha256"
  log "hdiutil create (HFS+, UDZO) -> $DMG"
  hdiutil create -quiet -volname "$VOLNAME" -srcfolder "$STAGE" \
    -fs HFS+ -format UDZO -imagekey zlib-level=9 -ov "$DMG"
  if [ "$CODESIGN" = 1 ]; then
    sign "$DMG"
  fi
  if [ "$NOTARIZE" = 1 ]; then
    log "notarytool submit (profile from DUALDESK_NOTARY_PROFILE)"
    xcrun notarytool submit "$DMG" --keychain-profile "$DUALDESK_NOTARY_PROFILE" --wait
    xcrun stapler staple "$DMG"
    xcrun stapler validate "$DMG"
  fi
  hdiutil verify -quiet "$DMG"
  (cd "$OUT_DIR" && printf '%s  %s\n' "$(sha256_of "$NAME.dmg")" "$NAME.dmg" >"$NAME.dmg.sha256")
}

mkdir -p "$OUT_DIR" "$WORK_DIR"
OUT_DIR=$(cd "$OUT_DIR" && pwd)
WORK_DIR="$OUT_DIR/work"
STAGE="$WORK_DIR/$NAME"
DMG="$OUT_DIR/$NAME.dmg"

if [ -z "$BINARY" ]; then
  build_universal
fi
check_binary
smoke_binary
stage_volume

if [ "$STAGE_ONLY" = 1 ]; then
  printf '%s\n' "$STAGE"
  exit 0
fi

make_dmg
log "done"
cat "$DMG.sha256"
