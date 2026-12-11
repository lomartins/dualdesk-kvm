#!/usr/bin/env bash
# EXPERIMENTAL: build the macOS .dmg from Linux, without hdiutil.
#
# Route: cargo-zigbuild (zig as linker, universal2 target) -> the same staging
# as scripts/macos/build-dmg.sh (--stage-only) -> xorrisofs (ISO 9660 + Rock
# Ridge, or HFS+ hybrid) -> `dmg` from libdmg-hfsplus (UDZO wrapper).
#
# The result is unsigned (only the linker's ad-hoc signature on each slice),
# not notarized, and was never checked by hdiutil on this machine. It is named
# *-linux-experimental.dmg on purpose. Treat it as usable only after the
# macOS verify job in .github/workflows/release-macos.yml passes for it.
# The official route is the macOS runner (scripts/macos/build-dmg.sh).
#
# Needs on PATH: cargo + rustup targets aarch64/x86_64-apple-darwin,
# cargo-zigbuild, zig (or python-zig from the `ziglang` wheel), xorriso,
# and the libdmg-hfsplus `dmg` tool (or DMG_TOOL=/path/to/dmg).
#
#   scripts/linux/cross-dmg-experimental.sh [--out DIR] [--version V] [--fs rr|hfsplus]

set -euo pipefail

die() { printf 'cross-dmg: error: %s\n' "$*" >&2; exit 1; }
log() { printf 'cross-dmg: %s\n' "$*" >&2; }

SCRIPT_DIR=$(cd "$(dirname "$0")" && pwd)
REPO_ROOT=$(cd "$SCRIPT_DIR/../.." && pwd)
RUST_DIR="$REPO_ROOT/rust"
OUT_DIR="$REPO_ROOT/dist/macos-linux"
VERSION="${DUALDESK_VERSION:-}"
FS=rr

while [ $# -gt 0 ]; do
  case "$1" in
    --out) [ $# -ge 2 ] || die "--out needs a value"; OUT_DIR=$2; shift 2 ;;
    --version) [ $# -ge 2 ] || die "--version needs a value"; VERSION=$2; shift 2 ;;
    --fs) [ $# -ge 2 ] || die "--fs needs a value"; FS=$2; shift 2 ;;
    -h|--help) sed -n '2,20p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) die "unknown option: $1" ;;
  esac
done
case "$FS" in rr|hfsplus) ;; *) die "--fs must be rr or hfsplus" ;; esac

if [ -z "$VERSION" ]; then
  VERSION=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version *= *"\(.*\)"/\1/p' "$RUST_DIR/Cargo.toml" | head -n 1)
fi
[ -n "$VERSION" ] || die "could not read version"

DMG_TOOL="${DMG_TOOL:-dmg}"
command -v cargo-zigbuild >/dev/null 2>&1 || die "cargo-zigbuild not found (pip install cargo-zigbuild ziglang)"
command -v xorriso >/dev/null 2>&1 || die "xorriso not found"
command -v "$DMG_TOOL" >/dev/null 2>&1 || die "libdmg-hfsplus 'dmg' not found (set DMG_TOOL)"
for t in aarch64-apple-darwin x86_64-apple-darwin; do
  rustup target list --installed | grep -qx "$t" || die "missing Rust target $t (rustup target add $t)"
done

export MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-11.0}"
mkdir -p "$OUT_DIR"
OUT_DIR=$(cd "$OUT_DIR" && pwd)
TARGET_DIR="${CARGO_TARGET_DIR:-$RUST_DIR/target}"

log "cargo zigbuild --target universal2-apple-darwin (macOS >= $MACOSX_DEPLOYMENT_TARGET)"
(cd "$RUST_DIR" && cargo zigbuild --release --locked -p dualdesk-cli --target universal2-apple-darwin)
BIN="$TARGET_DIR/universal2-apple-darwin/release/dualdesk"
[ -f "$BIN" ] || die "zigbuild output missing: $BIN"

STAGE=$("$REPO_ROOT/scripts/macos/build-dmg.sh" --binary "$BIN" --stage-only \
  --out "$OUT_DIR" --version "$VERSION")
[ -d "$STAGE" ] || die "staging failed"

NAME="DualDesk-KVM-${VERSION}-macos-universal-linux-experimental-${FS}"
VOLNAME="DualDesk KVM ${VERSION}"
ISO="$OUT_DIR/work/$NAME.iso"
DMG="$OUT_DIR/$NAME.dmg"
rm -f "$ISO" "$DMG" "$DMG.sha256"

# Fixed timestamps keep the image byte-stable across runs of the same input.
EPOCH="${SOURCE_DATE_EPOCH:-$(git -C "$REPO_ROOT" log -1 --format=%ct 2>/dev/null || echo 0)}"
STAMP=$(date -u -d "@$EPOCH" +%Y%m%d%H%M%S00)
if [ "$FS" = hfsplus ]; then
  log "xorrisofs ISO 9660 + Rock Ridge + HFS+ hybrid"
  xorriso -as mkisofs -D -l -r -V "$VOLNAME" -no-pad -dir-mode 0755 -hfsplus \
    -o "$ISO" "$STAGE" -- -volume_date all_file_dates "=$EPOCH" -volume_date uuid "$STAMP"
else
  log "xorrisofs ISO 9660 + Rock Ridge (same layout Bitcoin Core used for Linux-built dmgs)"
  xorriso -as mkisofs -D -l -r -V "$VOLNAME" -no-pad -dir-mode 0755 \
    -o "$ISO" "$STAGE" -- -volume_date all_file_dates "=$EPOCH" -volume_date uuid "$STAMP"
fi
[ -s "$ISO" ] || die "xorriso produced no image"

log "libdmg-hfsplus: $DMG_TOOL $ISO -> $DMG"
"$DMG_TOOL" "$ISO" "$DMG" >/dev/null
[ -s "$DMG" ] || die "dmg tool produced no image"

(cd "$OUT_DIR" && sha256sum "$NAME.dmg" >"$NAME.dmg.sha256")
log "done (UNVERIFIED on macOS until the CI verify job passes)"
cat "$DMG.sha256"
