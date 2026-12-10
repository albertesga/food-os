#!/usr/bin/env bash
# Verificación completa de FOOD OS. Salta lo que todavía no existe y lo indica.
set -uo pipefail
cd "$(dirname "$0")/.."

fail=0; ran=(); skipped=()
step() { # step "nombre" cmd...
  local name="$1"; shift
  echo "▶ $name"
  if "$@"; then ran+=("✓ $name"); else ran+=("✗ $name"); fail=1; fi
}

# OpenSpec
if command -v openspec >/dev/null 2>&1; then
  if [ -n "$(find openspec/changes -mindepth 1 -maxdepth 1 -type d ! -name archive 2>/dev/null)" ] || [ -n "$(ls -A openspec/specs 2>/dev/null | grep -v .gitkeep)" ]; then
    step "openspec validate" env OPENSPEC_TELEMETRY=0 openspec validate --all --strict --no-interactive
  else skipped+=("openspec validate (sin specs ni cambios)"); fi
else skipped+=("openspec (CLI no instalado)"); fi

# Rust / Tauri
if [ -f src-tauri/Cargo.toml ]; then
  # tauri::generate_context! necesita el frontend compilado (frontendDist = ../dist).
  if [ -f package.json ] && [ ! -f dist/index.html ]; then step "npm run build (para Tauri)" npm run -s build; fi
  step "cargo fmt"    cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check
  step "cargo clippy" cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
  step "cargo test"   cargo test --manifest-path src-tauri/Cargo.toml
else skipped+=("Rust (no existe src-tauri/)"); fi

# Frontend
if [ -f package.json ]; then
  has() { node -e "process.exit(require('./package.json').scripts?.['$1']?0:1)"; }
  for s in lint typecheck test; do
    if has "$s"; then step "npm run $s" npm run -s "$s"; else skipped+=("npm run $s (sin script)"); fi
  done
else skipped+=("Frontend (no existe package.json)"); fi

echo; echo "── Resumen ──"
for r in "${ran[@]:-}"; do [ -n "$r" ] && echo "$r"; done
for s in "${skipped[@]:-}"; do [ -n "$s" ] && echo "– saltado: $s"; done
exit $fail
