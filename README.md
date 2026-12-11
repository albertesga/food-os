# FOOD OS

Sistema operativo de nutrición personal y constructor visual de platos. App de escritorio (Tauri 2 + React), offline-first; los datos se guardan solo en local (SQLite).

Estado: **Fase 1 — onboarding nutricional** implementada. Detalle: [docs/product/phase-1-onboarding.md](docs/product/phase-1-onboarding.md).

## Instalar en macOS (sin programar)

1. En GitHub, abre **Actions → Instalador macOS** y entra en la última ejecución con ✓ verde (o pulsa **Run workflow** para generar una nueva; tarda unos 15 min).
2. Abajo, en **Artifacts**, descarga **FOOD-OS-macOS** (hace falta tener la sesión de GitHub iniciada). Se descarga un `.zip`: ábrelo y tendrás `FOOD OS_0.1.0_universal.dmg`.
3. Abre el `.dmg` y arrastra **FOOD OS** a la carpeta **Aplicaciones**.
4. Abre FOOD OS desde Aplicaciones. Como la app no está firmada con un certificado de Apple, macOS la bloqueará la primera vez:
   - macOS 15 (Sequoia) o posterior: cierra el aviso, ve a **Ajustes del Sistema → Privacidad y seguridad**, baja hasta el mensaje sobre «FOOD OS» y pulsa **Abrir igualmente**; confirma con tu contraseña.
   - macOS 14 o anterior: en Aplicaciones, clic derecho (o Control+clic) sobre FOOD OS → **Abrir** → **Abrir**.
   
   Solo hace falta la primera vez. No desactives Gatekeeper ni otras protecciones del sistema.
5. Para actualizar, repite los pasos con un `.dmg` nuevo y reemplaza la app en Aplicaciones. Tus datos se conservan en `~/Library/Application Support/app.foodos.desktop/`.

## Requisitos (desarrollo)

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
