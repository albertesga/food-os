//! Informes semanal y mensual (Fase 10): lee los datos del rango y delega en `domain::reports`.
use std::collections::BTreeSet;

use rusqlite::Connection;

use super::{planner_repo, repo, tracking_repo};
use crate::domain::meals::NutrientValues;
use crate::domain::reports::{
    self, MonthlyReport, PlanActualRow, PlanActualSummary, PrepSummary, ReportInput,
    ShoppingSummary, TargetVersion, WeeklyReport,
};
use crate::domain::tracking::analytics::adherence;
use crate::domain::tracking::body::{self, MeasurementKind};
use crate::error::AppResult;

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn target_versions(conn: &Connection) -> AppResult<Vec<TargetVersion>> {
    Ok(conn
        .prepare_cached(
            "SELECT id, created_at, method, energy_kcal, protein_g, carbs_g, fat_g, fiber_g, vegetables_g, fruit_g
             FROM daily_nutrition_target ORDER BY id",
        )?
        .query_map([], |r| {
            Ok(TargetVersion {
                id: r.get(0)?,
                created_at: r.get(1)?,
                method: r.get(2)?,
                values: NutrientValues {
                    energy_kcal: r.get(3)?,
                    protein_g: r.get(4)?,
                    carbs_g: r.get(5)?,
                    fat_g: r.get(6)?,
                    fiber_g: r.get(7)?,
                    vegetables_g: r.get(8)?,
                    fruit_g: r.get(9)?,
                },
            })
        })?
        .collect::<Result<_, _>>()?)
}

fn favorites(conn: &Connection) -> AppResult<BTreeSet<i64>> {
    Ok(conn
        .prepare_cached("SELECT meal_id FROM meal_favorite")?
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?)
}

fn plan_summary(conn: &Connection, from: &str, to: &str) -> AppResult<PlanActualSummary> {
    let p = tracking_repo::plan_vs_actual(conn, from, to)?;
    Ok(PlanActualSummary {
        metrics: p
            .totals
            .into_iter()
            .map(|m| PlanActualRow {
                metric: m.metric,
                unit: m.unit,
                planned: m.planned,
                planned_partial: m.planned_partial,
                registered: m.registered,
                registered_partial: m.registered_partial,
            })
            .collect(),
        planned_meals: p.meals.planned,
        consumed: p.meals.consumed,
        skipped: p.meals.skipped,
        pending: p.meals.pending,
        unplanned: p.meals.unplanned,
        ingredient_changes: p.changes.len() as u32,
    })
}

fn slot_names(conn: &Connection) -> AppResult<Vec<String>> {
    Ok(planner_repo::slots(conn)?
        .into_iter()
        .map(|s| s.name)
        .collect())
}

pub fn monthly(conn: &Connection, month: &str) -> AppResult<MonthlyReport> {
    let (from, to) = reports::month_range(month)?;
    let data = tracking_repo::range_data(conn, &from, &to)?;
    let tolerance = planner_repo::get_settings(conn)?.tolerance_pct;
    let slots = slot_names(conn)?;
    let fav = favorites(conn)?;
    let now = repo::now(conn)?;
    // Toda la serie de peso hasta el final del mes, para que la SMA 7 tenga historia previa.
    let mut ms = tracking_repo::load_measurements(conn, "0000-01-01", &to)?;
    ms.reverse();
    let series = body::series(&ms);
    let weight = series
        .iter()
        .find(|s| s.kind == MeasurementKind::Weight && s.label.is_none());
    let versions = target_versions(conn)?;
    let plan = plan_summary(conn, &from, &to)?;
    let input = ReportInput {
        from: &from,
        to: &to,
        days: &data.days,
        intake: &data.intake,
        slots: &slots,
        skipped: &data.skipped,
        favorite_meals: &fav,
        adherence: adherence(&data.days, tolerance),
        tolerance_pct: tolerance,
        generated_at: &now,
        app_version: APP_VERSION,
    };
    Ok(reports::monthly(month, input, plan, weight, &versions))
}

fn shopping_summary(conn: &Connection, from: &str, to: &str) -> AppResult<ShoppingSummary> {
    let (lists, items, checked): (u32, u32, u32) = conn.query_row(
        "SELECT COUNT(DISTINCT l.id),
                COUNT(i.id) FILTER (WHERE i.removed = 0),
                COUNT(i.id) FILTER (WHERE i.removed = 0 AND i.checked = 1)
         FROM shopping_list l LEFT JOIN shopping_list_item i ON i.list_id = l.id
         WHERE substr(l.created_at, 1, 10) BETWEEN ?1 AND ?2",
        [from, to],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    Ok(ShoppingSummary {
        lists_created: lists,
        items,
        items_checked: checked,
    })
}

fn prep_summary(conn: &Connection, from: &str, to: &str) -> AppResult<PrepSummary> {
    let (batches, grams): (u32, f64) = conn.query_row(
        "SELECT COUNT(*), COALESCE(SUM(quantity_g), 0) FROM prep_batch WHERE prepared_on BETWEEN ?1 AND ?2",
        [from, to],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let linked: u32 = conn.query_row(
        "SELECT COUNT(*) FROM prep_batch_meal m JOIN prep_batch b ON b.id = m.batch_id
         WHERE b.prepared_on BETWEEN ?1 AND ?2",
        [from, to],
        |r| r.get(0),
    )?;
    Ok(PrepSummary {
        batches,
        grams,
        linked_meals: linked,
    })
}

pub fn weekly(conn: &Connection, date: &str) -> AppResult<WeeklyReport> {
    let (from, to) = reports::week_range(date)?;
    let data = tracking_repo::range_data(conn, &from, &to)?;
    let tolerance = planner_repo::get_settings(conn)?.tolerance_pct;
    let slots = slot_names(conn)?;
    let fav = favorites(conn)?;
    let now = repo::now(conn)?;
    let input = ReportInput {
        from: &from,
        to: &to,
        days: &data.days,
        intake: &data.intake,
        slots: &slots,
        skipped: &data.skipped,
        favorite_meals: &fav,
        adherence: vec![],
        tolerance_pct: tolerance,
        generated_at: &now,
        app_version: APP_VERSION,
    };
    Ok(reports::weekly(
        input,
        shopping_summary(conn, &from, &to)?,
        prep_summary(conn, &from, &to)?,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_in_memory;

    #[test]
    fn informes_vacios_no_fallan() {
        let c = open_in_memory();
        let m = monthly(&c, "2027-02").unwrap();
        assert_eq!(m.summary.days_in_range, 28);
        assert_eq!(m.summary.days_logged, 0);
        assert!(m.weight.is_none());
        assert!(m.averages.iter().all(|a| a.value.is_none()));
        let w = weekly(&c, "2027-02-10").unwrap();
        assert_eq!(
            (w.from.as_str(), w.to.as_str()),
            ("2027-02-08", "2027-02-14")
        );
        assert_eq!(w.days_without_logs.len(), 7);
        assert_eq!(w.shopping, ShoppingSummary::default());
    }
}
