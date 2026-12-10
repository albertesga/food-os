//! Nutrición diaria: agrega comidas y compara con objetivos. Una franja sin registrar no es 0.
use serde::{Deserialize, Serialize};

use super::meal::{calculate_meal, FoodIndex, MealCalcInput, MealResult};
use super::totals::{find, sum_parts, sum_total_lists, Part, Total, TotalStatus};
use crate::domain::composition::nutrients;
use crate::domain::meals::MealType;
use crate::domain::nutrition::DailyTargets;
use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SlotStatus {
    /// Comido y registrado.
    Logged,
    /// Comido, cantidades estimadas por el usuario.
    Estimated,
    /// Previsto, aún no comido.
    Planned,
    /// Sin información: no cuenta como 0.
    NotLogged,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DaySlot {
    pub name: String,
    pub meal_type: MealType,
    pub status: SlotStatus,
    /// Obligatorio salvo en `not_logged`.
    #[serde(default)]
    pub meal: Option<MealCalcInput>,
}

/// Objetivo diario de un nutriente. `carbohydrate` = HC según la base usada en la distribución
/// energética; el resto son códigos de `nutrient_definition`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NutrientTarget {
    pub code: String,
    pub target: f64,
}

pub const CARBOHYDRATE: &str = "carbohydrate";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DayRow {
    pub code: String,
    pub unit: String,
    pub target: f64,
    /// Solo comidas registradas (`logged`).
    pub consumed: Total,
    pub remaining: Option<f64>,
    /// consumido / objetivo × 100, sin tope.
    pub pct_achieved: Option<f64>,
    /// El día está incompleto o el consumido es parcial: el restante es provisional.
    pub provisional: bool,
    pub estimated: Option<f64>,
    pub planned: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SlotSummary {
    pub position: usize,
    pub name: String,
    pub meal_type: MealType,
    pub status: SlotStatus,
    pub meal: Option<MealResult>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DaySummary {
    pub slots: Vec<SlotSummary>,
    /// Falso si hay franjas sin registrar.
    pub complete: bool,
    pub not_logged_slots: Vec<usize>,
    pub rows: Vec<DayRow>,
    /// Totales por estado (posiciones = franjas).
    pub logged: Vec<Total>,
    pub estimated: Vec<Total>,
    pub planned: Vec<Total>,
    pub notes: Vec<String>,
}

pub const MAX_SLOTS: usize = 12;
pub const MAX_TARGETS: usize = 60;

fn unit_of(code: &str) -> AppResult<String> {
    if code == CARBOHYDRATE {
        return Ok("g".into());
    }
    nutrients::find(code)
        .map(|d| d.unit.as_str().to_string())
        .ok_or_else(|| AppError::validation("targets", "Nutriente desconocido."))
}

/// Objetivos de la Fase 1 → filas del día. Los micronutrientes de texto libre que no son un código
/// conocido se devuelven aparte, sin adivinar.
pub fn targets_from_daily(t: &DailyTargets) -> (Vec<NutrientTarget>, Vec<String>) {
    let v = &t.values;
    let mut out: Vec<NutrientTarget> = [
        ("energy_kcal", v.energy_kcal),
        ("protein", v.protein_g),
        (CARBOHYDRATE, v.carbs_g),
        ("fat_total", v.fat_g),
        ("fiber", v.fiber_g),
    ]
    .into_iter()
    .filter_map(|(c, x)| {
        x.map(|target| NutrientTarget {
            code: c.into(),
            target,
        })
    })
    .collect();
    let mut unmapped = Vec::new();
    for m in &t.micronutrients {
        match nutrients::find(m.nutrient.trim()) {
            Some(d) if d.unit.as_str() == m.unit.trim() => out.push(NutrientTarget {
                code: d.code.into(),
                target: m.amount,
            }),
            _ => unmapped.push(m.nutrient.clone()),
        }
    }
    (out, unmapped)
}

fn sum_by(slots: &[SlotSummary], status: SlotStatus) -> Vec<Total> {
    sum_total_lists(
        slots
            .iter()
            .filter(|s| s.status == status)
            .filter_map(|s| s.meal.as_ref().map(|m| (s.position, m.total.as_slice()))),
    )
}

fn carbs_by(slots: &[SlotSummary], status: SlotStatus) -> Total {
    sum_parts(
        CARBOHYDRATE,
        "g",
        slots.iter().filter(|s| s.status == status).filter_map(|s| {
            s.meal
                .as_ref()
                .map(|m| (s.position, Part::from(&m.energy.carbohydrate.grams)))
        }),
    )
}

pub fn summarize_day(
    slots: &[DaySlot],
    targets: &[NutrientTarget],
    foods: &FoodIndex,
) -> AppResult<DaySummary> {
    if slots.len() > MAX_SLOTS {
        return Err(AppError::validation(
            "slots",
            format!("Máximo {MAX_SLOTS} comidas al día."),
        ));
    }
    for (k, s) in slots.iter().enumerate() {
        if s.name.trim().is_empty() || s.name.trim().chars().count() > 40 {
            return Err(AppError::validation(
                format!("slots.{k}.name"),
                "Pon un nombre (máx. 40 caracteres).",
            ));
        }
    }
    if targets.len() > MAX_TARGETS {
        return Err(AppError::validation(
            "targets",
            format!("Máximo {MAX_TARGETS} objetivos."),
        ));
    }
    for (i, t) in targets.iter().enumerate() {
        if !t.target.is_finite() || t.target < 0.0 {
            return Err(AppError::validation(
                format!("targets.{i}.target"),
                "El objetivo debe ser un número mayor o igual que 0.",
            ));
        }
        if targets[..i].iter().any(|o| o.code == t.code) {
            return Err(AppError::validation("targets", "Hay objetivos repetidos."));
        }
        unit_of(&t.code)?;
    }
    let summaries = slots
        .iter()
        .enumerate()
        .map(|(k, s)| {
            let meal = match (s.status, &s.meal) {
                (SlotStatus::NotLogged, _) => None,
                (_, Some(m)) => Some(calculate_meal(m, foods).map_err(|e| match e {
                    AppError::Validation { field, message } => {
                        AppError::validation(format!("slots.{k}.meal.{field}"), message)
                    }
                    e => e,
                })?),
                (_, None) => {
                    return Err(AppError::validation(
                        format!("slots.{k}.meal"),
                        "Falta la comida: márcala como no registrada si no hay datos.",
                    ))
                }
            };
            Ok(SlotSummary {
                position: k,
                name: s.name.trim().to_string(),
                meal_type: s.meal_type,
                status: s.status,
                meal,
            })
        })
        .collect::<AppResult<Vec<_>>>()?;

    let not_logged: Vec<usize> = summaries
        .iter()
        .filter(|s| s.status == SlotStatus::NotLogged)
        .map(|s| s.position)
        .collect();
    let complete = not_logged.is_empty() && !summaries.is_empty();
    let logged = sum_by(&summaries, SlotStatus::Logged);
    let estimated = sum_by(&summaries, SlotStatus::Estimated);
    let planned = sum_by(&summaries, SlotStatus::Planned);
    let has = |st: SlotStatus| summaries.iter().any(|s| s.status == st);

    let rows = targets
        .iter()
        .map(|t| {
            let pick = |list: &[Total], st: SlotStatus| -> Total {
                if t.code == CARBOHYDRATE {
                    carbs_by(&summaries, st)
                } else {
                    find(list, &t.code).cloned().expect("código validado")
                }
            };
            let consumed = pick(&logged, SlotStatus::Logged);
            let other =
                |list: &[Total], st: SlotStatus| has(st).then(|| pick(list, st).value).flatten();
            let c = consumed.value;
            DayRow {
                unit: unit_of(&t.code).unwrap_or_default(),
                code: t.code.clone(),
                target: t.target,
                remaining: c.map(|c| t.target - c),
                pct_achieved: c.filter(|_| t.target > 0.0).map(|c| c / t.target * 100.0),
                provisional: !complete
                    || !matches!(consumed.status, TotalStatus::Complete | TotalStatus::Empty)
                    || has(SlotStatus::Estimated)
                    || has(SlotStatus::Planned),
                consumed,
                estimated: other(&estimated, SlotStatus::Estimated),
                planned: other(&planned, SlotStatus::Planned),
            }
        })
        .collect();

    let mut notes = Vec::new();
    if !not_logged.is_empty() {
        notes.push(
            "Hay comidas sin registrar: no se cuentan como 0 kcal y el restante es provisional."
                .into(),
        );
    }
    if has(SlotStatus::Estimated) || has(SlotStatus::Planned) {
        notes.push(
            "Lo estimado y lo planificado se muestran aparte; no forman parte del consumido."
                .into(),
        );
    }
    Ok(DaySummary {
        slots: summaries,
        complete,
        not_logged_slots: not_logged,
        rows,
        logged,
        estimated,
        planned,
        notes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::engine::fixtures::*;
    use crate::domain::engine::meal::tests::{index, item, reference_meal};
    use crate::domain::nutrition::{Micronutrient, TargetMethod};

    fn slot(name: &str, status: SlotStatus, meal: Option<MealCalcInput>) -> DaySlot {
        DaySlot {
            name: name.into(),
            meal_type: MealType::Other,
            status,
            meal,
        }
    }

    fn energy_target() -> Vec<NutrientTarget> {
        vec![NutrientTarget {
            code: "energy_kcal".into(),
            target: 2000.0,
        }]
    }

    /// Comida de 500 kcal exactas con aceite de oliva (884 kcal/100 g): 500 / 8,84 g.
    fn breakfast_500() -> (MealCalcInput, FoodIndex) {
        let o = olive_oil();
        (
            MealCalcInput {
                ingredients: vec![item(&o, 500.0 / 8.84)],
                servings: 1.0,
            },
            index(&[o]),
        )
    }

    fn foods_all() -> FoodIndex {
        let mut f = reference_meal(1.0).1;
        f.extend(breakfast_500().1);
        f
    }

    #[test]
    fn dos_registradas_y_cena_sin_registrar() {
        // 500 + 679,65 = 1179,65; restante 820,35; 58,9825 %
        let slots = vec![
            slot("Desayuno", SlotStatus::Logged, Some(breakfast_500().0)),
            slot("Comida", SlotStatus::Logged, Some(reference_meal(1.0).0)),
            slot("Cena", SlotStatus::NotLogged, None),
        ];
        let d = summarize_day(&slots, &energy_target(), &foods_all()).unwrap();
        let r = &d.rows[0];
        assert!(close(r.consumed.value.unwrap(), 1179.65));
        assert!(close(r.remaining.unwrap(), 820.35));
        assert!(close(r.pct_achieved.unwrap(), 58.9825));
        assert!(!d.complete && r.provisional);
        assert_eq!(d.not_logged_slots, vec![2]);
    }

    #[test]
    fn planificado_aparte() {
        let slots = vec![
            slot("Comida", SlotStatus::Logged, Some(reference_meal(1.0).0)),
            slot("Cena", SlotStatus::Planned, Some(breakfast_500().0)),
        ];
        let d = summarize_day(&slots, &energy_target(), &foods_all()).unwrap();
        let r = &d.rows[0];
        assert!(close(r.consumed.value.unwrap(), 679.65));
        assert!(close(r.planned.unwrap(), 500.0));
        assert_eq!(r.estimated, None);
        assert!(d.complete && r.provisional);
    }

    #[test]
    fn coherencia_dia_y_comidas() {
        let slots = vec![
            slot("A", SlotStatus::Logged, Some(reference_meal(1.0).0)),
            slot("B", SlotStatus::Logged, Some(reference_meal(2.0).0)),
        ];
        let targets = vec![
            NutrientTarget {
                code: "protein".into(),
                target: 140.0,
            },
            NutrientTarget {
                code: CARBOHYDRATE.into(),
                target: 250.0,
            },
        ];
        let d = summarize_day(&slots, &targets, &foods_all()).unwrap();
        // El día suma los totales de cada comida (no por ración).
        assert!(close(d.rows[0].consumed.value.unwrap(), 2.0 * 56.6075));
        assert!(close(d.rows[1].consumed.value.unwrap(), 2.0 * 74.36));
        assert!(d.complete && !d.rows[0].provisional);
    }

    #[test]
    fn comida_registrada_sin_datos_y_objetivo_desconocido() {
        let slots = vec![slot("A", SlotStatus::Logged, None)];
        assert!(summarize_day(&slots, &energy_target(), &foods_all()).is_err());
        let bad = vec![NutrientTarget {
            code: "xyz".into(),
            target: 1.0,
        }];
        assert!(summarize_day(&[], &bad, &foods_all()).is_err());
    }

    #[test]
    fn objetivos_de_fase_1() {
        let t = DailyTargets {
            values: crate::domain::meals::NutrientValues {
                energy_kcal: Some(2200.0),
                protein_g: Some(140.0),
                ..Default::default()
            },
            micronutrients: vec![
                Micronutrient {
                    nutrient: "iron".into(),
                    amount: 11.0,
                    unit: "mg".into(),
                },
                Micronutrient {
                    nutrient: "Hierro".into(),
                    amount: 11.0,
                    unit: "mg".into(),
                },
            ],
            method: TargetMethod::Manual,
            estimate: None,
        };
        let (ts, unmapped) = targets_from_daily(&t);
        assert_eq!(ts.len(), 3);
        assert_eq!(unmapped, vec!["Hierro".to_string()]);
    }
}
