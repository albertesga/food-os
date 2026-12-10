//! IPC del generador de comidas (Fase 6). Capa fina: valida, carga candidatos con la BD bloqueada y
//! resuelve el modelo FUERA del bloqueo y del hilo async (`spawn_blocking`): el solver puede tardar
//! algunos segundos y no debe parar el resto de comandos.
use std::sync::atomic::{AtomicBool, Ordering};

use tauri::State;

use super::{lock, AppState};
use crate::db::generator_repo;
use crate::domain::generator::microlp_solver::MicroLpSolver;
use crate::domain::generator::{
    generate, optimize, GenerationRequest, GenerationResult, OptimizationPreview, OptimizeRequest,
};
use crate::error::{AppError, AppResult};

/// Un solo cálculo de optimización a la vez (evita acumular trabajos de CPU desde la webview).
static BUSY: AtomicBool = AtomicBool::new(false);

struct Busy;
impl Busy {
    fn take() -> AppResult<Busy> {
        if BUSY.swap(true, Ordering::AcqRel) {
            return Err(AppError::validation(
                "request",
                "Ya hay un cálculo de optimización en curso.",
            ));
        }
        Ok(Busy)
    }
}
impl Drop for Busy {
    fn drop(&mut self) {
        BUSY.store(false, Ordering::Release);
    }
}

const AUTO_NOTE: &str = "No elegiste ingredientes: FOOD OS ha usado tus preferidos, la despensa y lo que sueles tener (siempre sin exclusiones).";

#[tauri::command]
pub async fn generate_meals(
    state: State<'_, AppState>,
    request: GenerationRequest,
) -> AppResult<GenerationResult> {
    request.validate()?;
    let busy = Busy::take()?;
    let (candidates, auto) = generator_repo::generation_candidates(&lock(&state)?.db, &request)?;
    tauri::async_runtime::spawn_blocking(move || {
        let _busy = busy;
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
    let busy = Busy::take()?;
    let foods = generator_repo::optimize_candidates(&lock(&state)?.db, &request)?;
    tauri::async_runtime::spawn_blocking(move || {
        let _busy = busy;
        optimize(&request, &foods, &MicroLpSolver)
    })
    .await
    .map_err(|e| AppError::State(format!("el optimizador se detuvo: {e}")))?
}
