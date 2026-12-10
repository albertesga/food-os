---
name: tauri-desktop-engineering
description: "Ingeniería de apps de escritorio con Tauri 2 (Rust + webview). Úsala al diseñar o escribir comandos IPC (#[tauri::command], invoke), estado compartido (State, Mutex), capabilities y permisos (src-tauri/capabilities), plugins oficiales (sql, store, fs, dialog, updater), CSP, migraciones SQLite, errores serializables, tests con mockIPC, estructura src-tauri o empaquetado/firma de la app de escritorio."
when_to_use: "Ejemplos: 'crea un comando para guardar una comida', 'el invoke falla con state not managed', 'qué permisos necesita el plugin sql', 'configura la CSP', 'añade migraciones', 'cómo testeo el frontend sin el backend'."
---

# Tauri 2 desktop engineering

Guía para escribir código Tauri 2 correcto y seguro. Las reglas detalladas y sus fuentes están en `references/tauri2-best-practices.md`; los ejemplos completos en `references/examples.md`. Léelos antes de escribir código no trivial.

## Flujo de trabajo

1. Identifica la capa: UI (frontend) · IPC (`commands/`) · dominio puro (`domain/`) · persistencia (`db/`) · configuración (`tauri.conf.json`, `capabilities/`).
2. Pon la lógica en dominio puro (sin `tauri`), testeable con `cargo test`. El comando solo valida, delega y mapea errores.
3. Registra cada comando en **un único** `tauri::generate_handler![...]`.
4. Añade el permiso mínimo necesario a la capability de la ventana que lo usa.
5. Escribe tests: unitarios en Rust; en el frontend, `mockIPC` de `@tauri-apps/api/mocks`.
6. Verifica: `cargo fmt --check && cargo clippy -- -D warnings && cargo test`.

## Reglas clave (resumen)

**Comandos**
- `#[tauri::command]`; en `lib.rs` no `pub`, en módulo aparte sí `pub` y se registran con ruta (`commands::save_meal`).
- Nombres únicos en todo el crate. Argumentos: `Deserialize`; retorno: `Serialize`.
- JS envía argumentos en camelCase por defecto (`invoke('save_meal', { mealId })` ↔ `meal_id`). Usa `rename_all = "snake_case"` solo si hay motivo.
- Errores: `Result<T, AppError>` con `thiserror` + `impl Serialize`. Nunca `unwrap()` en comandos.
- Trabajo pesado o E/S: `async fn`. Los async no pueden recibir `&str` ni `State<'_, T>` salvo que devuelvan `Result` → devuelve siempre `Result`.
- Datos en streaming: `tauri::ipc::Channel<T>`, no eventos. Binarios grandes: `tauri::ipc::Response`.

**Estado**
- `app.manage(...)` en `setup`; accede con `State<'_, T>`. No envuelvas en `Arc`.
- `std::sync::Mutex` por defecto; `tokio::sync::Mutex` solo si el guard cruza un `.await`.
- Define `type AppState = Mutex<AppStateInner>;` y úsalo siempre: un tipo de `State` incorrecto compila pero falla en runtime.

**Seguridad**
- Capabilities: un fichero por capability en `src-tauri/capabilities/`, `windows` explícitas, mínimo privilegio. Las capabilities que se solapan en una ventana se suman.
- Permisos de plugins: `<plugin>:default` o `<plugin>:allow-<acción>`. Ejemplo verificado: `sql:default` NO incluye escrituras; hace falta `sql:allow-execute`.
- CSP siempre definida en `tauri.conf.json`; sin scripts remotos ni CDNs.
- Valida en Rust todo lo que llega por IPC: el webview no es de confianza.

**Persistencia (SQLite)**
- Migraciones versionadas y nunca editadas tras publicarse; una versión nueva por cambio.
- Parámetros enlazados (`$1, $2` con plugin-sql; `?` con rusqlite). Nunca SQL concatenado.

## Antialucinaciones

- **Tauri 2 ≠ Tauri 1.** No uses `allowlist`, `tauri::api::*` de v1 ni `@tauri-apps/api/tauri` (en v2 es `@tauri-apps/api/core`). Si un ejemplo encontrado usa eso, es de v1.
- No inventes identificadores de permisos: compruébalos en la página del plugin en v2.tauri.app o en `src-tauri/gen/schemas/` tras compilar.
- Si no sabes si una API existe en la versión instalada, mira `Cargo.lock` / `package.json` y la doc de esa versión antes de usarla. Dilo si no puedes verificarlo.
- Versión de referencia al crear esta skill: Tauri 2.13 (anunciada 2026-12-07). Comprueba la instalada.

## Compatibilidad con otras skills

Esta skill define *cómo* exponer y persistir; las fórmulas y reglas de dominio vienen de `fitness-science`, `training-programming`, `fitness-assessments` y `performance-analytics`, y el modelo de ejercicios de `exercise-library`. Implementa esas reglas en `domain/` respetando las unidades SI de `CLAUDE.md`.
