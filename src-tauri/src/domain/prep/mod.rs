//! Preparación y batch cooking (Fase 8). Lógica pura: tareas de cocinado agrupadas a partir de las
//! entradas del plan y fichas oficiales de conservación con procedencia. Sin `tauri`, sin BD.
pub mod batch;
pub mod safety;

pub use batch::*;
pub use safety::*;
