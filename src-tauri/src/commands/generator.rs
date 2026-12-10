//! IPC del generador de comidas (Fase 6). Capa fina: valida, carga candidatos con la BD bloqueada y
//! resuelve el modelo FUERA del bloqueo y del hilo async (`spawn_blocking`): el solver puede tardar
//! algunos segundos y no debe parar el resto de comandos.
use tauri::State;

use super::{lock, AppState};
use crate::db::generator_repo;
use crate::domain::generator::microlp_solver::MicroLpSolver;
use crate::domain::generator::{
    generate, optimize, GenerationRequest, GenerationResult, OptimizationPreview, OptimizeRequest,
};
use crate::error::{AppError, AppResult};

const AUTO_NOTE: &str = "No elegiste ingredientes: FOOD OS ha usado tus preferidos, la despensa y lo que sueles tener (siempre sin exclusiones).";

#[tauri::command]
pub async fn generate_meals(
    state: State<'_, AppState>,
    request: GenerationRequest,
) -> AppResult<GenerationResult> {
    request.validate()?;
    let (candidates, auto) = generator_repo::generation_candidates(&lock(&state)?.db, &request)?;
    tauri::async_runtime::spawn_blocking(move || {
        let mut r = generate(&request, &candidates, &MicroLpSolver);
        if auto {
            r.notes.insert(0, AUTO_NOTE.into());
        }
        r
    })
    .await
    .map_err(|e| AppError::State(format!("el generador se detuvo: {e}")))
}

#[tauri::command]
pub async fn optimize_meal(
    state: State<'_, AppState>,
    request: OptimizeRequest,
) -> AppResult<OptimizationPreview> {
    crate::domain::generator::optimize::validate(&request)?;
    let foods = generator_repo::optimize_candidates(&lock(&state)?.db, &request)?;
    tauri::async_runtime::spawn_blocking(move || optimize(&request, &foods, &MicroLpSolver))
        .await
        .map_err(|e| AppError::State(format!("el optimizador se detuvo: {e}")))?
}
