//! Batch cooking y lotes preparados (Fase 8). Los lotes, sus destinos y sus eventos son histórico
//! (solo INSERT, triggers en 0007). La caducidad solo la pone el usuario: la app no la calcula.
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use super::repo::now;
use super::shopping_repo::{select_entries, InfoCache, PlanScope};
use crate::domain::planner::dates;
use crate::domain::prep::{batch_use, guide, plan_batches, MethodGroup, PrepMethod};
use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchPlan {
    pub entries: usize,
    pub groups: Vec<MethodGroup>,
}

pub fn batch_plan(conn: &Connection, scope: PlanScope) -> AppResult<BatchPlan> {
    let entries = select_entries(conn, &scope)?;
    let mut cache = InfoCache::default();
    let mut raw = Vec::new();
    for e in &entries {
        let origin = e.origin();
        for ing in &e.result.ingredients {
            let info = cache.get(conn, &ing.food.id)?;
            if let Some((m, u)) = batch_use(info, ing, origin.clone()) {
                raw.push((info.id.clone(), m, u));
            }
        }
    }
    let items = raw
        .into_iter()
        .map(|(id, m, u)| (&cache.0[&id], m, u))
        .collect();
    Ok(BatchPlan {
        entries: entries.len(),
        groups: plan_batches(items),
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Storage {
    Fridge,
    Freezer,
    Pantry,
    Other,
}

impl Storage {
    fn code(self) -> &'static str {
        match self {
            Self::Fridge => "fridge",
            Self::Freezer => "freezer",
            Self::Pantry => "pantry",
            Self::Other => "other",
        }
    }
    fn parse(s: &str) -> Self {
        match s {
            "fridge" => Self::Fridge,
            "freezer" => Self::Freezer,
            "pantry" => Self::Pantry,
            _ => Self::Other,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchMealRef {
    pub plan_entry_id: Option<i64>,
    pub meal_id: Option<i64>,
    pub label: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchInput {
    pub food_id: Option<String>,
    pub label: String,
    pub method: PrepMethod,
    pub prepared_on: String,
    pub quantity_g: f64,
    pub storage: Storage,
    pub expires_on: Option<String>,
    pub guidance_id: Option<String>,
    pub notes: Option<String>,
    #[serde(default)]
    pub meals: Vec<BatchMealRef>,
}

fn clean(s: Option<String>, max: usize) -> Option<String> {
    s.map(|n| n.trim().chars().take(max).collect::<String>())
        .filter(|n| !n.is_empty())
}

pub fn record_batch(conn: &mut Connection, b: BatchInput) -> AppResult<i64> {
    let label = clean(Some(b.label), 120)
        .ok_or_else(|| AppError::validation("label", "Escribe qué has preparado."))?;
    dates::parse("preparedOn", &b.prepared_on)?;
    if let Some(e) = &b.expires_on {
        if dates::parse("expiresOn", e)? < dates::parse("preparedOn", &b.prepared_on)? {
            return Err(AppError::validation(
                "expiresOn",
                "La caducidad no puede ser anterior a la preparación.",
            ));
        }
    }
    if !b.quantity_g.is_finite() || b.quantity_g <= 0.0 || b.quantity_g > 100_000.0 {
        return Err(AppError::validation(
            "quantityG",
            "La cantidad debe ser mayor que 0 y como máximo 100 000 g.",
        ));
    }
    if let Some(g) = &b.guidance_id {
        if guide().entry(g).is_none() {
            return Err(AppError::validation(
                "guidanceId",
                "Ficha de conservación desconocida.",
            ));
        }
    }
    if b.meals.len() > 50 {
        return Err(AppError::validation("meals", "Máximo 50 comidas destino."));
    }
    if let Some(f) = &b.food_id {
        let ok: bool = conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM food WHERE id = ?1)",
            [f],
            |r| r.get(0),
        )?;
        if !ok {
            return Err(AppError::validation("foodId", "Alimento no encontrado."));
        }
    }
    let at = now(conn)?;
    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO prep_batch (food_id, label, method, prepared_on, quantity_g, storage, expires_on,
           guidance_id, notes, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            b.food_id,
            label,
            b.method.code(),
            b.prepared_on,
            b.quantity_g,
            b.storage.code(),
            b.expires_on,
            b.guidance_id,
            clean(b.notes, 500),
            at
        ],
    )?;
    let id = tx.last_insert_rowid();
    for m in b.meals {
        let label = clean(Some(m.label), 160).ok_or_else(|| {
            AppError::validation("meals", "Cada comida destino necesita un nombre.")
        })?;
        if let Some(eid) = m.plan_entry_id {
            let ok: bool = tx.query_row(
                "SELECT EXISTS (SELECT 1 FROM plan_entry WHERE id = ?1)",
                [eid],
                |r| r.get(0),
            )?;
            if !ok {
                return Err(AppError::validation(
                    "meals",
                    "Entrada del plan no encontrada.",
                ));
            }
        }
        if let Some(mid) = m.meal_id {
            let ok: bool = tx.query_row(
                "SELECT EXISTS (SELECT 1 FROM meal WHERE id = ?1)",
                [mid],
                |r| r.get(0),
            )?;
            if !ok {
                return Err(AppError::validation("meals", "Comida no encontrada."));
            }
        }
        tx.execute(
            "INSERT INTO prep_batch_meal (batch_id, plan_entry_id, meal_id, label) VALUES (?1, ?2, ?3, ?4)",
            params![id, m.plan_entry_id, m.meal_id, label],
        )?;
    }
    tx.commit()?;
    Ok(id)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BatchEventKind {
    Consumed,
    Discarded,
    Note,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchEvent {
    pub id: i64,
    pub kind: BatchEventKind,
    pub note: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchView {
    pub id: i64,
    pub food_id: Option<String>,
    pub label: String,
    pub method: PrepMethod,
    pub prepared_on: String,
    pub quantity_g: f64,
    pub storage: Storage,
    pub expires_on: Option<String>,
    pub guidance_id: Option<String>,
    pub notes: Option<String>,
    pub created_at: String,
    pub meals: Vec<BatchMealRef>,
    pub events: Vec<BatchEvent>,
    /// Activo si no tiene evento «consumido» ni «descartado».
    pub active: bool,
}

pub fn add_event(
    conn: &Connection,
    batch_id: i64,
    kind: BatchEventKind,
    note: Option<String>,
) -> AppResult<i64> {
    let closed: Option<bool> = conn
        .query_row(
            "SELECT EXISTS (SELECT 1 FROM prep_batch_event WHERE batch_id = b.id
                            AND kind IN ('consumed', 'discarded'))
             FROM prep_batch b WHERE b.id = ?1",
            [batch_id],
            |r| r.get(0),
        )
        .optional()?;
    match closed {
        None => return Err(AppError::validation("batchId", "Lote no encontrado.")),
        Some(true) if kind != BatchEventKind::Note => {
            return Err(AppError::validation("kind", "El lote ya está cerrado."))
        }
        _ => {}
    }
    let note = clean(note, 200);
    if kind == BatchEventKind::Note && note.is_none() {
        return Err(AppError::validation("note", "Escribe la nota."));
    }
    conn.execute(
        "INSERT INTO prep_batch_event (batch_id, kind, note, created_at) VALUES (?1, ?2, ?3, ?4)",
        params![
            batch_id,
            match kind {
                BatchEventKind::Consumed => "consumed",
                BatchEventKind::Discarded => "discarded",
                BatchEventKind::Note => "note",
            },
            note,
            now(conn)?
        ],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn list_batches(conn: &Connection, include_closed: bool) -> AppResult<Vec<BatchView>> {
    type Row = (
        i64,
        Option<String>,
        String,
        String,
        String,
        f64,
        String,
        Option<String>,
        Option<String>,
        Option<String>,
        String,
    );
    let rows: Vec<Row> = conn
        .prepare(
            "SELECT id, food_id, label, method, prepared_on, quantity_g, storage, expires_on, guidance_id,
                    notes, created_at
             FROM prep_batch ORDER BY prepared_on DESC, id DESC LIMIT 300",
        )?
        .query_map([], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
                r.get(7)?,
                r.get(8)?,
                r.get(9)?,
                r.get(10)?,
            ))
        })?
        .collect::<Result<_, _>>()?;
    let mut meals_st = conn.prepare_cached(
        "SELECT plan_entry_id, meal_id, label FROM prep_batch_meal WHERE batch_id = ?1 ORDER BY rowid",
    )?;
    let mut ev_st = conn.prepare_cached(
        "SELECT id, kind, note, created_at FROM prep_batch_event WHERE batch_id = ?1 ORDER BY id",
    )?;
    let mut out = Vec::new();
    for r in rows {
        let meals = meals_st
            .query_map([r.0], |x| {
                Ok(BatchMealRef {
                    plan_entry_id: x.get(0)?,
                    meal_id: x.get(1)?,
                    label: x.get(2)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        let events = ev_st
            .query_map([r.0], |x| {
                let k: String = x.get(1)?;
                Ok(BatchEvent {
                    id: x.get(0)?,
                    kind: match k.as_str() {
                        "consumed" => BatchEventKind::Consumed,
                        "discarded" => BatchEventKind::Discarded,
                        _ => BatchEventKind::Note,
                    },
                    note: x.get(2)?,
                    created_at: x.get(3)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        let active = !events.iter().any(|e| e.kind != BatchEventKind::Note);
        if !active && !include_closed {
            continue;
        }
        out.push(BatchView {
            id: r.0,
            food_id: r.1,
            label: r.2,
            method: PrepMethod::parse(&r.3).unwrap_or(PrepMethod::Unspecified),
            prepared_on: r.4,
            quantity_g: r.5,
            storage: Storage::parse(&r.6),
            expires_on: r.7,
            guidance_id: r.8,
            notes: r.9,
            created_at: r.10,
            meals,
            events,
            active,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::test_support::*;
    use crate::domain::composition::PreparationState;

    #[test]
    fn batch_de_arroz_y_lotes_inmutables() {
        let mut c = setup();
        let mut ids = vec![];
        for (d, g) in [(MON, 150.0), (TUE, 200.0), (FRI, 150.0)] {
            let m = meal(
                &mut c,
                &format!("Arroz {g}"),
                1.0,
                vec![
                    ing(ARROZ, g, Some(PreparationState::Boiled)),
                    ing(BROCOLI, 100.0, None),
                    ing(SALSA, 30.0, None),
                ],
            );
            ids.push(plan(&mut c, d, 1, m, None));
        }
        let p = batch_plan(&c, PlanScope::Week { date: MON.into() }).unwrap();
        assert_eq!(p.entries, 3);
        let boiled = p
            .groups
            .iter()
            .find(|g| g.method == PrepMethod::Boiled)
            .unwrap();
        let rice = &boiled.tasks[0];
        assert!((rice.cooked_g.unwrap() - 500.0).abs() < 1e-9);
        assert!((rice.raw_g.unwrap() - 200.0).abs() < 1e-9);
        assert_eq!(rice.guidance_id.as_deref(), Some("cooked-rice-starch"));
        let sauce = p
            .groups
            .iter()
            .find(|g| g.method == PrepMethod::Sauce)
            .unwrap();
        assert!((sauce.tasks[0].cooked_g.unwrap() - 90.0).abs() < 1e-9);
        assert!(p
            .groups
            .iter()
            .all(|g| g.tasks.iter().all(|t| t.food_id != BROCOLI)));

        let id = record_batch(
            &mut c,
            BatchInput {
                food_id: Some(ARROZ.into()),
                label: "Arroz hervido".into(),
                method: PrepMethod::Boiled,
                prepared_on: MON.into(),
                quantity_g: 500.0,
                storage: Storage::Fridge,
                expires_on: None,
                guidance_id: Some("cooked-rice-starch".into()),
                notes: None,
                meals: ids
                    .iter()
                    .map(|e| BatchMealRef {
                        plan_entry_id: Some(*e),
                        meal_id: None,
                        label: format!("Entrada {e}"),
                    })
                    .collect(),
            },
        )
        .unwrap();
        let b = &list_batches(&c, false).unwrap()[0];
        assert_eq!((b.id, b.expires_on.clone(), b.meals.len()), (id, None, 3));
        assert!(c
            .execute("UPDATE prep_batch SET quantity_g = 1", [])
            .is_err());
        assert!(c.execute("DELETE FROM prep_batch_meal", []).is_err());
        add_event(&c, id, BatchEventKind::Discarded, None).unwrap();
        assert!(add_event(&c, id, BatchEventKind::Consumed, None).is_err());
        assert!(list_batches(&c, false).unwrap().is_empty());
        let all = list_batches(&c, true).unwrap();
        assert!(!all[0].active);
        assert_eq!(all[0].quantity_g, 500.0);
    }

    #[test]
    fn validaciones_de_lote() {
        let mut c = setup();
        let base = || BatchInput {
            food_id: None,
            label: "Lentejas".into(),
            method: PrepMethod::Boiled,
            prepared_on: MON.into(),
            quantity_g: 400.0,
            storage: Storage::Freezer,
            expires_on: Some("2026-12-01".into()),
            guidance_id: None,
            notes: None,
            meals: vec![],
        };
        assert!(record_batch(&mut c, base()).is_err(), "caducidad anterior");
        let mut b = base();
        b.expires_on = None;
        b.guidance_id = Some("inventada".into());
        assert!(record_batch(&mut c, b).is_err());
        let mut b = base();
        b.expires_on = None;
        b.quantity_g = 0.0;
        assert!(record_batch(&mut c, b).is_err());
        let mut b = base();
        b.expires_on = None;
        b.meals = vec![BatchMealRef {
            plan_entry_id: Some(999),
            meal_id: None,
            label: "x".into(),
        }];
        assert!(record_batch(&mut c, b).is_err(), "entrada inexistente");
    }
}
