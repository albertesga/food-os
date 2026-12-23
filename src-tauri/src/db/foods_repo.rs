//! Repositorio de la base de composición de alimentos (Fase 2). SQL siempre parametrizado.
//! Los valores nutricionales son inmutables (triggers de la migración 0003): este módulo solo
//! inserta; una corrección crea un registro nuevo.
use rusqlite::types::ToSql;
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::domain::composition::claims::{self, NutritionFilter};
use crate::domain::composition::label::per_100;
use crate::domain::composition::priority::{self, ImportOutcome};
use crate::domain::composition::validate::{self, Defaults, Issue};
use crate::domain::composition::{
    enum_parse, enum_str, nutrients, text, Basis, CanonicalFood, FoodDraft, FoodKind,
    NutrientValue, Portion, PreparationState, RawNutrient, SourceType, ValueStatus,
    VerificationStatus,
};
use crate::error::{AppError, AppResult};
use crate::import::{Row, Sink};

use super::repo::now;

const UNCATEGORIZED: &str = "uncategorized";
const BATCH: usize = 1000;

pub(crate) fn conv<T: serde::de::DeserializeOwned>(s: String) -> rusqlite::Result<T> {
    enum_parse(&s).ok_or_else(|| {
        rusqlite::Error::FromSqlConversionFailure(
            0,
            rusqlite::types::Type::Text,
            format!("valor desconocido: {s}").into(),
        )
    })
}

/// Rellena `name_norm` de los conceptos de catálogo (la normalización sin tildes vive en Rust).
pub fn backfill_name_norm(conn: &Connection) -> AppResult<()> {
    let rows: Vec<(String, String)> = conn
        .prepare("SELECT id, name_es FROM food WHERE name_norm = ''")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    for (id, name) in rows {
        conn.execute(
            "UPDATE food SET name_norm = ?1 WHERE id = ?2",
            params![text::normalize(&name), id],
        )?;
    }
    Ok(())
}

// ── Fuentes ─────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FoodSourceView {
    pub id: String,
    pub name: String,
    pub source_type: SourceType,
    pub license: String,
    pub license_url: Option<String>,
    pub attribution: String,
    pub redistribution: String,
    pub homepage: Option<String>,
    pub priority: i64,
    pub food_count: i64,
}

pub fn list_sources(conn: &Connection) -> AppResult<Vec<FoodSourceView>> {
    let mut st = conn.prepare(
        "SELECT s.id, s.name, s.source_type, s.license, s.license_url, s.attribution, s.redistribution,
                s.homepage, s.priority,
                (SELECT COUNT(*) FROM food f WHERE f.source_id = s.id AND f.kind <> 'concept')
         FROM food_source s ORDER BY s.priority, s.id",
    )?;
    let v = st
        .query_map([], |r| {
            Ok(FoodSourceView {
                id: r.get(0)?,
                name: r.get(1)?,
                source_type: conv(r.get(2)?)?,
                license: r.get(3)?,
                license_url: r.get(4)?,
                attribution: r.get(5)?,
                redistribution: r.get(6)?,
                homepage: r.get(7)?,
                priority: r.get(8)?,
                food_count: r.get(9)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(v)
}

fn source_type(conn: &Connection, id: &str) -> AppResult<Option<SourceType>> {
    let t: Option<String> = conn
        .prepare_cached("SELECT source_type FROM food_source WHERE id = ?1")?
        .query_row([id], |r| r.get(0))
        .optional()?;
    Ok(t.and_then(|t| enum_parse(&t)))
}

// ── Escritura ───────────────────────────────────────────────────────────────

pub struct InsertMeta<'a> {
    pub id: &'a str,
    pub job_id: Option<i64>,
    pub obtained_at: &'a str,
    pub derived_from: Option<&'a str>,
    pub verification: Option<VerificationStatus>,
}

fn insert_food(conn: &Connection, f: &CanonicalFood, m: &InsertMeta) -> AppResult<()> {
    let st = source_type(conn, &f.source_id)?.ok_or_else(|| {
        AppError::validation("source_id", format!("Fuente desconocida: {}.", f.source_id))
    })?;
    let (quality, confidence) = priority::default_quality(st);
    let verification = m
        .verification
        .unwrap_or_else(|| priority::default_verification(st));
    let group_id = match &f.food_group {
        Some(g) => {
            let gid = format!("{}:{}", f.source_id, text::normalize(g));
            conn.prepare_cached(
                "INSERT OR IGNORE INTO food_group (id, name, source_id) VALUES (?1, ?2, ?3)",
            )?
            .execute(params![gid, g, f.source_id])?;
            Some(gid)
        }
        None => None,
    };
    conn.prepare_cached(
        "INSERT INTO food (id, name_es, category, culinary_role, origin, emoji, sort_order, kind,
            preparation_state, basis, scientific_name, brand, food_group_id, source_id, source_food_id,
            source_name, obtained_at, source_updated_at, verification_status, quality, confidence,
            edible_portion_pct, derived_from_food_id, import_job_id, name_norm, notes, created_at)
         VALUES (?1, ?2, ?3, 'unassigned', 'unknown', '', 0, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13,
            ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?13)",
    )?
    .execute(params![
        m.id,
        f.name,
        f.category.as_deref().unwrap_or(UNCATEGORIZED),
        enum_str(f.kind),
        enum_str(f.preparation_state),
        enum_str(f.basis),
        f.scientific_name,
        f.brand,
        group_id,
        f.source_id,
        f.source_food_id,
        f.source_name,
        m.obtained_at,
        f.source_updated_at,
        enum_str(verification),
        quality,
        confidence,
        f.edible_portion_pct,
        m.derived_from,
        m.job_id,
        f.name_norm,
        f.notes,
    ])?;
    let mut ins = conn.prepare_cached(
        "INSERT INTO food_nutrient (food_id, nutrient_code, value, status, derivation) VALUES (?1, ?2, ?3, ?4, ?5)",
    )?;
    for n in &f.nutrients {
        ins.execute(params![
            m.id,
            n.code,
            n.value,
            enum_str(n.status),
            n.derivation
        ])?;
    }
    let mut al = conn.prepare_cached(
        "INSERT OR IGNORE INTO food_alias (food_id, alias, alias_norm) VALUES (?1, ?2, ?3)",
    )?;
    for a in &f.aliases {
        al.execute(params![m.id, a, text::normalize(a)])?;
    }
    let mut bc = conn
        .prepare_cached("INSERT OR IGNORE INTO food_barcode (barcode, food_id) VALUES (?1, ?2)")?;
    for b in &f.barcodes {
        bc.execute(params![b, m.id])?;
    }
    let mut po = conn.prepare_cached(
        "INSERT INTO food_portion (food_id, label, amount, unit, gram_weight, source_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
    )?;
    for p in &f.portions {
        po.execute(params![
            m.id,
            p.label,
            p.amount,
            p.unit,
            p.gram_weight,
            f.source_id
        ])?;
    }
    conn.prepare_cached(
        "INSERT INTO food_fts (food_id, name, aliases, brand) VALUES (?1, ?2, ?3, ?4)",
    )?
    .execute(params![
        m.id,
        f.name,
        f.aliases.join(" "),
        f.brand.as_deref().unwrap_or("")
    ])?;
    Ok(())
}

pub(crate) fn load_values(conn: &Connection, id: &str) -> AppResult<Vec<NutrientValue>> {
    let v = conn
        .prepare_cached(
            "SELECT nutrient_code, value, status, derivation FROM food_nutrient WHERE food_id = ?1",
        )?
        .query_map([id], |r| {
            Ok(NutrientValue {
                code: r.get(0)?,
                value: r.get(1)?,
                status: conv(r.get(2)?)?,
                derivation: r.get(3)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(v)
}

fn id_free(conn: &Connection, id: &str) -> AppResult<bool> {
    Ok(conn
        .prepare_cached("SELECT 1 FROM food WHERE id = ?1")?
        .query_row([id], |_| Ok(()))
        .optional()?
        .is_none())
}

/// Primer id libre `base`, `base@v2`, `base@v3`…
fn free_id(conn: &Connection, base: &str) -> AppResult<String> {
    if id_free(conn, base)? {
        return Ok(base.to_string());
    }
    for v in 2.. {
        let id = format!("{base}@v{v}");
        if id_free(conn, &id)? {
            return Ok(id);
        }
    }
    unreachable!()
}

fn mark_superseded(conn: &Connection, old: &str, new: &str) -> AppResult<()> {
    conn.execute(
        "UPDATE food SET superseded_by_food_id = ?1 WHERE id = ?2",
        params![new, old],
    )?;
    Ok(())
}

// ── Importación ─────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConflictPolicy {
    Skip,
    NewVersion,
}

pub struct ImportSpec {
    pub source_id: String,
    pub format: String,
    pub file_name: String,
    pub conflict_policy: ConflictPolicy,
    pub license_accepted: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportJob {
    pub id: i64,
    pub source_id: String,
    pub format: String,
    pub file_name: String,
    pub conflict_policy: String,
    pub status: String,
    pub started_at: String,
    pub finished_at: Option<String>,
    pub records_read: i64,
    pub imported: i64,
    pub skipped: i64,
    pub errors: i64,
    pub warnings: i64,
    pub duplicates: i64,
    pub conflicts: i64,
    pub possible_duplicates: i64,
    /// Nutriente → nº de alimentos importados sin ese dato.
    pub missing_nutrients: BTreeMap<String, i64>,
    pub failure: Option<String>,
}

pub fn create_job(conn: &Connection, spec: &ImportSpec) -> AppResult<i64> {
    if !spec.license_accepted {
        return Err(AppError::validation(
            "licenseAccepted",
            "Debes aceptar la licencia y las condiciones de la fuente.",
        ));
    }
    if source_type(conn, &spec.source_id)?.is_none() {
        return Err(AppError::validation("sourceId", "Fuente desconocida."));
    }
    let t = now(conn)?;
    conn.execute(
        "INSERT INTO food_import_job (source_id, format, file_name, conflict_policy, license_accepted, status, started_at)
         VALUES (?1, ?2, ?3, ?4, 1, 'running', ?5)",
        params![spec.source_id, spec.format, spec.file_name, enum_str(spec.conflict_policy), t],
    )?;
    Ok(conn.last_insert_rowid())
}

#[derive(Default)]
struct Counters {
    read: i64,
    imported: i64,
    skipped: i64,
    errors: i64,
    warnings: i64,
    duplicates: i64,
    conflicts: i64,
    possible_duplicates: i64,
    missing: BTreeMap<String, i64>,
}

fn save_counters(conn: &Connection, job: i64, c: &Counters) -> AppResult<()> {
    conn.prepare_cached(
        "UPDATE food_import_job SET records_read = ?2, imported = ?3, skipped = ?4, errors = ?5, warnings = ?6,
            duplicates = ?7, conflicts = ?8, possible_duplicates = ?9, missing_nutrients = ?10 WHERE id = ?1",
    )?
    .execute(params![
        job,
        c.read,
        c.imported,
        c.skipped,
        c.errors,
        c.warnings,
        c.duplicates,
        c.conflicts,
        c.possible_duplicates,
        serde_json::to_string(&c.missing)?,
    ])?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn add_issue(
    conn: &Connection,
    job: i64,
    row: &str,
    kind: &str,
    field: Option<&str>,
    msg: &str,
    sfid: Option<&str>,
    food: Option<&str>,
) -> AppResult<()> {
    conn.prepare_cached(
        "INSERT INTO food_import_issue (job_id, row_ref, kind, field, message, source_food_id, food_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
    )?
    .execute(params![job, row, kind, field, msg, sfid, food])?;
    Ok(())
}

fn existing_identity(conn: &Connection, f: &CanonicalFood) -> AppResult<Option<String>> {
    let id = match &f.source_food_id {
        Some(sfid) => conn
            .prepare_cached("SELECT id FROM food WHERE source_id = ?1 AND source_food_id = ?2 AND superseded_by_food_id IS NULL")?
            .query_row(params![f.source_id, sfid], |r| r.get(0))
            .optional()?,
        None => conn
            .prepare_cached(
                "SELECT id FROM food WHERE source_id = ?1 AND source_food_id IS NULL AND name_norm = ?2
                   AND preparation_state = ?3 AND COALESCE(brand, '') = ?4 AND superseded_by_food_id IS NULL",
            )?
            .query_row(
                params![f.source_id, f.name_norm, enum_str(f.preparation_state), f.brand.as_deref().unwrap_or("")],
                |r| r.get(0),
            )
            .optional()?,
    };
    Ok(id)
}

/// Coincidencias en OTRA fuente: mismo código de barras, o mismo nombre normalizado + estado + marca.
/// Solo se informan; nunca se fusionan.
fn possible_duplicates(
    conn: &Connection,
    f: &CanonicalFood,
) -> AppResult<Vec<(String, &'static str)>> {
    let mut out = vec![];
    for b in &f.barcodes {
        let hits: Vec<String> = conn
            .prepare_cached("SELECT f.id FROM food_barcode b JOIN food f ON f.id = b.food_id WHERE b.barcode = ?1 AND f.source_id <> ?2 LIMIT 3")?
            .query_map(params![b, f.source_id], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        out.extend(hits.into_iter().map(|h| (h, "mismo código de barras")));
    }
    let hits: Vec<String> = conn
        .prepare_cached(
            "SELECT id FROM food WHERE name_norm = ?1 AND preparation_state = ?2 AND COALESCE(brand, '') = ?3
               AND source_id <> ?4 AND kind <> 'concept' LIMIT 3",
        )?
        .query_map(
            params![f.name_norm, enum_str(f.preparation_state), f.brand.as_deref().unwrap_or(""), f.source_id],
            |r| r.get(0),
        )?
        .collect::<Result<_, _>>()?;
    out.extend(
        hits.into_iter()
            .map(|h| (h, "mismo nombre, estado y marca")),
    );
    Ok(out)
}

struct Importer<'c> {
    conn: &'c Connection,
    job: i64,
    spec_source: String,
    policy: ConflictPolicy,
    obtained_at: String,
    c: Counters,
    in_batch: usize,
    /// Vista previa (Fase 10): todo ocurre dentro de una transacción externa que se deshace.
    dry: bool,
}

impl Importer<'_> {
    fn issues(
        &mut self,
        row: &str,
        kind: &str,
        list: &[Issue],
        sfid: Option<&str>,
    ) -> AppResult<()> {
        for i in list {
            add_issue(
                self.conn,
                self.job,
                row,
                kind,
                Some(&i.field),
                &i.message,
                sfid,
                None,
            )?;
        }
        Ok(())
    }

    fn row(&mut self, row: Row) -> AppResult<()> {
        if self.dry {
            self.c.read += 1;
            return self.process(row);
        }
        if self.in_batch == 0 {
            self.conn.execute_batch("BEGIN IMMEDIATE")?;
        }
        self.in_batch += 1;
        self.c.read += 1;
        self.process(row)?;
        if self.in_batch >= BATCH {
            self.commit()?;
        }
        Ok(())
    }

    fn commit(&mut self) -> AppResult<()> {
        if self.in_batch > 0 {
            save_counters(self.conn, self.job, &self.c)?;
            self.conn.execute_batch("COMMIT")?;
            self.in_batch = 0;
        }
        Ok(())
    }

    fn process(&mut self, row: Row) -> AppResult<()> {
        let draft = match row.draft {
            Ok(d) => d,
            Err(msg) => {
                self.c.errors += 1;
                self.c.skipped += 1;
                return add_issue(
                    self.conn,
                    self.job,
                    &row.row_ref,
                    "error",
                    None,
                    &msg,
                    None,
                    None,
                );
            }
        };
        let sfid = draft.source_food_id.clone();
        let defaults = Defaults {
            source_id: self.spec_source.clone(),
            kind: FoodKind::Generic,
        };
        let (food, warnings) = match validate::normalize(draft, &defaults) {
            Ok(x) => x,
            Err(errs) => {
                self.c.errors += 1;
                self.c.skipped += 1;
                return self.issues(&row.row_ref, "error", &errs, sfid.as_deref());
            }
        };
        if food.kind == FoodKind::Concept {
            self.c.errors += 1;
            self.c.skipped += 1;
            return add_issue(
                self.conn,
                self.job,
                &row.row_ref,
                "error",
                Some("kind"),
                "No se pueden importar conceptos de catálogo.",
                sfid.as_deref(),
                None,
            );
        }
        if source_type(self.conn, &food.source_id)?.is_none() {
            self.c.errors += 1;
            self.c.skipped += 1;
            return add_issue(
                self.conn,
                self.job,
                &row.row_ref,
                "error",
                Some("source_id"),
                "Fuente desconocida.",
                sfid.as_deref(),
                None,
            );
        }
        if !warnings.is_empty() {
            self.c.warnings += 1;
            self.issues(&row.row_ref, "warning", &warnings, sfid.as_deref())?;
        }
        let existing = existing_identity(self.conn, &food)?;
        let outcome = match &existing {
            Some(id) => priority::classify(Some(&load_values(self.conn, id)?), &food.nutrients),
            None => ImportOutcome::New,
        };
        let new_id = match (outcome, self.policy) {
            (ImportOutcome::Duplicate, _) => {
                self.c.duplicates += 1;
                self.c.skipped += 1;
                return add_issue(
                    self.conn,
                    self.job,
                    &row.row_ref,
                    "duplicate",
                    None,
                    "Registro ya importado con los mismos valores: se omite.",
                    sfid.as_deref(),
                    existing.as_deref(),
                );
            }
            (ImportOutcome::Conflict, ConflictPolicy::Skip) => {
                self.c.conflicts += 1;
                self.c.skipped += 1;
                return add_issue(self.conn, self.job, &row.row_ref, "conflict", None, "Ya existe con valores distintos: no se modifica. Reimporta con «crear nueva versión» si quieres conservar ambos.", sfid.as_deref(), existing.as_deref());
            }
            (ImportOutcome::Conflict, ConflictPolicy::NewVersion) => {
                self.c.conflicts += 1;
                let old = existing.as_deref().expect("conflicto implica existente");
                let base = old.split('@').next().unwrap_or(old).to_string();
                free_id(self.conn, &base)?
            }
            (ImportOutcome::New, _) => {
                let base = match &food.source_food_id {
                    Some(s) => format!("{}:{}", food.source_id, s),
                    None => format!("{}:j{}-{}", food.source_id, self.job, self.c.read),
                };
                free_id(self.conn, &base)?
            }
        };
        for (other, why) in possible_duplicates(self.conn, &food)? {
            self.c.possible_duplicates += 1;
            add_issue(
                self.conn,
                self.job,
                &row.row_ref,
                "possible_duplicate",
                None,
                &format!("Posible duplicado de {other} ({why}). No se fusiona."),
                sfid.as_deref(),
                Some(&other),
            )?;
        }
        insert_food(
            self.conn,
            &food,
            &InsertMeta {
                id: &new_id,
                job_id: Some(self.job),
                obtained_at: &self.obtained_at,
                derived_from: None,
                verification: None,
            },
        )?;
        if outcome == ImportOutcome::Conflict {
            let old = existing.expect("conflicto implica existente");
            mark_superseded(self.conn, &old, &new_id)?;
            add_issue(self.conn, self.job, &row.row_ref, "conflict", None, &format!("Valores distintos: se crea la versión {new_id}; {old} se conserva como sustituido."), sfid.as_deref(), Some(&new_id))?;
        }
        for d in nutrients::NUTRIENTS {
            if !food.nutrients.iter().any(|n| n.code == d.code) {
                *self.c.missing.entry(d.code.to_string()).or_default() += 1;
            }
        }
        self.c.imported += 1;
        Ok(())
    }
}

/// Ejecuta una importación ya creada con `create_job`. `read` entrega las filas al sumidero.
pub fn run_import(
    conn: &Connection,
    job: i64,
    policy: ConflictPolicy,
    read: impl FnOnce(&mut Sink) -> AppResult<()>,
) -> AppResult<ImportJob> {
    let spec_source: String = conn.query_row(
        "SELECT source_id FROM food_import_job WHERE id = ?1",
        [job],
        |r| r.get(0),
    )?;
    let mut imp = Importer {
        conn,
        job,
        spec_source,
        policy,
        obtained_at: now(conn)?,
        c: Counters::default(),
        in_batch: 0,
        dry: false,
    };
    let result = read(&mut |row| imp.row(row));
    let result = result.and_then(|_| imp.commit());
    // Vínculos con el catálogo y nombres en español antes de darlo por completado: quien espera a
    // que termine (la primera semana) encuentra los datos listos y la base sin ocupar.
    let finished = result.is_ok().then(|| label_imported(conn, job));
    let t = now(conn)?;
    match result {
        Ok(()) => {
            conn.execute(
                "UPDATE food_import_job SET status = 'completed', finished_at = ?2 WHERE id = ?1",
                params![job, t],
            )?;
        }
        Err(e) => {
            // Lo ya validado se conserva; el trabajo queda como fallido con el motivo.
            let _ = imp.commit();
            if conn.is_autocommit() {
                save_counters(conn, job, &imp.c)?;
            } else {
                conn.execute_batch("ROLLBACK")?;
            }
            let msg = match &e {
                AppError::Validation { message, .. } => message.clone(),
                _ => "Error interno durante la importación.".to_string(),
            };
            conn.execute(
                "UPDATE food_import_job SET status = 'failed', finished_at = ?2, failure = ?3 WHERE id = ?1",
                params![job, t, msg],
            )?;
        }
    }
    finished.unwrap_or_else(|| label_imported(conn, job))?;
    get_job(conn, job)
}

fn label_imported(conn: &Connection, job: i64) -> AppResult<()> {
    // Mapeo curado del catálogo por ID de fuente (no por nombre) para lo importado en este trabajo.
    super::catalog_links::apply(conn, Some(&[job]))?;
    // Nombres en español para mostrar (el original queda como alias de búsqueda).
    super::food_names::apply(conn, Some(&[job]))?;
    Ok(())
}

/// Resultado de la vista previa de una importación de alimentos: nada queda escrito.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FoodImportPreview {
    pub counts: ImportJob,
    pub issues: Vec<ImportIssue>,
    pub sample: Vec<PreviewFood>,
    /// Se analizaron solo los primeros registros (fichero grande o tiempo agotado).
    pub partial: bool,
    pub records_limit: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewFood {
    pub name: String,
    pub preparation_state: String,
    pub basis: String,
    pub brand: Option<String>,
    pub source_food_id: Option<String>,
    /// (código, valor, unidad, estado) de energía y macronutrientes principales.
    pub nutrients: Vec<(String, Option<f64>, String, String)>,
}

const PREVIEW_STOP: &str = "\u{0}preview-limit";

/// Analiza `read` con la misma validación, duplicados y conflictos que una importación real, dentro
/// de una transacción que se deshace al terminar. Se detiene tras `limit` registros o `deadline`.
pub fn preview_import(
    conn: &Connection,
    spec: &ImportSpec,
    limit: Option<u64>,
    deadline: std::time::Instant,
    read: impl FnOnce(&mut Sink) -> AppResult<()>,
) -> AppResult<FoodImportPreview> {
    conn.execute_batch("BEGIN")?;
    let result = (|| {
        let job = create_job(conn, spec)?;
        let mut imp = Importer {
            conn,
            job,
            spec_source: spec.source_id.clone(),
            policy: spec.conflict_policy,
            obtained_at: now(conn)?,
            c: Counters::default(),
            in_batch: 0,
            dry: true,
        };
        let mut partial = false;
        let res = read(&mut |row| {
            if limit.is_some_and(|l| imp.c.read as u64 >= l) || std::time::Instant::now() > deadline
            {
                partial = true;
                return Err(AppError::validation("preview", PREVIEW_STOP));
            }
            imp.row(row)
        });
        match res {
            Ok(()) => {}
            Err(AppError::Validation { message, .. }) if message == PREVIEW_STOP => {}
            Err(e) => return Err(e),
        }
        save_counters(conn, job, &imp.c)?;
        let counts = get_job(conn, job)?;
        let issues = list_issues(conn, job, None, 200, 0)?;
        let mut st = conn.prepare(
            "SELECT id, COALESCE(display_name_es, name_es), preparation_state, basis, brand, source_food_id FROM food
             WHERE import_job_id = ?1 ORDER BY rowid LIMIT 20",
        )?;
        type FoodRow = (
            String,
            String,
            String,
            String,
            Option<String>,
            Option<String>,
        );
        let foods: Vec<FoodRow> = st
            .query_map([job], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ))
            })?
            .collect::<Result<_, _>>()?;
        let mut nst = conn.prepare(
            "SELECT n.nutrient_code, n.value, d.unit, n.status FROM food_nutrient n
             JOIN nutrient_definition d ON d.code = n.nutrient_code
             WHERE n.food_id = ?1 AND n.nutrient_code IN
               ('energy_kcal', 'protein', 'carbohydrate_total', 'carbohydrate_available', 'carbohydrate_label', 'fat_total', 'fiber')
             ORDER BY n.nutrient_code",
        )?;
        let mut sample = Vec::new();
        for (id, name, prep_state, basis, brand, sfid) in foods {
            let nutrients = nst
                .query_map([&id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
                .collect::<Result<_, _>>()?;
            sample.push(PreviewFood {
                name,
                preparation_state: prep_state,
                basis,
                brand,
                source_food_id: sfid,
                nutrients,
            });
        }
        Ok(FoodImportPreview {
            counts,
            issues,
            sample,
            partial,
            records_limit: limit,
        })
    })();
    conn.execute_batch("ROLLBACK")?;
    result
}

/// Marca como fallidos los trabajos que quedaron "en curso" (la app se cerró a mitad).
/// Motivo con el que se marca un trabajo que seguía en curso cuando la app se cerró.
pub const INTERRUPTED: &str = "La app se cerró durante la importación.";

pub fn fail_stale_jobs(conn: &Connection) -> AppResult<()> {
    conn.execute(
        "UPDATE food_import_job SET status = 'failed', failure = ?1 WHERE status = 'running'",
        [INTERRUPTED],
    )?;
    Ok(())
}

fn job_from_row(r: &rusqlite::Row) -> rusqlite::Result<ImportJob> {
    let missing: String = r.get(16)?;
    Ok(ImportJob {
        id: r.get(0)?,
        source_id: r.get(1)?,
        format: r.get(2)?,
        file_name: r.get(3)?,
        conflict_policy: r.get(4)?,
        status: r.get(5)?,
        started_at: r.get(6)?,
        finished_at: r.get(7)?,
        records_read: r.get(8)?,
        imported: r.get(9)?,
        skipped: r.get(10)?,
        errors: r.get(11)?,
        warnings: r.get(12)?,
        duplicates: r.get(13)?,
        conflicts: r.get(14)?,
        possible_duplicates: r.get(15)?,
        missing_nutrients: serde_json::from_str(&missing).unwrap_or_default(),
        failure: r.get(17)?,
    })
}

const JOB_COLS: &str =
    "id, source_id, format, file_name, conflict_policy, status, started_at, finished_at,
    records_read, imported, skipped, errors, warnings, duplicates, conflicts, possible_duplicates,
    missing_nutrients, failure";

pub fn get_job(conn: &Connection, id: i64) -> AppResult<ImportJob> {
    conn.query_row(
        &format!("SELECT {JOB_COLS} FROM food_import_job WHERE id = ?1"),
        [id],
        job_from_row,
    )
    .optional()?
    .ok_or_else(|| AppError::validation("jobId", "Importación no encontrada."))
}

pub fn list_jobs(conn: &Connection) -> AppResult<Vec<ImportJob>> {
    let v = conn
        .prepare(&format!(
            "SELECT {JOB_COLS} FROM food_import_job ORDER BY id DESC LIMIT 100"
        ))?
        .query_map([], job_from_row)?
        .collect::<Result<_, _>>()?;
    Ok(v)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportIssue {
    pub row_ref: String,
    pub kind: String,
    pub field: Option<String>,
    pub message: String,
    pub source_food_id: Option<String>,
    pub food_id: Option<String>,
}

pub fn list_issues(
    conn: &Connection,
    job: i64,
    kind: Option<&str>,
    limit: u32,
    offset: u32,
) -> AppResult<Vec<ImportIssue>> {
    let v = conn
        .prepare(
            "SELECT row_ref, kind, field, message, source_food_id, food_id FROM food_import_issue
             WHERE job_id = ?1 AND (?2 IS NULL OR kind = ?2) ORDER BY id LIMIT ?3 OFFSET ?4",
        )?
        .query_map(params![job, kind, limit.min(500), offset], |r| {
            Ok(ImportIssue {
                row_ref: r.get(0)?,
                kind: r.get(1)?,
                field: r.get(2)?,
                message: r.get(3)?,
                source_food_id: r.get(4)?,
                food_id: r.get(5)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(v)
}

// ── Búsqueda ────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SearchQuery {
    pub text: Option<String>,
    pub barcode: Option<String>,
    pub kinds: Vec<FoodKind>,
    pub category: Option<String>,
    pub food_group_id: Option<String>,
    pub preparation_state: Option<PreparationState>,
    pub source_id: Option<String>,
    pub brand: Option<String>,
    pub favorites_only: bool,
    pub include_superseded: bool,
    pub nutrition: NutritionFilter,
    pub limit: Option<u32>,
    pub offset: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FoodSummary {
    pub id: String,
    pub name: String,
    pub kind: FoodKind,
    pub preparation_state: PreparationState,
    pub basis: Basis,
    pub brand: Option<String>,
    pub category: Option<String>,
    pub food_group: Option<String>,
    pub source_id: String,
    pub source_name: String,
    pub source_type: SourceType,
    pub verification_status: VerificationStatus,
    pub energy_kcal: Option<f64>,
    pub protein: Option<f64>,
    pub carbohydrate: Option<f64>,
    pub fat_total: Option<f64>,
    pub favorite: bool,
    pub superseded: bool,
    /// Nombre del alimento del catálogo al que está vinculado (en español), si lo hay.
    pub concept_name: Option<String>,
    /// Nombre original de la fuente cuando se muestra una traducción (`name`).
    pub name_original: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchPage {
    pub items: Vec<FoodSummary>,
    pub has_more: bool,
}

/// Valores para filtros nutricionales. HC: disponibles → etiqueta → totales.
const FILTER_JOINS: &str = "
  LEFT JOIN food_nutrient ne ON ne.food_id = f.id AND ne.nutrient_code = 'energy_kcal'
  LEFT JOIN food_nutrient np ON np.food_id = f.id AND np.nutrient_code = 'protein'
  LEFT JOIN food_nutrient nca ON nca.food_id = f.id AND nca.nutrient_code = 'carbohydrate_available'
  LEFT JOIN food_nutrient ncl ON ncl.food_id = f.id AND ncl.nutrient_code = 'carbohydrate_label'
  LEFT JOIN food_nutrient nct ON nct.food_id = f.id AND nct.nutrient_code = 'carbohydrate_total'
  LEFT JOIN food_nutrient nfi ON nfi.food_id = f.id AND nfi.nutrient_code = 'fiber'
  LEFT JOIN food_nutrient nsa ON nsa.food_id = f.id AND nsa.nutrient_code = 'fat_saturated'
  LEFT JOIN food_nutrient ntr ON ntr.food_id = f.id AND ntr.nutrient_code = 'fat_trans'
  LEFT JOIN food_nutrient nsu ON nsu.food_id = f.id AND nsu.nutrient_code = 'sugars'";

/// Uniones de la consulta de resumen (una fila por alimento).
const SUMMARY_JOINS: &str = "
  LEFT JOIN food_nutrient ne ON ne.food_id = f.id AND ne.nutrient_code = 'energy_kcal'
  LEFT JOIN food_nutrient np ON np.food_id = f.id AND np.nutrient_code = 'protein'
  LEFT JOIN food_nutrient nfa ON nfa.food_id = f.id AND nfa.nutrient_code = 'fat_total'
  LEFT JOIN food_nutrient nca ON nca.food_id = f.id AND nca.nutrient_code = 'carbohydrate_available'
  LEFT JOIN food_nutrient ncl ON ncl.food_id = f.id AND ncl.nutrient_code = 'carbohydrate_label'
  LEFT JOIN food_nutrient nct ON nct.food_id = f.id AND nct.nutrient_code = 'carbohydrate_total'
  JOIN food_source s ON s.id = f.source_id
  LEFT JOIN food_group g ON g.id = f.food_group_id
  LEFT JOIN food_preference fav ON fav.food_id = f.id AND fav.level = 'love'";

const CARB: &str = "COALESCE(nca.value, ncl.value, nct.value)";

/// Traducción a SQL de `domain::composition::claims` (mismas constantes; test de equivalencia).
fn nutrition_sql(n: &NutritionFilter, w: &mut Vec<String>, p: &mut Vec<Box<dyn ToSql>>) {
    use claims::*;
    if n.high_protein {
        w.push(format!("(ne.value > 0 AND np.value * {KCAL_PER_G_PROTEIN} >= {HIGH_PROTEIN_ENERGY_FRACTION} * ne.value)"));
    }
    if n.high_fiber {
        w.push(format!(
            "(nfi.value >= {HIGH_FIBER_G_PER_100G} OR (ne.value > 0 AND nfi.value * 100.0 / ne.value >= {HIGH_FIBER_G_PER_100KCAL}))"
        ));
    }
    if n.low_saturated_fat {
        w.push(format!(
            "(nsa.value IS NOT NULL AND ne.value IS NOT NULL AND
              (nsa.value + COALESCE(ntr.value, 0)) <= CASE f.basis WHEN 'per_100ml' THEN {LOW_SATFAT_G_PER_100ML} ELSE {LOW_SATFAT_G_PER_100G} END
              AND (nsa.value + COALESCE(ntr.value, 0)) * {KCAL_PER_G_FAT} <= {LOW_SATFAT_ENERGY_FRACTION} * ne.value)"
        ));
    }
    if n.low_sugars {
        w.push(format!(
            "(nsu.value IS NOT NULL AND nsu.value <= CASE f.basis WHEN 'per_100ml' THEN {LOW_SUGARS_G_PER_100ML} ELSE {LOW_SUGARS_G_PER_100G} END)"
        ));
    }
    if let Some(m) = n.energy_min_kcal {
        w.push("ne.value >= ?".into());
        p.push(Box::new(m));
    }
    if let Some(m) = n.energy_max_kcal {
        w.push("ne.value <= ?".into());
        p.push(Box::new(m));
    }
    if let Some(m) = n.carbohydrate_min_g {
        w.push(format!("{CARB} >= ?"));
        p.push(Box::new(m));
    }
}

fn fts_query(text: &str) -> Option<String> {
    let t = text::tokens(text);
    (!t.is_empty()).then(|| {
        t.iter()
            .map(|x| format!("\"{x}\"*"))
            .collect::<Vec<_>>()
            .join(" ")
    })
}

pub fn search(conn: &Connection, q: &SearchQuery) -> AppResult<SearchPage> {
    let limit = q.limit.unwrap_or(50).clamp(1, 200);
    let mut w: Vec<String> = vec![];
    let mut p: Vec<Box<dyn ToSql>> = vec![];
    let text = q.text.as_deref().map(str::trim).filter(|t| !t.is_empty());
    // Un texto que es solo un GTIN se trata como búsqueda por código de barras.
    let barcode = q.barcode.clone().or_else(|| {
        text.filter(|t| t.len() >= 8 && t.len() <= 14 && t.bytes().all(|b| b.is_ascii_digit()))
            .map(str::to_string)
    });
    let mut from = String::from("food f");
    let mut order = String::from("s.priority, lower(COALESCE(f.display_name_es, f.name_norm))");
    if let Some(b) = &barcode {
        w.push("f.id IN (SELECT food_id FROM food_barcode WHERE barcode = ?)".into());
        p.push(Box::new(b.clone()));
    } else if let Some(t) = text {
        let Some(m) = fts_query(t) else {
            return Ok(SearchPage {
                items: vec![],
                has_more: false,
            });
        };
        from = "food_fts JOIN food f ON f.id = food_fts.food_id".into();
        w.push("food_fts MATCH ?".into());
        p.push(Box::new(m));
        order = "bm25(food_fts, 0.0, 10.0, 5.0, 2.0), s.priority, length(COALESCE(f.display_name_es, f.name_es))".into();
    }
    let kinds = if q.kinds.is_empty() {
        vec![FoodKind::Generic, FoodKind::Branded, FoodKind::Custom]
    } else {
        q.kinds.clone()
    };
    w.push(format!(
        "f.kind IN ({})",
        kinds
            .iter()
            .map(|k| format!("'{}'", enum_str(*k)))
            .collect::<Vec<_>>()
            .join(", ")
    ));
    if !q.include_superseded {
        w.push("f.superseded_by_food_id IS NULL".into());
    }
    if q.favorites_only {
        // Favorito propio o de su concepto del catálogo (p. ej. marcado en el onboarding).
        w.push(
            "EXISTS (SELECT 1 FROM food_preference fp WHERE fp.level = 'love'
                     AND (fp.food_id = f.id OR fp.food_id = f.concept_id))"
                .into(),
        );
    }
    for (col, val) in [
        ("f.category", q.category.clone()),
        ("f.food_group_id", q.food_group_id.clone()),
        ("f.source_id", q.source_id.clone()),
        ("f.preparation_state", q.preparation_state.map(enum_str)),
    ] {
        if let Some(v) = val {
            w.push(format!("{col} = ?"));
            p.push(Box::new(v));
        }
    }
    if let Some(b) = q.brand.as_deref().map(str::trim).filter(|b| !b.is_empty()) {
        w.push("f.brand LIKE ? ESCAPE '\\'".into());
        p.push(Box::new(format!(
            "%{}%",
            b.replace('\\', "\\\\")
                .replace('%', "\\%")
                .replace('_', "\\_")
        )));
    }
    nutrition_sql(&q.nutrition, &mut w, &mut p);
    let joins = format!(
        "JOIN food_source s ON s.id = f.source_id {}",
        if q.nutrition.is_empty() {
            ""
        } else {
            FILTER_JOINS
        }
    );
    // Fase 1: ids de la página (solo las uniones que exigen los filtros). Fase 2: resúmenes.
    let sql = format!(
        "SELECT f.id FROM {from} {joins} WHERE {} ORDER BY {order} LIMIT ? OFFSET ?",
        w.join(" AND ")
    );
    p.push(Box::new(limit + 1));
    p.push(Box::new(q.offset));
    let mut st = conn.prepare(&sql)?;
    let refs: Vec<&dyn ToSql> = p.iter().map(|b| b.as_ref()).collect();
    let mut ids: Vec<String> = st
        .query_map(refs.as_slice(), |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let has_more = ids.len() > limit as usize;
    ids.truncate(limit as usize);
    let items = ids
        .iter()
        .map(|id| summary(conn, id))
        .collect::<AppResult<Vec<_>>>()?;
    Ok(SearchPage { items, has_more })
}

fn summary_from_row(r: &rusqlite::Row) -> rusqlite::Result<FoodSummary> {
    let category: String = r.get(6)?;
    Ok(FoodSummary {
        id: r.get(0)?,
        name: r.get(1)?,
        kind: conv(r.get(2)?)?,
        preparation_state: conv(r.get(3)?)?,
        basis: conv(r.get(4)?)?,
        brand: r.get(5)?,
        category: (category != UNCATEGORIZED).then_some(category),
        food_group: r.get(7)?,
        source_id: r.get(8)?,
        source_name: r.get(9)?,
        source_type: conv(r.get(10)?)?,
        verification_status: conv(r.get(11)?)?,
        energy_kcal: r.get(12)?,
        protein: r.get(13)?,
        carbohydrate: r.get(14)?,
        fat_total: r.get(15)?,
        favorite: r.get(16)?,
        superseded: r.get(17)?,
        concept_name: r.get(18)?,
        name_original: r.get(19)?,
    })
}

pub(crate) fn summary(conn: &Connection, id: &str) -> AppResult<FoodSummary> {
    conn.prepare_cached(&format!(
        "SELECT f.id, COALESCE(f.display_name_es, f.name_es), f.kind, f.preparation_state, f.basis, f.brand,
                f.category, COALESCE(g.name_es, g.name), f.source_id,
                s.name, s.source_type, f.verification_status, ne.value, np.value, {CARB}, nfa.value,
                fav.food_id IS NOT NULL, f.superseded_by_food_id IS NOT NULL,
                (SELECT c.name_es FROM food c WHERE c.id = f.concept_id),
                CASE WHEN f.display_name_es IS NOT NULL AND f.display_name_es <> f.name_es THEN f.name_es END
         FROM food f {SUMMARY_JOINS} WHERE f.id = ?1"
    ))?
    .query_row([id], summary_from_row)
    .optional()?
    .ok_or_else(|| AppError::validation("id", "Alimento no encontrado."))
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FoodGroupView {
    pub id: String,
    pub name: String,
    pub source_id: String,
}

pub fn list_groups(conn: &Connection) -> AppResult<Vec<FoodGroupView>> {
    let v = conn
        .prepare(
            "SELECT id, COALESCE(name_es, name), source_id FROM food_group
             ORDER BY lower(COALESCE(name_es, name))",
        )?
        .query_map([], |r| {
            Ok(FoodGroupView {
                id: r.get(0)?,
                name: r.get(1)?,
                source_id: r.get(2)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(v)
}

// ── Ficha ───────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NutrientRow {
    pub code: String,
    pub name: String,
    pub unit: String,
    pub group: String,
    /// `None` = sin dato (no es cero).
    pub value: Option<f64>,
    pub status: Option<ValueStatus>,
    pub derivation: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FoodRef {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FoodDetail {
    #[serde(flatten)]
    pub summary: FoodSummary,
    pub scientific_name: Option<String>,
    pub source_food_id: Option<String>,
    pub original_name: Option<String>,
    pub source: FoodSourceView,
    pub obtained_at: Option<String>,
    pub source_updated_at: Option<String>,
    pub quality: Option<String>,
    pub confidence: Option<String>,
    pub edible_portion_pct: Option<f64>,
    pub notes: Option<String>,
    pub import_job_id: Option<i64>,
    pub nutrients: Vec<NutrientRow>,
    pub portions: Vec<Portion>,
    pub aliases: Vec<String>,
    pub barcodes: Vec<String>,
    pub derived_from: Option<FoodRef>,
    pub superseded_by: Option<FoodRef>,
    pub concept: Option<FoodRef>,
}

fn food_ref(conn: &Connection, id: Option<String>) -> AppResult<Option<FoodRef>> {
    let Some(id) = id else { return Ok(None) };
    let name: Option<String> = conn
        .query_row(
            "SELECT COALESCE(display_name_es, name_es) FROM food WHERE id = ?1",
            [&id],
            |r| r.get(0),
        )
        .optional()?;
    Ok(name.map(|name| FoodRef { id, name }))
}

pub fn get_food(conn: &Connection, id: &str) -> AppResult<FoodDetail> {
    let summary = summary(conn, id)?;
    type Extra = (
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<f64>,
        Option<String>,
        Option<i64>,
        Option<String>,
        Option<String>,
        Option<String>,
    );
    let x: Extra = conn.query_row(
        "SELECT scientific_name, source_food_id, source_name, obtained_at, source_updated_at, quality, confidence,
                edible_portion_pct, notes, import_job_id, derived_from_food_id, superseded_by_food_id, concept_id
         FROM food WHERE id = ?1",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?, r.get(9)?, r.get(10)?, r.get(11)?, r.get(12)?)),
    )?;
    let source = list_sources(conn)?
        .into_iter()
        .find(|s| s.id == summary.source_id)
        .ok_or_else(|| AppError::State("fuente no encontrada".into()))?;
    let nutrients = conn
        .prepare(
            "SELECT d.code, d.name_es, d.unit, d.nutrient_group, n.value, n.status, n.derivation
             FROM nutrient_definition d LEFT JOIN food_nutrient n ON n.nutrient_code = d.code AND n.food_id = ?1
             ORDER BY d.sort_order",
        )?
        .query_map([id], |r| {
            let status: Option<String> = r.get(5)?;
            Ok(NutrientRow {
                code: r.get(0)?,
                name: r.get(1)?,
                unit: r.get(2)?,
                group: r.get(3)?,
                value: r.get(4)?,
                status: status.map(conv).transpose()?,
                derivation: r.get(6)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    let portions = conn
        .prepare("SELECT label, amount, unit, gram_weight FROM food_portion WHERE food_id = ?1 ORDER BY id")?
        .query_map([id], |r| Ok(Portion { label: r.get(0)?, amount: r.get(1)?, unit: r.get(2)?, gram_weight: r.get(3)? }))?
        .collect::<Result<_, _>>()?;
    let aliases = conn
        .prepare("SELECT alias FROM food_alias WHERE food_id = ?1 ORDER BY alias")?
        .query_map([id], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let barcodes = conn
        .prepare("SELECT barcode FROM food_barcode WHERE food_id = ?1 ORDER BY barcode")?
        .query_map([id], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    Ok(FoodDetail {
        scientific_name: x.0,
        source_food_id: x.1,
        original_name: x.2,
        obtained_at: x.3,
        source_updated_at: x.4,
        quality: x.5,
        confidence: x.6,
        edible_portion_pct: x.7,
        notes: x.8,
        import_job_id: x.9,
        derived_from: food_ref(conn, x.10)?,
        superseded_by: food_ref(conn, x.11)?,
        concept: food_ref(conn, x.12)?,
        summary,
        source,
        nutrients,
        portions,
        aliases,
        barcodes,
    })
}

// ── Alimentos personalizados ────────────────────────────────────────────────

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NutrientInput {
    pub code: String,
    pub value: Option<f64>,
    #[serde(default)]
    pub status: Option<ValueStatus>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomFoodInput {
    pub name: String,
    pub preparation_state: PreparationState,
    pub basis: Basis,
    pub brand: Option<String>,
    pub barcode: Option<String>,
    pub category: Option<String>,
    pub scientific_name: Option<String>,
    #[serde(default)]
    pub aliases: Vec<String>,
    /// Si hay ración, los valores se introdujeron por ración (en g o ml según `basis`).
    pub serving_size: Option<f64>,
    pub serving_label: Option<String>,
    pub nutrients: Vec<NutrientInput>,
    pub notes: Option<String>,
}

fn custom_draft(
    input: CustomFoodInput,
    original: Option<&[NutrientValue]>,
) -> AppResult<FoodDraft> {
    let serving = match input.serving_size {
        Some(s) if !(s.is_finite() && s > 0.0) => {
            return Err(AppError::validation(
                "servingSize",
                "La ración debe ser mayor que 0.",
            ))
        }
        s => s,
    };
    let mut nutrients = vec![];
    for n in input.nutrients {
        let status = n.status.unwrap_or(if n.value.is_some() {
            ValueStatus::Label
        } else {
            ValueStatus::NotAvailable
        });
        if status == ValueStatus::NotAvailable && n.value.is_none() {
            continue; // sin dato: no se guarda
        }
        let value = match (n.value, serving) {
            (Some(v), Some(s)) => Some(
                per_100(v, s).ok_or_else(|| AppError::validation(&n.code, "Valor no válido."))?,
            ),
            (v, _) => v,
        };
        // En una corrección, lo que no cambia conserva su estado y derivación originales.
        let kept = original.and_then(|o| {
            o.iter()
                .find(|x| x.code == n.code && x.value == value && serving.is_none())
        });
        nutrients.push(match kept {
            Some(k) => RawNutrient {
                code: k.code.clone(),
                value: k.value,
                unit: None,
                status: k.status,
                derivation: k.derivation.clone(),
            },
            None => RawNutrient {
                code: n.code,
                value,
                unit: None,
                status,
                derivation: Some(match serving {
                    Some(s) => format!(
                        "Etiqueta introducida por el usuario, por ración de {s}; convertido a 100"
                    ),
                    None => "Introducido por el usuario".into(),
                }),
            },
        });
    }
    let portions = match (serving, input.basis) {
        (Some(s), Basis::Per100g) => vec![Portion {
            label: input
                .serving_label
                .clone()
                .filter(|l| !l.trim().is_empty())
                .unwrap_or_else(|| "1 ración".into()),
            amount: Some(1.0),
            unit: None,
            gram_weight: s,
        }],
        _ => vec![],
    };
    Ok(FoodDraft {
        source_id: Some("user".into()),
        source_food_id: None,
        name: input.name.clone(),
        source_name: None,
        kind: Some(FoodKind::Custom),
        preparation_state: Some(input.preparation_state),
        basis: Some(input.basis),
        brand: input.brand,
        scientific_name: input.scientific_name,
        barcodes: input.barcode.into_iter().collect(),
        category: input.category,
        food_group: None,
        aliases: input.aliases,
        nutrients,
        portions,
        source_updated_at: None,
        edible_portion_pct: None,
        notes: input.notes,
    })
}

fn next_custom_id(conn: &Connection) -> AppResult<String> {
    let n: i64 = conn.query_row("SELECT COUNT(*) FROM food WHERE kind = 'custom'", [], |r| {
        r.get(0)
    })?;
    for i in (n + 1).. {
        let id = format!("custom:{i}");
        if id_free(conn, &id)? {
            return Ok(id);
        }
    }
    unreachable!()
}

fn normalize_or_err(draft: FoodDraft) -> AppResult<CanonicalFood> {
    let defaults = Defaults {
        source_id: "user".into(),
        kind: FoodKind::Custom,
    };
    match validate::normalize(draft, &defaults) {
        Ok((f, _warnings)) => Ok(f),
        Err(errs) => {
            let e = &errs[0];
            Err(AppError::validation(e.field.clone(), e.message.clone()))
        }
    }
}

fn insert_custom(
    tx: &Transaction,
    f: &CanonicalFood,
    derived_from: Option<&str>,
) -> AppResult<String> {
    let id = next_custom_id(tx)?;
    let t = now(tx)?;
    insert_food(
        tx,
        f,
        &InsertMeta {
            id: &id,
            job_id: None,
            obtained_at: &t,
            derived_from,
            verification: Some(VerificationStatus::UserEntered),
        },
    )?;
    Ok(id)
}

pub fn create_custom(conn: &mut Connection, input: CustomFoodInput) -> AppResult<FoodDetail> {
    let food = normalize_or_err(custom_draft(input, None)?)?;
    let tx = conn.transaction()?;
    let id = insert_custom(&tx, &food, None)?;
    tx.commit()?;
    get_food(conn, &id)
}

fn kind_of(conn: &Connection, id: &str) -> AppResult<FoodKind> {
    let k: Option<String> = conn
        .query_row("SELECT kind FROM food WHERE id = ?1", [id], |r| r.get(0))
        .optional()?;
    k.and_then(|k| enum_parse(&k))
        .ok_or_else(|| AppError::validation("id", "Alimento no encontrado."))
}

/// Copia un alimento como personalizado; el original no cambia.
pub fn duplicate(conn: &mut Connection, id: &str) -> AppResult<FoodDetail> {
    if kind_of(conn, id)? == FoodKind::Concept {
        return Err(AppError::validation(
            "id",
            "Un concepto de catálogo no tiene valores que duplicar.",
        ));
    }
    let d = get_food(conn, id)?;
    let values = load_values(conn, id)?;
    let food = CanonicalFood {
        source_id: "user".into(),
        source_food_id: None,
        name: format!("{} (copia)", d.summary.name),
        name_norm: text::normalize(&format!("{} (copia)", d.summary.name)),
        source_name: None,
        kind: FoodKind::Custom,
        preparation_state: d.summary.preparation_state,
        basis: d.summary.basis,
        brand: d.summary.brand.clone(),
        scientific_name: d.scientific_name.clone(),
        barcodes: vec![],
        category: d.summary.category.clone(),
        food_group: None,
        aliases: vec![],
        nutrients: values
            .into_iter()
            .map(|v| NutrientValue {
                derivation: Some(format!(
                    "Copiado de {id}{}",
                    v.derivation.map(|x| format!(" — {x}")).unwrap_or_default()
                )),
                ..v
            })
            .collect(),
        portions: d.portions.clone(),
        source_updated_at: None,
        edible_portion_pct: d.edible_portion_pct,
        notes: d.notes.clone(),
    };
    let tx = conn.transaction()?;
    let new_id = insert_custom(&tx, &food, Some(id))?;
    tx.commit()?;
    get_food(conn, &new_id)
}

/// Corrige un registro creando una versión personalizada nueva vinculada al original, que se
/// conserva intacto y queda marcado como sustituido.
pub fn correct(conn: &mut Connection, id: &str, input: CustomFoodInput) -> AppResult<FoodDetail> {
    if kind_of(conn, id)? == FoodKind::Concept {
        return Err(AppError::validation(
            "id",
            "Un concepto de catálogo no tiene valores que corregir.",
        ));
    }
    let original = load_values(conn, id)?;
    let food = normalize_or_err(custom_draft(input, Some(&original))?)?;
    let tx = conn.transaction()?;
    let new_id = insert_custom(&tx, &food, Some(id))?;
    mark_superseded(&tx, id, &new_id)?;
    tx.commit()?;
    get_food(conn, &new_id)
}

/// Estrella de favorito = preferencia «Favorito» (Fase 5). Quitarla deja el alimento en neutral.
pub fn set_favorite(conn: &Connection, id: &str, favorite: bool) -> AppResult<bool> {
    kind_of(conn, id)?;
    if favorite {
        super::preferences_repo::check_levels_allowed(
            conn,
            &[id.to_string()],
            crate::domain::foods::PreferenceLevel::Love,
        )?;
        conn.execute(
            "INSERT INTO food_preference (food_id, level, updated_at) VALUES (?1, 'love', ?2)
             ON CONFLICT (food_id) DO UPDATE SET level = 'love', updated_at = excluded.updated_at",
            params![id, now(conn)?],
        )?;
    } else {
        conn.execute(
            "DELETE FROM food_preference WHERE food_id = ?1 AND level = 'love'",
            [id],
        )?;
    }
    Ok(favorite)
}

/// Vincula (o desvincula) un registro con datos a un concepto del catálogo. Acción explícita del
/// usuario: nunca se hace automáticamente por similitud de nombre.
pub fn link_concept(
    conn: &Connection,
    id: &str,
    concept_id: Option<&str>,
) -> AppResult<FoodDetail> {
    if kind_of(conn, id)? == FoodKind::Concept {
        return Err(AppError::validation(
            "id",
            "Solo se vinculan registros con valores.",
        ));
    }
    if let Some(c) = concept_id {
        if kind_of(conn, c)? != FoodKind::Concept {
            return Err(AppError::validation(
                "conceptId",
                "El destino debe ser un alimento del catálogo.",
            ));
        }
    }
    conn.execute(
        "UPDATE food SET concept_id = ?1 WHERE id = ?2",
        params![concept_id, id],
    )?;
    super::catalog_links::refresh_search_aliases(conn, id)?;
    get_food(conn, id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_in_memory;
    use crate::import::{self, ImportFormat};

    fn spec(source: &str, policy: ConflictPolicy) -> ImportSpec {
        ImportSpec {
            source_id: source.into(),
            format: "canonical_csv".into(),
            file_name: "t.csv".into(),
            conflict_policy: policy,
            license_accepted: true,
        }
    }

    fn import_csv(conn: &Connection, csv: &str, source: &str, policy: ConflictPolicy) -> ImportJob {
        let job = create_job(conn, &spec(source, policy)).unwrap();
        run_import(conn, job, policy, |sink| {
            import::read(ImportFormat::CanonicalCsv, csv.as_bytes(), sink)
        })
        .unwrap()
    }

    // Datos SINTÉTICOS de prueba: no son valores reales de ningún alimento.
    const CSV: &str =
        "source_food_id,name,preparation_state,protein,energy_kcal,sugars,fiber,sodium,barcode\n\
        A1,Alimento prueba crudo,raw,25,500,2,,100,\n\
        A2,Alimento prueba hervido,boiled,10,100,,7,,4006381333931\n\
        A3,,raw,1,,,,,\n\
        A4,Malo,raw,-1,,,,,\n";

    #[test]
    fn importa_y_reimportar_no_duplica() {
        let c = open_in_memory();
        let j = import_csv(&c, CSV, "bedca", ConflictPolicy::Skip);
        assert_eq!(
            (j.records_read, j.imported, j.skipped, j.errors, j.warnings),
            (4, 3, 1, 1, 1)
        );
        assert_eq!(j.status, "completed");
        assert_eq!(j.missing_nutrients.get("fiber"), Some(&2));
        let j2 = import_csv(&c, CSV, "bedca", ConflictPolicy::Skip);
        assert_eq!((j2.imported, j2.duplicates), (0, 3));
        let n: i64 = c
            .query_row(
                "SELECT COUNT(*) FROM food WHERE source_id = 'bedca'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 3);
        let issues = list_issues(&c, j.id, Some("warning"), 50, 0).unwrap();
        assert!(issues
            .iter()
            .any(|i| i.row_ref == "fila 5" && i.field.as_deref() == Some("protein")));
        assert_eq!(get_food(&c, "bedca:A4").unwrap().summary.protein, None);
    }

    #[test]
    fn conflicto_no_sobrescribe_y_nueva_version_conserva_original() {
        let c = open_in_memory();
        import_csv(&c, CSV, "bedca", ConflictPolicy::Skip);
        let changed = CSV.replace(
            "A1,Alimento prueba crudo,raw,25",
            "A1,Alimento prueba crudo,raw,26",
        );
        let j = import_csv(&c, &changed, "bedca", ConflictPolicy::Skip);
        assert_eq!((j.conflicts, j.imported), (1, 0));
        let p: f64 = c.query_row("SELECT value FROM food_nutrient WHERE food_id = 'bedca:A1' AND nutrient_code = 'protein'", [], |r| r.get(0)).unwrap();
        assert_eq!(p, 25.0);
        let j = import_csv(&c, &changed, "bedca", ConflictPolicy::NewVersion);
        assert_eq!((j.conflicts, j.imported, j.duplicates), (1, 1, 2));
        let old = get_food(&c, "bedca:A1").unwrap();
        assert_eq!(old.superseded_by.unwrap().id, "bedca:A1@v2");
        assert_eq!(
            get_food(&c, "bedca:A1@v2").unwrap().summary.protein,
            Some(26.0)
        );
        assert_eq!(old.summary.protein, Some(25.0));
    }

    #[test]
    fn valores_inmutables_y_registros_no_borrables() {
        let c = open_in_memory();
        import_csv(&c, CSV, "bedca", ConflictPolicy::Skip);
        assert!(c
            .execute(
                "UPDATE food_nutrient SET value = 1 WHERE food_id = 'bedca:A1'",
                []
            )
            .is_err());
        assert!(c
            .execute("DELETE FROM food_nutrient WHERE food_id = 'bedca:A1'", [])
            .is_err());
        assert!(c
            .execute("UPDATE food SET name_es = 'x' WHERE id = 'bedca:A1'", [])
            .is_err());
        assert!(c
            .execute("DELETE FROM food WHERE id = 'bedca:A1'", [])
            .is_err());
    }

    #[test]
    fn crudo_y_hervido_distintos_y_ausente_no_es_cero() {
        let c = open_in_memory();
        import_csv(&c, CSV, "bedca", ConflictPolicy::Skip);
        let raw = get_food(&c, "bedca:A1").unwrap();
        let boiled = get_food(&c, "bedca:A2").unwrap();
        assert_eq!(raw.summary.preparation_state, PreparationState::Raw);
        assert_eq!(boiled.summary.preparation_state, PreparationState::Boiled);
        let fiber = raw.nutrients.iter().find(|n| n.code == "fiber").unwrap();
        assert_eq!((fiber.value, fiber.status), (None, None));
        let salt = raw.nutrients.iter().find(|n| n.code == "salt").unwrap();
        assert_eq!(salt.status, Some(ValueStatus::Calculated));
        assert_eq!(
            raw.source.attribution,
            "AESAN/BEDCA Base de Datos Española de Composición de Alimentos v1.0 (2010)"
        );
    }

    #[test]
    fn posible_duplicado_por_codigo_de_barras_sin_fusion() {
        let c = open_in_memory();
        import_csv(&c, CSV, "bedca", ConflictPolicy::Skip);
        let j = import_csv(
            &c,
            "source_food_id,name,protein,barcode\nX,Otro nombre,3,4006381333931\n",
            "off",
            ConflictPolicy::Skip,
        );
        assert_eq!((j.imported, j.possible_duplicates), (1, 1));
        assert_eq!(
            get_food(&c, "off:X").unwrap().barcodes,
            vec!["4006381333931"]
        );
    }

    #[test]
    fn busqueda_texto_codigo_y_filtros() {
        let c = open_in_memory();
        import_csv(&c, CSV, "bedca", ConflictPolicy::Skip);
        let s = |q: SearchQuery| {
            search(&c, &q)
                .unwrap()
                .items
                .into_iter()
                .map(|i| i.id)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            s(SearchQuery {
                text: Some("PRUEBA hérv".into()),
                ..Default::default()
            }),
            ["bedca:A2"]
        );
        assert_eq!(
            s(SearchQuery {
                text: Some("4006381333931".into()),
                ..Default::default()
            }),
            ["bedca:A2"]
        );
        let hp = SearchQuery {
            nutrition: NutritionFilter {
                high_protein: true,
                ..Default::default()
            },
            ..Default::default()
        };
        assert_eq!(s(hp), ["bedca:A1", "bedca:A2"]); // 25×4=100/500=20 %; 10×4=40/100
        let hf = SearchQuery {
            nutrition: NutritionFilter {
                high_fiber: true,
                ..Default::default()
            },
            ..Default::default()
        };
        assert_eq!(s(hf), ["bedca:A2"]);
        let ls = SearchQuery {
            nutrition: NutritionFilter {
                low_sugars: true,
                ..Default::default()
            },
            ..Default::default()
        };
        assert_eq!(s(ls), ["bedca:A1"]); // A2 sin dato de azúcares → no cumple
                                         // Los conceptos del catálogo no aparecen por defecto, pero se pueden pedir.
        let cq = SearchQuery {
            text: Some("platano".into()),
            kinds: vec![FoodKind::Concept],
            ..Default::default()
        };
        assert_eq!(s(cq).len(), 1);
    }

    #[test]
    fn filtros_sql_equivalen_al_dominio() {
        use crate::domain::composition::claims::{matches, FilterValues};
        let c = open_in_memory();
        // Rejilla sintética de valores para comparar SQL y dominio.
        let mut csv = String::from(
            "source_food_id,name,basis,energy_kcal,protein,fiber,fat_saturated,sugars\n",
        );
        let opts = ["", "0", "1.5", "3", "6", "25", "120"];
        let mut i = 0;
        for e in ["", "40", "100", "500"] {
            for p in opts {
                for f in ["", "2", "7"] {
                    for sa in ["", "0.5", "1.5", "2"] {
                        for su in ["", "2", "5", "8"] {
                            for b in ["per_100g", "per_100ml"] {
                                i += 1;
                                if p == "120" {
                                    continue;
                                }
                                csv.push_str(&format!("{i},n{i},{b},{e},{p},{f},{sa},{su}\n"));
                            }
                        }
                    }
                }
            }
        }
        import_csv(&c, &csv, "bedca", ConflictPolicy::Skip);
        let filters = [
            NutritionFilter {
                high_protein: true,
                ..Default::default()
            },
            NutritionFilter {
                high_fiber: true,
                ..Default::default()
            },
            NutritionFilter {
                low_saturated_fat: true,
                ..Default::default()
            },
            NutritionFilter {
                low_sugars: true,
                ..Default::default()
            },
            NutritionFilter {
                energy_min_kcal: Some(50.0),
                energy_max_kcal: Some(400.0),
                ..Default::default()
            },
        ];
        let all = search(
            &c,
            &SearchQuery {
                limit: Some(200),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(all.has_more);
        for f in filters {
            let mut sql_ids: Vec<String> = vec![];
            let mut off = 0;
            loop {
                let page = search(
                    &c,
                    &SearchQuery {
                        nutrition: f.clone(),
                        limit: Some(200),
                        offset: off,
                        ..Default::default()
                    },
                )
                .unwrap();
                sql_ids.extend(page.items.into_iter().map(|i| i.id));
                if !page.has_more {
                    break;
                }
                off += 200;
            }
            let mut dom_ids = vec![];
            let mut st = c
                .prepare("SELECT id FROM food WHERE source_id = 'bedca'")
                .unwrap();
            let ids: Vec<String> = st
                .query_map([], |r| r.get(0))
                .unwrap()
                .collect::<Result<_, _>>()
                .unwrap();
            for id in ids {
                let v = load_values(&c, &id).unwrap();
                let g = |k: &str| v.iter().find(|x| x.code == k).and_then(|x| x.value);
                let basis: String = c
                    .query_row("SELECT basis FROM food WHERE id = ?1", [&id], |r| r.get(0))
                    .unwrap();
                let fv = FilterValues {
                    basis: enum_parse(&basis),
                    energy_kcal: g("energy_kcal"),
                    protein: g("protein"),
                    fiber: g("fiber"),
                    fat_saturated: g("fat_saturated"),
                    fat_trans: g("fat_trans"),
                    sugars: g("sugars"),
                    carbohydrate: None,
                };
                if matches(&f, &fv) {
                    dom_ids.push(id);
                }
            }
            sql_ids.sort();
            dom_ids.sort();
            assert_eq!(sql_ids, dom_ids, "{f:?}");
        }
    }

    fn input(protein: Option<f64>) -> CustomFoodInput {
        CustomFoodInput {
            name: "Mi barrita".into(),
            preparation_state: PreparationState::AsSold,
            basis: Basis::Per100g,
            brand: None,
            barcode: None,
            category: None,
            scientific_name: None,
            aliases: vec!["barrita".into()],
            serving_size: Some(30.0),
            serving_label: Some("1 barrita".into()),
            nutrients: vec![
                NutrientInput {
                    code: "protein".into(),
                    value: protein,
                    status: None,
                },
                NutrientInput {
                    code: "salt".into(),
                    value: Some(0.3),
                    status: None,
                },
            ],
            notes: None,
        }
    }

    #[test]
    fn alimento_personalizado_por_racion() {
        let mut c = open_in_memory();
        let d = create_custom(&mut c, input(Some(6.0))).unwrap();
        assert_eq!(d.summary.kind, FoodKind::Custom);
        assert_eq!(d.summary.protein, Some(20.0));
        assert_eq!(d.portions[0].gram_weight, 30.0);
        let na = d.nutrients.iter().find(|n| n.code == "sodium").unwrap();
        assert!((na.value.unwrap() - 400.0).abs() < 1e-9); // 1 g sal/100 g → 400 mg sodio
        assert_eq!(na.status, Some(ValueStatus::Calculated));
        assert_eq!(
            d.nutrients
                .iter()
                .find(|n| n.code == "fiber")
                .unwrap()
                .value,
            None
        );
        assert_eq!(d.source.id, "user");
    }

    #[test]
    fn corregir_y_duplicar_conservan_el_original() {
        let mut c = open_in_memory();
        import_csv(&c, CSV, "bedca", ConflictPolicy::Skip);
        let mut i = input(Some(30.0));
        i.serving_size = None;
        let fixed = correct(&mut c, "bedca:A1", i).unwrap();
        assert_eq!(fixed.derived_from.as_ref().unwrap().id, "bedca:A1");
        let orig = get_food(&c, "bedca:A1").unwrap();
        assert_eq!(orig.summary.protein, Some(25.0));
        assert_eq!(orig.superseded_by.unwrap().id, fixed.summary.id);
        let copy = duplicate(&mut c, "bedca:A2").unwrap();
        assert_eq!(copy.summary.protein, Some(10.0));
        assert!(!get_food(&c, "bedca:A2").unwrap().summary.superseded);
        assert!(duplicate(&mut c, "white-rice").is_err());
    }

    #[test]
    fn favoritos_y_vinculo_a_concepto() {
        let c = open_in_memory();
        import_csv(&c, CSV, "bedca", ConflictPolicy::Skip);
        set_favorite(&c, "bedca:A1", true).unwrap();
        let fav = search(
            &c,
            &SearchQuery {
                favorites_only: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(fav.items.len(), 1);
        let d = link_concept(&c, "bedca:A1", Some("white-rice")).unwrap();
        assert_eq!(d.concept.unwrap().id, "white-rice");
        assert!(link_concept(&c, "bedca:A1", Some("bedca:A2")).is_err());
    }

    #[test]
    fn licencia_obligatoria() {
        let c = open_in_memory();
        let mut s = spec("off", ConflictPolicy::Skip);
        s.license_accepted = false;
        assert!(create_job(&c, &s).is_err());
    }

    #[test]
    fn importa_foundation_real_incluido() {
        let c = open_in_memory();
        let d = import::bundled::find("usda-foundation-2026-10").unwrap();
        let job = create_job(
            &c,
            &ImportSpec {
                source_id: d.source_id.into(),
                format: "usda_fdc_json".into(),
                file_name: d.file_name.into(),
                conflict_policy: ConflictPolicy::Skip,
                license_accepted: true,
            },
        )
        .unwrap();
        let j = import::bundled::with_reader(d, |r| {
            run_import(&c, job, ConflictPolicy::Skip, |sink| {
                import::read(ImportFormat::UsdaFdcJson, r, sink)
            })
        })
        .unwrap();
        assert_eq!(j.records_read, d.records as i64);
        assert_eq!(j.imported + j.skipped, j.records_read);
        assert!(j.imported > 400, "{j:?}");
        let raw = search(
            &c,
            &SearchQuery {
                text: Some("rice white raw".into()),
                preparation_state: Some(PreparationState::Raw),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(raw
            .items
            .iter()
            .all(|i| i.preparation_state == PreparationState::Raw));
        let any = search(
            &c,
            &SearchQuery {
                source_id: Some("usda-fdc-foundation".into()),
                limit: Some(1),
                ..Default::default()
            },
        )
        .unwrap();
        let f = get_food(&c, &any.items[0].id).unwrap();
        assert_eq!(f.source.license, "Dominio público (CC0 1.0)");
        assert!(f.source_food_id.is_some());
    }

    #[test]
    #[ignore = "rendimiento: cargo test -- --ignored busqueda_rapida"]
    fn busqueda_rapida_500k() {
        let c = open_in_memory();
        let job = create_job(&c, &spec("bedca", ConflictPolicy::Skip)).unwrap();
        let words = [
            "yogur", "arroz", "pollo", "manzana", "pan", "queso", "leche", "atun", "pasta",
            "lenteja",
        ];
        run_import(&c, job, ConflictPolicy::Skip, |sink| {
            for i in 0..500_000u32 {
                let w = words[(i % 10) as usize];
                sink(Row {
                    row_ref: i.to_string(),
                    draft: Ok(FoodDraft {
                        source_food_id: Some(i.to_string()),
                        name: format!("{w} variedad {i}"),
                        nutrients: vec![RawNutrient {
                            code: "protein".into(),
                            value: Some((i % 30) as f64),
                            unit: None,
                            status: ValueStatus::Reported,
                            derivation: None,
                        }],
                        ..Default::default()
                    }),
                })?;
            }
            Ok(())
        })
        .unwrap();
        let t = std::time::Instant::now();
        let p = search(
            &c,
            &SearchQuery {
                text: Some("yogur".into()),
                ..Default::default()
            },
        )
        .unwrap();
        let ms = t.elapsed().as_millis();
        assert_eq!(p.items.len(), 50);
        assert!(ms < 200, "búsqueda {ms} ms");
    }

    #[test]
    #[ignore = "lento: importa SR Legacy y FNDDS completos"]
    fn importa_todos_los_datasets_incluidos() {
        let c = open_in_memory();
        for d in import::bundled::DATASETS {
            let t = std::time::Instant::now();
            let job = create_job(
                &c,
                &ImportSpec {
                    source_id: d.source_id.into(),
                    format: "usda_fdc_json".into(),
                    file_name: d.file_name.into(),
                    conflict_policy: ConflictPolicy::Skip,
                    license_accepted: true,
                },
            )
            .unwrap();
            let j = import::bundled::with_reader(d, |r| {
                run_import(&c, job, ConflictPolicy::Skip, |sink| {
                    import::read(ImportFormat::UsdaFdcJson, r, sink)
                })
            })
            .unwrap();
            eprintln!(
                "{}: {:?} en {:?}",
                d.id,
                (
                    j.records_read,
                    j.imported,
                    j.errors,
                    j.warnings,
                    j.possible_duplicates
                ),
                t.elapsed()
            );
            assert_eq!(j.records_read, d.records as i64);
            assert_eq!(j.status, "completed");
            for i in list_issues(&c, j.id, Some("error"), 20, 0).unwrap() {
                eprintln!("  {} {:?} {}", i.row_ref, i.field, i.message);
            }
        }
    }
}
