//! Analítica histórica de lo registrado: periodos, medias semanales y mensuales, tendencia con media
//! móvil simple de 7 valores (performance-analytics, references/metrics.md: «Media móvil simple
//! 7 d»), frecuencia por franja, comidas más registradas, variedad y adherencia por objetivo.
//! Fuente: metrics.md «Media móvil simple 7 d» (estándar, sin ID).
//! La adherencia usa la tolerancia del planificador (Fase 7): criterio de FOOD OS, no científico.
use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::domain::planner::dates;
use crate::domain::planner::totals::PlanMetric;
use crate::error::AppResult;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Period {
    Days7,
    Days30,
    Days90,
    Months6,
    Year1,
    All,
}

/// Máximo de días por consulta («todo»): 10 años.
pub const MAX_DAYS: i64 = 3660;
pub const SMA_WINDOW: usize = 7;

impl Period {
    /// Nº de días del periodo terminando hoy. 6 meses = 182 días; 1 año = 365 días.
    pub fn days(self) -> Option<i64> {
        match self {
            Period::Days7 => Some(7),
            Period::Days30 => Some(30),
            Period::Days90 => Some(90),
            Period::Months6 => Some(182),
            Period::Year1 => Some(365),
            Period::All => None,
        }
    }
}

/// Rango `[from, to]` del periodo. «Todo» empieza en el primer registro (o hoy si no hay).
pub fn period_range(p: Period, today: &str, first: Option<&str>) -> AppResult<(String, String)> {
    let t = dates::parse("today", today)?;
    let from = match p.days() {
        Some(n) => t - (n - 1),
        None => match first {
            Some(f) => dates::parse("first", f)?.max(t - (MAX_DAYS - 1)).min(t),
            None => t,
        },
    };
    Ok((dates::format(from), today.into()))
}

/// Media móvil simple: en cada punto con valor, media de los últimos `window` valores disponibles
/// (incluido el actual). `None` hasta reunir `window` valores.
pub fn sma(values: &[Option<f64>], window: usize) -> Vec<Option<f64>> {
    let mut seen: Vec<f64> = Vec::new();
    values
        .iter()
        .map(|v| {
            let x = (*v)?;
            seen.push(x);
            if seen.len() < window {
                return None;
            }
            let last = &seen[seen.len() - window..];
            Some(last.iter().sum::<f64>() / window as f64)
        })
        .collect()
}

/// Valor de una métrica en un día. `partial` = algún registro sin dato para esa métrica.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MetricValue {
    pub value: Option<f64>,
    pub partial: bool,
}

/// Resumen de un día para la analítica (orden de `PlanMetric::ALL`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DayPoint {
    pub date: String,
    pub has_log: bool,
    pub complete: bool,
    pub has_estimated: bool,
    /// Registrado (consumido + estimado + importado).
    pub registered: Vec<MetricValue>,
    pub targets: Vec<Option<f64>>,
}

/// Registro para frecuencia, favoritas y variedad.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogPoint {
    pub date: String,
    pub slot_name: Option<String>,
    pub meal_id: Option<i64>,
    pub meal_name: Option<String>,
    pub food_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BucketAverage {
    /// Lunes de la semana (AAAA-MM-DD) o mes (AAAA-MM).
    pub key: String,
    pub days_in_range: u32,
    pub days_logged: u32,
    pub days_incomplete: u32,
    /// Media sobre los días con registro y dato; `None` si no hay ninguno.
    pub averages: Vec<Option<f64>>,
    /// Algún día con dato parcial en esa métrica.
    pub partial: Vec<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrendPoint {
    pub date: String,
    pub energy_kcal: Option<f64>,
    pub energy_sma7: Option<f64>,
    pub protein_g: Option<f64>,
    pub protein_sma7: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Adherence {
    pub metric: PlanMetric,
    /// Días completos con objetivo y dato completo.
    pub days_evaluated: u32,
    pub days_within: u32,
    pub days_under: u32,
    pub days_over: u32,
    pub pct_within: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CountRow {
    pub key: String,
    pub label: String,
    pub count: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VarietyRow {
    pub week_start: String,
    pub distinct_foods: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Analytics {
    pub period: Period,
    pub from: String,
    pub to: String,
    pub days: Vec<DayPoint>,
    pub days_logged: u32,
    pub days_incomplete: u32,
    pub weekly: Vec<BucketAverage>,
    pub monthly: Vec<BucketAverage>,
    pub trend: Vec<TrendPoint>,
    pub adherence: Vec<Adherence>,
    pub tolerance_pct: f64,
    pub slot_frequency: Vec<CountRow>,
    pub favorite_meals: Vec<CountRow>,
    pub variety: Vec<VarietyRow>,
}

fn buckets(days: &[DayPoint], key: impl Fn(&str) -> String) -> Vec<BucketAverage> {
    let mut groups: BTreeMap<String, Vec<&DayPoint>> = BTreeMap::new();
    for d in days {
        groups.entry(key(&d.date)).or_default().push(d);
    }
    groups
        .into_iter()
        .map(|(k, ds)| {
            let logged: Vec<&&DayPoint> = ds.iter().filter(|d| d.has_log).collect();
            let n = PlanMetric::ALL.len();
            let mut averages = Vec::with_capacity(n);
            let mut partial = Vec::with_capacity(n);
            for m in 0..n {
                let vals: Vec<f64> = logged
                    .iter()
                    .filter_map(|d| d.registered[m].value)
                    .collect();
                averages.push(if vals.is_empty() {
                    None
                } else {
                    Some(vals.iter().sum::<f64>() / vals.len() as f64)
                });
                partial.push(logged.iter().any(|d| d.registered[m].partial));
            }
            BucketAverage {
                key: k,
                days_in_range: ds.len() as u32,
                days_logged: logged.len() as u32,
                days_incomplete: logged.iter().filter(|d| !d.complete).count() as u32,
                averages,
                partial,
            }
        })
        .collect()
}

fn week_key(date: &str) -> String {
    dates::parse("date", date)
        .map(|d| dates::format(dates::week_start(d)))
        .unwrap_or_default()
}

pub fn adherence(days: &[DayPoint], tolerance_pct: f64) -> Vec<Adherence> {
    PlanMetric::ALL
        .iter()
        .map(|&m| {
            let i = m as usize;
            let (mut n, mut within, mut under, mut over) = (0, 0, 0, 0);
            for d in days.iter().filter(|d| d.has_log && d.complete) {
                let (
                    Some(t),
                    MetricValue {
                        value: Some(v),
                        partial: false,
                    },
                ) = (d.targets[i], d.registered[i])
                else {
                    continue;
                };
                if t <= 0.0 {
                    continue;
                }
                n += 1;
                let tol = t * tolerance_pct / 100.0;
                if v < t - tol {
                    under += 1;
                } else if v > t + tol {
                    over += 1;
                } else {
                    within += 1;
                }
            }
            Adherence {
                metric: m,
                days_evaluated: n,
                days_within: within,
                days_under: under,
                days_over: over,
                pct_within: (n > 0).then(|| within as f64 / n as f64 * 100.0),
            }
        })
        .collect()
}

pub fn analytics(
    period: Period,
    from: &str,
    to: &str,
    days: Vec<DayPoint>,
    logs: &[LogPoint],
    tolerance_pct: f64,
) -> Analytics {
    let energy: Vec<Option<f64>> = days
        .iter()
        .map(|d| {
            d.registered[PlanMetric::EnergyKcal as usize]
                .value
                .filter(|_| d.has_log)
        })
        .collect();
    let protein: Vec<Option<f64>> = days
        .iter()
        .map(|d| {
            d.registered[PlanMetric::ProteinG as usize]
                .value
                .filter(|_| d.has_log)
        })
        .collect();
    let (es, ps) = (sma(&energy, SMA_WINDOW), sma(&protein, SMA_WINDOW));
    let trend = days
        .iter()
        .enumerate()
        .map(|(k, d)| TrendPoint {
            date: d.date.clone(),
            energy_kcal: energy[k],
            energy_sma7: es[k],
            protein_g: protein[k],
            protein_sma7: ps[k],
        })
        .collect();

    let mut slots: BTreeMap<String, u32> = BTreeMap::new();
    let mut meals: BTreeMap<i64, (String, u32)> = BTreeMap::new();
    let mut weeks: BTreeMap<String, BTreeSet<&str>> = BTreeMap::new();
    for l in logs {
        *slots
            .entry(l.slot_name.clone().unwrap_or_default())
            .or_default() += 1;
        if let Some(id) = l.meal_id {
            let e = meals
                .entry(id)
                .or_insert_with(|| (l.meal_name.clone().unwrap_or_default(), 0));
            e.1 += 1;
        }
        weeks
            .entry(week_key(&l.date))
            .or_default()
            .extend(l.food_ids.iter().map(String::as_str));
    }
    let mut slot_frequency: Vec<CountRow> = slots
        .into_iter()
        .map(|(k, c)| CountRow {
            label: if k.is_empty() {
                "Sin franja".into()
            } else {
                k.clone()
            },
            key: k,
            count: c,
        })
        .collect();
    slot_frequency.sort_by(|a, b| b.count.cmp(&a.count).then(a.key.cmp(&b.key)));
    let mut favorite_meals: Vec<CountRow> = meals
        .into_iter()
        .map(|(id, (name, c))| CountRow {
            key: id.to_string(),
            label: name,
            count: c,
        })
        .collect();
    favorite_meals.sort_by(|a, b| b.count.cmp(&a.count).then(a.label.cmp(&b.label)));
    favorite_meals.truncate(10);

    Analytics {
        period,
        from: from.into(),
        to: to.into(),
        days_logged: days.iter().filter(|d| d.has_log).count() as u32,
        days_incomplete: days.iter().filter(|d| d.has_log && !d.complete).count() as u32,
        weekly: buckets(&days, week_key),
        monthly: buckets(&days, |d| d[..7].to_string()),
        adherence: adherence(&days, tolerance_pct),
        tolerance_pct,
        trend,
        slot_frequency,
        favorite_meals,
        variety: weeks
            .into_iter()
            .map(|(w, s)| VarietyRow {
                week_start: w,
                distinct_foods: s.len() as u32,
            })
            .collect(),
        days,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(date: &str, kcal: Option<f64>, complete: bool, target: Option<f64>) -> DayPoint {
        let n = PlanMetric::ALL.len();
        let mut registered = vec![
            MetricValue {
                value: None,
                partial: false
            };
            n
        ];
        registered[0] = MetricValue {
            value: kcal,
            partial: false,
        };
        let mut targets = vec![None; n];
        targets[0] = target;
        DayPoint {
            date: date.into(),
            has_log: kcal.is_some(),
            complete,
            has_estimated: false,
            registered,
            targets,
        }
    }

    #[test]
    fn media_movil_de_7_valores() {
        let v: Vec<Option<f64>> = [1800.0, 2000.0, 2200.0, 1900.0, 2100.0, 2000.0, 2000.0]
            .iter()
            .map(|x| Some(*x))
            .collect();
        let s = sma(&v, 7);
        assert_eq!(s[5], None);
        assert!((s[6].unwrap() - 2000.0).abs() < 1e-9);
        // Huecos: se usan los últimos valores disponibles y el hueco queda sin valor.
        let mut g = v.clone();
        g.insert(3, None);
        let s = sma(&g, 7);
        assert_eq!(s[3], None);
        assert!((s[7].unwrap() - 2000.0).abs() < 1e-9);
        let w = [80.0, 80.4, 79.8, 80.2, 80.6, 80.0, 80.4].map(Some);
        assert!((sma(&w, 7)[6].unwrap() - 80.2).abs() < 1e-9);
    }

    #[test]
    fn media_semanal_solo_dias_con_registro() {
        // Semana del lunes 2026-12-07: 5 días con 2000 kcal y 2 sin registro.
        let days: Vec<DayPoint> = (7..=13)
            .map(|d| {
                let k = if d <= 11 { Some(2000.0) } else { None };
                day(&format!("2026-12-{d:02}"), k, true, None)
            })
            .collect();
        let w = buckets(&days, week_key);
        assert_eq!(w.len(), 1);
        assert_eq!(w[0].key, "2026-12-07");
        assert_eq!((w[0].days_in_range, w[0].days_logged), (7, 5));
        assert_eq!(w[0].averages[0], Some(2000.0));
        let m = buckets(&days, |d| d[..7].to_string());
        assert_eq!(m[0].key, "2026-12");
    }

    #[test]
    fn adherencia_por_objetivo() {
        let days = vec![
            day("2026-12-01", Some(1950.0), true, Some(2000.0)),
            day("2026-12-02", Some(2300.0), true, Some(2000.0)),
            day("2026-12-03", Some(2050.0), true, Some(2000.0)),
            day("2026-12-04", Some(1700.0), true, Some(2000.0)),
            // Incompleto: no se evalúa.
            day("2026-12-05", Some(900.0), false, Some(2000.0)),
        ];
        let a = &adherence(&days, 10.0)[0];
        assert_eq!((a.days_evaluated, a.days_within), (4, 2));
        assert_eq!((a.days_under, a.days_over), (1, 1));
        assert_eq!(a.pct_within, Some(50.0));
        // Sin objetivo: nada que evaluar.
        assert_eq!(adherence(&days, 10.0)[1].days_evaluated, 0);
    }

    #[test]
    fn periodos() {
        let (f, t) = period_range(Period::Days7, "2026-12-10", None).unwrap();
        assert_eq!((f.as_str(), t.as_str()), ("2026-12-04", "2026-12-10"));
        let (f, _) = period_range(Period::All, "2026-12-10", Some("2026-01-01")).unwrap();
        assert_eq!(f, "2026-01-01");
        let (f, _) = period_range(Period::All, "2026-12-10", None).unwrap();
        assert_eq!(f, "2026-12-10");
    }

    #[test]
    fn frecuencia_favoritas_y_variedad() {
        let l = |date: &str, slot: &str, meal: Option<i64>, foods: &[&str]| LogPoint {
            date: date.into(),
            slot_name: Some(slot.into()),
            meal_id: meal,
            meal_name: meal.map(|m| format!("M{m}")),
            food_ids: foods.iter().map(|s| s.to_string()).collect(),
        };
        let logs = vec![
            l("2026-12-07", "Comida", Some(1), &["a", "b"]),
            l("2026-12-08", "Comida", Some(1), &["a", "c"]),
            l("2026-12-08", "Cena", Some(2), &["d"]),
            l("2026-12-14", "Cena", None, &["a"]),
        ];
        let a = analytics(
            Period::Days30,
            "2026-12-01",
            "2026-12-14",
            vec![],
            &logs,
            10.0,
        );
        assert_eq!(a.slot_frequency[0].count, 2);
        assert_eq!(a.favorite_meals[0].label, "M1");
        assert_eq!(a.favorite_meals[0].count, 2);
        assert_eq!(a.variety[0].distinct_foods, 4);
        assert_eq!(a.variety[1].distinct_foods, 1);
    }
}
