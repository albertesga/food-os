use super::*;
use crate::db::data_import_repo::{commit, parse_path, DataKind, Decisions};
use crate::db::test_support::{setup, MON, TUE};
use crate::domain::interop::connectors::{APPLE_HEALTH, BODYOS};

fn tmp(name: &str, body: &str) -> std::path::PathBuf {
    let p = std::env::temp_dir().join(format!("foodos-interop-{}-{name}", std::process::id()));
    std::fs::write(&p, body).unwrap();
    p
}

fn count(c: &Connection, sql: &str) -> i64 {
    c.query_row(sql, [], |r| r.get(0)).unwrap()
}

#[test]
fn desactivados_por_defecto_y_consentimiento_append_only() {
    let mut c = setup();
    let list = list_connectors(&c).unwrap();
    assert!(list.iter().all(|v| !v.enabled && v.consent.is_empty()));
    assert!(ensure_enabled(&c, BODYOS).is_err());
    let v = grant(&mut c, BODYOS).unwrap();
    assert!(v.enabled);
    assert_eq!(v.consent[0].action, "grant");
    assert!(!v.consent[0].fields.is_empty());
    let v = revoke(&mut c, BODYOS, false).unwrap();
    assert!(!v.enabled);
    assert_eq!(v.consent.len(), 2);
    assert!(c.execute("DELETE FROM connector_consent", []).is_err());
    assert!(grant(&mut c, "desconocido").is_err());
}

const HEALTH: &str = r#"<HealthData>
 <Record type="HKQuantityTypeIdentifierBodyMass" sourceName="B" unit="kg" startDate="2026-12-14 08:00:00 +0100" endDate="2026-12-14 08:00:00 +0100" value="80.2"/>
 <Workout workoutActivityType="HKWorkoutActivityTypeRunning" duration="30" durationUnit="min" sourceName="W" startDate="2026-12-15 18:00:00 +0100" endDate="2026-12-15 18:30:00 +0100"/>
</HealthData>"#;

#[test]
fn revocar_con_anulacion_no_borra_nada() {
    let mut c = setup();
    grant(&mut c, APPLE_HEALTH).unwrap();
    let path = tmp("h.xml", HEALTH);
    let p = parse_path(&c, DataKind::AppleHealth, &path).unwrap();
    let job = commit(&mut c, &p, "h.xml", 1, &Decisions::default()).unwrap();
    assert_eq!(job.imported, 2);
    let v = revoke(&mut c, APPLE_HEALTH, true).unwrap();
    assert!(v.consent[0].voided_data);
    assert_eq!(v.pending_suggestions, 0);
    assert_eq!(
        count(&c, "SELECT COUNT(*) FROM body_measurement"),
        1,
        "no se borra"
    );
    assert_eq!(count(&c, "SELECT COUNT(*) FROM body_measurement_void"), 1);
    assert_eq!(
        count(
            &c,
            "SELECT COUNT(*) FROM training_suggestion_decision WHERE decision = 'revoked'"
        ),
        1
    );
}

#[test]
fn aplicar_y_descartar_sugerencias() {
    let mut c = setup();
    grant(&mut c, BODYOS).unwrap();
    let body = r#"{"schema":"bodyos.training.v1","days":[
      {"date":"2026-12-14","classification":"high","planned":[{"name":"Pierna","modality":"strength"}]},
      {"date":"2026-12-15","classification":"rest"}]}"#;
    let path = tmp("b.json", body);
    let p = parse_path(&c, DataKind::Bodyos, &path).unwrap();
    commit(&mut c, &p, "b.json", 1, &Decisions::default()).unwrap();
    // El lunes ya estaba marcado como descanso: al aplicar fuerza, el descanso se retira.
    planner_repo::set_day_activities(
        &mut c,
        MON,
        vec![DayActivity {
            activity: Activity::Rest,
            label: None,
        }],
    )
    .unwrap();
    let s = list_suggestions(&c, MON, TUE, true).unwrap();
    assert_eq!(s.len(), 2);
    assert_eq!(s[0].current[0].activity, Activity::Rest);
    let list = apply_suggestion(&mut c, s[0].id).unwrap();
    assert_eq!(
        list.iter().map(|a| a.activity).collect::<Vec<_>>(),
        vec![Activity::Strength]
    );
    assert!(apply_suggestion(&mut c, s[0].id).is_err(), "ya resuelta");
    dismiss_suggestion(&c, s[1].id).unwrap();
    assert!(list_suggestions(&c, MON, TUE, true).unwrap().is_empty());
    assert_eq!(list_suggestions(&c, MON, TUE, false).unwrap().len(), 2);
    // Descartar no toca el plan del martes.
    assert_eq!(
        count(
            &c,
            &format!("SELECT COUNT(*) FROM plan_day_activity WHERE date = '{TUE}'")
        ),
        0
    );
    // Nunca se crean objetivos.
    assert_eq!(count(&c, "SELECT COUNT(*) FROM daily_nutrition_target"), 0);
}
