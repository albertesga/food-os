//! Motor de cálculo nutricional (Fase 3). Lógica pura y determinista: sin `tauri`, sin BD, sin red,
//! sin reloj, sin IA. Misma entrada → mismo resultado.
//!
//! Convenciones: `.claude/skills/fitness-science/references/nutrition-engine.md`.
//! - Fórmula base: cantidad = valor por 100 g (o 100 ml) × gramos comestibles / 100.
//! - Un valor ausente nunca es 0 (`AmountStatus::Missing`).
//! - Rendimiento de cocción como máximo una vez; retención solo de registro crudo a cocinado.
//! - Energía de macros con factores [EU1169-XIV].
pub mod daily;
pub mod distribution;
pub mod energy;
pub mod food;
pub mod ingredient;
pub mod meal;
pub mod plate;
pub mod quantity;
pub mod targets;
pub mod totals;

pub use food::*;

#[cfg(test)]
pub(crate) mod fixtures;
