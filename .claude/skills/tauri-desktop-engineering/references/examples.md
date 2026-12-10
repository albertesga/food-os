# Ejemplos Tauri 2 para FOOD OS

Ejemplos ilustrativos basados en la doc oficial (ver `tauri2-best-practices.md`). Ajusta nombres al código real.

## Error serializable (`src-tauri/src/error.rs`)

```rust
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("validación: {0}")]
    Validation(String),
    #[error("base de datos: {0}")]
    Db(String),
    #[error("no encontrado: {0}")]
    NotFound(String),
}

impl serde::Serialize for AppError {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

pub type AppResult<T> = Result<T, AppError>;
```

## Estado con alias de tipo

```rust
use std::sync::Mutex;

#[derive(Default)]
pub struct AppStateInner {
    pub active_profile_id: Option<i64>,
}
pub type AppState = Mutex<AppStateInner>;
```

## Comando fino que delega en dominio (`commands/nutrition.rs`)

```rust
use crate::{domain::energy, error::{AppError, AppResult}};

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BmrInput { pub weight_kg: f64, pub height_cm: f64, pub age_years: u32, pub sex: energy::Sex }

#[tauri::command]
pub async fn estimate_bmr(input: BmrInput) -> AppResult<f64> {
    if !(20.0..=400.0).contains(&input.weight_kg) {
        return Err(AppError::Validation("peso fuera de rango".into()));
    }
    Ok(energy::mifflin_st_jeor(input.weight_kg, input.height_cm, input.age_years, input.sex))
}
```

## Registro (`lib.rs`)

```rust
mod commands; mod domain; mod error; mod state;

use tauri::Manager;

pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            app.manage(state::AppState::default());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::nutrition::estimate_bmr,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
```

## Llamada desde el frontend

```ts
import { invoke } from '@tauri-apps/api/core';
const bmr = await invoke<number>('estimate_bmr', {
  input: { weightKg: 80, heightCm: 180, ageYears: 30, sex: 'male' },
});
```

## Capability mínima (`src-tauri/capabilities/main.json`)

```json
{
  "$schema": "../gen/schemas/desktop-schema.json",
  "identifier": "main-capability",
  "description": "Permisos de la ventana principal",
  "windows": ["main"],
  "permissions": ["core:default"]
}
```
Añade permisos de plugins solo cuando se usen (p. ej. `"sql:default"`).

## Test del frontend con mockIPC

```ts
import { mockIPC, clearMocks } from '@tauri-apps/api/mocks';
import { invoke } from '@tauri-apps/api/core';
import { afterEach, expect, test } from 'vitest';

afterEach(() => clearMocks());

test('estimate_bmr', async () => {
  mockIPC((cmd) => (cmd === 'estimate_bmr' ? 1780 : undefined));
  expect(await invoke('estimate_bmr', { input: {} })).toBe(1780);
});
```
