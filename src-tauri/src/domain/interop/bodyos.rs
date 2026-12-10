//! Contrato de fichero `bodyos.training.v1` (Fase 10, design D7). BODY OS no existe todavía: esto
//! define lo que FOOD OS aceptará. Se valida y se convierte en sugerencias de etiqueta de día; el
//! volumen y la intensidad solo se muestran. Nunca se derivan kcal del entrenamiento.
//! sRPE = RPE (CR-10) × minutos (performance-analytics, references/metrics.md, ID FOS2001): aquí
//! solo se valida que sea un número finito ≥ 0, no se recalcula.
use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{clip_label, DayActivity, RowIssue, SuggestedActivity};
use crate::domain::planner::dates;

pub const SCHEMA: &str = "bodyos.training.v1";
/// Máximo de días por fichero (10 años).
pub const MAX_DAYS: usize = 3660;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Classification {
    Rest,
    Low,
    Moderate,
    High,
}

impl Classification {
    pub fn as_str(self) -> &'static str {
        match self {
            Classification::Rest => "rest",
            Classification::Low => "low",
            Classification::Moderate => "moderate",
            Classification::High => "high",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub id: Option<String>,
    pub name: Option<String>,
    pub modality: String,
    pub duration_s: Option<f64>,
    pub completed_at: Option<String>,
    pub sets: Option<f64>,
    pub tonnage_kg: Option<f64>,
    pub rpe: Option<f64>,
    pub srpe_au: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrainingDay {
    pub date: String,
    pub classification: Option<Classification>,
    pub planned: Vec<Session>,
    pub completed: Vec<Session>,
    pub activities: Vec<SuggestedActivity>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Parsed {
    pub generated_at: Option<String>,
    pub source_version: Option<String>,
    pub days: Vec<TrainingDay>,
    pub errors: Vec<RowIssue>,
    pub warnings: Vec<RowIssue>,
    pub records_read: u32,
}

const DAY_KEYS: [&str; 4] = ["date", "classification", "planned", "completed"];
const SESSION_KEYS: [&str; 8] = [
    "id",
    "name",
    "modality",
    "durationS",
    "volume",
    "intensity",
    "completedAt",
    "notes",
];

fn num(v: &Value, row: &str, field: &str, max: Option<f64>) -> Result<Option<f64>, RowIssue> {
    match v {
        Value::Null => Ok(None),
        Value::Number(n) => {
            let x = n.as_f64().unwrap_or(f64::NAN);
            if !x.is_finite() || x < 0.0 || max.is_some_and(|m| x > m) {
                Err(RowIssue {
                    row_ref: row.into(),
                    field: Some(field.into()),
                    message: match max {
                        Some(m) => format!("Debe estar entre 0 y {m}."),
                        None => "Debe ser un número ≥ 0.".into(),
                    },
                })
            } else {
                Ok(Some(x))
            }
        }
        _ => Err(RowIssue {
            row_ref: row.into(),
            field: Some(field.into()),
            message: "Debe ser un número.".into(),
        }),
    }
}

fn session(v: &Value, row: &str, warnings: &mut Vec<RowIssue>) -> Result<Session, RowIssue> {
    let o = v.as_object().ok_or_else(|| RowIssue {
        row_ref: row.into(),
        field: None,
        message: "Cada sesión debe ser un objeto.".into(),
    })?;
    for k in o.keys().filter(|k| !SESSION_KEYS.contains(&k.as_str())) {
        warnings.push(RowIssue {
            row_ref: row.into(),
            field: Some(k.clone()),
            message: "Campo desconocido: se ignora.".into(),
        });
    }
    let modality = o
        .get("modality")
        .and_then(Value::as_str)
        .unwrap_or("other")
        .to_string();
    if !matches!(
        modality.as_str(),
        "strength" | "running" | "padel" | "other"
    ) {
        return Err(RowIssue {
            row_ref: row.into(),
            field: Some("modality".into()),
            message: "Modalidad no válida (strength, running, padel u other).".into(),
        });
    }
    let null = Value::Null;
    let vol = o.get("volume").unwrap_or(&null);
    let int = o.get("intensity").unwrap_or(&null);
    let s = |k: &str| {
        o.get(k)
            .and_then(Value::as_str)
            .map(|x| x.chars().take(120).collect::<String>())
    };
    Ok(Session {
        id: s("id"),
        name: s("name"),
        modality,
        duration_s: num(
            o.get("durationS").unwrap_or(&null),
            row,
            "durationS",
            Some(86_400.0),
        )?,
        completed_at: s("completedAt"),
        sets: num(
            vol.get("sets").unwrap_or(&null),
            row,
            "volume.sets",
            Some(500.0),
        )?,
        tonnage_kg: num(
            vol.get("tonnageKg").unwrap_or(&null),
            row,
            "volume.tonnageKg",
            Some(1_000_000.0),
        )?,
        rpe: num(
            int.get("rpe").unwrap_or(&null),
            row,
            "intensity.rpe",
            Some(10.0),
        )?,
        srpe_au: num(
            int.get("srpeAu").unwrap_or(&null),
            row,
            "intensity.srpeAu",
            // Máximo coherente con sRPE = RPE CR-10 × min (FOS2001): 10 × 1440 min.
            Some(14_400.0),
        )?,
    })
}

/// Sugerencias de etiqueta: modalidad → actividad; `rest` sin sesiones → descanso.
pub fn activities(
    c: Option<Classification>,
    planned: &[Session],
    completed: &[Session],
) -> Vec<SuggestedActivity> {
    // Lo realizado manda; si no hay nada realizado, lo planificado.
    let sessions = if completed.is_empty() {
        planned
    } else {
        completed
    };
    let mut set: BTreeSet<SuggestedActivity> = sessions
        .iter()
        .map(|s| match s.modality.as_str() {
            "strength" => SuggestedActivity {
                activity: DayActivity::Strength,
                label: None,
            },
            "running" => SuggestedActivity {
                activity: DayActivity::Running,
                label: None,
            },
            "padel" => SuggestedActivity {
                activity: DayActivity::Padel,
                label: None,
            },
            _ => SuggestedActivity {
                activity: DayActivity::OtherSport,
                label: s.name.as_deref().and_then(clip_label),
            },
        })
        .collect();
    if set.is_empty() && c == Some(Classification::Rest) {
        set.insert(SuggestedActivity {
            activity: DayActivity::Rest,
            label: None,
        });
    }
    set.into_iter().collect()
}

pub fn parse(v: &Value) -> Result<Parsed, String> {
    let schema = v.get("schema").and_then(Value::as_str).unwrap_or("");
    if schema != SCHEMA {
        return Err(format!(
            "Esquema no admitido: «{}». Este FOOD OS admite «{SCHEMA}».",
            schema.chars().take(60).collect::<String>()
        ));
    }
    let days_v = v
        .get("days")
        .and_then(Value::as_array)
        .ok_or("Falta la lista «days».")?;
    if days_v.len() > MAX_DAYS {
        return Err(format!("Demasiados días (máx. {MAX_DAYS})."));
    }
    let mut out = Parsed {
        generated_at: v
            .get("generatedAt")
            .and_then(Value::as_str)
            .map(str::to_string),
        source_version: v
            .get("source")
            .and_then(|s| s.get("version"))
            .and_then(Value::as_str)
            .map(str::to_string),
        days: vec![],
        errors: vec![],
        warnings: vec![],
        records_read: days_v.len() as u32,
    };
    let mut seen = BTreeSet::new();
    for (i, d) in days_v.iter().enumerate() {
        let row = format!("día #{}", i + 1);
        let res = (|| -> Result<TrainingDay, RowIssue> {
            let o = d.as_object().ok_or_else(|| RowIssue {
                row_ref: row.clone(),
                field: None,
                message: "Cada día debe ser un objeto.".into(),
            })?;
            for k in o.keys().filter(|k| !DAY_KEYS.contains(&k.as_str())) {
                out.warnings.push(RowIssue {
                    row_ref: row.clone(),
                    field: Some(k.clone()),
                    message: "Campo desconocido: se ignora.".into(),
                });
            }
            let date = o.get("date").and_then(Value::as_str).unwrap_or("");
            if date.len() != 10 || dates::parse("date", date).is_err() {
                return Err(RowIssue {
                    row_ref: row.clone(),
                    field: Some("date".into()),
                    message: "Fecha no válida (AAAA-MM-DD).".into(),
                });
            }
            let classification = match o.get("classification") {
                None | Some(Value::Null) => None,
                Some(c) => Some(serde_json::from_value::<Classification>(c.clone()).map_err(
                    |_| RowIssue {
                        row_ref: row.clone(),
                        field: Some("classification".into()),
                        message: "Clasificación no válida (rest, low, moderate o high).".into(),
                    },
                )?),
            };
            let list = |k: &str, warnings: &mut Vec<RowIssue>| -> Result<Vec<Session>, RowIssue> {
                match o.get(k) {
                    None | Some(Value::Null) => Ok(vec![]),
                    Some(Value::Array(a)) => a.iter().map(|s| session(s, &row, warnings)).collect(),
                    Some(_) => Err(RowIssue {
                        row_ref: row.clone(),
                        field: Some(k.into()),
                        message: "Debe ser una lista.".into(),
                    }),
                }
            };
            let planned = list("planned", &mut out.warnings)?;
            let completed = list("completed", &mut out.warnings)?;
            Ok(TrainingDay {
                date: date.into(),
                activities: activities(classification, &planned, &completed),
                classification,
                planned,
                completed,
            })
        })();
        match res {
            Ok(day) if !seen.insert(day.date.clone()) => out.errors.push(RowIssue {
                row_ref: row,
                field: Some("date".into()),
                message: "Fecha repetida en el fichero.".into(),
            }),
            Ok(day) => out.days.push(day),
            Err(e) => out.errors.push(e),
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn file(days: Value) -> Value {
        json!({"schema": SCHEMA, "generatedAt": "2027-01-10T08:00:00Z", "source": {"app": "BODY OS", "version": "0.1"}, "days": days})
    }

    #[test]
    fn dia_de_fuerza_alto() {
        let p = parse(&file(json!([{
            "date": "2027-01-11", "classification": "high",
            "planned": [{"id": "s1", "name": "Pierna", "modality": "strength", "durationS": 3600, "volume": {"sets": 18, "tonnageKg": 7200}, "intensity": {"rpe": 8, "srpeAu": 480}}],
            "completed": [{"id": "s1", "name": "Pierna", "modality": "strength", "completedAt": "2027-01-11T18:30:00Z", "durationS": 3400, "volume": {"sets": 17}, "intensity": {"rpe": 8.5}}]
        }]))).unwrap();
        assert!(p.errors.is_empty(), "{:?}", p.errors);
        let d = &p.days[0];
        assert_eq!(d.classification, Some(Classification::High));
        assert_eq!(
            d.activities,
            vec![SuggestedActivity {
                activity: DayActivity::Strength,
                label: None
            }]
        );
        assert_eq!(d.completed[0].rpe, Some(8.5));
    }

    #[test]
    fn descanso_y_otro_deporte() {
        let p = parse(&file(json!([
            {"date": "2027-01-12", "classification": "rest"},
            {"date": "2027-01-13", "classification": "low", "planned": [{"name": "Natación suave", "modality": "other"}]}
        ]))).unwrap();
        assert_eq!(p.days[0].activities[0].activity, DayActivity::Rest);
        assert_eq!(p.days[1].activities[0].activity, DayActivity::OtherSport);
        assert_eq!(
            p.days[1].activities[0].label.as_deref(),
            Some("Natación suave")
        );
    }

    #[test]
    fn errores_y_avisos() {
        assert!(parse(&json!({"schema": "bodyos.training.v2", "days": []}))
            .unwrap_err()
            .contains("bodyos.training.v1"));
        let p = parse(&file(json!([
            {"date": "2027-01-11", "planned": [{"modality": "strength", "intensity": {"rpe": 14}}]},
            {"date": "2027-13-01"},
            {"date": "2027-01-14", "mood": "ok"},
            {"date": "2027-01-14"},
            {"date": "2027-01-15", "classification": "extreme"}
        ])))
        .unwrap();
        assert_eq!(p.records_read, 5);
        assert_eq!(p.days.len(), 1);
        assert_eq!(p.errors.len(), 4);
        assert_eq!(p.errors[0].field.as_deref(), Some("intensity.rpe"));
        // El mensaje no incluye el valor.
        assert!(!p.errors[0].message.contains("14"));
        assert_eq!(p.warnings[0].field.as_deref(), Some("mood"));
    }
}
