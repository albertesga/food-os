//! Exportación de Apple Health (Fase 10, design D6): conversión de unidades y mapeo de tipos.
//! Solo peso, cintura y entrenamientos; todo lo demás se ignora. Fechas: día local de `startDate`
//! (`AAAA-MM-DD HH:MM:SS ±HHMM`, la fecha tal como la registró el dispositivo).
//! Conversiones exactas por definición: 1 lb = 0,45359237 kg; 1 st = 14 lb; 1 in = 2,54 cm; 1 ft =
//! 12 in (acuerdo internacional de la yarda y la libra de 1959). Fuente pendiente de añadir a
//! `references/` (no hay ID en sources.md para definiciones de unidades).
use serde::{Deserialize, Serialize};

use super::{clip_label, DayActivity, SuggestedActivity};
use crate::domain::tracking::body::MeasurementKind;

pub const BODY_MASS: &str = "HKQuantityTypeIdentifierBodyMass";
pub const WAIST: &str = "HKQuantityTypeIdentifierWaistCircumference";

pub const LB_KG: f64 = 0.45359237;
pub const IN_CM: f64 = 2.54;

/// Tipo de registro que se importa, o `None` si se ignora.
pub fn measurement_kind(record_type: &str) -> Option<MeasurementKind> {
    match record_type {
        BODY_MASS => Some(MeasurementKind::Weight),
        WAIST => Some(MeasurementKind::Waist),
        _ => None,
    }
}

/// Convierte a kg (peso) o cm (cintura). `None` = unidad no admitida.
pub fn to_internal(kind: MeasurementKind, value: f64, unit: &str) -> Option<f64> {
    let f = match (kind, unit.trim()) {
        (MeasurementKind::Weight, "kg") => 1.0,
        (MeasurementKind::Weight, "g") => 0.001,
        (MeasurementKind::Weight, "lb") => LB_KG,
        (MeasurementKind::Weight, "st") => 14.0 * LB_KG,
        (MeasurementKind::Waist, "cm") => 1.0,
        (MeasurementKind::Waist, "m") => 100.0,
        (MeasurementKind::Waist, "mm") => 0.1,
        (MeasurementKind::Waist, "in") => IN_CM,
        (MeasurementKind::Waist, "ft") => 12.0 * IN_CM,
        _ => return None,
    };
    value.is_finite().then_some(value * f)
}

/// Día local (`AAAA-MM-DD`) de una fecha de la exportación.
pub fn local_date(s: &str) -> Option<String> {
    let d = s.get(..10)?;
    let b = d.as_bytes();
    (b[4] == b'-' && b[7] == b'-' && d.chars().filter(char::is_ascii_digit).count() == 8)
        .then(|| d.to_string())
}

/// Duración en segundos a partir de `duration` + `durationUnit` (min por defecto).
pub fn duration_s(value: f64, unit: Option<&str>) -> Option<f64> {
    let f = match unit.unwrap_or("min") {
        "s" | "sec" => 1.0,
        "min" => 60.0,
        "hr" | "h" => 3600.0,
        _ => return None,
    };
    (value.is_finite() && value >= 0.0).then_some(value * f)
}

/// `HKWorkoutActivityType…` → etiqueta sugerida.
pub fn workout_activity(t: &str) -> SuggestedActivity {
    let short = t.strip_prefix("HKWorkoutActivityType").unwrap_or(t);
    let activity = match short {
        "TraditionalStrengthTraining" | "FunctionalStrengthTraining" => DayActivity::Strength,
        "Running" => DayActivity::Running,
        _ => DayActivity::OtherSport,
    };
    SuggestedActivity {
        activity,
        label: (activity == DayActivity::OtherSport)
            .then(|| clip_label(short))
            .flatten(),
    }
}

/// Elemento leído de la exportación.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "type")]
pub enum HealthItem {
    Measurement {
        kind: MeasurementKind,
        date: String,
        /// kg o cm.
        value: f64,
        source_name: String,
        start: String,
    },
    Workout {
        date: String,
        activity: SuggestedActivity,
        activity_type: String,
        duration_s: Option<f64>,
        source_name: String,
        start: String,
    },
}

impl HealthItem {
    /// Clave externa estable para no importar dos veces lo mismo.
    pub fn external_key(&self) -> String {
        match self {
            HealthItem::Measurement {
                kind,
                start,
                value,
                source_name,
                ..
            } => {
                // El valor y la fuente van resumidos: la clave de procedencia no guarda datos de salud.
                format!(
                    "{}|{start}|{}",
                    kind.as_str(),
                    super::fnv(&format!("{value:.4}|{source_name}"))
                )
            }
            HealthItem::Workout {
                activity_type,
                start,
                source_name,
                ..
            } => {
                format!(
                    "workout|{start}|{}",
                    super::fnv(&format!("{activity_type}|{source_name}"))
                )
            }
        }
    }
    pub fn date(&self) -> &str {
        match self {
            HealthItem::Measurement { date, .. } | HealthItem::Workout { date, .. } => date,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unidades() {
        let w = to_internal(MeasurementKind::Weight, 176.37, "lb").unwrap();
        assert!((w - 80.0).abs() < 0.01, "{w}");
        assert_eq!(to_internal(MeasurementKind::Waist, 32.0, "in"), Some(81.28));
        assert_eq!(to_internal(MeasurementKind::Waist, 0.8, "m"), Some(80.0));
        let st = to_internal(MeasurementKind::Weight, 12.0, "st").unwrap();
        assert!((st - 76.2035).abs() < 1e-3, "{st}");
        assert!((to_internal(MeasurementKind::Weight, 80_000.0, "g").unwrap() - 80.0).abs() < 1e-9);
        assert!((to_internal(MeasurementKind::Waist, 2.5, "ft").unwrap() - 76.2).abs() < 1e-9);
        assert!((to_internal(MeasurementKind::Waist, 800.0, "mm").unwrap() - 80.0).abs() < 1e-9);
        assert_eq!(to_internal(MeasurementKind::Weight, 1.0, "oz"), None);
        assert_eq!(to_internal(MeasurementKind::Weight, f64::NAN, "kg"), None);
    }

    #[test]
    fn fechas_duraciones_y_tipos() {
        assert_eq!(
            local_date("2024-03-05 23:30:00 +0100").as_deref(),
            Some("2024-03-05")
        );
        assert_eq!(local_date("ayer"), None);
        assert_eq!(duration_s(30.0, Some("min")), Some(1800.0));
        assert_eq!(duration_s(1.0, Some("weeks")), None);
        assert_eq!(
            workout_activity("HKWorkoutActivityTypeRunning").activity,
            DayActivity::Running
        );
        assert_eq!(
            workout_activity("HKWorkoutActivityTypeTraditionalStrengthTraining").activity,
            DayActivity::Strength
        );
        let o = workout_activity("HKWorkoutActivityTypeCycling");
        assert_eq!(
            (o.activity, o.label.as_deref()),
            (DayActivity::OtherSport, Some("Cycling"))
        );
        assert_eq!(
            measurement_kind("HKQuantityTypeIdentifierActiveEnergyBurned"),
            None
        );
    }
}
