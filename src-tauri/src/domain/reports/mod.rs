//! Informes semanal y mensual (Fase 10). Solo agregan lo que ya calculan las Fases 7–9 a partir de
//! registros inmutables: medias sobre días con registro, rankings, variedad, desviaciones frente al
//! objetivo, registros que faltan, tendencia de peso (SMA 7, performance-analytics metrics.md) y
//! versiones de objetivos. Sin puntuaciones, diagnósticos ni valoraciones de adecuación.
use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::domain::meals::NutrientValues;
use crate::domain::planner::dates;
use crate::domain::planner::totals::PlanMetric;
use crate::domain::tracking::analytics::{Adherence, DayPoint, MetricValue, VarietyRow};
use crate::domain::tracking::body::{MeasurementSeries, SeriesPoint};
use crate::domain::tracking::day::{group_tracking, FoodGroup, IntakeFacts};
use crate::domain::tracking::intake::{ItemChange, ValueKind};
use crate::error::{AppError, AppResult};

pub const NOTICE_NOT_MEDICAL: &str =
    "Este informe resume tus registros. No es una valoración médica ni diagnostica nada.";
pub const NOTICE_ADEQUACY: &str =
    "Cumplir objetivos de energía o macronutrientes no implica que la dieta sea nutricionalmente adecuada.";
pub const NOTICE_WEIGHT: &str =
    "La ingesta de un día no explica directamente una fluctuación concreta del peso.";
pub const NOTICE_AVERAGES: &str =
    "Las medias se calculan solo con los días que tienen registros; «≥» indica que algún alimento no tenía dato.";

pub const TOP_MEALS: usize = 10;
pub const TOP_INGREDIENTS: usize = 15;
/// Grupos con algo registrado: se considera presente con ≥ 1 g comestible (criterio FOOD OS, no
/// científico: solo evita contar restos de redondeo).
const GROUP_PRESENT_G: f64 = 1.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetVersion {
    pub id: i64,
    pub created_at: String,
    pub method: String,
    pub values: NutrientValues,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanActualSummary {
    pub metrics: Vec<PlanActualRow>,
    pub planned_meals: u32,
    pub consumed: u32,
    pub skipped: u32,
    pub pending: u32,
    pub unplanned: u32,
    pub ingredient_changes: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanActualRow {
    pub metric: PlanMetric,
    pub unit: String,
    pub planned: Option<f64>,
    pub planned_partial: bool,
    pub registered: Option<f64>,
    pub registered_partial: bool,
}

/// Todo lo que necesita un informe, ya leído de la BD.
pub struct ReportInput<'a> {
    pub from: &'a str,
    pub to: &'a str,
    /// Un punto por día del rango, en orden.
    pub days: &'a [DayPoint],
    /// Registros vigentes del rango.
    pub intake: &'a [IntakeFacts],
    /// Nombres de franja por posición (horario actual).
    pub slots: &'a [String],
    /// (fecha, posición de franja) omitidas en el plan.
    pub skipped: &'a [(String, usize)],
    pub favorite_meals: &'a BTreeSet<i64>,
    pub adherence: Vec<Adherence>,
    pub tolerance_pct: f64,
    pub generated_at: &'a str,
    pub app_version: &'a str,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub days_in_range: u32,
    pub days_logged: u32,
    pub days_complete: u32,
    pub entries: u32,
    pub consumed: u32,
    pub estimated: u32,
    pub imported: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AverageRow {
    pub metric: PlanMetric,
    pub unit: String,
    /// Media diaria sobre días con registro y dato; `None` = sin dato.
    pub value: Option<f64>,
    /// Algún día con dato parcial: la media es un mínimo («≥»).
    pub partial: bool,
    pub days_with_data: u32,
    /// Media del objetivo en esos mismos días (si hay objetivo).
    pub target: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SlotRow {
    pub slot: String,
    pub days_logged: u32,
    pub days_skipped: u32,
    pub days_in_range: u32,
    pub pct_logged: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MealRank {
    pub meal_id: Option<i64>,
    pub name: String,
    pub count: u32,
    pub favorite: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IngredientRank {
    pub food_id: String,
    pub name: String,
    pub entries: u32,
    /// Porción comestible total en g (ingredientes por 100 g).
    pub grams: f64,
    /// Total en ml (ingredientes por 100 ml).
    pub ml: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupTotal {
    pub group: FoodGroup,
    pub grams: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Variety {
    pub distinct_foods: u32,
    pub weekly: Vec<VarietyRow>,
    pub groups: Vec<GroupTotal>,
    pub groups_present: u32,
    pub groups_total: u32,
    pub measure: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WeightSection {
    pub measurements: u32,
    pub first: Option<SeriesPoint>,
    pub last: Option<SeriesPoint>,
    /// Diferencia de la media móvil (última − primera disponible en el rango).
    pub sma7_change: Option<f64>,
    pub unit: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetChange {
    pub version: TargetVersion,
    /// Diferencia frente a la versión anterior, orden de `PlanMetric::ALL`.
    pub diff: Vec<Option<f64>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetSection {
    pub at_start: Option<TargetVersion>,
    pub changes: Vec<TargetChange>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonthlyReport {
    pub month: String,
    pub from: String,
    pub to: String,
    pub generated_at: String,
    pub app_version: String,
    pub summary: Summary,
    pub averages: Vec<AverageRow>,
    pub slot_regularity: Vec<SlotRow>,
    pub top_meals: Vec<MealRank>,
    pub top_ingredients: Vec<IngredientRank>,
    pub variety: Variety,
    pub plan_vs_actual: PlanActualSummary,
    pub adherence: Vec<Adherence>,
    pub tolerance_pct: f64,
    pub weight: Option<WeightSection>,
    pub targets: TargetSection,
    pub notices: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeviationStatus {
    Ok,
    NoTarget,
    NoData,
    NoLog,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Deviation {
    pub metric: PlanMetric,
    pub registered: MetricValue,
    pub target: Option<f64>,
    /// Registrado − objetivo (unidad de la métrica).
    pub diff: Option<f64>,
    pub pct: Option<f64>,
    pub status: DeviationStatus,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WeeklyDay {
    pub date: String,
    pub has_log: bool,
    pub complete: bool,
    /// Día incompleto: las cifras pueden cambiar.
    pub provisional: bool,
    pub entries: u32,
    pub deviations: Vec<Deviation>,
    pub missing_slots: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShoppingSummary {
    pub lists_created: u32,
    pub items: u32,
    pub items_checked: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrepSummary {
    pub batches: u32,
    pub grams: f64,
    pub linked_meals: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WeeklyReport {
    pub week_start: String,
    pub from: String,
    pub to: String,
    pub generated_at: String,
    pub app_version: String,
    pub summary: Summary,
    pub days: Vec<WeeklyDay>,
    pub averages: Vec<AverageRow>,
    pub days_without_logs: Vec<String>,
    pub top_meals: Vec<MealRank>,
    pub shopping: ShoppingSummary,
    pub prep: PrepSummary,
    pub tolerance_pct: f64,
    pub notices: Vec<String>,
}

/// Rango del mes `YYYY-MM`.
pub fn month_range(month: &str) -> AppResult<(String, String)> {
    let bad = || AppError::validation("month", "Mes no válido (AAAA-MM).");
    let (y, m) = month.split_once('-').ok_or_else(bad)?;
    let (y, m): (i32, u32) = (y.parse().map_err(|_| bad())?, m.parse().map_err(|_| bad())?);
    if !(1..=12).contains(&m) || !(1900..=9999).contains(&y) || month.len() != 7 {
        return Err(bad());
    }
    let first = format!("{y:04}-{m:02}-01");
    let next = if m == 12 {
        format!("{:04}-01-01", y + 1)
    } else {
        format!("{y:04}-{:02}-01", m + 1)
    };
    let last = dates::parse("month", &next)? - 1;
    Ok((first, dates::format(last)))
}

/// Rango lunes–domingo de la semana que contiene `date`.
pub fn week_range(date: &str) -> AppResult<(String, String)> {
    let d = dates::week_start(dates::parse("weekStart", date)?);
    Ok((dates::format(d), dates::format(d + 6)))
}

pub fn summary(days: &[DayPoint], intake: &[IntakeFacts]) -> Summary {
    let count = |k: ValueKind| intake.iter().filter(|f| f.value_kind == k).count() as u32;
    Summary {
        days_in_range: days.len() as u32,
        days_logged: days.iter().filter(|d| d.has_log).count() as u32,
        days_complete: days.iter().filter(|d| d.has_log && d.complete).count() as u32,
        entries: intake.len() as u32,
        consumed: count(ValueKind::Consumed),
        estimated: count(ValueKind::Estimated),
        imported: count(ValueKind::Imported),
    }
}

/// Media diaria por métrica sobre días con registro y dato.
pub fn averages(days: &[DayPoint]) -> Vec<AverageRow> {
    PlanMetric::ALL
        .iter()
        .map(|&m| {
            let i = m as usize;
            let with: Vec<&DayPoint> = days
                .iter()
                .filter(|d| d.has_log && d.registered[i].value.is_some())
                .collect();
            let n = with.len();
            let mean =
                |xs: Vec<f64>| (!xs.is_empty()).then(|| xs.iter().sum::<f64>() / xs.len() as f64);
            let targets: Vec<f64> = with.iter().filter_map(|d| d.targets[i]).collect();
            AverageRow {
                metric: m,
                unit: m.unit().into(),
                value: mean(with.iter().filter_map(|d| d.registered[i].value).collect()),
                partial: with.iter().any(|d| d.registered[i].partial),
                days_with_data: n as u32,
                target: if targets.len() == n {
                    mean(targets)
                } else {
                    None
                },
            }
        })
        .collect()
}

pub fn slot_regularity(
    days: &[DayPoint],
    intake: &[IntakeFacts],
    slots: &[String],
    skipped: &[(String, usize)],
) -> Vec<SlotRow> {
    let n = days.len() as u32;
    slots
        .iter()
        .enumerate()
        .map(|(pos, name)| {
            let logged: BTreeSet<&str> = intake
                .iter()
                .filter(|f| f.slot_position == Some(pos))
                .map(|f| f.date.as_str())
                .collect();
            let sk: BTreeSet<&str> = skipped
                .iter()
                .filter(|(d, s)| *s == pos && !logged.contains(d.as_str()))
                .map(|(d, _)| d.as_str())
                .collect();
            SlotRow {
                slot: name.clone(),
                days_logged: logged.len() as u32,
                days_skipped: sk.len() as u32,
                days_in_range: n,
                pct_logged: if n == 0 {
                    0.0
                } else {
                    logged.len() as f64 / n as f64 * 100.0
                },
            }
        })
        .collect()
}

/// Comidas más registradas (por comida guardada; las construidas, por su nombre).
pub fn top_meals(intake: &[IntakeFacts], favorites: &BTreeSet<i64>, limit: usize) -> Vec<MealRank> {
    let mut by: BTreeMap<(Option<i64>, String), u32> = BTreeMap::new();
    for f in intake {
        let key = match f.meal_id {
            Some(id) => (Some(id), String::new()),
            None if f.items.len() > 1 => (None, f.label.clone()),
            None => continue,
        };
        *by.entry(key).or_default() += 1;
    }
    let names: BTreeMap<i64, &str> = intake
        .iter()
        .filter_map(|f| f.meal_id.map(|id| (id, f.label.as_str())))
        .collect();
    let mut v: Vec<MealRank> = by
        .into_iter()
        .map(|((id, label), count)| MealRank {
            meal_id: id,
            name: id
                .and_then(|i| names.get(&i).map(|s| s.to_string()))
                .unwrap_or(label),
            count,
            favorite: id.is_some_and(|i| favorites.contains(&i)),
        })
        .collect();
    v.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.name.cmp(&b.name)));
    v.truncate(limit);
    v
}

pub fn top_ingredients(intake: &[IntakeFacts], limit: usize) -> Vec<IngredientRank> {
    let mut by: BTreeMap<String, IngredientRank> = BTreeMap::new();
    for f in intake {
        let mut seen = BTreeSet::new();
        for i in f.items.iter().filter(|i| i.change != ItemChange::Removed) {
            let r = by
                .entry(i.food_id.clone())
                .or_insert_with(|| IngredientRank {
                    food_id: i.food_id.clone(),
                    name: i.food_name.clone(),
                    entries: 0,
                    grams: 0.0,
                    ml: 0.0,
                });
            if seen.insert(i.food_id.as_str()) {
                r.entries += 1;
            }
            if i.per_100ml {
                r.ml += i.edible;
            } else {
                r.grams += i.edible;
            }
        }
    }
    let mut v: Vec<IngredientRank> = by.into_values().collect();
    v.sort_by(|a, b| {
        b.entries
            .cmp(&a.entries)
            .then(b.grams.total_cmp(&a.grams))
            .then_with(|| a.name.cmp(&b.name))
    });
    v.truncate(limit);
    v
}

pub fn variety(intake: &[IntakeFacts], weekly: Vec<VarietyRow>) -> Variety {
    let distinct: BTreeSet<&str> = intake
        .iter()
        .flat_map(|f| f.items.iter())
        .filter(|i| i.change != ItemChange::Removed)
        .map(|i| i.food_id.as_str())
        .collect();
    let g = group_tracking(intake);
    Variety {
        distinct_foods: distinct.len() as u32,
        weekly,
        groups_total: crate::domain::tracking::day::FoodGroup::ALL.len() as u32,
        groups_present: g
            .groups
            .iter()
            .filter(|r| r.grams >= GROUP_PRESENT_G)
            .count() as u32,
        groups: g
            .groups
            .into_iter()
            .map(|r| GroupTotal {
                group: r.group,
                grams: r.grams,
            })
            .collect(),
        measure: g.measure,
    }
}

/// Alimentos distintos por semana (lunes) dentro del rango.
pub fn weekly_variety(intake: &[IntakeFacts]) -> Vec<VarietyRow> {
    let mut weeks: BTreeMap<String, BTreeSet<&str>> = BTreeMap::new();
    for f in intake {
        let Ok(d) = dates::parse("date", &f.date) else {
            continue;
        };
        let set = weeks
            .entry(dates::format(dates::week_start(d)))
            .or_default();
        for i in f.items.iter().filter(|i| i.change != ItemChange::Removed) {
            set.insert(i.food_id.as_str());
        }
    }
    weeks
        .into_iter()
        .map(|(week_start, s)| VarietyRow {
            week_start,
            distinct_foods: s.len() as u32,
        })
        .collect()
}

/// Peso en el rango: primer y último valor diario y cambio de la SMA 7. `None` sin medidas.
// Fuente: performance-analytics/references/metrics.md («Media móvil simple 7 d», estándar).
pub fn weight(series: Option<&MeasurementSeries>, from: &str, to: &str) -> Option<WeightSection> {
    let s = series?;
    let pts: Vec<&SeriesPoint> = s
        .points
        .iter()
        .filter(|p| p.date.as_str() >= from && p.date.as_str() <= to)
        .collect();
    if pts.is_empty() {
        return None;
    }
    let smas: Vec<f64> = pts.iter().filter_map(|p| p.sma7).collect();
    Some(WeightSection {
        measurements: pts.len() as u32,
        first: pts.first().map(|p| (*p).clone()),
        last: pts.last().map(|p| (*p).clone()),
        sma7_change: (smas.len() >= 2).then(|| smas[smas.len() - 1] - smas[0]),
        unit: s.unit.clone(),
    })
}

/// Versión vigente al empezar el rango y versiones creadas dentro, con la diferencia por métrica.
pub fn target_changes(versions: &[TargetVersion], from: &str, to: &str) -> TargetSection {
    let start = format!("{from}T00:00:00");
    let end = format!("{to}T23:59:59.999Z");
    let at_start = versions
        .iter()
        .rev()
        .find(|v| v.created_at.as_str() < start.as_str())
        .cloned();
    let mut prev = at_start.clone();
    let mut changes = Vec::new();
    for v in versions.iter().filter(|v| {
        v.created_at.as_str() >= start.as_str() && v.created_at.as_str() <= end.as_str()
    }) {
        let diff = PlanMetric::ALL
            .iter()
            .map(|m| match (&prev, m.of(&v.values)) {
                (Some(p), Some(now)) => m.of(&p.values).map(|before| now - before),
                _ => None,
            })
            .collect();
        changes.push(TargetChange {
            version: v.clone(),
            diff,
        });
        prev = Some(v.clone());
    }
    TargetSection { at_start, changes }
}

fn deviations(d: &DayPoint) -> Vec<Deviation> {
    PlanMetric::ALL
        .iter()
        .map(|&m| {
            let i = m as usize;
            let reg = d.registered[i];
            let target = d.targets[i];
            let (diff, pct, status) = if !d.has_log {
                (None, None, DeviationStatus::NoLog)
            } else if target.is_none() {
                (None, None, DeviationStatus::NoTarget)
            } else if reg.value.is_none() {
                (None, None, DeviationStatus::NoData)
            } else {
                let (v, t) = (reg.value.unwrap_or(0.0), target.unwrap_or(0.0));
                let diff = v - t;
                (
                    Some(diff),
                    (t > 0.0).then(|| diff / t * 100.0),
                    DeviationStatus::Ok,
                )
            };
            Deviation {
                metric: m,
                registered: reg,
                target,
                diff,
                pct,
                status,
            }
        })
        .collect()
}

fn missing_slots(
    date: &str,
    intake: &[IntakeFacts],
    slots: &[String],
    skipped: &[(String, usize)],
) -> Vec<String> {
    slots
        .iter()
        .enumerate()
        .filter(|(pos, _)| {
            !intake
                .iter()
                .any(|f| f.date == date && f.slot_position == Some(*pos))
                && !skipped.iter().any(|(d, s)| d == date && s == pos)
        })
        .map(|(_, n)| n.clone())
        .collect()
}

pub fn monthly(
    month: &str,
    input: ReportInput,
    plan: PlanActualSummary,
    weight_series: Option<&MeasurementSeries>,
    versions: &[TargetVersion],
) -> MonthlyReport {
    let weight = weight(weight_series, input.from, input.to);
    let mut notices = vec![
        NOTICE_NOT_MEDICAL.to_string(),
        NOTICE_ADEQUACY.to_string(),
        NOTICE_AVERAGES.to_string(),
    ];
    if weight.is_some() {
        notices.push(NOTICE_WEIGHT.into());
    }
    MonthlyReport {
        month: month.into(),
        from: input.from.into(),
        to: input.to.into(),
        generated_at: input.generated_at.into(),
        app_version: input.app_version.into(),
        summary: summary(input.days, input.intake),
        averages: averages(input.days),
        slot_regularity: slot_regularity(input.days, input.intake, input.slots, input.skipped),
        top_meals: top_meals(input.intake, input.favorite_meals, TOP_MEALS),
        top_ingredients: top_ingredients(input.intake, TOP_INGREDIENTS),
        variety: variety(input.intake, weekly_variety(input.intake)),
        plan_vs_actual: plan,
        adherence: input.adherence,
        tolerance_pct: input.tolerance_pct,
        weight,
        targets: target_changes(versions, input.from, input.to),
        notices,
    }
}

pub fn weekly(input: ReportInput, shopping: ShoppingSummary, prep: PrepSummary) -> WeeklyReport {
    let days = input
        .days
        .iter()
        .map(|d| WeeklyDay {
            date: d.date.clone(),
            has_log: d.has_log,
            complete: d.complete,
            provisional: d.has_log && !d.complete,
            entries: input.intake.iter().filter(|f| f.date == d.date).count() as u32,
            deviations: deviations(d),
            missing_slots: missing_slots(&d.date, input.intake, input.slots, input.skipped),
        })
        .collect();
    WeeklyReport {
        week_start: input.from.into(),
        from: input.from.into(),
        to: input.to.into(),
        generated_at: input.generated_at.into(),
        app_version: input.app_version.into(),
        summary: summary(input.days, input.intake),
        days,
        averages: averages(input.days),
        days_without_logs: input
            .days
            .iter()
            .filter(|d| !d.has_log)
            .map(|d| d.date.clone())
            .collect(),
        top_meals: top_meals(input.intake, input.favorite_meals, 5),
        shopping,
        prep,
        tolerance_pct: input.tolerance_pct,
        notices: vec![
            NOTICE_NOT_MEDICAL.into(),
            NOTICE_ADEQUACY.into(),
            NOTICE_AVERAGES.into(),
        ],
    }
}

#[cfg(test)]
mod tests;
