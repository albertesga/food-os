//! Persistencia SQLite con rusqlite (ADR 0001). Migraciones versionadas con `PRAGMA user_version`.
pub mod calc_repo;
pub mod catalog_links;
pub mod data_import_repo;
pub mod export_repo;
pub mod food_names;
pub mod foods_repo;
pub mod generator_repo;
pub mod interop_repo;
pub mod meals_repo;
pub mod planner_repo;
pub mod preferences_repo;
pub mod prep_repo;
pub mod recipe_week_repo;
pub mod recipes_repo;
pub mod repo;
pub mod reports_repo;
pub mod shopping_repo;
#[cfg(test)]
pub(crate) mod test_support;
pub mod tracking_repo;

use rusqlite::Connection;
use std::path::Path;

use crate::error::AppResult;

/// Migraciones en orden. Una migración publicada NO se edita: añade una nueva.
const MIGRATIONS: &[(&str, &str)] = &[
    (
        "0001_onboarding",
        include_str!("../../migrations/0001_onboarding.sql"),
    ),
    (
        "0002_food_catalog",
        include_str!("../../migrations/0002_food_catalog.sql"),
    ),
    (
        "0003_food_composition",
        include_str!("../../migrations/0003_food_composition.sql"),
    ),
    (
        "0004_meals",
        include_str!("../../migrations/0004_meals.sql"),
    ),
    (
        "0005_food_preferences",
        include_str!("../../migrations/0005_food_preferences.sql"),
    ),
    (
        "0006_meal_planner",
        include_str!("../../migrations/0006_meal_planner.sql"),
    ),
    (
        "0007_shopping_meal_prep",
        include_str!("../../migrations/0007_shopping_meal_prep.sql"),
    ),
    (
        "0008_nutrition_tracking",
        include_str!("../../migrations/0008_nutrition_tracking.sql"),
    ),
    (
        "0009_reports_interop",
        include_str!("../../migrations/0009_reports_interop.sql"),
    ),
    (
        "0010_recipes",
        include_str!("../../migrations/0010_recipes.sql"),
    ),
    (
        "0011_food_display_name",
        include_str!("../../migrations/0011_food_display_name.sql"),
    ),
    (
        "0012_recipe_preference",
        include_str!("../../migrations/0012_recipe_preference.sql"),
    ),
];

pub fn schema_version() -> i64 {
    MIGRATIONS.len() as i64
}

fn configure(conn: &Connection) -> AppResult<()> {
    // recursive_triggers: un INSERT OR REPLACE dispara los triggers de borrado (histórico inmutable).
    conn.execute_batch(
        "PRAGMA foreign_keys = ON; PRAGMA recursive_triggers = ON; PRAGMA journal_mode = WAL;",
    )?;
    // Varias conexiones (UI + importación en segundo plano): espera en vez de fallar si hay bloqueo.
    conn.busy_timeout(std::time::Duration::from_secs(30))?;
    Ok(())
}

pub fn migrate(conn: &mut Connection) -> AppResult<()> {
    let current: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    for (i, (_name, sql)) in MIGRATIONS.iter().enumerate() {
        let version = i as i64 + 1;
        if version <= current {
            continue;
        }
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", version)?;
        tx.commit()?;
    }
    foods_repo::backfill_name_norm(conn)?;
    food_names::apply(conn, None)?;
    Ok(())
}

pub fn open(path: &Path) -> AppResult<Connection> {
    let mut conn = Connection::open(path)?;
    configure(&conn)?;
    migrate(&mut conn)?;
    Ok(conn)
}

#[cfg(test)]
pub fn open_in_memory() -> Connection {
    let mut conn = Connection::open_in_memory().expect("memoria");
    conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA recursive_triggers = ON;")
        .unwrap();
    migrate(&mut conn).expect("migrar");
    conn
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migra_dos_veces_y_conserva_datos() {
        let mut c = open_in_memory();
        c.execute("UPDATE onboarding_state SET step = 3 WHERE id = 1", [])
            .unwrap();
        migrate(&mut c).unwrap();
        let v: i64 = c
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(v, schema_version());
        let step: i64 = c
            .query_row("SELECT step FROM onboarding_state", [], |r| r.get(0))
            .unwrap();
        assert_eq!(step, 3);
    }

    #[test]
    fn fichero_en_disco_persiste() {
        let dir = std::env::temp_dir().join(format!("foodos-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("t.sqlite3");
        let _ = std::fs::remove_file(&path);
        {
            let c = open(&path).unwrap();
            c.execute("UPDATE onboarding_state SET step = 5", [])
                .unwrap();
        }
        let c = open(&path).unwrap();
        let step: i64 = c
            .query_row("SELECT step FROM onboarding_state", [], |r| r.get(0))
            .unwrap();
        assert_eq!(step, 5);
        drop(c);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn catalogo_con_13_categorias_y_sin_nutrientes() {
        let c = open_in_memory();
        let cats: i64 = c
            .query_row("SELECT COUNT(DISTINCT category) FROM food", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(cats, 13);
        let n: i64 = c
            .query_row("SELECT COUNT(*) FROM food", [], |r| r.get(0))
            .unwrap();
        assert!(n >= 100);
        let cols: Vec<String> = c
            .prepare("SELECT name FROM pragma_table_info('food')")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert!(!cols
            .iter()
            .any(|c| c.contains("kcal") || c.contains("protein") || c.ends_with("_g")));
        // Todos los alérgenos del catálogo son de la lista UE.
        let als: Vec<String> = c
            .prepare("SELECT DISTINCT allergen FROM food_allergen")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert!(als
            .iter()
            .all(|a| crate::domain::foods::Allergen::parse(a).is_some()));
    }

    #[test]
    fn objetivos_historicos_no_se_modifican() {
        let c = open_in_memory();
        c.execute(
            "INSERT INTO daily_nutrition_target (created_at, energy_kcal, method) VALUES ('2026-12-10T00:00:00Z', 2000, 'manual')",
            [],
        ).unwrap();
        assert!(c
            .execute("UPDATE daily_nutrition_target SET energy_kcal = 1", [])
            .is_err());
        assert!(c.execute("DELETE FROM daily_nutrition_target", []).is_err());
    }

    #[test]
    fn definiciones_de_nutrientes_coinciden_con_el_dominio() {
        let c = open_in_memory();
        let db: Vec<(String, String)> = c
            .prepare("SELECT code, unit FROM nutrient_definition ORDER BY code")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        let mut dom: Vec<(String, String)> = crate::domain::composition::nutrients::NUTRIENTS
            .iter()
            .map(|n| (n.code.to_string(), n.unit.as_str().to_string()))
            .collect();
        dom.sort();
        assert_eq!(db, dom);
    }

    #[test]
    fn migracion_0003_conserva_la_fase_1() {
        // Base en el estado de la Fase 1 (v2) con preferencias, exclusiones y alergias.
        let mut c = Connection::open_in_memory().unwrap();
        c.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        let tx = c.transaction().unwrap();
        tx.execute_batch(MIGRATIONS[0].1).unwrap();
        tx.execute_batch(MIGRATIONS[1].1).unwrap();
        tx.pragma_update(None, "user_version", 2).unwrap();
        tx.commit().unwrap();
        c.execute_batch(
            "INSERT INTO food_preference VALUES ('white-rice', 'love', '2026-12-10T00:00:00Z');
             INSERT INTO food_exclusion (food_id, updated_at) VALUES ('lamb', '2026-12-10T00:00:00Z');
             INSERT INTO food_allergy (food_id) VALUES ('prawns');",
        )
        .unwrap();
        let before: Vec<(String, String, String)> = c
            .prepare("SELECT id, name_es, category FROM food ORDER BY id")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        migrate(&mut c).unwrap();
        let after: Vec<(String, String, String)> = c
            .prepare("SELECT id, name_es, category FROM food ORDER BY id")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(before, after);
        let (concepts, without_norm): (i64, i64) = c
            .query_row(
                "SELECT COUNT(*), SUM(name_norm = '') FROM food WHERE kind = 'concept' AND source_id = 'foodos-catalog' AND preparation_state = 'unspecified'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!((concepts, without_norm), (before.len() as i64, 0));
        let kept: i64 = c
            .query_row(
                "SELECT (SELECT COUNT(*) FROM food_preference) + (SELECT COUNT(*) FROM exclusion_rule) + (SELECT COUNT(*) FROM food_allergy)",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(kept, 3);
        assert_eq!(repo::list_foods(&c).unwrap().len(), before.len());
        let nutrients: i64 = c
            .query_row("SELECT COUNT(*) FROM food_nutrient", [], |r| r.get(0))
            .unwrap();
        assert_eq!(nutrients, 0);
    }

    #[test]
    fn migracion_0005_conserva_preferencias_exclusiones_y_favoritos() {
        let mut c = Connection::open_in_memory().unwrap();
        c.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        let tx = c.transaction().unwrap();
        for (_, sql) in &MIGRATIONS[..4] {
            tx.execute_batch(sql).unwrap();
        }
        tx.pragma_update(None, "user_version", 4).unwrap();
        tx.commit().unwrap();
        c.execute_batch(
            "INSERT INTO food_preference VALUES ('salmon', 'love', '2026-12-10T00:00:00Z');
             INSERT INTO food_preference VALUES ('lentils', 'dislike', '2026-12-10T00:00:00Z');
             INSERT INTO food_exclusion (food_id, updated_at) VALUES ('beef-liver', '2026-12-10T00:00:00Z');
             INSERT INTO food_favorite VALUES ('lentils', '2026-12-10T00:00:00Z');
             INSERT INTO food_favorite VALUES ('quinoa', '2026-12-10T00:00:00Z');
             INSERT INTO food_favorite VALUES ('beef-liver', '2026-12-10T00:00:00Z');
             INSERT INTO food_intolerance (allergen, severity) VALUES ('milk', 'mild');",
        )
        .unwrap();
        migrate(&mut c).unwrap();
        let level = |id: &str| -> Option<String> {
            c.query_row(
                "SELECT level FROM food_preference WHERE food_id = ?1",
                [id],
                |r| r.get(0),
            )
            .ok()
        };
        assert_eq!(level("salmon").as_deref(), Some("love"));
        assert_eq!(level("lentils").as_deref(), Some("dislike"));
        assert_eq!(level("quinoa").as_deref(), Some("love"));
        assert_eq!(level("beef-liver"), None);
        let excl: Vec<(String, String, String)> = c
            .prepare("SELECT kind, scope, scope_value FROM exclusion_rule")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(
            excl,
            vec![("personal".into(), "food".into(), "beef-liver".into())]
        );
        let strict: i64 = c
            .query_row("SELECT strict FROM food_intolerance", [], |r| r.get(0))
            .unwrap();
        assert_eq!(strict, 0);
        let prefs = repo::get_preferences(&c).unwrap();
        assert_eq!(
            prefs.get("beef-liver"),
            Some(&crate::domain::foods::PreferenceLevel::Exclude)
        );
    }
}
