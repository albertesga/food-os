# ADR 0001 — Persistencia SQLite con `rusqlite` en Rust

- Estado: aceptado (propuesto en la Fase 1; SQLite confirmado por Tito el 2026-12-10)
- Fecha: 2026-12-10

## Contexto

CLAUDE.md fija SQLite local y deja abierta la librería: `tauri-plugin-sql` (SQL desde el frontend vía IPC genérico) o `rusqlite` (SQL solo en Rust). También fija capas `commands/ → domain/ → db/`, que el frontend nunca recalcula métricas y que se valida en Rust todo lo que llega por IPC.

## Decisión

`rusqlite` (feature `bundled`, SQLite embebido) usado solo desde `src-tauri/src/db/`. El frontend habla con comandos IPC tipados (`get_onboarding`, `save_profile`, …), nunca con SQL.

Migraciones: ficheros `src-tauri/migrations/NNNN_nombre.sql` incluidos con `include_str!`, aplicados en orden dentro de una transacción y registrados con `PRAGMA user_version`. Una migración publicada no se edita jamás; cada cambio de esquema es una migración nueva.

## Consecuencias

- (+) La webview no puede ejecutar SQL arbitrario: no hace falta conceder `sql:allow-execute` (superficie de ataque menor).
- (+) Validación, reglas (alergias estrictas, reparto de objetivos) y cálculos en Rust, testeables con `cargo test` y SQLite en memoria.
- (+) Sin permisos de plugin adicionales en `capabilities/`.
- (−) Cada operación nueva requiere un comando. Aceptable: la API queda explícita.
- (−) `bundled` compila SQLite (C) en cada plataforma; ya hay toolchain de C por Tauri.

## Alternativa descartada

`tauri-plugin-sql`: rápida de usar, pero pone SQL y reglas de negocio en el frontend y exige el permiso de escritura `sql:allow-execute` para toda la webview.
