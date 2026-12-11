#!/usr/bin/env bash
# Roda a suíte sem rede, sem /dev real, sem home e sem /run/sys do host.
# Uso: bash tools/run-offline.sh [módulos unittest...]
#      bash tools/run-offline.sh -- <args para python3>
set -euo pipefail
repo=$(cd -- "$(dirname -- "$0")/.." && pwd)
if [[ ${1:-} == -- ]]; then
    shift
else
    set -- -m unittest -v "${@:-discover}"
    if [[ $# -eq 4 && $4 == discover ]]; then set -- -m unittest discover -s tests -v; fi
fi
exec bwrap --unshare-all --die-with-parent --new-session \
    --ro-bind /usr /usr --symlink usr/lib /lib --symlink usr/lib /lib64 \
    --symlink usr/bin /bin --proc /proc --dev /dev --tmpfs /tmp \
    --ro-bind /etc/passwd /etc/passwd --ro-bind /etc/group /etc/group \
    --ro-bind "$repo" /repo --chdir /repo \
    --clearenv --setenv PATH /usr/bin --setenv HOME /nonexistent \
    --setenv TMPDIR /tmp --setenv PYTHONNOUSERSITE 1 \
    --setenv PYTHONDONTWRITEBYTECODE 1 -- /usr/bin/python3 -B "$@"
