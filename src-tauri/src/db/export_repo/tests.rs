use super::*;
use crate::db::foods_repo::{create_job, run_import, ConflictPolicy, ImportSpec};
use crate::db::test_support::{setup, MON, POLLO};
use crate::db::tracking_repo::{correct_intake, log_intake, LogInput};
use crate::domain::builder::BuilderIngredient;
use crate::domain::engine::quantity::QuantityInput;
use crate::domain::tracking::intake::{IntakeSource, LogItem, ValueKind};
use crate::import::ImportFormat;

fn log(id: &str, g: f64) -> LogInput {
    LogInput {
        source: IntakeSource::Food,
        value_kind: ValueKind::Consumed,
        date: Some(MON.into()),
        time_hhmm: Some("13:00".into()),
        slot_position: Some(1),
        plan_entry_id: None,
        meal_id: None,
        servings: None,
        meal_version_id: None,
        label: None,
        items: Some(vec![LogItem {
            ingredient: BuilderIngredient {
                food_id: id.into(),
                quantity: QuantityInput::grams(g),
                role: None,
                allocation: vec![],
                locked: false,
            },
            planned_position: None,
        }]),
        note: None,
        save_as_meal: None,
    }
}

fn export(c: &Connection, d: Dataset, f: ExportFormat) -> (u64, String) {
    let mut buf = Vec::new();
    let n = write_dataset(c, d, f, "0000-01-01", "9999-12-31", &mut buf).unwrap();
    (n, String::from_utf8(buf).unwrap())
}

#[test]
fn alimentos_json_con_procedencia_y_sin_dato_null() {
    let c = setup();
    let (n, s) = export(&c, Dataset::CustomFoods, ExportFormat::Json);
    assert_eq!(n, 4);
    let v: Value = serde_json::from_str(&s).unwrap();
    assert_eq!(v["schema"], "foodos.export.v1");
    let pollo = v["records"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["food_id"] == POLLO)
        .unwrap();
    assert_eq!(pollo["preparation_state"], "raw");
    assert_eq!(pollo["basis"], "per_100g");
    assert_eq!(pollo["nutrients"]["protein"]["value"], 22.0);
    assert_eq!(pollo["nutrients"]["protein"]["unit"], "g");
    assert_eq!(pollo["provenance"]["source_id"], "user");
    assert!(pollo["provenance"]["import_job_id"].is_i64());
    // Sin dato: el nutriente no existe (no se inventa un 0).
    assert!(pollo["nutrients"]["vitamin_d"].is_null());
}

fn reimport(c: &Connection, format: ImportFormat, data: &str) -> crate::db::foods_repo::ImportJob {
    let job = create_job(
        c,
        &ImportSpec {
            source_id: "user".into(),
            format: format.label().into(),
            file_name: "export".into(),
            conflict_policy: ConflictPolicy::Skip,
            license_accepted: true,
        },
    )
    .unwrap();
    run_import(c, job, ConflictPolicy::Skip, |sink| {
        crate::import::read(format, data.as_bytes(), sink)
    })
    .unwrap()
}

#[test]
fn alimentos_reimportables_en_csv_y_json() {
    let c = setup();
    let (_, csv) = export(&c, Dataset::CustomFoods, ExportFormat::Csv);
    assert!(csv.lines().next().unwrap().contains("protein[g]"));
    // En la misma base: mismos ID de fuente y valores → duplicados, sin errores de formato.
    let job = reimport(&c, ImportFormat::CanonicalCsv, &csv);
    assert_eq!(
        (job.records_read, job.errors, job.duplicates),
        (4, 0, 4),
        "{job:?}"
    );
    let (_, json) = export(&c, Dataset::CustomFoods, ExportFormat::Json);
    let job = reimport(&c, ImportFormat::CanonicalJson, &json);
    assert_eq!(
        (job.records_read, job.errors, job.duplicates),
        (4, 0, 4),
        "{job:?}"
    );
    // En una base vacía se crean con los mismos nutrientes y estado.
    let c2 = crate::db::open_in_memory();
    let job = reimport(&c2, ImportFormat::CanonicalCsv, &csv);
    assert_eq!(job.imported, 4, "{job:?}");
    let (prot, state): (f64, String) = c2
        .query_row(
            "SELECT n.value, f.preparation_state FROM food f JOIN food_nutrient n ON n.food_id = f.id
             WHERE f.source_food_id = 't-pollo' AND n.nutrient_code = 'protein'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!((prot, state.as_str()), (22.0, "raw"));
}

#[test]
fn registros_con_anulados_y_correcciones() {
    let mut c = setup();
    let id = log_intake(&mut c, log(POLLO, 150.0)).unwrap();
    let new_id = correct_intake(&mut c, id, log(POLLO, 200.0)).unwrap();
    let (n, s) = export(&c, Dataset::Intake, ExportFormat::Json);
    assert_eq!(n, 2);
    let v: Value = serde_json::from_str(&s).unwrap();
    let recs = v["records"].as_array().unwrap();
    let old = recs.iter().find(|r| r["entry_id"] == id).unwrap();
    let new = recs.iter().find(|r| r["entry_id"] == new_id).unwrap();
    assert!(old["voided_at"].is_string());
    assert_eq!(new["replaces_id"], id);
    assert_eq!(new["value_kind"], "consumed");
    assert_eq!(new["items"][0]["edible_unit"], "g");
    let (_, csv) = export(&c, Dataset::Intake, ExportFormat::Csv);
    assert_eq!(csv.lines().count(), 3);
    assert!(csv.lines().next().unwrap().contains("total_energy_kcal"));
}

#[test]
fn copia_completa_con_manifiesto() {
    let mut c = setup();
    log_intake(&mut c, log(POLLO, 100.0)).unwrap();
    let mut buf = std::io::Cursor::new(Vec::new());
    let m = write_backup(&c, &mut buf).unwrap();
    assert!(m.counts.iter().any(|(k, n)| k == "intake" && *n == 1));
    assert_eq!(m.migration_version, crate::db::schema_version());
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(buf.into_inner())).unwrap();
    let names: Vec<String> = (0..z.len())
        .map(|i| z.by_index(i).unwrap().name().to_string())
        .collect();
    for f in [
        "foods.json",
        "meals.json",
        "intake.json",
        "body_measurements.json",
        "manifest.json",
    ] {
        assert!(names.contains(&f.to_string()), "{f}");
    }
    let mut s = String::new();
    std::io::Read::read_to_string(&mut z.by_name("intake.json").unwrap(), &mut s).unwrap();
    let v: Value = serde_json::from_str(&s).unwrap();
    assert_eq!(v["records"].as_array().unwrap().len(), 1);
}

#[test]
fn rango_incompleto_y_pdf_rechazados() {
    let r = ExportRequest {
        dataset: Dataset::Intake,
        format: ExportFormat::Csv,
        from: Some("2027-01-01".into()),
        to: None,
    };
    assert!(range(&r).is_err());
    let c = setup();
    let mut buf = Vec::new();
    assert!(write_dataset(&c, Dataset::Meals, ExportFormat::Pdf, "a", "b", &mut buf).is_err());
}
