//! Base de datos de composición de alimentos (Fase 2): modelo canónico, unidades, validación,
//! prioridad de fuentes, filtros nutricionales y datos de etiqueta. Lógica pura, sin `tauri`.
//! Fuentes normativas citadas: [EU1169-I] Reglamento (UE) 1169/2011, anexo I; [EU1169-XIV] anexo XIV;
//! [EU1924] Reglamento (CE) 1924/2006, anexo; [GS1] GS1 General Specifications, dígito de control.
//! Ver `.claude/skills/fitness-science/references/food-composition.md`.
pub mod claims;
pub mod gtin;
pub mod label;
pub mod model;
pub mod nutrients;
pub mod prep;
pub mod priority;
pub mod text;
pub mod validate;

pub use model::*;
