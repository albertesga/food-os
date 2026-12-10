//! Lista de la compra (Fase 8). Lógica pura: medida de compra por uso a partir del resultado del
//! motor guardado en cada versión, agregación, grupos de compra, despensa, costes y exportación.
//! No recalcula nutrición ni inventa factores: si falta uno, la cantidad queda en la medida conocida.
pub mod aggregate;
pub mod cost;
pub mod export;
pub mod groups;
pub mod quantity;

pub use aggregate::*;
pub use groups::*;
pub use quantity::*;

#[cfg(test)]
pub(crate) mod fixtures;
