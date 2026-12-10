#!/usr/bin/env bash
# Tests fetch-gsap.sh in a scratch copy: (1) normal GNU tools; (2) simulated BSD tools
# (base64 rejects -w0, no sha256sum, shasum present). Needs network (npm registry). Writes nothing in the repo.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
work="$(mktemp -d)"; trap 'rm -rf "$work"' EXIT
run() { # $1 = label, $2 = optional PATH prefix
  rm -rf "$work/d"; mkdir -p "$work/d"; cp "$here/fetch-gsap.sh" "$work/d/"
  PATH="${2:+$2:}$PATH" "$work/d/fetch-gsap.sh" | sed "s/^/[$1] /"
  test -s "$work/d/src/vendor/gsap.min.js"
}
run gnu ""
# BSD simulation: shims placed first in PATH
shim="$work/bsd"; mkdir -p "$shim"
real_b64="$(command -v base64)"; real_sha="$(command -v sha256sum)"
cat >"$shim/base64" <<SH
#!/bin/sh
for a in "\$@"; do case "\$a" in -w*) echo "base64: illegal option -- w" >&2; exit 1;; esac; done
exec "$real_b64" "\$@"
SH
cat >"$shim/shasum" <<SH
#!/bin/sh
[ "\$1" = "-a" ] && [ "\$2" = "256" ] && shift 2
exec "$real_sha" "\$@"
SH
chmod +x "$shim/base64" "$shim/shasum"
# hide sha256sum: build a PATH of symlinks without it
safe="$work/safe"; mkdir -p "$safe"
for d in $(echo "$PATH" | tr ':' ' '); do for f in "$d"/*; do n="${f##*/}"; [ "$n" = sha256sum ] || [ -e "$safe/$n" ] || ln -s "$f" "$safe/$n" 2>/dev/null || true; done; done
rm -rf "$work/d"; mkdir -p "$work/d"; cp "$here/fetch-gsap.sh" "$work/d/"
PATH="$shim:$safe" "$work/d/fetch-gsap.sh" | sed 's/^/[bsd-sim] /'
test -s "$work/d/src/vendor/gsap.min.js"
echo "ok: GNU and simulated-BSD paths verified (simulation, not a real BSD/macOS run)"
