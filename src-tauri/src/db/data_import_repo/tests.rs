use std::sync::atomic::{AtomicU32, Ordering};

use super::*;
use crate::db::export_repo::write_dataset;
use crate::db::test_support::{ing, meal, setup, ARROZ, MON, POLLO, TUE};
use crate::db::tracking_repo::{log_intake, LogInput};
use crate::domain::export::{Dataset, ExportFormat};
use crate::domain::tracking::body::MeasurementKind;

static N: AtomicU32 = AtomicU32::new(0);

fn tmp(ext: &str, body: &str) -> std::path::PathBuf {
    let p = std::env::temp_dir().join(format!(
        "foodos-dimport-{}-{}.{ext}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    std::fs::write(&p, body).unwrap();
    p
}

fn log(date: &str, id: &str, g: f64) -> LogInput {
    let mut l = log_input(date, "13:00", Some(1), "Prueba", vec![ing(id, g, None)]);
    l.value_kind = ValueKind::Consumed;
    l.source = IntakeSource::Food;
    l.label = None;
    l.note = None;
    l
}

fn export(c: &Connection, d: Dataset, f: ExportFormat) -> String {
    let mut buf = Vec::new();
    write_dataset(c, d, f, "0000-01-01", "9999-12-31", &mut buf).unwrap();
    String::from_utf8(buf).unwrap()
}

fn count(c: &Connection, sql: &str) -> i64 {
    c.query_row(sql, [], |r| r.get(0)).unwrap()
}

fn run(
    c: &mut Connection,
    kind: DataKind,
    path: &Path,
    d: &Decisions,
) -> (DataPreview, DataImportJob) {
    let p = parse_path(c, kind, path).unwrap();
    let pv = preview(c, &p, "f").unwrap();
    let job = commit(c, &p, "f", 1, d).unwrap();
    (pv, job)
}

#[test]
fn registros_json_exportados_se_reimportan_en_bd_vacia_y_luego_son_duplicados() {
    let mut a = setup();
    log_intake(&mut a, log(MON, POLLO, 150.0)).unwrap();
    log_intake(&mut a, log(MON, ARROZ, 80.0)).unwrap();
    let path = tmp("json", &export(&a, Dataset::Intake, ExportFormat::Json));

    let mut b = setup();
    let (pv, job) = run(&mut b, DataKind::Intake, &path, &Decisions::default());
    assert_eq!((pv.records_read, pv.to_import, pv.duplicates), (2, 2, 0));
    assert!(pv.conflict_days.is_empty());
    // Ambos registros del mismo día entran: el conflicto se mide antes de importar.
    assert_eq!((job.imported, job.skipped, job.errors), (2, 0, 0));
    assert_eq!(
        count(
            &b,
            "SELECT COUNT(*) FROM intake_entry WHERE value_kind = 'imported'"
        ),
        2
    );
    assert_eq!(
        count(
            &b,
            "SELECT COUNT(*) FROM imported_record WHERE target_kind = 'intake_entry'"
        ),
        2
    );

    // Reimportar: todo duplicado, nada nuevo.
    let (pv, job) = run(&mut b, DataKind::Intake, &path, &Decisions::default());
    assert_eq!((pv.to_import, pv.duplicates), (0, 2));
    assert_eq!((job.imported, job.duplicates), (0, 2));
    assert_eq!(count(&b, "SELECT COUNT(*) FROM intake_entry"), 2);
}

#[test]
fn dia_con_datos_se_omite_salvo_que_se_incluya() {
    let mut a = setup();
    log_intake(&mut a, log(MON, POLLO, 150.0)).unwrap();
    log_intake(&mut a, log(TUE, ARROZ, 80.0)).unwrap();
    let path = tmp("json", &export(&a, Dataset::Intake, ExportFormat::Json));

    let mut b = setup();
    log_intake(&mut b, log(MON, ARROZ, 50.0)).unwrap();
    let p = parse_path(&b, DataKind::Intake, &path).unwrap();
    let pv = preview(&b, &p, "f").unwrap();
    assert_eq!(pv.conflict_days, vec![MON.to_string()]);
    assert_eq!(pv.to_import, 1);
    let job = commit(&mut b, &p, "f", 1, &Decisions::default()).unwrap();
    assert_eq!((job.imported, job.skipped), (1, 1));
    // El registro original no se toca.
    assert_eq!(count(&b, "SELECT COUNT(*) FROM intake_void"), 0);

    // Segunda vez incluyendo el lunes: solo entra lo omitido.
    let job = commit(
        &mut b,
        &p,
        "f",
        1,
        &Decisions {
            include_days: vec![MON.into()],
        },
    )
    .unwrap();
    assert_eq!((job.imported, job.duplicates), (1, 1));
    assert_eq!(
        count(
            &b,
            &format!("SELECT COUNT(*) FROM intake_entry WHERE date = '{MON}'")
        ),
        2
    );
}

#[test]
fn registros_csv_exportado_y_plantilla() {
    let mut a = setup();
    log_intake(&mut a, log(MON, POLLO, 150.0)).unwrap();
    let path = tmp("csv", &export(&a, Dataset::Intake, ExportFormat::Csv));
    let mut b = setup();
    let (pv, job) = run(&mut b, DataKind::Intake, &path, &Decisions::default());
    assert_eq!(pv.format, "foodos_csv");
    assert_eq!(job.imported, 1, "{:?}", pv.issues);

    let csv = "date,time,slot,food,amount,unit,state\n\
               2026-12-16,08:30,Desayuno,Arroz crudo,60,g,raw\n\
               2026-12-16,14:00,Merienda,user:t-pollo,120,g,\n\
               2026-12-16,25:00,,Arroz crudo,60,g,\n\
               2026-12-16,20:00,,Algo que no existe,60,g,\n";
    let path = tmp("csv", csv);
    let p = parse_path(&b, DataKind::Intake, &path).unwrap();
    assert_eq!(p.format, "intake_csv");
    assert_eq!(p.records_read, 4);
    assert_eq!(p.errors.len(), 2);
    assert_eq!(p.warnings.len(), 1, "franja inexistente");
    let job = commit(&mut b, &p, "f", 1, &Decisions::default()).unwrap();
    assert_eq!((job.imported, job.errors), (2, 2));
    assert_eq!(
        count(
            &b,
            "SELECT COUNT(*) FROM data_import_issue WHERE kind = 'error'"
        ),
        2
    );
}

#[test]
fn comidas_json_con_nombre_unico() {
    let mut a = setup();
    meal(
        &mut a,
        "Pollo con arroz",
        1.0,
        vec![ing(POLLO, 150.0, None), ing(ARROZ, 80.0, None)],
    );
    let path = tmp("json", &export(&a, Dataset::Meals, ExportFormat::Json));
    // Misma BD: el nombre ya existe, se crea con sufijo; nunca se modifica la original.
    let (pv, job) = run(&mut a, DataKind::Meals, &path, &Decisions::default());
    assert_eq!(pv.to_import, 1);
    assert_eq!(job.imported, 1);
    let names: Vec<String> = a
        .prepare("SELECT name FROM meal ORDER BY id")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(names, ["Pollo con arroz", "Pollo con arroz (importada)"]);
    let id: i64 = a
        .query_row("SELECT MAX(id) FROM meal", [], |r| r.get(0))
        .unwrap();
    assert_eq!(
        provenance_of(&a, "meal", id).unwrap().unwrap().source,
        "foodos_export"
    );
}

#[test]
fn fichero_equivocado_o_no_exportacion() {
    let c = setup();
    let path = tmp(
        "json",
        r#"{"schema":"foodos.export.v1","dataset":"meals","records":[]}"#,
    );
    assert!(parse_path(&c, DataKind::Intake, &path).is_err());
    let path = tmp("json", r#"{"records":[]}"#);
    assert!(parse_path(&c, DataKind::Meals, &path).is_err());
}

const HEALTH: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<HealthData locale="es_ES">
 <Record type="HKQuantityTypeIdentifierBodyMass" sourceName="Báscula" unit="kg" startDate="2026-12-14 08:00:00 +0100" endDate="2026-12-14 08:00:00 +0100" value="80.2"/>
 <Record type="HKQuantityTypeIdentifierBodyMass" sourceName="Báscula" unit="kg" startDate="2026-12-15 08:00:00 +0100" endDate="2026-12-15 08:00:00 +0100" value="80.0"/>
 <Record type="HKQuantityTypeIdentifierBodyMass" sourceName="Báscula" unit="kg" startDate="2026-12-16 08:00:00 +0100" endDate="2026-12-16 08:00:00 +0100" value="900"/>
 <Workout workoutActivityType="HKWorkoutActivityTypeRunning" duration="30" durationUnit="min" sourceName="Watch" startDate="2026-12-15 18:00:00 +0100" endDate="2026-12-15 18:30:00 +0100"/>
</HealthData>"#;

#[test]
fn apple_health_peso_y_entrenos_como_sugerencias() {
    let mut c = setup();
    // Peso manual el lunes: ese día se omite por defecto.
    crate::db::tracking_repo::add_measurement(
        &c,
        MeasurementInput {
            date: MON.into(),
            kind: MeasurementKind::Weight,
            label: None,
            value: 81.0,
            note: None,
        },
    )
    .unwrap();
    let path = tmp("xml", HEALTH);
    let p = parse_path(&c, DataKind::AppleHealth, &path).unwrap();
    assert!(
        preview(&c, &p, "f").is_err(),
        "conector desactivado por defecto"
    );
    crate::db::interop_repo::grant(&mut c, APPLE_HEALTH).unwrap();
    let (pv, job) = run(&mut c, DataKind::AppleHealth, &path, &Decisions::default());
    assert_eq!(pv.conflict_days, vec![MON.to_string()]);
    assert_eq!(pv.errors, 1, "900 kg fuera de rango");
    assert_eq!(pv.to_import, 2, "peso del martes + día de entrenos");
    assert_eq!((job.imported, job.skipped, job.errors), (2, 1, 1));
    assert_eq!(count(&c, "SELECT COUNT(*) FROM body_measurement"), 2);
    let (conn_id, acts): (String, String) = c
        .query_row(
            "SELECT connector_id, activities_json FROM training_suggestion",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(conn_id, APPLE_HEALTH);
    assert!(acts.contains("running"), "{acts}");
    // Nunca se guarda ni se usa la energía estimada como kcal a comer.
    assert_eq!(count(&c, "SELECT COUNT(*) FROM daily_nutrition_target"), 0);
    let (_, job) = run(&mut c, DataKind::AppleHealth, &path, &Decisions::default());
    assert_eq!(job.imported, 0);
    assert_eq!(job.duplicates, 2);
}

#[test]
fn bodyos_dias_como_sugerencias() {
    let mut c = setup();
    let body = r#"{"schema":"bodyos.training.v1","days":[
      {"date":"2026-12-14","classification":"high","planned":[{"name":"Pierna","modality":"strength"}]},
      {"date":"2026-12-15","classification":"rest"}]}"#;
    let path = tmp("json", body);
    crate::db::interop_repo::grant(&mut c, BODYOS).unwrap();
    let (pv, job) = run(&mut c, DataKind::Bodyos, &path, &Decisions::default());
    assert_eq!(pv.to_import, 2);
    assert_eq!(job.imported, 2);
    assert_eq!(job.connector_id.as_deref(), Some(BODYOS));
    assert_eq!(
        count(
            &c,
            "SELECT COUNT(*) FROM training_suggestion WHERE classification = 'high'"
        ),
        1
    );
    // No toca el plan: las sugerencias se aplican aparte.
    assert_eq!(count(&c, "SELECT COUNT(*) FROM plan_day_activity"), 0);
}

#[test]
fn aviso_si_los_totales_del_fichero_difieren_mas_de_un_1_por_ciento() {
    let mut a = setup();
    log_intake(&mut a, log(MON, POLLO, 100.0)).unwrap(); // 120 kcal recalculadas
    log_intake(&mut a, log(TUE, POLLO, 100.0)).unwrap();
    let mut v: serde_json::Value =
        serde_json::from_str(&export(&a, Dataset::Intake, ExportFormat::Json)).unwrap();
    let set = |r: &mut serde_json::Value, kcal: f64| {
        for t in r["totals"].as_array_mut().unwrap() {
            if t["code"] == "energy_kcal" {
                t["value"] = json!(kcal);
            }
        }
    };
    set(&mut v["records"][0], 120.6); // +0,5 %: sin aviso
    set(&mut v["records"][1], 122.4); // +2 %: aviso
    let path = tmp("json", &v.to_string());
    let b = setup();
    let p = parse_path(&b, DataKind::Intake, &path).unwrap();
    let pv = preview(&b, &p, "f").unwrap();
    assert_eq!(pv.warnings, 1, "{:?}", pv.issues);
    assert_eq!(pv.issues[0].field.as_deref(), Some("energy_kcal"));
}
