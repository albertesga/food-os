//! Generador automático de comidas por optimización matemática (Fase 6). Lógica pura: sin `tauri`,
//! sin BD, sin red, sin IA. Las cantidades salen de un modelo MILP; los valores nutricionales, del
//! motor de la Fase 3 (`domain::engine`). Las exclusiones estrictas de la Fase 5 se aplican antes del
//! modelo y nunca se relajan.
//!
//! Solver: interfaz neutra en `milp` y única implementación en `microlp_solver` (ADR 0003).
pub mod generate;
pub mod microlp_solver;
pub mod milp;
pub mod model;
pub mod optimize;
pub mod problem;
pub mod roles;

pub use generate::generate;
pub use model::*;
pub use optimize::{optimize, OptimizationPreview, OptimizeAction, OptimizeRequest};

#[cfg(test)]
pub(crate) mod fixtures;
#[cfg(test)]
mod tests;
