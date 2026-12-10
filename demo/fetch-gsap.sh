#!/usr/bin/env bash
# Fetches GSAP 3.14.2 from the official npm registry into src/vendor/ (git-ignored, never committed).
# GSAP is third-party (https://gsap.com/standard-license); this repo does not redistribute it.
# Reuses src/vendor/gsap.min.js only if its SHA-256 matches the pinned value. Sends no project data.
set -euo pipefail
VERSION="3.14.2"
TARBALL_SHA512_B64="P8/mMxVLU7o4+55+1TCnQrPmgjPKnwkzkXOK1asnR9Jg2lna4tEY5qBJjMmAaOBDDZWtlRjBXjLa0w53G/uBLA=="  # npm dist.integrity
FILE_SHA256="c174bfce53a729418d57a8ad8625e7247c793a22fef8e2851e3cfa3de9cd8280"  # package/dist/gsap.min.js
cd "$(dirname "$0")"
# Portable helpers: GNU coreutils (sha256sum) or BSD/macOS (shasum / openssl); base64 without GNU-only -w0.
sha256_of() {
  if command -v sha256sum >/dev/null 2>&1; then sha256sum "$1" | cut -d' ' -f1
  elif command -v shasum >/dev/null 2>&1; then shasum -a 256 "$1" | cut -d' ' -f1
  else openssl dgst -sha256 -r "$1" | cut -d' ' -f1; fi
}
sha512_b64_of() { openssl dgst -sha512 -binary "$1" | base64 | tr -d '\n'; }
dest="src/vendor/gsap.min.js"
if [ -f "$dest" ] && [ "$(sha256_of "$dest")" = "$FILE_SHA256" ]; then
  echo "gsap@$VERSION: verified local copy at demo/$dest"; exit 0
fi
command -v npm >/dev/null || { echo "error: npm is required once to fetch gsap@$VERSION (or place a matching file at demo/$dest)" >&2; exit 1; }
tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT
(cd "$tmp" && npm pack "gsap@$VERSION" --silent >/dev/null) \
  || { echo "error: could not download gsap@$VERSION from the npm registry (network?). Retry online." >&2; exit 1; }
got="$(sha512_b64_of "$tmp/gsap-$VERSION.tgz")"
[ "$got" = "$TARBALL_SHA512_B64" ] || { echo "error: gsap tarball integrity mismatch; refusing to use it" >&2; exit 1; }
tar -xzf "$tmp/gsap-$VERSION.tgz" -C "$tmp" package/dist/gsap.min.js
[ "$(sha256_of "$tmp/package/dist/gsap.min.js")" = "$FILE_SHA256" ] || { echo "error: gsap.min.js hash mismatch" >&2; exit 1; }
mkdir -p src/vendor && install -m 644 "$tmp/package/dist/gsap.min.js" "$dest"
echo "gsap@$VERSION: fetched and verified into demo/$dest"
