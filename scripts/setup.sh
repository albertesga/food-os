#!/usr/bin/env bash
# Prepara una máquina para trabajar en FOOD OS con Claude Code. Ejecutar una vez desde la raíz del repo.
# - enabledPlugins en el repo NO instala los plugins: hay que instalarlos (https://code.claude.com/docs/en/plugins/org).
# - OpenSpec CLI requiere Node >= 22.20 (https://github.com/Fission-AI/OpenSpec).
set -euo pipefail
cd "$(dirname "$0")/.."

command -v node >/dev/null || { echo "Falta Node.js (>= 22.20)"; exit 1; }

if ! command -v openspec >/dev/null; then
  npm install -g @fission-ai/openspec@latest
fi
openspec config set telemetry.enabled false >/dev/null 2>&1 || true
openspec update . >/dev/null 2>&1 || true   # refresca las skills de OpenSpec a la versión instalada

claude plugin marketplace add anthropics/claude-plugins-official 2>/dev/null || true
for p in frontend-design feature-dev pr-review-toolkit plugin-dev; do
  claude plugin install "${p}@claude-plugins-official" --scope project
done

echo "Listo. Abre Claude Code en esta carpeta y acepta el diálogo de confianza."
