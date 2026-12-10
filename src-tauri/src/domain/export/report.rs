//! Maquetación de los informes semanal y mensual para PDF (presentación, redondeada) y CSV
//! (valores sin redondear, una fila por dato con su unidad).
use super::pdf::{Block, Doc, Table};
use crate::domain::planner::totals::PlanMetric;
use crate::domain::reports::{AverageRow, DeviationStatus, MonthlyReport, WeeklyReport};
use crate::domain::tracking::day::FoodGroup;

pub fn metric_label(m: PlanMetric) -> &'static str {
    match m {
        PlanMetric::EnergyKcal => "Energía",
        PlanMetric::ProteinG => "Proteína",
        PlanMetric::CarbsG => "Hidratos de carbono",
        PlanMetric::FatG => "Grasa",
        PlanMetric::FiberG => "Fibra",
        PlanMetric::VegetablesG => "Verdura (peso comestible)",
        PlanMetric::FruitG => "Fruta (peso comestible)",
    }
}

pub fn group_label(g: FoodGroup) -> &'static str {
    match g {
        FoodGroup::Vegetables => "Verdura",
        FoodGroup::Fruit => "Fruta",
        FoodGroup::WholeGrains => "Cereales integrales",
        FoodGroup::Legumes => "Legumbres y mixtos",
        FoodGroup::ProteinSources => "Fuentes de proteína",
        FoodGroup::AddedFats => "Grasas añadidas",
    }
}

/// Número en formato español: miles con «.», decimales con «,».
pub fn num(v: f64, decimals: usize) -> String {
    let s = format!("{:.*}", decimals, v.abs());
    let (int, frac) = s.split_once('.').map_or((s.as_str(), ""), |(a, b)| (a, b));
    let mut grouped = String::new();
    for (i, ch) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            grouped.push('.');
        }
        grouped.push(ch);
    }
    let sign = if v < 0.0 && s.chars().any(|c| c.is_ascii_digit() && c != '0') {
        "-"
    } else {
        ""
    };
    if frac.is_empty() {
        format!("{sign}{grouped}")
    } else {
        format!("{sign}{grouped},{frac}")
    }
}

fn decimals(m: PlanMetric) -> usize {
    if m == PlanMetric::EnergyKcal {
        0
    } else {
        1
    }
}

fn value(v: Option<f64>, partial: bool, m: PlanMetric) -> String {
    match v {
        None => "Sin dato".into(),
        Some(x) => format!(
            "{}{} {}",
            if partial { "≥ " } else { "" },
            num(x, decimals(m)),
            m.unit()
        ),
    }
}

fn average_table(rows: &[AverageRow]) -> Table {
    Table {
        headers: vec![
            "Métrica".into(),
            "Media diaria".into(),
            "Objetivo medio".into(),
            "Días con dato".into(),
        ],
        rows: rows
            .iter()
            .map(|a| {
                vec![
                    metric_label(a.metric).into(),
                    value(a.value, a.partial, a.metric),
                    a.target.map_or("Sin objetivo".into(), |t| {
                        format!("{} {}", num(t, decimals(a.metric)), a.metric.unit())
                    }),
                    a.days_with_data.to_string(),
                ]
            })
            .collect(),
        widths: vec![3.0, 2.0, 2.0, 1.3],
        right: vec![false, true, true, true],
    }
}

fn date_es(d: &str) -> String {
    let p: Vec<&str> = d.split('-').collect();
    if p.len() == 3 {
        format!("{}/{}/{}", p[2], p[1], p[0])
    } else {
        d.into()
    }
}

pub fn monthly_doc(r: &MonthlyReport) -> Doc {
    let mut b = vec![
        Block::Title(format!("Informe mensual · {}", r.month)),
        Block::Note(format!(
            "Del {} al {} · generado {} · FOOD OS {}",
            date_es(&r.from),
            date_es(&r.to),
            r.generated_at,
            r.app_version
        )),
    ];
    for n in &r.notices {
        b.push(Block::Note(n.clone()));
    }
    let s = &r.summary;
    b.push(Block::Heading("1. Resumen del mes".into()));
    b.push(Block::Paragraph(format!(
        "{} de {} días con registros ({} completos). {} registros: {} pesados, {} estimados, {} importados.",
        s.days_logged, s.days_in_range, s.days_complete, s.entries, s.consumed, s.estimated, s.imported
    )));
    b.push(Block::Heading(
        "2–5. Energía, macronutrientes, fibra, fruta y verdura".into(),
    ));
    b.push(Block::Table(average_table(&r.averages)));
    b.push(Block::Heading("6. Regularidad de las comidas".into()));
    b.push(Block::Table(Table {
        headers: vec![
            "Franja".into(),
            "Días registrada".into(),
            "Días omitida".into(),
            "% de días".into(),
        ],
        rows: r
            .slot_regularity
            .iter()
            .map(|x| {
                vec![
                    x.slot.clone(),
                    format!("{} de {}", x.days_logged, x.days_in_range),
                    x.days_skipped.to_string(),
                    format!("{} %", num(x.pct_logged, 0)),
                ]
            })
            .collect(),
        widths: vec![3.0, 2.0, 1.5, 1.5],
        right: vec![false, true, true, true],
    }));
    b.push(Block::Heading(
        "7. Comidas favoritas y más registradas".into(),
    ));
    if r.top_meals.is_empty() {
        b.push(Block::Paragraph("Sin comidas registradas.".into()));
    } else {
        b.push(Block::Table(Table {
            headers: vec!["Comida".into(), "Veces".into(), "Favorita".into()],
            rows: r
                .top_meals
                .iter()
                .map(|m| {
                    vec![
                        m.name.clone(),
                        m.count.to_string(),
                        if m.favorite { "Sí".into() } else { "".into() },
                    ]
                })
                .collect(),
            widths: vec![4.0, 1.0, 1.0],
            right: vec![false, true, false],
        }));
    }
    b.push(Block::Heading("8. Ingredientes más usados".into()));
    if r.top_ingredients.is_empty() {
        b.push(Block::Paragraph("Sin ingredientes registrados.".into()));
    } else {
        b.push(Block::Table(Table {
            headers: vec!["Alimento".into(), "Registros".into(), "Total".into()],
            rows: r
                .top_ingredients
                .iter()
                .map(|i| {
                    vec![
                        i.name.clone(),
                        i.entries.to_string(),
                        match (i.grams > 0.0, i.ml > 0.0) {
                            (true, true) => format!("{} g + {} ml", num(i.grams, 0), num(i.ml, 0)),
                            (false, true) => format!("{} ml", num(i.ml, 0)),
                            _ => format!("{} g", num(i.grams, 0)),
                        },
                    ]
                })
                .collect(),
            widths: vec![4.0, 1.2, 1.5],
            right: vec![false, true, true],
        }));
    }
    let v = &r.variety;
    b.push(Block::Heading("9. Variedad".into()));
    b.push(Block::Paragraph(format!(
        "{} alimentos distintos en el mes; {} de {} grupos con registros ({}).",
        v.distinct_foods, v.groups_present, v.groups_total, v.measure
    )));
    b.push(Block::Table(Table {
        headers: vec!["Grupo".into(), "Total del mes".into()],
        rows: v
            .groups
            .iter()
            .map(|g| {
                vec![
                    group_label(g.group).into(),
                    format!("{} g", num(g.grams, 0)),
                ]
            })
            .collect(),
        widths: vec![3.0, 1.5],
        right: vec![false, true],
    }));
    if !v.weekly.is_empty() {
        b.push(Block::Table(Table {
            headers: vec!["Semana (lunes)".into(), "Alimentos distintos".into()],
            rows: v
                .weekly
                .iter()
                .map(|w| vec![date_es(&w.week_start), w.distinct_foods.to_string()])
                .collect(),
            widths: vec![3.0, 1.5],
            right: vec![false, true],
        }));
    }
    let p = &r.plan_vs_actual;
    b.push(Block::Heading("10. Planificado frente a registrado".into()));
    b.push(Block::Paragraph(format!(
        "{} comidas planificadas: {} registradas, {} omitidas, {} pendientes; {} registros sin plan; {} cambios de ingrediente.",
        p.planned_meals, p.consumed, p.skipped, p.pending, p.unplanned, p.ingredient_changes
    )));
    b.push(Block::Table(Table {
        headers: vec![
            "Métrica".into(),
            "Planificado (total)".into(),
            "Registrado (total)".into(),
        ],
        rows: p
            .metrics
            .iter()
            .map(|m| {
                vec![
                    metric_label(m.metric).into(),
                    value(m.planned, m.planned_partial, m.metric),
                    value(m.registered, m.registered_partial, m.metric),
                ]
            })
            .collect(),
        widths: vec![3.0, 2.0, 2.0],
        right: vec![false, true, true],
    }));
    b.push(Block::Paragraph(format!(
        "Días dentro de la tolerancia (± {} %) sobre días completos con objetivo: {}.",
        num(r.tolerance_pct, 0),
        r.adherence
            .iter()
            .filter(|a| a.days_evaluated > 0)
            .map(|a| format!(
                "{} {} de {}",
                metric_label(a.metric).to_lowercase(),
                a.days_within,
                a.days_evaluated
            ))
            .collect::<Vec<_>>()
            .join("; ")
    )));
    b.push(Block::Heading("11. Peso corporal".into()));
    match &r.weight {
        None => b.push(Block::Paragraph("Sin medidas de peso en el mes.".into())),
        Some(w) => {
            let pt = |p: &Option<crate::domain::tracking::body::SeriesPoint>| {
                p.as_ref().map_or("—".into(), |p| {
                    format!("{} kg ({})", num(p.value, 1), date_es(&p.date))
                })
            };
            b.push(Block::Paragraph(format!(
                "{} días con medida. Primera: {}. Última: {}. Cambio de la media móvil de 7 valores: {}.",
                w.measurements, pt(&w.first), pt(&w.last),
                w.sma7_change.map_or("sin suficientes medidas".into(), |c| format!("{} kg", num(c, 1)))
            )));
        }
    }
    b.push(Block::Heading(
        "12. Cambios en los objetivos nutricionales".into(),
    ));
    match &r.targets.at_start {
        Some(v) => b.push(Block::Paragraph(format!(
            "Vigente al empezar el mes: versión {} ({}), {} kcal.",
            v.id,
            v.method,
            v.values.energy_kcal.map_or("—".into(), |e| num(e, 0))
        ))),
        None => b.push(Block::Paragraph("Sin objetivos al empezar el mes.".into())),
    }
    if r.targets.changes.is_empty() {
        b.push(Block::Paragraph(
            "Sin cambios de objetivos en el mes.".into(),
        ));
    } else {
        b.push(Block::Table(Table {
            headers: vec!["Fecha".into(), "Versión".into(), "Cambios".into()],
            rows: r
                .targets
                .changes
                .iter()
                .map(|c| {
                    vec![
                        c.version.created_at.chars().take(10).collect::<String>(),
                        format!("{} ({})", c.version.id, c.version.method),
                        PlanMetric::ALL
                            .iter()
                            .zip(&c.diff)
                            .filter_map(|(m, d)| {
                                d.filter(|x| x.abs() > 1e-9).map(|d| {
                                    format!(
                                        "{} {}{} {}",
                                        metric_label(*m),
                                        if d > 0.0 { "+" } else { "" },
                                        num(d, decimals(*m)),
                                        m.unit()
                                    )
                                })
                            })
                            .collect::<Vec<_>>()
                            .join("; "),
                    ]
                })
                .collect(),
            widths: vec![1.3, 1.3, 5.0],
            right: vec![false, false, false],
        }));
    }
    Doc {
        title: format!("FOOD OS · informe mensual {}", r.month),
        blocks: b,
    }
}

fn status_label(s: DeviationStatus) -> &'static str {
    match s {
        DeviationStatus::Ok => "",
        DeviationStatus::NoTarget => "Sin objetivo",
        DeviationStatus::NoData => "Sin dato",
        DeviationStatus::NoLog => "Sin registros",
    }
}

pub fn weekly_doc(r: &WeeklyReport) -> Doc {
    let mut b = vec![
        Block::Title(format!(
            "Informe semanal · {} – {}",
            date_es(&r.from),
            date_es(&r.to)
        )),
        Block::Note(format!(
            "Generado {} · FOOD OS {}",
            r.generated_at, r.app_version
        )),
    ];
    for n in &r.notices {
        b.push(Block::Note(n.clone()));
    }
    b.push(Block::Heading("Resumen por día".into()));
    let main = [
        PlanMetric::EnergyKcal,
        PlanMetric::ProteinG,
        PlanMetric::CarbsG,
        PlanMetric::FatG,
    ];
    let mut headers = vec!["Día".to_string(), "Registros".into()];
    headers.extend(
        main.iter()
            .map(|m| format!("{} (Δ objetivo)", metric_label(*m))),
    );
    b.push(Block::Table(Table {
        headers,
        rows: r
            .days
            .iter()
            .map(|d| {
                let mut row = vec![
                    format!(
                        "{}{}",
                        date_es(&d.date),
                        if d.provisional { " (provisional)" } else { "" }
                    ),
                    d.entries.to_string(),
                ];
                for m in main {
                    let dv = &d.deviations[m as usize];
                    row.push(match dv.status {
                        DeviationStatus::Ok => format!(
                            "{} ({}{} · {}{} %)",
                            value(dv.registered.value, dv.registered.partial, m),
                            if dv.diff.unwrap_or(0.0) > 0.0 {
                                "+"
                            } else {
                                ""
                            },
                            num(dv.diff.unwrap_or(0.0), decimals(m)),
                            if dv.pct.unwrap_or(0.0) > 0.0 { "+" } else { "" },
                            num(dv.pct.unwrap_or(0.0), 0)
                        ),
                        DeviationStatus::NoTarget => format!(
                            "{} (sin objetivo)",
                            value(dv.registered.value, dv.registered.partial, m)
                        ),
                        s => status_label(s).into(),
                    });
                }
                row
            })
            .collect(),
        widths: vec![1.6, 0.9, 2.0, 2.0, 2.0, 2.0],
        right: vec![false, true, true, true, true, true],
    }));
    b.push(Block::Heading("Medias de la semana".into()));
    b.push(Block::Table(average_table(&r.averages)));
    b.push(Block::Heading("Registros que faltan".into()));
    let missing: Vec<Vec<String>> = r
        .days
        .iter()
        .filter(|d| d.has_log && !d.missing_slots.is_empty())
        .map(|d| vec![date_es(&d.date), d.missing_slots.join(", ")])
        .collect();
    if r.days_without_logs.is_empty() && missing.is_empty() {
        b.push(Block::Paragraph("No falta ningún registro.".into()));
    } else {
        if !r.days_without_logs.is_empty() {
            b.push(Block::Paragraph(format!(
                "Días sin registros: {}.",
                r.days_without_logs
                    .iter()
                    .map(|d| date_es(d))
                    .collect::<Vec<_>>()
                    .join(", ")
            )));
        }
        if !missing.is_empty() {
            b.push(Block::Table(Table {
                headers: vec!["Día".into(), "Franjas sin registrar ni omitir".into()],
                rows: missing,
                widths: vec![1.0, 4.0],
                right: vec![],
            }));
        }
    }
    b.push(Block::Heading("Comidas más comunes".into()));
    if r.top_meals.is_empty() {
        b.push(Block::Paragraph("Sin comidas registradas.".into()));
    } else {
        b.push(Block::Table(Table {
            headers: vec!["Comida".into(), "Veces".into()],
            rows: r
                .top_meals
                .iter()
                .map(|m| vec![m.name.clone(), m.count.to_string()])
                .collect(),
            widths: vec![4.0, 1.0],
            right: vec![false, true],
        }));
    }
    b.push(Block::Heading("Compra y preparación".into()));
    b.push(Block::Paragraph(format!(
        "Listas de la compra creadas: {} ({} artículos, {} marcados). Lotes preparados: {} ({} g, {} comidas enlazadas).",
        r.shopping.lists_created, r.shopping.items, r.shopping.items_checked,
        r.prep.batches, num(r.prep.grams, 0), r.prep.linked_meals
    )));
    Doc {
        title: format!("FOOD OS · informe semanal {}", r.from),
        blocks: b,
    }
}

fn csv_line(w: &mut csv::Writer<Vec<u8>>, cells: &[String]) {
    let _ = w.write_record(cells);
}

fn opt(v: Option<f64>) -> String {
    v.map(|x| x.to_string()).unwrap_or_default()
}

/// CSV «largo»: sección, elemento, métrica, valor, unidad, nota. Valores sin redondear.
pub fn monthly_csv(r: &MonthlyReport) -> Vec<u8> {
    let mut w = csv::Writer::from_writer(Vec::new());
    csv_line(
        &mut w,
        &["section", "item", "metric", "value", "unit", "note"].map(String::from),
    );
    let row =
        |w: &mut csv::Writer<Vec<u8>>, s: &str, i: &str, m: &str, v: String, u: &str, n: &str| {
            csv_line(w, &[s.into(), i.into(), m.into(), v, u.into(), n.into()])
        };
    row(&mut w, "meta", "month", "", r.month.clone(), "", "");
    row(
        &mut w,
        "meta",
        "generated_at",
        "",
        r.generated_at.clone(),
        "",
        "",
    );
    let s = &r.summary;
    for (k, v) in [
        ("days_in_range", s.days_in_range),
        ("days_logged", s.days_logged),
        ("days_complete", s.days_complete),
        ("entries", s.entries),
        ("consumed", s.consumed),
        ("estimated", s.estimated),
        ("imported", s.imported),
    ] {
        row(&mut w, "summary", k, "", v.to_string(), "days|entries", "");
    }
    for a in &r.averages {
        let m = format!("{:?}", a.metric);
        row(
            &mut w,
            "average",
            "daily_mean",
            &m,
            opt(a.value),
            a.metric.unit(),
            if a.partial { "partial" } else { "" },
        );
        row(
            &mut w,
            "average",
            "target_mean",
            &m,
            opt(a.target),
            a.metric.unit(),
            "",
        );
    }
    for x in &r.slot_regularity {
        row(
            &mut w,
            "slot_regularity",
            &x.slot,
            "days_logged",
            x.days_logged.to_string(),
            "days",
            &format!("skipped={}", x.days_skipped),
        );
    }
    for m in &r.top_meals {
        row(
            &mut w,
            "top_meals",
            &m.name,
            "count",
            m.count.to_string(),
            "entries",
            if m.favorite { "favorite" } else { "" },
        );
    }
    for i in &r.top_ingredients {
        row(
            &mut w,
            "top_ingredients",
            &i.name,
            "grams",
            i.grams.to_string(),
            "g",
            &format!("food_id={}; entries={}; ml={}", i.food_id, i.entries, i.ml),
        );
    }
    row(
        &mut w,
        "variety",
        "distinct_foods",
        "",
        r.variety.distinct_foods.to_string(),
        "foods",
        "",
    );
    for g in &r.variety.groups {
        row(
            &mut w,
            "variety",
            &format!("{:?}", g.group),
            "grams",
            g.grams.to_string(),
            "g",
            &r.variety.measure,
        );
    }
    for m in &r.plan_vs_actual.metrics {
        let k = format!("{:?}", m.metric);
        row(
            &mut w,
            "plan_vs_actual",
            "planned",
            &k,
            opt(m.planned),
            m.metric.unit(),
            if m.planned_partial { "partial" } else { "" },
        );
        row(
            &mut w,
            "plan_vs_actual",
            "registered",
            &k,
            opt(m.registered),
            m.metric.unit(),
            if m.registered_partial { "partial" } else { "" },
        );
    }
    for a in &r.adherence {
        row(
            &mut w,
            "adherence",
            &format!("{:?}", a.metric),
            "days_within",
            a.days_within.to_string(),
            "days",
            &format!(
                "evaluated={}; tolerance_pct={}",
                a.days_evaluated, r.tolerance_pct
            ),
        );
    }
    if let Some(wt) = &r.weight {
        if let Some(p) = &wt.first {
            row(
                &mut w,
                "weight",
                &p.date,
                "first",
                p.value.to_string(),
                "kg",
                "",
            );
        }
        if let Some(p) = &wt.last {
            row(
                &mut w,
                "weight",
                &p.date,
                "last",
                p.value.to_string(),
                "kg",
                "",
            );
        }
        row(
            &mut w,
            "weight",
            "sma7_change",
            "",
            opt(wt.sma7_change),
            "kg",
            "",
        );
    }
    for c in &r.targets.changes {
        for (m, d) in PlanMetric::ALL.iter().zip(&c.diff) {
            row(
                &mut w,
                "target_changes",
                &c.version.created_at,
                &format!("{m:?}"),
                opt(*d),
                m.unit(),
                &format!("version={}", c.version.id),
            );
        }
    }
    for n in &r.notices {
        row(&mut w, "notice", "", "", n.clone(), "", "");
    }
    w.into_inner().unwrap_or_default()
}

pub fn weekly_csv(r: &WeeklyReport) -> Vec<u8> {
    let mut w = csv::Writer::from_writer(Vec::new());
    csv_line(
        &mut w,
        &[
            "date",
            "metric",
            "registered",
            "partial",
            "target",
            "diff",
            "pct",
            "status",
            "unit",
            "provisional",
            "missing_slots",
        ]
        .map(String::from),
    );
    for d in &r.days {
        for dv in &d.deviations {
            csv_line(
                &mut w,
                &[
                    d.date.clone(),
                    format!("{:?}", dv.metric),
                    opt(dv.registered.value),
                    dv.registered.partial.to_string(),
                    opt(dv.target),
                    opt(dv.diff),
                    opt(dv.pct),
                    format!("{:?}", dv.status),
                    dv.metric.unit().into(),
                    d.provisional.to_string(),
                    d.missing_slots.join("|"),
                ],
            );
        }
    }
    w.into_inner().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numeros_en_espanol() {
        assert_eq!(num(2000.0, 0), "2.000");
        assert_eq!(num(1234567.891, 1), "1.234.567,9");
        assert_eq!(num(-200.0, 0), "-200");
        assert_eq!(num(-0.04, 1), "0,0");
        assert_eq!(num(5.0, 1), "5,0");
    }
}
