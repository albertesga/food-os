//! Planificador diario/semanal (Fase 7). Lógica pura: fechas, ajustes, totales desde instantáneas,
//! variedad, resumen semanal y generación determinista de semana. Sin `tauri`, sin BD, sin reloj.
//!
//! Lo planificado (futuro, editable) y lo consumido (histórico) son registros distintos; aquí solo se
//! agregan valores ya calculados por el motor de la Fase 3 y guardados en la versión de cada comida.
pub mod dates;
pub mod generate;
pub mod model;
pub mod recipe_week;
pub mod summary;
pub mod totals;
pub mod variety;

pub use model::*;

#[cfg(test)]
pub(crate) mod fixtures;
