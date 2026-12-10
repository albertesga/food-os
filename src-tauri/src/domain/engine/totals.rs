//! Cantidades con estado y sumas que no convierten un dato ausente en 0.
use serde::{Deserialize, Serialize};

use crate::domain::composition::nutrients::NUTRIENTS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AmountStatus {
    Known,
    /// Traza o bajo el límite de detección según la fuente.
    Trace,
    /// Sin dato en el registro. Nunca equivale a 0.
    Missing,
}

/// Cantidad de un nutriente en un ingrediente.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Amount {
    pub code: String,
    pub unit: String,
    pub value: Option<f64>,
    pub status: AmountStatus,
    /// Retención aplicada (%), con su origen.
    pub retention_pct: Option<f64>,
    pub retention_origin: Option<String>,
    /// Se calculó desde un registro crudo para un alimento cocinado sin factor de retención.
    pub retention_missing: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TotalStatus {
    /// Todas las partes tienen dato.
    Complete,
    /// Hay suma de partes con dato, pero alguna parte no lo tiene.
    Partial,
    /// Solo hay trazas.
    Trace,
    /// Ninguna parte tiene dato.
    Missing,
    /// No hay partes (comida o día vacío).
    Empty,
}

/// Suma de un nutriente. `missing_in` / `trace_in` son posiciones de las partes sumadas
/// (ingredientes en una comida, franjas en un día).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Total {
    pub code: String,
    pub unit: String,
    pub value: Option<f64>,
    pub status: TotalStatus,
    pub missing_in: Vec<usize>,
    pub trace_in: Vec<usize>,
}

impl Total {
    pub fn is_complete(&self) -> bool {
        matches!(self.status, TotalStatus::Complete)
    }

    pub fn scaled(&self, divisor: f64) -> Total {
        Total {
            value: self.value.map(|v| v / divisor),
            ..self.clone()
        }
    }
}

/// Aporte de una parte a una suma.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Part {
    Known(f64),
    /// Valor conocido pero incompleto (total parcial de una comida dentro de un día).
    Partial(f64),
    Trace,
    Missing,
}

impl From<&Amount> for Part {
    fn from(a: &Amount) -> Self {
        match (a.status, a.value) {
            (AmountStatus::Known, Some(v)) => Part::Known(v),
            (AmountStatus::Trace, _) => Part::Trace,
            _ => Part::Missing,
        }
    }
}

impl From<&Total> for Part {
    fn from(t: &Total) -> Self {
        match (t.status, t.value) {
            (TotalStatus::Complete, Some(v)) => Part::Known(v),
            (TotalStatus::Partial, Some(v)) => Part::Partial(v),
            (TotalStatus::Trace, _) => Part::Trace,
            (TotalStatus::Empty, _) => Part::Known(0.0),
            _ => Part::Missing,
        }
    }
}

/// Suma en el orden dado (determinista).
pub fn sum_parts(code: &str, unit: &str, parts: impl IntoIterator<Item = (usize, Part)>) -> Total {
    let mut value: Option<f64> = None;
    let (mut missing_in, mut trace_in) = (Vec::new(), Vec::new());
    let mut n = 0;
    for (i, p) in parts {
        n += 1;
        match p {
            Part::Known(v) => value = Some(value.unwrap_or(0.0) + v),
            Part::Partial(v) => {
                value = Some(value.unwrap_or(0.0) + v);
                missing_in.push(i);
            }
            Part::Trace => trace_in.push(i),
            Part::Missing => missing_in.push(i),
        }
    }
    let status = match (
        n,
        value.is_some(),
        missing_in.is_empty(),
        trace_in.is_empty(),
    ) {
        (0, ..) => TotalStatus::Empty,
        (_, true, true, _) => TotalStatus::Complete,
        (_, true, false, _) => TotalStatus::Partial,
        (_, false, true, false) => TotalStatus::Trace,
        _ => TotalStatus::Missing,
    };
    Total {
        code: code.into(),
        unit: unit.into(),
        value: if n == 0 { Some(0.0) } else { value },
        status,
        missing_in,
        trace_in,
    }
}

/// Totales de todos los nutrientes definidos, en el orden de `NUTRIENTS`.
pub fn sum_amount_lists<'a>(lists: impl Iterator<Item = &'a [Amount]> + Clone) -> Vec<Total> {
    NUTRIENTS
        .iter()
        .map(|d| {
            let parts = lists.clone().enumerate().map(|(i, l)| {
                let p = l
                    .iter()
                    .find(|a| a.code == d.code)
                    .map(Part::from)
                    .unwrap_or(Part::Missing);
                (i, p)
            });
            sum_parts(d.code, d.unit.as_str(), parts)
        })
        .collect()
}

pub fn sum_total_lists<'a>(
    lists: impl Iterator<Item = (usize, &'a [Total])> + Clone,
) -> Vec<Total> {
    NUTRIENTS
        .iter()
        .map(|d| {
            let parts = lists.clone().map(|(i, l)| {
                let p = l
                    .iter()
                    .find(|t| t.code == d.code)
                    .map(Part::from)
                    .unwrap_or(Part::Missing);
                (i, p)
            });
            sum_parts(d.code, d.unit.as_str(), parts)
        })
        .collect()
}

pub fn find<'a>(totals: &'a [Total], code: &str) -> Option<&'a Total> {
    totals.iter().find(|t| t.code == code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ausente_no_es_cero() {
        let t = sum_parts("fiber", "g", [(0, Part::Known(2.6)), (1, Part::Missing)]);
        assert_eq!(t.value, Some(2.6));
        assert_eq!(t.status, TotalStatus::Partial);
        assert_eq!(t.missing_in, vec![1]);
        let t = sum_parts("fiber", "g", [(0, Part::Missing), (1, Part::Missing)]);
        assert_eq!((t.value, t.status), (None, TotalStatus::Missing));
    }

    #[test]
    fn trazas_y_vacio() {
        let t = sum_parts("iodine", "µg", [(0, Part::Trace)]);
        assert_eq!((t.value, t.status), (None, TotalStatus::Trace));
        let t = sum_parts("iodine", "µg", [(0, Part::Trace), (1, Part::Known(3.0))]);
        assert_eq!((t.value, t.status), (Some(3.0), TotalStatus::Complete));
        assert_eq!(t.trace_in, vec![0]);
        let t = sum_parts("iodine", "µg", []);
        assert_eq!(t.status, TotalStatus::Empty);
    }

    #[test]
    fn parcial_se_propaga() {
        let t = sum_parts(
            "fiber",
            "g",
            [(0, Part::Partial(2.0)), (1, Part::Known(1.0))],
        );
        assert_eq!((t.value, t.status), (Some(3.0), TotalStatus::Partial));
        assert_eq!(t.missing_in, vec![0]);
    }
}
