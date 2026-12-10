//! Día de seguimiento: suma lo registrado (consumido, estimado, importado) y lo planificado por
//! separado, grupos de alimentos, micronutrientes con cobertura y completitud del día.
//! Solo agregación de valores del motor: sin fórmulas nuevas. Un dato ausente nunca es 0.
use serde::{Deserialize, Serialize};

use super::intake::{IntakeSource, ItemChange, ItemFact, StoredTotal, ValueKind};
use crate::domain::engine::energy::EnergyConvention;
use crate::domain::engine::food::CulinaryRole;
use crate::domain::engine::totals::{sum_parts, Part, Total, TotalStatus};
use crate::domain::meals::NutrientValues;
use crate::domain::planner::totals::PlanMetric;
use crate::domain::planner::EntryStatus;

/// Registro vigente (no anulado) de un día.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IntakeFacts {
    pub id: i64,
    pub date: String,
    pub time_hhmm: String,
    pub slot_position: Option<usize>,
    pub slot_name: Option<String>,
    pub source: IntakeSource,
    pub value_kind: ValueKind,
    pub label: String,
    pub meal_id: Option<i64>,
    pub plan_entry_id: Option<i64>,
    /// Registro de la Fase 7 sin instantánea propia: valores de la versión planificada.
    pub legacy: bool,
    pub totals: Vec<StoredTotal>,
    pub items: Vec<ItemFact>,
}

impl IntakeFacts {
    pub fn total(&self, code: &str) -> Option<&StoredTotal> {
        self.totals.iter().find(|t| t.code == code)
    }
}

/// Entrada del plan del día con sus valores planificados (orden de `PlanMetric::ALL`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanFacts {
    pub entry_id: i64,
    pub slot_position: usize,
    pub slot_name: String,
    pub time_hhmm: String,
    pub meal_name: String,
    pub status: EntryStatus,
    pub metrics: Vec<Total>,
}

/// Objetivo de micronutriente del usuario ya convertido a la unidad del código.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MicroTarget {
    pub code: String,
    pub amount: f64,
}

/// Micronutrientes del seguimiento (prompt 9), códigos de `nutrient_definition`.
pub const MICRONUTRIENTS: [&str; 21] = [
    "fiber",
    "calcium",
    "iron",
    "magnesium",
    "potassium",
    "zinc",
    "selenium",
    "iodine",
    "vitamin_a",
    "vitamin_c",
    "vitamin_d",
    "vitamin_e",
    "vitamin_k",
    "thiamin",
    "riboflavin",
    "niacin",
    "pantothenic_acid",
    "vitamin_b6",
    "biotin",
    "folate",
    "vitamin_b12",
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MetricRow {
    pub metric: PlanMetric,
    pub unit: String,
    pub target: Option<f64>,
    pub consumed: Total,
    pub estimated: Total,
    pub imported: Total,
    /// consumido + estimado + importado.
    pub registered: Total,
    /// Todas las entradas del plan del día (también las ya registradas), valor planificado.
    pub planned: Total,
    /// Entradas planificadas sin registrar ni omitir.
    pub pending: Total,
    /// registrado / objetivo × 100, sin tope. `None` sin objetivo o sin dato.
    pub pct: Option<f64>,
    /// Día incompleto o registrado parcial: el restante y el % son provisionales.
    pub provisional: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MacroRow {
    pub grams: Total,
    pub kcal: Option<f64>,
    /// % de la energía de proteína + HC + grasa; `None` si algún macro está incompleto.
    pub pct: Option<f64>,
}

/// Distribución de macros de lo registrado (factores del motor, convención UE 1169/2011 anexo XIV).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MacroSplit {
    pub protein: MacroRow,
    pub carbohydrate: MacroRow,
    pub fat: MacroRow,
    pub denominator_kcal: f64,
    pub complete: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FoodGroup {
    Vegetables,
    Fruit,
    WholeGrains,
    Legumes,
    ProteinSources,
    AddedFats,
}

impl FoodGroup {
    pub const ALL: [FoodGroup; 6] = [
        FoodGroup::Vegetables,
        FoodGroup::Fruit,
        FoodGroup::WholeGrains,
        FoodGroup::Legumes,
        FoodGroup::ProteinSources,
        FoodGroup::AddedFats,
    ];
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupRow {
    pub group: FoodGroup,
    pub grams: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NamedFood {
    pub food_id: String,
    pub name: String,
}

/// Grupos en g de peso comestible tal como se pesó.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupTracking {
    pub measure: String,
    pub groups: Vec<GroupRow>,
    /// Bases de HC sin marca de integral: no cuentan como integrales ni como refinadas.
    pub unclassified_carb_g: f64,
    pub unclassified_carb_foods: Vec<NamedFood>,
    /// Ingredientes en ml (base por 100 ml): no se suman a un peso.
    pub volume_items: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MicroRow {
    pub code: String,
    pub unit: String,
    pub value: Option<f64>,
    pub status: TotalStatus,
    pub items_with_data: u32,
    pub items: u32,
    pub target: Option<f64>,
    /// valor / objetivo × 100. Con total parcial es un mínimo (`pct_lower_bound`).
    pub pct: Option<f64>,
    pub pct_lower_bound: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlanState {
    Completed,
    Skipped,
    /// Planificada, sin registrar ni omitir; próxima si es hoy y su hora no ha pasado.
    Pending,
    Upcoming,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanBrief {
    pub entry_id: i64,
    pub slot_position: usize,
    pub slot_name: String,
    pub time_hhmm: String,
    pub meal_name: String,
    pub state: PlanState,
    pub planned_kcal: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IntakeBrief {
    pub id: i64,
    pub time_hhmm: String,
    pub slot_position: Option<usize>,
    pub slot_name: Option<String>,
    pub label: String,
    pub source: IntakeSource,
    pub value_kind: ValueKind,
    pub legacy: bool,
    pub plan_entry_id: Option<i64>,
    pub meal_id: Option<i64>,
    pub kcal: Option<f64>,
    pub kcal_status: TotalStatus,
    pub items: Vec<ItemFact>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DayReport {
    pub date: String,
    pub complete: bool,
    /// Franjas del horario sin registro ni omisión.
    pub open_slots: Vec<usize>,
    pub rows: Vec<MetricRow>,
    pub macros: MacroSplit,
    pub groups: GroupTracking,
    pub micronutrients: Vec<MicroRow>,
    pub plan: Vec<PlanBrief>,
    pub entries: Vec<IntakeBrief>,
    pub has_estimated: bool,
}

fn missing(code: &str, unit: &str) -> Total {
    Total {
        code: code.into(),
        unit: unit.into(),
        value: None,
        status: TotalStatus::Missing,
        missing_in: vec![],
        trace_in: vec![],
    }
}

fn sum_stored<'a>(code: &str, unit: &str, parts: impl Iterator<Item = &'a IntakeFacts>) -> Total {
    sum_parts(
        code,
        unit,
        parts.enumerate().map(|(i, f)| {
            let p = f
                .total(code)
                .map(|t| Part::from(&t.as_total()))
                .unwrap_or(Part::Missing);
            (i, p)
        }),
    )
}

fn pct(value: Option<f64>, target: Option<f64>) -> Option<f64> {
    match (value, target) {
        (Some(v), Some(t)) if t > 0.0 => Some(v / t * 100.0),
        _ => None,
    }
}

/// Código de `intake_nutrient` para cada métrica del plan.
pub fn metric_code(m: PlanMetric) -> &'static str {
    match m {
        PlanMetric::EnergyKcal => "energy_kcal",
        PlanMetric::ProteinG => "protein",
        PlanMetric::CarbsG => super::intake::CARBOHYDRATE,
        PlanMetric::FatG => "fat_total",
        PlanMetric::FiberG => "fiber",
        PlanMetric::VegetablesG => super::intake::VEGETABLES,
        PlanMetric::FruitG => super::intake::FRUIT,
    }
}

pub struct DayInput<'a> {
    pub date: &'a str,
    /// Nº de franjas del horario.
    pub slots: usize,
    pub intake: &'a [IntakeFacts],
    pub plan: &'a [PlanFacts],
    pub targets: &'a NutrientValues,
    pub micro_targets: &'a [MicroTarget],
    /// Hora actual si `date` es hoy (para «próximas»).
    pub now_hhmm: Option<&'a str>,
}

pub fn day_report(d: DayInput) -> DayReport {
    let kind = |k: ValueKind| d.intake.iter().filter(move |f| f.value_kind == k);
    // Completitud: cada franja tiene un registro o una entrada omitida.
    let open_slots: Vec<usize> = (0..d.slots)
        .filter(|&s| {
            let logged = d.intake.iter().any(|f| f.slot_position == Some(s));
            let skipped = d
                .plan
                .iter()
                .any(|p| p.slot_position == s && p.status == EntryStatus::Skipped);
            !logged && !skipped
        })
        .collect();
    let complete = open_slots.is_empty();

    let pending_plan: Vec<&PlanFacts> = d
        .plan
        .iter()
        .filter(|p| p.status == EntryStatus::Planned)
        .collect();
    let rows = PlanMetric::ALL
        .iter()
        .map(|&m| {
            let (code, unit) = (metric_code(m), m.unit());
            let consumed = sum_stored(code, unit, kind(ValueKind::Consumed));
            let estimated = sum_stored(code, unit, kind(ValueKind::Estimated));
            let imported = sum_stored(code, unit, kind(ValueKind::Imported));
            let registered = sum_stored(code, unit, d.intake.iter());
            let plan_sum = |it: &mut dyn Iterator<Item = &PlanFacts>| {
                let parts: Vec<(usize, Part)> = it
                    .enumerate()
                    .map(|(i, p)| (i, Part::from(&p.metrics[m as usize])))
                    .collect();
                sum_parts(code, unit, parts)
            };
            let planned = plan_sum(&mut d.plan.iter());
            let pending = plan_sum(&mut pending_plan.iter().copied());
            let target = m.of(d.targets);
            MetricRow {
                metric: m,
                unit: unit.into(),
                target,
                pct: pct(registered.value, target),
                provisional: !complete
                    || !matches!(
                        registered.status,
                        TotalStatus::Complete | TotalStatus::Empty
                    ),
                consumed,
                estimated,
                imported,
                registered,
                planned,
                pending,
            }
        })
        .collect();

    DayReport {
        date: d.date.into(),
        complete,
        open_slots,
        rows,
        macros: macro_split(d.intake),
        groups: group_tracking(d.intake),
        micronutrients: micro_rows(d.intake, d.micro_targets),
        plan: d
            .plan
            .iter()
            .map(|p| PlanBrief {
                entry_id: p.entry_id,
                slot_position: p.slot_position,
                slot_name: p.slot_name.clone(),
                time_hhmm: p.time_hhmm.clone(),
                meal_name: p.meal_name.clone(),
                state: match p.status {
                    EntryStatus::Completed => PlanState::Completed,
                    EntryStatus::Skipped => PlanState::Skipped,
                    EntryStatus::Planned => match d.now_hhmm {
                        Some(now) if p.time_hhmm.as_str() >= now => PlanState::Upcoming,
                        _ => PlanState::Pending,
                    },
                },
                planned_kcal: p.metrics[PlanMetric::EnergyKcal as usize].value,
            })
            .collect(),
        entries: d
            .intake
            .iter()
            .map(|f| {
                let kcal = f.total("energy_kcal");
                IntakeBrief {
                    id: f.id,
                    time_hhmm: f.time_hhmm.clone(),
                    slot_position: f.slot_position,
                    slot_name: f.slot_name.clone(),
                    label: f.label.clone(),
                    source: f.source,
                    value_kind: f.value_kind,
                    legacy: f.legacy,
                    plan_entry_id: f.plan_entry_id,
                    meal_id: f.meal_id,
                    kcal: kcal.and_then(|t| t.value),
                    kcal_status: kcal.map(|t| t.status).unwrap_or(TotalStatus::Missing),
                    items: f.items.clone(),
                }
            })
            .collect(),
        has_estimated: d
            .intake
            .iter()
            .any(|f| f.value_kind == ValueKind::Estimated),
    }
}

pub fn macro_split(intake: &[IntakeFacts]) -> MacroSplit {
    // Fuente: [EU1169-XIV] (4 / 4 / 9 kcal/g), factores del motor de la Fase 3.
    let f = EnergyConvention::Eu1169Annex14.factors();
    let p = sum_stored("protein", "g", intake.iter());
    let c = sum_stored(super::intake::CARBOHYDRATE, "g", intake.iter());
    let fat = sum_stored("fat_total", "g", intake.iter());
    let complete = [&p, &c, &fat]
        .iter()
        .all(|t| matches!(t.status, TotalStatus::Complete));
    let kcal = |t: &Total, k: f64| t.value.map(|g| g * k);
    let (pk, ck, fk) = (
        kcal(&p, f.protein),
        kcal(&c, f.carbohydrate),
        kcal(&fat, f.fat),
    );
    let denominator = pk.unwrap_or(0.0) + ck.unwrap_or(0.0) + fk.unwrap_or(0.0);
    let share = |k: Option<f64>| {
        k.filter(|_| complete && denominator > 0.0)
            .map(|k| k / denominator * 100.0)
    };
    MacroSplit {
        protein: MacroRow {
            pct: share(pk),
            kcal: pk,
            grams: p,
        },
        carbohydrate: MacroRow {
            pct: share(ck),
            kcal: ck,
            grams: c,
        },
        fat: MacroRow {
            pct: share(fk),
            kcal: fk,
            grams: fat,
        },
        denominator_kcal: denominator,
        complete,
    }
}

pub fn group_tracking(intake: &[IntakeFacts]) -> GroupTracking {
    let mut g = [0.0_f64; 6];
    let (mut unclassified, mut volume) = (0.0, 0);
    let mut foods: Vec<NamedFood> = Vec::new();
    for i in intake
        .iter()
        .flat_map(|f| f.items.iter())
        .filter(|i| i.change != ItemChange::Removed)
    {
        if i.per_100ml {
            volume += 1;
            continue;
        }
        let slot = match i.role {
            Some(CulinaryRole::Vegetable) => Some(0),
            Some(CulinaryRole::Fruit) => Some(1),
            Some(CulinaryRole::LegumeMixed) => Some(3),
            Some(CulinaryRole::Protein) => Some(4),
            Some(CulinaryRole::AddedFat) => Some(5),
            Some(CulinaryRole::Carbohydrate) if i.whole_grain == Some(true) => Some(2),
            Some(CulinaryRole::Carbohydrate) => {
                unclassified += i.edible;
                if !foods.iter().any(|f| f.food_id == i.food_id) {
                    foods.push(NamedFood {
                        food_id: i.food_id.clone(),
                        name: i.food_name.clone(),
                    });
                }
                None
            }
            _ => None,
        };
        if let Some(s) = slot {
            g[s] += i.edible;
        }
    }
    GroupTracking {
        measure: crate::domain::engine::plate::MEASURE.into(),
        groups: [
            FoodGroup::Vegetables,
            FoodGroup::Fruit,
            FoodGroup::WholeGrains,
            FoodGroup::Legumes,
            FoodGroup::ProteinSources,
            FoodGroup::AddedFats,
        ]
        .into_iter()
        .zip(g)
        .map(|(group, grams)| GroupRow { group, grams })
        .collect(),
        unclassified_carb_g: unclassified,
        unclassified_carb_foods: foods,
        volume_items: volume,
    }
}

fn unit_of(code: &str) -> &'static str {
    crate::domain::composition::nutrients::NUTRIENTS
        .iter()
        .find(|n| n.code == code)
        .map(|n| n.unit.as_str())
        .unwrap_or("")
}

pub fn micro_rows(intake: &[IntakeFacts], targets: &[MicroTarget]) -> Vec<MicroRow> {
    MICRONUTRIENTS
        .iter()
        .map(|&code| {
            let unit = unit_of(code);
            let t = if intake.is_empty() {
                missing(code, unit)
            } else {
                sum_stored(code, unit, intake.iter())
            };
            let (with, items) = intake
                .iter()
                .filter_map(|f| f.total(code))
                .fold((0, 0), |(a, b), s| (a + s.items_with_data, b + s.items));
            let target = targets.iter().find(|m| m.code == code).map(|m| m.amount);
            let shown = match t.status {
                TotalStatus::Complete | TotalStatus::Partial => t.value,
                _ => None,
            };
            MicroRow {
                code: code.into(),
                unit: unit.into(),
                pct: pct(shown, target),
                pct_lower_bound: t.status == TotalStatus::Partial,
                value: shown,
                status: if intake.is_empty() {
                    TotalStatus::Empty
                } else {
                    t.status
                },
                items_with_data: with,
                items,
                target,
            }
        })
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::domain::tracking::intake::ItemChange;

    pub fn st(code: &str, unit: &str, v: Option<f64>, with: u32, items: u32) -> StoredTotal {
        StoredTotal {
            code: code.into(),
            unit: unit.into(),
            value: v,
            status: match (v, with == items) {
                (None, _) => TotalStatus::Missing,
                (Some(_), true) => TotalStatus::Complete,
                (Some(_), false) => TotalStatus::Partial,
            },
            items_with_data: with,
            items,
        }
    }

    pub fn facts(id: i64, kind: ValueKind, slot: Option<usize>, kcal: f64) -> IntakeFacts {
        IntakeFacts {
            id,
            date: "2026-12-10".into(),
            time_hhmm: "13:00".into(),
            slot_position: slot,
            slot_name: None,
            source: IntakeSource::Food,
            value_kind: kind,
            label: "x".into(),
            meal_id: None,
            plan_entry_id: None,
            legacy: false,
            totals: vec![
                st("energy_kcal", "kcal", Some(kcal), 1, 1),
                st("protein", "g", Some(kcal / 20.0), 1, 1),
                st("carbohydrate", "g", Some(kcal / 10.0), 1, 1),
                st("fat_total", "g", Some(kcal / 45.0), 1, 1),
            ],
            items: vec![],
        }
    }

    fn plan(id: i64, slot: usize, status: EntryStatus, kcal: f64, time: &str) -> PlanFacts {
        PlanFacts {
            entry_id: id,
            slot_position: slot,
            slot_name: format!("F{slot}"),
            time_hhmm: time.into(),
            meal_name: "m".into(),
            status,
            metrics: PlanMetric::ALL
                .iter()
                .map(|m| Total {
                    code: metric_code(*m).into(),
                    unit: m.unit().into(),
                    value: Some(if *m == PlanMetric::EnergyKcal {
                        kcal
                    } else {
                        0.0
                    }),
                    status: TotalStatus::Complete,
                    missing_in: vec![],
                    trace_in: vec![],
                })
                .collect(),
        }
    }

    fn input<'a>(
        intake: &'a [IntakeFacts],
        plan: &'a [PlanFacts],
        targets: &'a NutrientValues,
        micro: &'a [MicroTarget],
    ) -> DayInput<'a> {
        DayInput {
            date: "2026-12-10",
            slots: 3,
            intake,
            plan,
            targets,
            micro_targets: micro,
            now_hhmm: Some("15:00"),
        }
    }

    #[test]
    fn consumido_estimado_y_planificado_por_separado() {
        let intake = [
            facts(1, ValueKind::Consumed, Some(0), 600.0),
            facts(2, ValueKind::Estimated, Some(1), 400.0),
        ];
        let plan = [
            plan(10, 0, EntryStatus::Completed, 550.0, "08:00"),
            plan(11, 2, EntryStatus::Planned, 500.0, "21:00"),
        ];
        let t = NutrientValues {
            energy_kcal: Some(2000.0),
            ..Default::default()
        };
        let r = day_report(input(&intake, &plan, &t, &[]));
        let e = &r.rows[0];
        assert_eq!(e.consumed.value, Some(600.0));
        assert_eq!(e.estimated.value, Some(400.0));
        assert_eq!(e.registered.value, Some(1000.0));
        assert_eq!(e.planned.value, Some(1050.0));
        // Lo planificado pendiente no cuenta como consumido.
        assert_eq!(e.pending.value, Some(500.0));
        assert_eq!(e.pct, Some(50.0));
        assert!(!r.complete && e.provisional);
        assert_eq!(r.open_slots, vec![2]);
        assert_eq!(r.plan[1].state, PlanState::Upcoming);
        assert!(r.has_estimated);
    }

    #[test]
    fn omitida_completa_el_dia_y_sin_objetivo_no_hay_pct() {
        let intake = [
            facts(1, ValueKind::Consumed, Some(0), 600.0),
            facts(2, ValueKind::Consumed, Some(1), 600.0),
        ];
        let plan = [plan(11, 2, EntryStatus::Skipped, 500.0, "21:00")];
        let t = NutrientValues::default();
        let r = day_report(input(&intake, &plan, &t, &[]));
        assert!(r.complete);
        assert!(r.rows.iter().all(|row| row.pct.is_none()));
        assert_eq!(r.rows[0].pending.value, Some(0.0));
    }

    #[test]
    fn macros_y_porcentajes() {
        let intake = [facts(1, ValueKind::Consumed, Some(0), 900.0)];
        let m = macro_split(&intake);
        // 45 g P (180 kcal), 90 g HC (360 kcal), 20 g G (180 kcal) → 720 kcal.
        assert!((m.denominator_kcal - 720.0).abs() < 1e-9);
        assert!((m.carbohydrate.pct.unwrap() - 50.0).abs() < 1e-9);
        let mut partial = intake.clone();
        partial[0].totals[1] = st("protein", "g", Some(45.0), 0, 1);
        partial[0].totals[1].status = TotalStatus::Partial;
        assert!(macro_split(&partial).protein.pct.is_none());
    }

    fn item(role: CulinaryRole, g: f64, wg: Option<bool>) -> ItemFact {
        ItemFact {
            food_id: format!("{role:?}{wg:?}"),
            food_name: "f".into(),
            role: Some(role),
            edible: g,
            per_100ml: false,
            whole_grain: wg,
            change: ItemChange::None,
            planned_position: None,
            planned_food_id: None,
            planned_food_name: None,
            planned_edible: None,
        }
    }

    #[test]
    fn grupos_con_integral_sin_clasificar() {
        let mut f = facts(1, ValueKind::Consumed, Some(0), 500.0);
        f.items = vec![
            item(CulinaryRole::Carbohydrate, 100.0, None),
            item(CulinaryRole::Carbohydrate, 80.0, Some(true)),
            item(CulinaryRole::Vegetable, 200.0, None),
            item(CulinaryRole::LegumeMixed, 120.0, None),
        ];
        let mut removed = item(CulinaryRole::Fruit, 0.0, None);
        removed.change = ItemChange::Removed;
        f.items.push(removed);
        let g = group_tracking(&[f]);
        let get = |x: FoodGroup| g.groups.iter().find(|r| r.group == x).unwrap().grams;
        assert_eq!(get(FoodGroup::WholeGrains), 80.0);
        assert_eq!(get(FoodGroup::Vegetables), 200.0);
        assert_eq!(get(FoodGroup::Legumes), 120.0);
        assert_eq!(get(FoodGroup::Fruit), 0.0);
        assert_eq!(g.unclassified_carb_g, 100.0);
        assert_eq!(g.unclassified_carb_foods.len(), 1);
    }

    #[test]
    fn micronutriente_parcial_es_minimo_y_sin_dato_no_es_cero() {
        let mut a = facts(1, ValueKind::Consumed, Some(0), 500.0);
        a.totals.push(st("vitamin_d", "µg", Some(2.0), 1, 4));
        a.totals.push(st("iron", "mg", Some(3.0), 3, 4));
        a.totals.push(st("iodine", "µg", None, 0, 4));
        let targets = [MicroTarget {
            code: "iron".into(),
            amount: 8.0,
        }];
        let rows = micro_rows(&[a], &targets);
        let get = |c: &str| rows.iter().find(|r| r.code == c).unwrap();
        let d = get("vitamin_d");
        assert_eq!(d.status, TotalStatus::Partial);
        assert_eq!(d.value, Some(2.0));
        assert_eq!((d.items_with_data, d.items), (1, 4));
        let fe = get("iron");
        assert!((fe.pct.unwrap() - 37.5).abs() < 1e-9);
        assert!(fe.pct_lower_bound);
        let i = get("iodine");
        assert_eq!(i.value, None);
        assert_eq!(i.status, TotalStatus::Missing);
        assert!(i.pct.is_none());
        // Un código sin dato en el registro (no guardado) tampoco es 0.
        assert_eq!(get("selenium").value, None);
        // Sin registros: vacío, sin valor.
        assert_eq!(micro_rows(&[], &[])[0].status, TotalStatus::Empty);
    }
}
