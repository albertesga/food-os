//! Constructor de platos (Fase 4). Lógica pura: formato, ingredientes con bloqueo, objetivos de la
//! comida con desviaciones e instantánea para guardar. Todo el cálculo nutricional es el del motor
//! (`domain::engine`); aquí solo se compara y se reorganiza su resultado.
pub mod image;
pub mod model;
pub mod snapshot;
pub mod targets;

pub use model::*;
pub use targets::*;

/// Código serde (`snake_case`) de un enum, para guardarlo en la BD.
pub fn code_of<T: serde::Serialize>(v: &T) -> String {
    match serde_json::to_value(v) {
        Ok(serde_json::Value::String(s)) => s,
        _ => String::new(),
    }
}
