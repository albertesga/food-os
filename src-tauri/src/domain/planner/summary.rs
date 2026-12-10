//! Resumen semanal: totales por día, medias, cobertura, alimentos repetidos y esfuerzo estimado.
use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::model::{EntryStatus, VarietyRules};
use super::totals::{
    compare, entry_values, sum_entries, AllocationRow, AllocationState, DayTargets, EntryValues,
    PlanMetric,
};
use super::variety::{self, FactsById, VarietyWarning, WeekItem};
use crate::domain::engine::totals::TotalStatus;

pub const WEEKLY_AVERAGE_NOTE: &str =
    "La media semanal no compensa todos los desequilibrios diarios: revisa también cada día.";

/// Entrada del plan ya resuelta (con su versión).
#[derive(Debug, Clone, PartialEq)]
pub struct DayEntry {
    pub meal_id: i64,
    pub version_id: i64,
    pub servings: f64,
    pub status: EntryStatus,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DayInput {
    pub date: String,
    pub entries: Vec<DayEntry>,
    pub targets: DayTargets,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DayTotals {
    pub date: String,
    pub planned_count: u32,
    pub completed_count: u32,
    pub skipped_count: u32,
    pub rows: Vec<AllocationRow>,
    pub targets: DayTargets,
}

/// Valores de las entradas que cuentan como planificadas (planificadas y completadas; no omitidas).
pub fn counted(entries: &[DayEntry], facts: &FactsById) -> Vec<EntryValues> {
    entries
        .iter()
        .filter(|e| e.status != EntryStatus::Skipped)
        .filter_map(|e| {
            facts
                .get(&e.version_id)
                .map(|f| entry_values(f, e.servings))
        })
        .collect()
}

pub fn day_totals(
    d: &DayInput,
    facts: &FactsById,
    tolerance_pct: f64,
    fruit_serving_g: Option<f64>,
) -> DayTotals {
    let vals = counted(&d.entries, facts);
    let planned = sum_entries(vals.iter());
    let n = |s: EntryStatus| d.entries.iter().filter(|e| e.status == s).count() as u32;
    DayTotals {
        date: d.date.clone(),
        planned_count: n(EntryStatus::Planned),
        completed_count: n(EntryStatus::Completed),
        skipped_count: n(EntryStatus::Skipped),
        rows: compare(
            &planned,
            &d.targets.base,
            &d.targets.target,
            tolerance_pct,
            fruit_serving_g,
        ),
        targets: d.targets.clone(),
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MetricAverage {
    pub metric: PlanMetric,
    pub unit: String,
    /// Media sobre los días con plan.
    pub average: Option<f64>,
    pub days_counted: u32,
    /// Algún día tiene datos parciales: la media es provisional.
    pub partial: bool,
    pub days_under: u32,
    pub days_ok: u32,
    pub days_over: u32,
    pub days_without_target: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepeatedFood {
    pub food_id: String,
    pub name: String,
    pub days: u32,
    pub entries: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrepEffort {
    /// Comidas distintas a preparar (cada una cuenta una vez por semana).
    pub distinct_meals: u32,
    /// Suma de los minutos introducidos por el usuario (Fase 5) por comida distinta.
    pub minutes: f64,
    pub ingredients_with_minutes: u32,
    pub ingredients_total: u32,
    pub partial: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WeekSummary {
    pub days: Vec<DayTotals>,
    pub averages: Vec<MetricAverage>,
    pub days_without_plan: u32,
    pub planned_entries: u32,
    pub completed_entries: u32,
    pub skipped_entries: u32,
    pub repeated_foods: Vec<RepeatedFood>,
    pub effort: PrepEffort,
    pub variety: Vec<VarietyWarning>,
    pub notes: Vec<String>,
}

pub fn week_summary(
    days: &[DayInput],
    facts: &FactsById,
    prep_minutes: &BTreeMap<String, f64>,
    tolerance_pct: f64,
    fruit_serving_g: Option<f64>,
    rules: &VarietyRules,
) -> WeekSummary {
    let totals: Vec<DayTotals> = days
        .iter()
        .map(|d| day_totals(d, facts, tolerance_pct, fruit_serving_g))
        .collect();
    let with_plan: Vec<&DayTotals> = totals
        .iter()
        .filter(|t| t.planned_count + t.completed_count > 0)
        .collect();
    let averages = PlanMetric::ALL
        .iter()
        .map(|&m| {
            let rows: Vec<&AllocationRow> = with_plan.iter().map(|t| &t.rows[m as usize]).collect();
            let vals: Vec<f64> = rows.iter().filter_map(|r| r.planned.value).collect();
            let c = |s: AllocationState| rows.iter().filter(|r| r.state == s).count() as u32;
            MetricAverage {
                metric: m,
                unit: m.unit().into(),
                average: (!vals.is_empty()).then(|| vals.iter().sum::<f64>() / vals.len() as f64),
                days_counted: vals.len() as u32,
                partial: rows.iter().any(|r| {
                    !matches!(r.planned.status, TotalStatus::Complete | TotalStatus::Empty)
                }),
                days_under: c(AllocationState::Under),
                days_ok: c(AllocationState::Ok),
                days_over: c(AllocationState::Over),
                days_without_target: c(AllocationState::NoTarget),
            }
        })
        .collect();

    // Alimentos repetidos y esfuerzo: solo entradas que cuentan.
    let mut food_days: BTreeMap<String, (String, BTreeSet<usize>, u32)> = BTreeMap::new();
    let mut items = Vec::new();
    let mut distinct: BTreeMap<i64, i64> = BTreeMap::new(); // meal_id → version_id (primera)
    for (k, d) in days.iter().enumerate() {
        for e in d
            .entries
            .iter()
            .filter(|e| e.status != EntryStatus::Skipped)
        {
            let Some(f) = facts.get(&e.version_id) else {
                continue;
            };
            items.push(WeekItem {
                day: k,
                meal_id: e.meal_id,
                version_id: e.version_id,
            });
            distinct.entry(e.meal_id).or_insert(e.version_id);
            let foods: BTreeSet<&str> = f.ingredients.iter().map(|i| i.food_id.as_str()).collect();
            for id in foods {
                let name = f
                    .ingredients
                    .iter()
                    .find(|i| i.food_id == id)
                    .map(|i| i.name.clone())
                    .unwrap_or_default();
                let slot = food_days
                    .entry(id.to_string())
                    .or_insert_with(|| (name, BTreeSet::new(), 0));
                slot.1.insert(k);
                slot.2 += 1;
            }
        }
    }
    let mut repeated_foods: Vec<RepeatedFood> = food_days
        .into_iter()
        .filter(|(_, (_, d, n))| d.len() > 1 || *n > 1)
        .map(|(food_id, (name, d, n))| RepeatedFood {
            food_id,
            name,
            days: d.len() as u32,
            entries: n,
        })
        .collect();
    repeated_foods.sort_by(|a, b| b.entries.cmp(&a.entries).then(a.name.cmp(&b.name)));

    let (mut minutes, mut with, mut total) = (0.0, 0u32, 0u32);
    for vid in distinct.values() {
        let Some(f) = facts.get(vid) else { continue };
        let foods: BTreeSet<&str> = f.ingredients.iter().map(|i| i.food_id.as_str()).collect();
        for id in foods {
            total += 1;
            if let Some(m) = prep_minutes.get(id) {
                minutes += m;
                with += 1;
            }
        }
    }
    let n = |s: EntryStatus| {
        days.iter()
            .flat_map(|d| d.entries.iter())
            .filter(|e| e.status == s)
            .count() as u32
    };
    WeekSummary {
        days_without_plan: (totals.len() - with_plan.len()) as u32,
        variety: variety::warnings(days.len(), &items, facts, rules),
        days: totals,
        averages,
        planned_entries: n(EntryStatus::Planned),
        completed_entries: n(EntryStatus::Completed),
        skipped_entries: n(EntryStatus::Skipped),
        repeated_foods,
        effort: PrepEffort {
            distinct_meals: distinct.len() as u32,
            minutes,
            ingredients_with_minutes: with,
            ingredients_total: total,
            partial: with < total,
        },
        notes: vec![
            WEEKLY_AVERAGE_NOTE.into(),
            "El esfuerzo usa los minutos de preparación que introdujiste por alimento; es una estimación, no un tiempo real.".into(),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::engine::food::CulinaryRole;
    use crate::domain::meals::NutrientValues;
    use crate::domain::planner::fixtures::{facts, with_foods};

    fn targets(kcal: f64) -> DayTargets {
        let v = NutrientValues {
            energy_kcal: Some(kcal),
            ..Default::default()
        };
        DayTargets {
            base: v.clone(),
            target: v,
            adjustment: None,
        }
    }

    fn entry(meal: i64, status: EntryStatus) -> DayEntry {
        DayEntry {
            meal_id: meal,
            version_id: meal * 10,
            servings: 1.0,
            status,
        }
    }

    #[test]
    fn media_sobre_dias_con_plan() {
        let f: FactsById = [facts(1, "Día", 2000.0, 100.0, Some(30.0))]
            .into_iter()
            .map(|f| (f.version_id, f))
            .collect();
        let days: Vec<DayInput> = (0..7)
            .map(|k| DayInput {
                date: format!("2026-12-{:02}", 14 + k),
                entries: if k < 5 {
                    vec![entry(1, EntryStatus::Planned)]
                } else {
                    vec![]
                },
                targets: targets(2000.0),
            })
            .collect();
        let s = week_summary(
            &days,
            &f,
            &BTreeMap::new(),
            10.0,
            None,
            &VarietyRules::default(),
        );
        let e = &s.averages[PlanMetric::EnergyKcal as usize];
        assert_eq!(e.average, Some(2000.0));
        assert_eq!(e.days_counted, 5);
        assert_eq!(e.days_ok, 5);
        assert_eq!(s.days_without_plan, 2);
        assert!(s.notes[0].contains("no compensa"));
    }

    #[test]
    fn omitidas_no_cuentan() {
        let f: FactsById = [facts(1, "A", 800.0, 40.0, None)]
            .into_iter()
            .map(|f| (f.version_id, f))
            .collect();
        let d = DayInput {
            date: "2026-12-14".into(),
            entries: vec![
                entry(1, EntryStatus::Completed),
                entry(1, EntryStatus::Skipped),
            ],
            targets: targets(2000.0),
        };
        let t = day_totals(&d, &f, 10.0, None);
        assert_eq!(t.rows[0].planned.value, Some(800.0));
        assert_eq!((t.completed_count, t.skipped_count), (1, 1));
        assert_eq!(t.rows[0].state, AllocationState::Under);
    }

    #[test]
    fn esfuerzo_parcial_y_repetidos() {
        let a = with_foods(
            facts(1, "A", 500.0, 30.0, None),
            &[
                ("pollo", CulinaryRole::Protein, 150.0),
                ("arroz", CulinaryRole::Carbohydrate, 80.0),
            ],
        );
        let b = with_foods(
            facts(2, "B", 500.0, 30.0, None),
            &[
                ("pollo", CulinaryRole::Protein, 150.0),
                ("brocoli", CulinaryRole::Vegetable, 150.0),
            ],
        );
        let f: FactsById = [a, b].into_iter().map(|f| (f.version_id, f)).collect();
        let days = vec![
            DayInput {
                date: "2026-12-14".into(),
                entries: vec![
                    entry(1, EntryStatus::Planned),
                    entry(2, EntryStatus::Planned),
                ],
                targets: targets(2000.0),
            },
            DayInput {
                date: "2026-12-15".into(),
                entries: vec![entry(1, EntryStatus::Planned)],
                targets: targets(2000.0),
            },
        ];
        let prep: BTreeMap<String, f64> =
            [("pollo".to_string(), 10.0), ("arroz".to_string(), 15.0)].into();
        let s = week_summary(&days, &f, &prep, 10.0, None, &VarietyRules::default());
        // Comidas distintas A y B; ingredientes: A(pollo, arroz) + B(pollo, brócoli) = 4, 3 con minutos.
        assert_eq!(s.effort.distinct_meals, 2);
        assert_eq!(s.effort.ingredients_total, 4);
        assert_eq!(s.effort.ingredients_with_minutes, 3);
        assert_eq!(s.effort.minutes, 35.0);
        assert!(s.effort.partial);
        let pollo = s
            .repeated_foods
            .iter()
            .find(|r| r.food_id == "pollo")
            .unwrap();
        assert_eq!((pollo.days, pollo.entries), (2, 3));
    }
}
