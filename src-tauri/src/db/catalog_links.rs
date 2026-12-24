//! Mapeo curado de conceptos del catálogo FOOD OS a registros USDA FoodData Central por FDC ID
//! (`resources/concept-links-usda.csv`). Cada fila cita la fuente y el ID: nunca se vincula por
//! similitud de nombre (spec food-provenance). Solo rellena vínculos vacíos: no pisa uno del usuario.
use rusqlite::{params, Connection, OptionalExtension};

use crate::error::{AppError, AppResult};

const LINKS_CSV: &str = include_str!("../../resources/concept-links-usda.csv");

/// (concepto, fuente, ID en la fuente).
pub fn curated_links() -> AppResult<Vec<(String, String, String)>> {
    let mut rd = csv::Reader::from_reader(LINKS_CSV.as_bytes());
    let mut out = Vec::new();
    for row in rd.records() {
        let r = row.map_err(|e| AppError::State(format!("mapeo curado ilegible: {e}")))?;
        out.push((r[0].to_string(), r[1].to_string(), r[2].to_string()));
    }
    Ok(out)
}

/// Aplica el mapeo curado a los registros sin vínculo. Con `jobs`, solo a los importados por esos
/// trabajos. Devuelve cuántos registros se vincularon.
pub fn apply(conn: &Connection, jobs: Option<&[i64]>) -> AppResult<usize> {
    let scope = match jobs {
        Some([]) => return Ok(0),
        Some(ids) => format!(
            " AND import_job_id IN ({})",
            ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
        ),
        None => String::new(),
    };
    let mut find = conn.prepare(&format!(
        "SELECT id FROM food WHERE source_id = ?1 AND source_food_id = ?2 AND concept_id IS NULL
           AND kind <> 'concept'{scope}"
    ))?;
    let mut set = conn.prepare("UPDATE food SET concept_id = ?1 WHERE id = ?2")?;
    let mut n = 0;
    for (concept, source, fdc) in curated_links()? {
        let ids: Vec<String> = find
            .query_map(params![source, fdc], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        for id in ids {
            set.execute(params![concept, id])?;
            refresh_search_aliases(conn, &id)?;
            n += 1;
        }
    }
    Ok(n)
}

/// La búsqueda encuentra un registro también por el nombre (en español) de su concepto vinculado y,
/// si tiene nombre traducido para mostrar, por su nombre original de la fuente.
pub fn refresh_search_aliases(conn: &Connection, id: &str) -> AppResult<()> {
    let row: Option<i64> = conn
        .prepare_cached("SELECT rowid FROM food_fts WHERE food_id = ?1")?
        .query_row([id], |r| r.get(0))
        .optional()?;
    row.map_or(Ok(()), |row| refresh_search_row(conn, id, row))
}

/// Como `refresh_search_aliases`, con la fila ya localizada. `food_fts` no tiene índice por
/// alimento: al actualizar miles, buscar cada uno recorrería la tabla entera cada vez.
pub(super) fn refresh_search_row(conn: &Connection, id: &str, row: i64) -> AppResult<()> {
    conn.prepare_cached(
        "UPDATE food_fts SET
            name = COALESCE((SELECT COALESCE(display_name_es, name_es) FROM food WHERE id = ?1), name),
            aliases = trim(
            COALESCE((SELECT group_concat(alias, ' ') FROM food_alias WHERE food_id = ?1), '') || ' ' ||
            COALESCE((SELECT c.name_es FROM food f JOIN food c ON c.id = f.concept_id WHERE f.id = ?1), '') || ' ' ||
            COALESCE((SELECT name_es FROM food WHERE id = ?1 AND display_name_es IS NOT NULL
                        AND display_name_es <> name_es), ''))
         WHERE rowid = ?2",
    )?
    .execute(params![id, row])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_mapeo_cita_conceptos_y_fuentes_validos() {
        let c = crate::db::open_in_memory();
        let links = curated_links().unwrap();
        assert!(links.len() > 150);
        for (concept, source, fdc) in &links {
            let kind: String = c
                .query_row("SELECT kind FROM food WHERE id = ?1", [concept], |r| {
                    r.get(0)
                })
                .unwrap_or_else(|_| panic!("concepto inexistente: {concept}"));
            assert_eq!(kind, "concept");
            assert!(
                source == "usda-fdc-foundation" || source == "usda-fdc-sr-legacy",
                "{source}"
            );
            assert!(fdc.parse::<u64>().is_ok(), "{fdc}");
        }
    }
}
