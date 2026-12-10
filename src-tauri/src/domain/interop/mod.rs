//! Interoperabilidad (Fase 10, ADR 0004): catálogo de conectores opcionales, contrato BODY OS y
//! mapeos de la exportación de Apple Health. Rust puro: sin red, sin `tauri`.
pub mod apple_health;
pub mod bodyos;
pub mod connectors;

use serde::{Deserialize, Serialize};

/// Actividades de día de la Fase 7 (`plan_day_activity.activity`).
pub use crate::domain::planner::Activity as DayActivity;

/// Etiqueta sugerida para un día, con texto opcional (máx. 40 caracteres, como la Fase 7).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SuggestedActivity {
    pub activity: DayActivity,
    pub label: Option<String>,
}

pub fn clip_label(s: &str) -> Option<String> {
    let t: String = s.trim().chars().take(40).collect();
    (!t.is_empty()).then_some(t)
}

/// Incidencia de validación de un registro externo. Nunca lleva el valor de salud.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RowIssue {
    pub row_ref: String,
    pub field: Option<String>,
    pub message: String,
}

/// FNV-1a de 64 bits: clave estable para contenido sin ID propio (no criptográfica). También evita
/// guardar valores de salud en claro dentro de claves de procedencia.
pub fn fnv(s: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}
