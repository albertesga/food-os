use super::*;
use crate::domain::engine::food::CulinaryRole;
use crate::domain::tracking::body::MeasurementKind;
use crate::domain::tracking::day::tests::facts;
use crate::domain::tracking::intake::ItemFact;

fn mv(v: Option<f64>, partial: bool) -> MetricValue {
    MetricValue { value: v, partial }
}

fn day(
    date: &str,
    has_log: bool,
    complete: bool,
    kcal: Option<f64>,
    target: Option<f64>,
) -> DayPoint {
    let mut registered = vec![mv(None, false); 7];
    registered[0] = mv(kcal, false);
    let mut targets = vec![None; 7];
    targets[0] = target;
    DayPoint {
        date: date.into(),
        has_log,
        complete,
        has_estimated: false,
        registered,
        targets,
    }
}

fn item(food: &str, g: f64, role: Option<CulinaryRole>) -> ItemFact {
    ItemFact {
        food_id: food.into(),
        food_name: food.to_uppercase(),
        role,
        edible: g,
        per_100ml: false,
        whole_grain: None,
        change: ItemChange::None,
        planned_position: None,
        planned_food_id: None,
        planned_food_name: None,
        planned_edible: None,
    }
}

#[test]
fn rangos_de_mes_y_semana() {
    assert_eq!(
        month_range("2027-02").unwrap(),
        ("2027-02-01".into(), "2027-02-28".into())
    );
    assert_eq!(month_range("2028-02").unwrap().1, "2028-02-29");
    assert_eq!(month_range("2026-12").unwrap().1, "2026-12-31");
    assert!(month_range("2026-13").is_err());
    assert!(month_range("2026-1").is_err());
    // 2026-12-10 es jueves: semana del lunes 7 al domingo 13.
    assert_eq!(
        week_range("2026-12-10").unwrap(),
        ("2026-12-07".into(), "2026-12-13".into())
    );
}

#[test]
fn medias_solo_con_dias_registrados() {
    // 30 días, 20 con registro que suman 40 000 kcal → 2000 kcal/día.
    let days: Vec<DayPoint> = (1..=30)
        .map(|d| {
            let date = format!("2027-04-{d:02}");
            if d <= 20 {
                day(&date, true, true, Some(2000.0), Some(2200.0))
            } else {
                day(&date, false, false, None, Some(2200.0))
            }
        })
        .collect();
    let a = averages(&days);
    assert_eq!(a[0].value, Some(2000.0));
    assert_eq!(a[0].days_with_data, 20);
    assert_eq!(a[0].target, Some(2200.0));
    assert!(!a[0].partial);
    // Sin dato de fibra: None, nunca 0.
    assert_eq!(a[PlanMetric::FiberG as usize].value, None);
    let s = summary(&days, &[]);
    assert_eq!((s.days_in_range, s.days_logged), (30, 20));
}

#[test]
fn media_parcial_marcada() {
    let mut d = day("2027-04-01", true, true, Some(1800.0), None);
    d.registered[PlanMetric::FiberG as usize] = mv(Some(12.0), true);
    let a = averages(&[d]);
    assert!(a[PlanMetric::FiberG as usize].partial);
    assert_eq!(a[PlanMetric::FiberG as usize].target, None);
}

#[test]
fn rankings_variedad_y_regularidad() {
    let mut a = facts(1, ValueKind::Consumed, Some(0), 500.0);
    a.date = "2027-04-01".into();
    a.meal_id = Some(7);
    a.label = "Bol de avena".into();
    a.items = vec![
        item("avena", 60.0, Some(CulinaryRole::Carbohydrate)),
        item("fresa", 100.0, Some(CulinaryRole::Fruit)),
    ];
    let mut b = a.clone();
    b.id = 2;
    b.date = "2027-04-02".into();
    let mut c = facts(3, ValueKind::Estimated, Some(1), 700.0);
    c.date = "2027-04-02".into();
    c.items = vec![
        item("brocoli", 150.0, Some(CulinaryRole::Vegetable)),
        item("fresa", 50.0, Some(CulinaryRole::Fruit)),
    ];
    let intake = vec![a, b, c];
    let fav: BTreeSet<i64> = [7].into();
    let m = top_meals(&intake, &fav, 10);
    assert_eq!(m.len(), 2);
    assert_eq!(
        (m[0].name.as_str(), m[0].count, m[0].favorite),
        ("Bol de avena", 2, true)
    );
    let ing = top_ingredients(&intake, 15);
    assert_eq!(ing[0].food_id, "fresa");
    assert_eq!((ing[0].entries, ing[0].grams), (3, 250.0));
    let v = variety(&intake, weekly_variety(&intake));
    assert_eq!(v.distinct_foods, 3);
    assert_eq!(v.groups_present, 2); // verdura y fruta; la avena sin marca no cuenta como integral
    let days = vec![
        day("2027-04-01", true, false, None, None),
        day("2027-04-02", true, true, None, None),
    ];
    let slots = vec!["Desayuno".to_string(), "Comida".to_string()];
    let skipped = vec![("2027-04-01".to_string(), 1)];
    let r = slot_regularity(&days, &intake, &slots, &skipped);
    assert_eq!((r[0].days_logged, r[0].pct_logged), (2, 100.0));
    assert_eq!((r[1].days_logged, r[1].days_skipped), (1, 1));
}

#[test]
fn desviaciones_y_faltantes() {
    let mut f = facts(1, ValueKind::Consumed, Some(0), 500.0);
    f.date = "2027-04-07".into();
    let d = day("2027-04-07", true, false, Some(2100.0), Some(2000.0));
    let slots = vec![
        "Desayuno".to_string(),
        "Comida".to_string(),
        "Cena".to_string(),
    ];
    let skipped = vec![("2027-04-07".to_string(), 1)];
    let input = ReportInput {
        from: "2027-04-05",
        to: "2027-04-11",
        days: &[d],
        intake: &[f],
        slots: &slots,
        skipped: &skipped,
        favorite_meals: &BTreeSet::new(),
        adherence: vec![],
        tolerance_pct: 10.0,
        generated_at: "2027-04-12T08:00:00Z",
        app_version: "0.1.0",
    };
    let w = weekly(input, ShoppingSummary::default(), PrepSummary::default());
    let wd = &w.days[0];
    assert!(wd.provisional);
    assert_eq!(wd.missing_slots, vec!["Cena".to_string()]);
    let e = &wd.deviations[0];
    assert_eq!((e.diff, e.status), (Some(100.0), DeviationStatus::Ok));
    assert!((e.pct.unwrap() - 5.0).abs() < 1e-9);
    // Fibra sin objetivo: «sin objetivo», no 0.
    assert_eq!(
        wd.deviations[PlanMetric::FiberG as usize].status,
        DeviationStatus::NoTarget
    );
    assert!(w
        .notices
        .iter()
        .any(|n| n.contains("nutricionalmente adecuada")));
}

#[test]
fn peso_y_objetivos() {
    let series = MeasurementSeries {
        kind: MeasurementKind::Weight,
        label: None,
        unit: "kg".into(),
        points: (1..=10)
            .map(|d| SeriesPoint {
                date: format!("2027-04-{d:02}"),
                value: 80.0 - d as f64 * 0.1,
                sma7: (d >= 7).then_some(80.0 - d as f64 * 0.1 + 0.3),
            })
            .collect(),
    };
    let w = weight(Some(&series), "2027-04-01", "2027-04-30").unwrap();
    assert_eq!(w.measurements, 10);
    assert!((w.sma7_change.unwrap() + 0.3).abs() < 1e-9);
    assert!(weight(None, "2027-04-01", "2027-04-30").is_none());
    assert!(weight(Some(&series), "2027-05-01", "2027-05-31").is_none());

    let v = |id, at: &str, kcal| TargetVersion {
        id,
        created_at: at.into(),
        method: "manual".into(),
        values: NutrientValues {
            energy_kcal: Some(kcal),
            ..Default::default()
        },
    };
    let versions = vec![
        v(1, "2027-03-01T10:00:00Z", 2200.0),
        v(2, "2027-04-12T09:00:00Z", 2000.0),
    ];
    let t = target_changes(&versions, "2027-04-01", "2027-04-30");
    assert_eq!(t.at_start.unwrap().id, 1);
    assert_eq!(t.changes.len(), 1);
    assert_eq!(t.changes[0].diff[0], Some(-200.0));
}
