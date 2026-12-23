//! Nombres en español para mostrar de registros importados de fuentes en inglés (USDA FDC).
//!
//! `food.name_es` guarda el nombre original de la fuente y es inmutable (procedencia, migración
//! 0003). La traducción curada vive en `resources/i18n/usda-names-es.tsv` (fuente, FDC ID, nombre
//! original, nombre en español) y se copia a `food.display_name_es` solo si el nombre original del
//! registro coincide con el del recurso: si la fuente cambia la descripción, no se aplica una
//! traducción desactualizada y se muestra el original. Nunca toca valores ni cantidades.
//! La búsqueda indexa el nombre en español y conserva el original como alias.
use rusqlite::{params, Connection};
use std::collections::HashMap;

use crate::error::AppResult;

const NAMES_TSV: &str = include_str!("../../resources/i18n/usda-names-es.tsv");
const GROUPS_TSV: &str = include_str!("../../resources/i18n/food-groups-es.tsv");

/// Filas del recurso: (fuente, ID en la fuente, nombre original, nombre en español).
pub fn curated_names(
) -> impl Iterator<Item = (&'static str, &'static str, &'static str, &'static str)> {
    NAMES_TSV.lines().skip(1).filter_map(|l| {
        let mut it = l.split('\t');
        Some((it.next()?, it.next()?, it.next()?, it.next()?))
    })
}

/// Grupos de alimentos: (nombre original, nombre en español).
pub fn curated_groups() -> impl Iterator<Item = (&'static str, &'static str)> {
    GROUPS_TSV
        .lines()
        .skip(1)
        .filter_map(|l| l.split_once('\t'))
}

/// Aplica las traducciones a los registros (con `jobs`, solo a los de esos trabajos de importación)
/// y a los grupos. Idempotente. Devuelve cuántos registros cambiaron.
pub fn apply(conn: &Connection, jobs: Option<&[i64]>) -> AppResult<usize> {
    let scope = match jobs {
        Some([]) => return Ok(0),
        Some(ids) => format!(
            " AND import_job_id IN ({})",
            ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
        ),
        None => String::new(),
    };
    conn.execute_batch("SAVEPOINT food_names")?;
    match apply_inner(conn, &scope) {
        Ok(n) => {
            conn.execute_batch("RELEASE food_names")?;
            Ok(n)
        }
        Err(e) => {
            conn.execute_batch("ROLLBACK TO food_names; RELEASE food_names")?;
            Err(e)
        }
    }
}

fn apply_inner(conn: &Connection, scope: &str) -> AppResult<usize> {
    let has_groups: bool =
        conn.query_row("SELECT EXISTS (SELECT 1 FROM food_group)", [], |r| r.get(0))?;
    if has_groups {
        let mut set = conn
            .prepare("UPDATE food_group SET name_es = ?2 WHERE name = ?1 AND name_es IS NOT ?2")?;
        for (name, es) in curated_groups() {
            set.execute(params![name, es])?;
        }
    }
    let has_usda: bool = conn.query_row(
        &format!("SELECT EXISTS (SELECT 1 FROM food WHERE source_id LIKE 'usda-fdc-%' AND kind <> 'concept'{scope})"),
        [],
        |r| r.get(0),
    )?;
    if !has_usda {
        return Ok(0);
    }
    let mut find = conn.prepare(&format!(
        "SELECT id FROM food WHERE source_id = ?1 AND source_food_id = ?2 AND name_es = ?3
           AND display_name_es IS NOT ?4 AND kind <> 'concept'{scope}"
    ))?;
    let rows: HashMap<String, i64> = conn
        .prepare("SELECT food_id, rowid FROM food_fts")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let mut set = conn.prepare("UPDATE food SET display_name_es = ?2 WHERE id = ?1")?;
    let mut n = 0;
    for (source, fdc, original, es) in curated_names() {
        let ids: Vec<String> = find
            .query_map(params![source, fdc, original, es], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        for id in ids {
            set.execute(params![id, es])?;
            if let Some(row) = rows.get(&id) {
                super::catalog_links::refresh_search_row(conn, &id, *row)?;
            }
            n += 1;
        }
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_recurso_cubre_las_tres_bases_usda_y_conserva_el_original() {
        let rows: Vec<_> = curated_names().collect();
        assert_eq!(rows.len(), 13_649);
        for (s, fdc, original, es) in &rows {
            assert!(
                *s == "usda-fdc-foundation" || *s == "usda-fdc-sr-legacy" || *s == "usda-fdc-fndds",
                "fuente desconocida: {s}"
            );
            assert!(
                fdc.bytes().all(|b| b.is_ascii_digit()),
                "FDC ID no numérico: {fdc}"
            );
            assert!(!original.is_empty() && !es.trim().is_empty());
        }
        let pollo = rows.iter().find(|r| r.1 == "171477").expect("FDC 171477");
        assert_eq!(
            pollo.2,
            "Chicken, broilers or fryers, breast, meat only, cooked, roasted"
        );
        assert!(pollo.3.starts_with("Pollo"), "{}", pollo.3);
        assert_eq!(curated_groups().count(), 197);
    }

    fn insert_usda(c: &Connection, id: &str, fdc: &str, name: &str) {
        c.execute(
            "INSERT INTO food (id, name_es, category, culinary_role, origin, emoji, sort_order, kind,
                               source_id, source_food_id, verification_status, name_norm)
             VALUES (?1, ?2, 'uncategorized', 'protein', 'animal', '', 0, 'generic',
                     'usda-fdc-sr-legacy', ?3, 'official', lower(?2))",
            params![id, name, fdc],
        )
        .unwrap();
        c.execute(
            "INSERT INTO food_fts (food_id, name, aliases, brand) VALUES (?1, ?2, '', '')",
            params![id, name],
        )
        .unwrap();
    }

    #[test]
    fn traduce_solo_si_el_original_coincide_y_busca_en_ambos_idiomas() {
        let c = crate::db::open_in_memory();
        insert_usda(
            &c,
            "usda:171477",
            "171477",
            "Chicken, broilers or fryers, breast, meat only, cooked, roasted",
        );
        insert_usda(
            &c,
            "usda:171478",
            "171478",
            "Descripción cambiada por la fuente",
        );
        assert_eq!(apply(&c, None).unwrap(), 1);
        let (orig, es): (String, Option<String>) = c
            .query_row(
                "SELECT name_es, display_name_es FROM food WHERE id = 'usda:171477'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(
            orig,
            "Chicken, broilers or fryers, breast, meat only, cooked, roasted"
        );
        let es = es.unwrap();
        assert!(es.starts_with("Pollo"), "{es}");
        let otro: Option<String> = c
            .query_row(
                "SELECT display_name_es FROM food WHERE id = 'usda:171478'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(otro, None);
        let hits = |q: &str| -> i64 {
            c.query_row(
                "SELECT COUNT(*) FROM food_fts WHERE food_fts MATCH ?1 AND food_id LIKE 'usda:%'",
                [q],
                |r| r.get(0),
            )
            .unwrap()
        };
        assert_eq!(hits("pechuga pollo"), 1);
        assert_eq!(hits("chicken breast"), 1);
        // Idempotente: una segunda pasada no cambia nada.
        assert_eq!(apply(&c, None).unwrap(), 0);
    }
}
