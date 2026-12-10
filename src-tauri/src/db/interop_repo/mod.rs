//! Conectores opcionales (Fase 10): estado, consentimiento (historial append-only), revocación y
//! sugerencias de etiqueta de día. Desactivados por defecto: sin fila en `connector_state`, el
//! conector está apagado. Ningún conector usa red ni credenciales.
use std::collections::BTreeSet;

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use super::{planner_repo, repo};
use crate::domain::interop::connectors::{self, ConnectorDef};
use crate::domain::interop::SuggestedActivity;
use crate::domain::planner::{Activity, DayActivity};
use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConsentEvent {
    pub action: String,
    pub fields: Vec<String>,
    pub purpose: String,
    pub voided_data: bool,
    pub at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectorView {
    #[serde(flatten)]
    pub def: &'static ConnectorDef,
    pub enabled: bool,
    pub last_import_at: Option<String>,
    pub last_error: Option<String>,
    pub imported_records: i64,
    pub pending_suggestions: i64,
    pub consent: Vec<ConsentEvent>,
}

pub fn is_enabled(conn: &Connection, id: &str) -> AppResult<bool> {
    Ok(conn
        .query_row(
            "SELECT enabled FROM connector_state WHERE connector_id = ?1",
            [id],
            |r| r.get::<_, bool>(0),
        )
        .optional()?
        .unwrap_or(false))
}

pub fn ensure_enabled(conn: &Connection, id: &str) -> AppResult<()> {
    if is_enabled(conn, id)? {
        Ok(())
    } else {
        Err(AppError::validation(
            "connectorId",
            "El conector está desactivado: actívalo y da tu consentimiento en «Datos y privacidad».",
        ))
    }
}

fn consent(conn: &Connection, id: &str) -> AppResult<Vec<ConsentEvent>> {
    let mut st = conn.prepare_cached(
        "SELECT action, fields_json, purpose, voided_data, at FROM connector_consent WHERE connector_id = ?1 ORDER BY id DESC",
    )?;
    let rows = st.query_map([id], |r| {
        Ok(ConsentEvent {
            action: r.get(0)?,
            fields: serde_json::from_str(&r.get::<_, String>(1)?).unwrap_or_default(),
            purpose: r.get(2)?,
            voided_data: r.get(3)?,
            at: r.get(4)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn view(conn: &Connection, def: &'static ConnectorDef) -> AppResult<ConnectorView> {
    let (enabled, last_import_at, last_error) = conn
        .query_row(
            "SELECT enabled, last_import_at, last_error FROM connector_state WHERE connector_id = ?1",
            [def.id],
            |r| Ok((r.get::<_, bool>(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?
        .unwrap_or((false, None, None));
    let imported_records = conn.query_row(
        "SELECT COUNT(*) FROM imported_record r JOIN data_import_job j ON j.id = r.job_id WHERE j.connector_id = ?1",
        [def.id],
        |r| r.get(0),
    )?;
    let pending_suggestions = conn.query_row(
        "SELECT COUNT(*) FROM training_suggestion s WHERE s.connector_id = ?1
           AND NOT EXISTS (SELECT 1 FROM training_suggestion_decision d WHERE d.suggestion_id = s.id)",
        [def.id],
        |r| r.get(0),
    )?;
    Ok(ConnectorView {
        def,
        enabled,
        last_import_at,
        last_error,
        imported_records,
        pending_suggestions,
        consent: consent(conn, def.id)?,
    })
}

pub fn list_connectors(conn: &Connection) -> AppResult<Vec<ConnectorView>> {
    connectors::CONNECTORS
        .iter()
        .map(|d| view(conn, d))
        .collect()
}

/// Activa el conector registrando el consentimiento explícito (campos y finalidad).
pub fn grant(conn: &mut Connection, id: &str) -> AppResult<ConnectorView> {
    let def = connectors::find(id)?;
    let tx = conn.transaction()?;
    let at = repo::now(&tx)?;
    tx.execute(
        "INSERT INTO connector_consent (connector_id, action, fields_json, purpose, voided_data, at) VALUES (?1, 'grant', ?2, ?3, 0, ?4)",
        params![def.id, serde_json::to_string(&connectors::consent_fields(def))?, def.purpose, at],
    )?;
    tx.execute(
        "INSERT INTO connector_state (connector_id, enabled, updated_at) VALUES (?1, 1, ?2)
         ON CONFLICT (connector_id) DO UPDATE SET enabled = 1, updated_at = excluded.updated_at",
        params![def.id, at],
    )?;
    tx.commit()?;
    view(conn, def)
}

/// Desactiva el conector. Con `void_data`, anula (sin borrar) las medidas importadas por él y
/// retira sus sugerencias pendientes. Las etiquetas ya aplicadas al plan son decisiones del usuario
/// y no se tocan.
pub fn revoke(conn: &mut Connection, id: &str, void_data: bool) -> AppResult<ConnectorView> {
    let def = connectors::find(id)?;
    let tx = conn.transaction()?;
    let at = repo::now(&tx)?;
    tx.execute(
        "INSERT INTO connector_consent (connector_id, action, fields_json, purpose, voided_data, at) VALUES (?1, 'revoke', ?2, ?3, ?4, ?5)",
        params![def.id, serde_json::to_string(&connectors::consent_fields(def))?, def.purpose, void_data, at],
    )?;
    tx.execute(
        "INSERT INTO connector_state (connector_id, enabled, updated_at) VALUES (?1, 0, ?2)
         ON CONFLICT (connector_id) DO UPDATE SET enabled = 0, updated_at = excluded.updated_at",
        params![def.id, at],
    )?;
    if void_data {
        tx.execute(
            "INSERT INTO body_measurement_void (measurement_id, voided_at)
             SELECT r.target_id, ?2 FROM imported_record r JOIN data_import_job j ON j.id = r.job_id
             WHERE j.connector_id = ?1 AND r.target_kind = 'body_measurement'
               AND NOT EXISTS (SELECT 1 FROM body_measurement_void v WHERE v.measurement_id = r.target_id)",
            params![def.id, at],
        )?;
        tx.execute(
            "INSERT INTO training_suggestion_decision (suggestion_id, decision, at)
             SELECT s.id, 'revoked', ?2 FROM training_suggestion s WHERE s.connector_id = ?1
               AND NOT EXISTS (SELECT 1 FROM training_suggestion_decision d WHERE d.suggestion_id = s.id)",
            params![def.id, at],
        )?;
    }
    tx.commit()?;
    view(conn, def)
}

// ── Sugerencias de etiqueta de día ──────────────────────────────────────────

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    pub id: i64,
    pub connector_id: String,
    pub date: String,
    pub classification: Option<String>,
    pub activities: Vec<SuggestedActivity>,
    pub detail: serde_json::Value,
    pub created_at: String,
    /// `None` = pendiente.
    pub decision: Option<String>,
    /// Etiquetas que el plan tiene ahora mismo ese día.
    pub current: Vec<DayActivity>,
}

pub fn list_suggestions(
    conn: &Connection,
    from: &str,
    to: &str,
    pending_only: bool,
) -> AppResult<Vec<Suggestion>> {
    let current = planner_repo::activities(conn, from, to)?;
    let mut st = conn.prepare_cached(
        "SELECT s.id, s.connector_id, s.date, s.classification, s.activities_json, s.detail_json, s.created_at, d.decision
         FROM training_suggestion s LEFT JOIN training_suggestion_decision d ON d.suggestion_id = s.id
         WHERE s.date BETWEEN ?1 AND ?2 AND (?3 = 0 OR d.decision IS NULL)
         ORDER BY s.date, s.id",
    )?;
    let rows = st.query_map(params![from, to, pending_only], |r| {
        Ok(Suggestion {
            id: r.get(0)?,
            connector_id: r.get(1)?,
            date: r.get(2)?,
            classification: r.get(3)?,
            activities: serde_json::from_str(&r.get::<_, String>(4)?).unwrap_or_default(),
            detail: serde_json::from_str(&r.get::<_, String>(5)?).unwrap_or_default(),
            created_at: r.get(6)?,
            decision: r.get(7)?,
            current: vec![],
        })
    })?;
    let mut out: Vec<Suggestion> = rows.collect::<Result<_, _>>()?;
    for s in &mut out {
        s.current = current.get(&s.date).cloned().unwrap_or_default();
    }
    Ok(out)
}

fn pending(conn: &Connection, id: i64) -> AppResult<(String, Vec<SuggestedActivity>)> {
    let row = conn
        .query_row(
            "SELECT s.date, s.activities_json, d.decision FROM training_suggestion s
             LEFT JOIN training_suggestion_decision d ON d.suggestion_id = s.id WHERE s.id = ?1",
            [id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<String>>(2)?,
                ))
            },
        )
        .optional()?
        .ok_or_else(|| AppError::validation("id", "Sugerencia no encontrada."))?;
    if row.2.is_some() {
        return Err(AppError::validation("id", "La sugerencia ya se resolvió."));
    }
    Ok((row.0, serde_json::from_str(&row.1).unwrap_or_default()))
}

/// Combina las etiquetas actuales del día con las sugeridas (regla de la Fase 7: descanso solo si
/// no hay deporte). Solo etiqueta el día: nunca cambia objetivos ni kcal.
pub fn merge(current: &[DayActivity], suggested: &[SuggestedActivity]) -> Vec<DayActivity> {
    let mut out: Vec<DayActivity> = current.to_vec();
    let have: BTreeSet<Activity> = out.iter().map(|a| a.activity).collect();
    for s in suggested {
        if !have.contains(&s.activity) {
            out.push(DayActivity {
                activity: s.activity,
                label: s.label.clone(),
            });
        }
    }
    if out.iter().any(|a| a.activity != Activity::Rest) {
        out.retain(|a| a.activity != Activity::Rest);
    }
    out
}

pub fn apply_suggestion(conn: &mut Connection, id: i64) -> AppResult<Vec<DayActivity>> {
    let (date, suggested) = pending(conn, id)?;
    let current = planner_repo::activities(conn, &date, &date)?
        .remove(&date)
        .unwrap_or_default();
    let list = planner_repo::set_day_activities(conn, &date, merge(&current, &suggested))?;
    conn.execute(
        "INSERT INTO training_suggestion_decision (suggestion_id, decision, at) VALUES (?1, 'applied', ?2)",
        params![id, repo::now(conn)?],
    )?;
    Ok(list)
}

pub fn dismiss_suggestion(conn: &Connection, id: i64) -> AppResult<()> {
    pending(conn, id)?;
    conn.execute(
        "INSERT INTO training_suggestion_decision (suggestion_id, decision, at) VALUES (?1, 'dismissed', ?2)",
        params![id, repo::now(conn)?],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests;
