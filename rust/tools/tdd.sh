#!/usr/bin/env bash
# Registra uma rodada RED/GREEN em TDD-LOG.md: tools/tdd.sh RED|GREEN "fatia" <args do cargo test>
set -u
cd "$(dirname "$0")/.." || exit 1
phase=$1; label=$2; shift 2
out=$(cargo test --offline "$@" 2>&1)
code=$?
summary=$(printf '%s\n' "$out" | grep -E '^test result:|^error(\[|:)|panicked at|^test .* FAILED$' | grep -v '0 passed; 0 failed' | head -n 12)
{
  printf '\n### %s — %s\n\n`cargo test --offline %s` → exit %s\n\n```\n%s\n```\n' "$phase" "$label" "$*" "$code" "$summary"
} >> TDD-LOG.md
printf '%s\n' "$out" | tail -n 25
exit 0
