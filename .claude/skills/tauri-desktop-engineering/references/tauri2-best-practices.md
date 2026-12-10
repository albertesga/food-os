# Tauri 2 — buenas prácticas (investigación 2026-12-10)

Cada punto indica su fuente. Todo lo marcado *Recomendación FOOD OS* es criterio del proyecto, no de la doc oficial.

## 1. Comandos IPC
Fuente: https://v2.tauri.app/develop/calling-rust/

- `#[tauri::command]`; nombres únicos aunque estén en módulos distintos.
- Un solo `invoke_handler(tauri::generate_handler![...])`: si se llama varias veces, solo vale el último.
- Comandos en `lib.rs` no pueden ser `pub`; en módulos separados deben serlo.
- Frontend: `import { invoke } from '@tauri-apps/api/core'`. Argumentos en camelCase por defecto; `#[tauri::command(rename_all = "snake_case")]` lo cambia.
- Argumentos `serde::Deserialize`; retorno `serde::Serialize`.
- `Result<T, E>`: `Err` rechaza la promesa. `E` debe implementar `Serialize` (patrón con `thiserror` + `impl Serialize`).
- Comandos no `async` corren en el hilo principal salvo `#[tauri::command(async)]`. Los `async` se ejecutan con `async_runtime::spawn`.
- Comandos `async` no admiten argumentos prestados (`&str`, `State<'_, T>`) salvo que devuelvan `Result`.
- `tauri::ipc::Channel<T>` para streaming (recomendado frente a eventos); `tauri::ipc::Response` para binarios grandes.
- Inyectables: `WebviewWindow`, `AppHandle`, `State<T>`, `ipc::Request`.
- Eventos: no tipados, siempre async, sin valor de retorno, solo JSON. `listen` devuelve una promesa con la función `unlisten`: esperar antes de llamarla.

## 2. Estado
Fuente: https://v2.tauri.app/develop/state-management/

- `app.manage(valor)` en `setup`; `State<'_, T>` en comandos; `app_handle.state::<T>()` fuera de ellos (trait `Manager`).
- No hace falta `Arc`. Para hilos, mover un `AppHandle` clonado.
- `std::sync::Mutex` suele bastar incluso en async; `tokio::sync::Mutex` si el guard cruza `.await`.
- Tipo de `State` incorrecto: error "state not managed for field" al invocar, o panic en `Manager::state()`. Mitigación: alias de tipo.

## 3. Capabilities y permisos
Fuentes: https://v2.tauri.app/security/capabilities/ · https://v2.tauri.app/security/

- Ficheros JSON/TOML en `src-tauri/capabilities/`. Todos se activan por defecto; si `tauri.conf.json` enumera capabilities, solo se usan esas.
- Campos: `$schema` (`../gen/schemas/desktop-schema.json`), `identifier`, `description`, `windows`, `platforms`, `permissions`, `remote.urls`.
- Sintaxis: `core:<plugin>:default`, `core:window:allow-set-title`, `<plugin>:default`, `<plugin>:allow-<acción>`.
- Mínimo privilegio. Las capabilities de una misma ventana se fusionan.
- Las fronteras se basan en *labels* de ventana, no en títulos.
- Por defecto, todos los comandos de `invoke_handler` son accesibles desde todas las ventanas; se restringe con `AppManifest::commands` en `build.rs`.
- Las capabilities no protegen frente a código Rust inseguro ni validaciones de scope mal hechas dentro de los comandos.

## 4. CSP
Fuente: https://v2.tauri.app/security/csp/

- Solo activa si se configura en `tauri.conf.json` (`app.security.csp`).
- Tauri añade nonces/hashes de los assets empaquetados al compilar.
- Restringir al máximo; no cargar scripts de CDNs. Con WebAssembly añadir `'wasm-unsafe-eval'` a `script-src`.

*Recomendación FOOD OS* (app sin red):
```json
"security": {
  "csp": {
    "default-src": "'self'",
    "connect-src": "ipc: http://ipc.localhost",
    "img-src": "'self' asset: http://asset.localhost blob: data:",
    "style-src": "'self' 'unsafe-inline'"
  }
}
```
Revisa `style-src 'unsafe-inline'` según la librería de estilos elegida.

## 5. Plugin SQL (SQLite)
Fuente: https://v2.tauri.app/plugin/sql/

- Instalar: `npm run tauri add sql` o `cargo add tauri-plugin-sql --features sqlite` + `npm install @tauri-apps/plugin-sql`.
- Registro: `.plugin(tauri_plugin_sql::Builder::default().add_migrations("sqlite:food-os.db", migrations).build())`.
- Ruta relativa a `BaseDirectory::AppConfig`.
- `Migration { version, description, sql, kind: MigrationKind::Up }`; versiones únicas; cada migración en transacción.
- Se aplican con `preload` en `tauri.conf.json` o al hacer `Database.load()`.
- Parámetros SQLite con `$1, $2…`.
- Permisos: `sql:default` = `allow-close`, `allow-load`, `allow-select`. Escritura requiere `sql:allow-execute`.

*Recomendación FOOD OS*: si las escrituras se hacen desde Rust (dominio + repositorios) en vez de desde JS, no conceder `sql:allow-execute` al webview. Decidir en ADR.

## 6. Tests
Fuente: https://v2.tauri.app/develop/tests/mocking/

- `@tauri-apps/api/mocks` ofrece `mockIPC`, `mockWindows`, `clearMocks` para testear el frontend sin backend.
- Lógica de dominio en Rust: tests unitarios normales (`cargo test`), sin runtime de Tauri.

## 7. Versión
Fuente: https://v2.tauri.app/blog/ — Tauri 2.13 anunciada el 2026-12-07; 2.12 el 2026-09-26.

## No verificado aquí (comprobar antes de usar)
Updater, firma/notarización en macOS, plugin store, sidecars, isolation pattern: consulta su página en v2.tauri.app antes de implementarlos.
