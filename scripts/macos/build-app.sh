#!/usr/bin/env bash
# Build DualDesk.app, the SwiftUI menu bar app (macOS 13+), as a universal
# (arm64 + x86_64) bundle:
#
#   1. cargo: libdualdesk_ffi.a for aarch64- and x86_64-apple-darwin, joined
#      with lipo into rust/target/universal-apple-darwin/release (the path
#      macos/Package.swift links from);
#   2. check that the library exports exactly the dd_* C ABI and nothing
#      that reaches HID hardware;
#   3. swift build -c release --arch arm64 --arch x86_64 (SwiftPM only);
#   4. assemble DualDesk.app (LSUIElement, bundle id dev.luisamartins.dualdesk)
#      and sign it: ad-hoc by default, Developer ID with --codesign.
#
# Runs on macOS with Xcode (or the Command Line Tools with Swift 5.9+) and
# rustup. Written for the bash 3.2 that ships with macOS.
#
#   ./scripts/macos/build-app.sh                  # -> dist/macos/DualDesk.app
#   ./scripts/macos/build-app.sh --out DIR --version 0.1.0
#   ./scripts/macos/build-app.sh --codesign       # needs DUALDESK_CODESIGN_IDENTITY
#
# Environment (same names as build-dmg.sh):
#   DUALDESK_VERSION             overrides the version from rust/Cargo.toml
#   DUALDESK_CODESIGN_IDENTITY   Developer ID identity for --codesign
#   DUALDESK_CODESIGN_KEYCHAIN   optional keychain path passed to codesign
#   MACOSX_DEPLOYMENT_TARGET     minimum macOS for the Rust objects (default
#                                11.0, as for the CLI; the app itself is 13.0)

set -euo pipefail

usage() {
  sed -n '2,26p' "$0" | sed 's/^# \{0,1\}//'
  cat <<'EOF'

Options:
  --out DIR        output directory (default: dist/macos)
  --version V      version string for Info.plist
  --skip-cargo     reuse rust/target/universal-apple-darwin/release/libdualdesk_ffi.a
  --codesign       sign with DUALDESK_CODESIGN_IDENTITY and the hardened runtime
  -h, --help       show this help
EOF
}

die() { printf 'build-app: error: %s\n' "$*" >&2; exit 1; }
log() { printf 'build-app: %s\n' "$*" >&2; }

SCRIPT_DIR=$(cd "$(dirname "$0")" && pwd)
REPO_ROOT=$(cd "$SCRIPT_DIR/../.." && pwd)
RUST_DIR="$REPO_ROOT/rust"
PKG_DIR="$REPO_ROOT/macos"
# Must match rustLibDir in macos/Package.swift.
UNIVERSAL_DIR="$RUST_DIR/target/universal-apple-darwin/release"
LIB_NAME="libdualdesk_ffi.a"

OUT_DIR="$REPO_ROOT/dist/macos"
VERSION="${DUALDESK_VERSION:-}"
SKIP_CARGO=0
CODESIGN=0

while [ $# -gt 0 ]; do
  case "$1" in
    --out) [ $# -ge 2 ] || die "--out needs a value"; OUT_DIR=$2; shift 2 ;;
    --version) [ $# -ge 2 ] || die "--version needs a value"; VERSION=$2; shift 2 ;;
    --skip-cargo) SKIP_CARGO=1; shift ;;
    --codesign) CODESIGN=1; shift ;;
    -h|--help) usage; exit 0 ;;
    *) die "unknown option: $1 (see --help)" ;;
  esac
done

[ "$(uname -s)" = "Darwin" ] || die "DualDesk.app needs macOS (swift, lipo, codesign)"

if [ -z "$VERSION" ]; then
  VERSION=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version *= *"\(.*\)"/\1/p' "$RUST_DIR/Cargo.toml" | head -n 1)
fi
[ -n "$VERSION" ] || die "could not read version from rust/Cargo.toml"
case "$VERSION" in
  *[!A-Za-z0-9._+-]*) die "version has unsupported characters: $VERSION" ;;
esac
# CFBundleShortVersionString must be numeric (1.2.3): drop any pre-release tag.
SHORT_VERSION=$(printf '%s' "$VERSION" | sed 's/[^0-9.].*$//; s/\.$//')
[ -n "$SHORT_VERSION" ] || SHORT_VERSION="0.0.0"

if [ "$CODESIGN" = 1 ]; then
  [ -n "${DUALDESK_CODESIGN_IDENTITY:-}" ] || die "--codesign needs DUALDESK_CODESIGN_IDENTITY"
fi

need() { command -v "$1" >/dev/null 2>&1 || die "missing tool: $1 ($2)"; }
need swift "install Xcode or run: xcode-select --install"
need lipo "run: xcode-select --install"
need codesign "run: xcode-select --install"
need nm "run: xcode-select --install"
need plutil "macOS only"

RUST_MIN="${MACOSX_DEPLOYMENT_TARGET:-11.0}"
TARGETS="aarch64-apple-darwin x86_64-apple-darwin"

# ------------------------------------------------------------- rust lib ----
build_rust_lib() {
  need cargo "install rustup from https://rustup.rs"
  need rustup "install rustup from https://rustup.rs"
  local installed t
  installed=$(rustup target list --installed)
  for t in $TARGETS; do
    printf '%s\n' "$installed" | grep -qx "$t" || die "missing Rust target $t; run: rustup target add $t"
  done
  for t in $TARGETS; do
    log "cargo build --release --locked -p dualdesk-ffi --target $t (macOS >= $RUST_MIN)"
    (cd "$RUST_DIR" && MACOSX_DEPLOYMENT_TARGET="$RUST_MIN" \
      cargo build --release --locked -p dualdesk-ffi --target "$t")
  done
  local target_dir="${CARGO_TARGET_DIR:-$RUST_DIR/target}"
  mkdir -p "$UNIVERSAL_DIR"
  lipo -create \
    "$target_dir/aarch64-apple-darwin/release/$LIB_NAME" \
    "$target_dir/x86_64-apple-darwin/release/$LIB_NAME" \
    -output "$UNIVERSAL_DIR/$LIB_NAME"
}

check_rust_lib() {
  local lib="$UNIVERSAL_DIR/$LIB_NAME" target_dir="${CARGO_TARGET_DIR:-$RUST_DIR/target}"
  local a t thin got nm_bin
  [ -f "$lib" ] || die "static library not found: $lib"
  log "architectures: $(lipo -archs "$lib")"
  # Apple's nm reads an older LLVM than rustc emits and fails on the objects
  # in the archive ("Unknown attribute kind"). Prefer the llvm-nm that ships
  # with rustup's llvm-tools component, and inspect the thin per-arch libs.
  nm_bin=$(find "$(rustc --print sysroot)" -type f -name llvm-nm 2>/dev/null | head -1 || true)
  [ -n "$nm_bin" ] || die "llvm-nm not found; run: rustup component add llvm-tools"
  for a in arm64 x86_64; do
    lipo "$lib" -verify_arch "$a" || die "$a slice missing in $lib"
    case "$a" in arm64) t=aarch64-apple-darwin ;; *) t=x86_64-apple-darwin ;; esac
    thin="$target_dir/$t/release/$LIB_NAME"
    [ -f "$thin" ] || die "thin library not found: $thin"
    got=$( { "$nm_bin" --defined-only --extern-only --just-symbol-name "$thin" 2>/dev/null || true; } | { grep '^_dd_' || true; } | sort -u | tr '\n' ' ')
    if [ "$got" != "_dd_free_string _dd_plan_json _dd_status_json " ]; then
      die "$a: unexpected C ABI symbols: '$got'"
    fi
    if { "$nm_bin" --undefined-only --just-symbol-name "$thin" 2>/dev/null || true; } | grep -q '^_IOHID'; then
      die "$a: libdualdesk_ffi.a references IOHID symbols; it must not reach hardware"
    fi
  done
  log "C ABI ok: dd_status_json, dd_plan_json, dd_free_string (no IOHID references)"
}

# ---------------------------------------------------------------- swift ----
build_swift() {
  # The package pins macOS 13; do not let the CLI's deployment target leak
  # into SwiftPM/XCBuild through the environment.
  log "swift build -c release --arch arm64 --arch x86_64"
  (cd "$PKG_DIR" && env -u MACOSX_DEPLOYMENT_TARGET \
    swift build -c release --arch arm64 --arch x86_64 --product DualDeskApp)
  BIN_DIR=$(cd "$PKG_DIR" && env -u MACOSX_DEPLOYMENT_TARGET \
    swift build -c release --arch arm64 --arch x86_64 --show-bin-path)
  EXE="$BIN_DIR/DualDeskApp"
  [ -f "$EXE" ] || die "swift build produced no executable at $EXE"
  local a
  for a in arm64 x86_64; do
    lipo "$EXE" -verify_arch "$a" || die "$a slice missing in $EXE"
  done
}

# ------------------------------------------------------------------ app ----
write_info_plist() {
  cat >"$1" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key><string>pt-BR</string>
  <key>CFBundleExecutable</key><string>DualDesk</string>
  <key>CFBundleIdentifier</key><string>dev.luisamartins.dualdesk</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>CFBundleName</key><string>DualDesk</string>
  <key>CFBundleDisplayName</key><string>DualDesk</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>${SHORT_VERSION}</string>
  <key>CFBundleVersion</key><string>${VERSION}</string>
  <key>LSMinimumSystemVersion</key><string>13.0</string>
  <key>LSUIElement</key><true/>
  <key>LSApplicationCategoryType</key><string>public.app-category.utilities</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSBluetoothAlwaysUsageDescription</key><string>O DualDesk só lê se o Bluetooth está autorizado; nada é conectado nesta prévia.</string>
  <key>NSHumanReadableCopyright</key><string>MIT License. Prévia de simulação, sem controle de hardware.</string>
</dict>
</plist>
EOF
}

assemble_app() {
  APP="$OUT_DIR/DualDesk.app"
  rm -rf "$APP"
  mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
  cp "$EXE" "$APP/Contents/MacOS/DualDesk"
  chmod 0755 "$APP/Contents/MacOS/DualDesk"
  write_info_plist "$APP/Contents/Info.plist"
  plutil -lint "$APP/Contents/Info.plist" >/dev/null || die "invalid Info.plist"
  printf 'APPL????' >"$APP/Contents/PkgInfo"
  cp "$REPO_ROOT/LICENSE" "$APP/Contents/Resources/LICENSE.txt"
}

sign_app() {
  if [ "$CODESIGN" = 1 ]; then
    local kc=""
    [ -n "${DUALDESK_CODESIGN_KEYCHAIN:-}" ] && kc="--keychain ${DUALDESK_CODESIGN_KEYCHAIN}"
    # shellcheck disable=SC2086 # $kc is intentionally split into two words
    codesign --force --timestamp --options runtime $kc \
      --sign "$DUALDESK_CODESIGN_IDENTITY" "$APP"
  else
    # Ad-hoc signature: required to run on Apple Silicon; not a Developer ID.
    codesign --force --sign - "$APP"
  fi
  codesign --verify --strict --verbose=2 "$APP"
}

mkdir -p "$OUT_DIR"
OUT_DIR=$(cd "$OUT_DIR" && pwd)

if [ "$SKIP_CARGO" = 0 ]; then
  build_rust_lib
fi
check_rust_lib
build_swift
assemble_app
sign_app
log "built $APP ($VERSION; arm64 + x86_64; macOS >= 13.0)"
printf '%s\n' "$APP"
