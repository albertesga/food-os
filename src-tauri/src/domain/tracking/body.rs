//! Medidas corporales opcionales (datos de salud: solo en local). Separadas de la nutrición.
//! Tendencia = media móvil simple de 7 valores.
//! Fuente: performance-analytics/references/metrics.md «Media móvil simple 7 d» (estándar, sin ID).
//! No se atribuye ninguna fluctuación de peso a la ingesta de un día.
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::analytics::{sma, SMA_WINDOW};
use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MeasurementKind {
    Weight,
    Waist,
    Hip,
    Chest,
    Arm,
    Thigh,
    Neck,
    Other,
}

impl MeasurementKind {
    pub fn as_str(self) -> &'static str {
        match self {
            MeasurementKind::Weight => "weight",
            MeasurementKind::Waist => "waist",
            MeasurementKind::Hip => "hip",
            MeasurementKind::Chest => "chest",
            MeasurementKind::Arm => "arm",
            MeasurementKind::Thigh => "thigh",
            MeasurementKind::Neck => "neck",
            MeasurementKind::Other => "other",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        crate::domain::composition::enum_parse(s)
    }
    pub fn unit(self) -> &'static str {
        if self == MeasurementKind::Weight {
            "kg"
        } else {
            "cm"
        }
    }
    /// Rango de validación de entrada (no clínico): descarta errores de tecleo.
    /// Fuente: fitness-science/references/formulas.md, «Criterio FOOD OS» (peso 30–300 kg,
    /// cintura 40–200 cm, los mismos que el perfil). El resto de perímetros no tienen rango en las
    /// referencias: 10–300 cm, criterio FOOD OS solo para descartar errores de unidad.
    pub fn range(self) -> (f64, f64) {
        match self {
            MeasurementKind::Weight => (30.0, 300.0),
            MeasurementKind::Waist => (40.0, 200.0),
            _ => (10.0, 300.0),
        }
    }
}

pub const MAX_LABEL: usize = 40;
pub const MAX_NOTE: usize = 500;

pub const FLUCTUATION_NOTICE: &str = "El peso varía de un día a otro por causas que no dependen solo de la ingesta. La ingesta de un día no explica por sí sola una fluctuación concreta: mira la tendencia.";

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeasurementInput {
    pub date: String,
    pub kind: MeasurementKind,
    #[serde(default)]
    pub label: Option<String>,
    pub value: f64,
    #[serde(default)]
    pub note: Option<String>,
}

/// Valida y normaliza etiqueta y nota.
pub fn validate(m: &MeasurementInput) -> AppResult<(Option<String>, Option<String>)> {
    let (lo, hi) = m.kind.range();
    if !m.value.is_finite() || m.value < lo || m.value > hi {
        return Err(AppError::validation(
            "value",
            format!("Valor fuera de rango ({lo}–{hi} {}).", m.kind.unit()),
        ));
    }
    let label = super::intake::clean_text("label", m.label.clone(), MAX_LABEL)?;
    match (m.kind, &label) {
        (MeasurementKind::Other, None) => {
            return Err(AppError::validation("label", "Indica qué medida es."))
        }
        (MeasurementKind::Other, _) => {}
        (_, Some(_)) => {
            return Err(AppError::validation(
                "label",
                "Solo «otra medida» lleva etiqueta.",
            ))
        }
        _ => {}
    }
    let note = super::intake::clean_text("note", m.note.clone(), MAX_NOTE)?;
    Ok((label, note))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Measurement {
    pub id: i64,
    pub date: String,
    pub kind: MeasurementKind,
    pub label: Option<String>,
    pub value: f64,
    pub unit: String,
    pub note: Option<String>,
    pub created_at: String,
    pub voided: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SeriesPoint {
    pub date: String,
    pub value: f64,
    pub sma7: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeasurementSeries {
    pub kind: MeasurementKind,
    pub label: Option<String>,
    pub unit: String,
    pub points: Vec<SeriesPoint>,
}

/// (fecha de alta, id, valor) del último registro del día.
type DayValue = (String, i64, f64);
type SeriesKey = (MeasurementKind, Option<String>);

/// Series por medida (y etiqueta en «otra»): un valor por día (el último registrado no anulado),
/// con la media móvil de los últimos 7 valores.
pub fn series(ms: &[Measurement]) -> Vec<MeasurementSeries> {
    let mut by: BTreeMap<SeriesKey, BTreeMap<String, DayValue>> = BTreeMap::new();
    for m in ms.iter().filter(|m| !m.voided) {
        let day = by.entry((m.kind, m.label.clone())).or_default();
        let e = day
            .entry(m.date.clone())
            .or_insert((m.created_at.clone(), m.id, m.value));
        if (m.created_at.as_str(), m.id) > (e.0.as_str(), e.1) {
            *e = (m.created_at.clone(), m.id, m.value);
        }
    }
    by.into_iter()
        .map(|((kind, label), days)| {
            let vals: Vec<Option<f64>> = days.values().map(|v| Some(v.2)).collect();
            let s = sma(&vals, SMA_WINDOW);
            MeasurementSeries {
                kind,
                label,
                unit: kind.unit().into(),
                points: days
                    .into_iter()
                    .zip(s)
                    .map(|((date, v), sma7)| SeriesPoint {
                        date,
                        value: v.2,
                        sma7,
                    })
                    .collect(),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(kind: MeasurementKind, v: f64, label: Option<&str>) -> MeasurementInput {
        MeasurementInput {
            date: "2026-12-10".into(),
            kind,
            label: label.map(Into::into),
            value: v,
            note: None,
        }
    }

    fn m(id: i64, date: &str, v: f64, voided: bool) -> Measurement {
        Measurement {
            id,
            date: date.into(),
            kind: MeasurementKind::Weight,
            label: None,
            value: v,
            unit: "kg".into(),
            note: None,
            created_at: format!("{date}T08:00:00Z"),
            voided,
        }
    }

    #[test]
    fn validacion() {
        assert!(validate(&input(MeasurementKind::Weight, 900.0, None)).is_err());
        assert!(validate(&input(MeasurementKind::Weight, 80.0, None)).is_ok());
        assert!(validate(&input(MeasurementKind::Waist, 30.0, None)).is_err());
        assert!(validate(&input(MeasurementKind::Weight, 25.0, None)).is_err());
        assert!(validate(&input(MeasurementKind::Other, 40.0, None)).is_err());
        assert!(validate(&input(MeasurementKind::Other, 40.0, Some("Gemelo"))).is_ok());
        assert!(validate(&input(MeasurementKind::Waist, 80.0, Some("x"))).is_err());
    }

    #[test]
    fn serie_con_media_movil_y_ultimo_del_dia() {
        let vals = [80.0, 80.4, 79.8, 80.2, 80.6, 80.0, 80.4];
        let mut ms: Vec<Measurement> = vals
            .iter()
            .enumerate()
            .map(|(k, v)| m(k as i64 + 1, &format!("2026-12-{:02}", k + 1), *v, false))
            .collect();
        // Segunda medida del día 1 (más tarde) y una anulada: cuenta la última vigente.
        let mut later = m(20, "2026-12-01", 81.0, false);
        later.created_at = "2026-12-01T20:00:00Z".into();
        ms.push(later);
        ms.push(m(21, "2026-12-02", 99.0, true));
        let s = series(&ms);
        assert_eq!(s.len(), 1);
        let p = &s[0].points;
        assert_eq!(p.len(), 7);
        assert_eq!(p[0].value, 81.0);
        assert_eq!(p[1].value, 80.4);
        assert!(p[5].sma7.is_none());
        let expected = (81.0 + 80.4 + 79.8 + 80.2 + 80.6 + 80.0 + 80.4) / 7.0;
        assert!((p[6].sma7.unwrap() - expected).abs() < 1e-9);
    }
}
