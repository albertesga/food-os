# FOOD OS

Sistema operativo de nutrición personal y constructor visual de platos. App de escritorio (Tauri 2 + React), offline-first; los datos se guardan solo en local (SQLite).

Estado: **Fase 1 — onboarding nutricional** implementada. Detalle: [docs/product/phase-1-onboarding.md](docs/product/phase-1-onboarding.md).

## Requisitos

- Node ≥ 22 y Rust estable.
- Dependencias de sistema de Tauri 2: <https://v2.tauri.app/start/prerequisites/> . La plataforma objetivo y la única del CI es macOS; en Linux (p. ej., contenedores de desarrollo) hacen falta `libwebkit2gtk-4.1-dev libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev`.

## Ejecutar

```bash
npm install
npm run tauri dev       # app de escritorio con recarga en caliente
npm run tauri build     # instalador para tu sistema
```

La base de datos se crea en el directorio de datos de la app (`app.foodos.desktop/food-os.sqlite3`; en macOS `~/Library/Application Support/app.foodos.desktop/`).

## Verificar

```bash
bash scripts/check.sh   # openspec validate, cargo fmt/clippy/test, eslint, tsc, vitest
```

## Estructura

```
src/                      React: features/onboarding (pasos), components/ui (estilo shadcn/ui), lib (IPC tipado, etiquetas)
src-tauri/src/domain/     Reglas y cálculos puros (perfil, nutrición, comidas, alimentos, cocina)
src-tauri/src/db/         rusqlite + migraciones (src-tauri/migrations/*.sql)
src-tauri/src/commands/   Comandos IPC finos (handlers testeables sin Tauri)
docs/                     Instrucciones permanentes, fases y ADR
openspec/                 Specs vivas y cambios
```

## Claude Code

```bash
bash scripts/setup.sh   # OpenSpec CLI + plugins oficiales de Claude Code
claude
```

Convenciones, arquitectura y flujo de trabajo: [CLAUDE.md](CLAUDE.md). Instrucciones permanentes del producto: [docs/product/permanent-instructions.md](docs/product/permanent-instructions.md).
