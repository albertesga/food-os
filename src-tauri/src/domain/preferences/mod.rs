//! Preferencias alimentarias y filtros dietéticos (Fase 5). Lógica pura: sin `tauri`, sin BD, sin
//! reloj (el día llega en el contexto).
//!
//! Punto de integración para el futuro generador de comidas: construir el contexto con
//! `db::preferences_repo::load_context` y usar `evaluate`, `filter_candidates`, `rank_candidates`
//! y `rank_substitutes`. Las exclusiones estrictas se aplican siempre antes que el ranking.
pub mod hints;
pub mod learning;
pub mod model;
pub mod ranking;
pub mod substitution;

pub use model::*;
pub use ranking::{filter_candidates, rank_candidates};
pub use substitution::rank_substitutes;
