//! Persistencia SQLite con rusqlite (ADR 0001). Migraciones versionadas con `PRAGMA user_version`.
pub mod repo;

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
];

pub fn schema_version() -> i64 {
    MIGRATIONS.len() as i64
}

fn configure(conn: &Connection) -> AppResult<()> {
    conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL;")?;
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
    conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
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
}
