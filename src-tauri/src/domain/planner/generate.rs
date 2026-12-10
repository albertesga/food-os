//! «Generar semana»: propuesta determinista que rellena solo franjas vacías.
//! 1) Plantilla de día según el tipo de día (ajustes del usuario).
//! 2) Comidas guardadas permitidas (Fase 5), puntuadas por cercanía al objetivo de la franja,
//!    favoritas y variedad configurada. La variedad solo penaliza: nunca descarta una comida.
//!
//! Nada se guarda aquí: el resultado es una vista previa.
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::model::{day_category, DayActivity, DayCategory, EntryOrigin, PlannerSettings, SlotDef};
use super::totals::{PlanMetric, VersionFacts};
use super::variety::{self, FactsById, VarietyWarning, WeekItem};

/// Pesos de la puntuación. Criterio de FOOD OS para ordenar candidatos, no una recomendación
/// nutricional: la cercanía a la energía de la franja pesa más que la proteína, y la preferencia
/// (favorita) puede compensar una penalización de variedad.
pub const W_ENERGY: f64 = 1.0;
pub const W_PROTEIN: f64 = 0.5;
pub const FAVORITE_BONUS: f64 = 0.3;
pub const REPEAT_PENALTY: f64 = 0.25;
pub const ROTATION_PENALTY: f64 = 0.2;

#[derive(Debug, Clone, PartialEq)]
pub struct GenCandidate {
    pub facts: VersionFacts,
    pub favorite: bool,
    /// Todos sus alimentos están permitidos por las exclusiones y alergias de la Fase 5.
    pub allowed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GenTemplateEntry {
    pub day_offset: u8,
    pub slot_position: usize,
    pub sort_order: i64,
    pub time_hhmm: Option<String>,
    pub meal_id: i64,
    pub servings: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GenDay {
    pub date: String,
    pub weekday: i64,
    pub activities: Vec<DayActivity>,
    /// Franjas con alguna entrada (planificada, omitida o completada): no se tocan.
    pub occupied: Vec<usize>,
    /// Comidas ya en el día, para la variedad.
    pub existing: Vec<(i64, i64)>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProposedEntry {
    pub date: String,
    pub slot_position: usize,
    pub sort_order: i64,
    pub slot_name: String,
    pub time_hhmm: String,
    pub meal_id: i64,
    pub meal_version_id: i64,
    pub meal_name: String,
    pub servings: f64,
    pub origin: EntryOrigin,
    pub template_id: Option<i64>,
    pub energy_kcal: Option<f64>,
    pub protein_g: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmptySlot {
    pub date: String,
    pub slot_position: usize,
    pub slot_name: String,
    pub targets: crate::domain::meals::NutrientValues,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WeekPreview {
    pub entries: Vec<ProposedEntry>,
    pub empty: Vec<EmptySlot>,
    pub day_categories: Vec<DayCategory>,
    pub warnings: Vec<String>,
    pub variety: Vec<VarietyWarning>,
}

fn rel_gap(value: Option<f64>, target: Option<f64>) -> f64 {
    match (value, target) {
        (Some(v), Some(t)) if t > 0.0 => (v - t).abs() / t,
        // Sin objetivo: no influye. Sin dato del candidato: peor caso moderado.
        (None, Some(t)) if t > 0.0 => 1.0,
        _ => 0.0,
    }
}

#[allow(clippy::too_many_arguments)]
fn propose(
    day: &GenDay,
    slot: &SlotDef,
    c: &GenCandidate,
    origin: EntryOrigin,
    template_id: Option<i64>,
    servings: f64,
    sort_order: i64,
    time: Option<&str>,
) -> ProposedEntry {
    let f = &c.facts;
    ProposedEntry {
        date: day.date.clone(),
        slot_position: slot.position,
        sort_order,
        slot_name: slot.name.clone(),
        time_hhmm: time.unwrap_or(&slot.time_hhmm).to_string(),
        meal_id: f.meal_id,
        meal_version_id: f.version_id,
        meal_name: f.meal_name.clone(),
        servings,
        origin,
        template_id,
        energy_kcal: f.metric(PlanMetric::EnergyKcal).value.map(|v| v * servings),
        protein_g: f.metric(PlanMetric::ProteinG).value.map(|v| v * servings),
    }
}

pub fn generate_week(
    days: &[GenDay],
    slots: &[SlotDef],
    candidates: &[GenCandidate],
    templates: &BTreeMap<i64, Vec<GenTemplateEntry>>,
    settings: &PlannerSettings,
) -> WeekPreview {
    let by_meal: BTreeMap<i64, &GenCandidate> =
        candidates.iter().map(|c| (c.facts.meal_id, c)).collect();
    let facts: FactsById = candidates
        .iter()
        .map(|c| (c.facts.version_id, c.facts.clone()))
        .collect();
    let mut items: Vec<WeekItem> = Vec::new();
    for (k, d) in days.iter().enumerate() {
        for (meal_id, version_id) in &d.existing {
            items.push(WeekItem {
                day: k,
                meal_id: *meal_id,
                version_id: *version_id,
            });
        }
    }
    // Las versiones fijadas en el plan que no son la última no están en `candidates`: sin datos
    // para variedad, no cuentan como alimento principal.

    let mut out = WeekPreview {
        entries: vec![],
        empty: vec![],
        day_categories: vec![],
        warnings: vec![],
        variety: vec![],
    };
    let rules = &settings.variety;
    let rot_roles = variety::rotation_roles(rules);
    let mut allowed: Vec<&GenCandidate> = candidates.iter().filter(|c| c.allowed).collect();
    allowed.sort_by(|a, b| {
        a.facts
            .meal_name
            .cmp(&b.facts.meal_name)
            .then(a.facts.meal_id.cmp(&b.facts.meal_id))
    });

    for (k, day) in days.iter().enumerate() {
        let cat = day_category(day.weekday, &day.activities);
        out.day_categories.push(cat);
        let mut filled: Vec<usize> = day.occupied.clone();
        // 1) Plantilla del tipo de día.
        if let Some(tid) = settings.category_templates.for_category(cat) {
            match templates.get(&tid) {
                None => out.warnings.push(format!(
                    "La plantilla asignada a «{}» ya no existe.",
                    cat.as_str()
                )),
                Some(entries) => {
                    let mut used_slots = Vec::new();
                    for te in entries {
                        let Some(slot) = slots.iter().find(|s| s.position == te.slot_position)
                        else {
                            continue;
                        };
                        if filled.contains(&slot.position) {
                            continue;
                        }
                        match by_meal.get(&te.meal_id) {
                            Some(c) if c.allowed => {
                                out.entries.push(propose(
                                    day,
                                    slot,
                                    c,
                                    EntryOrigin::Template,
                                    Some(tid),
                                    te.servings,
                                    te.sort_order,
                                    te.time_hhmm.as_deref(),
                                ));
                                items.push(WeekItem {
                                    day: k,
                                    meal_id: c.facts.meal_id,
                                    version_id: c.facts.version_id,
                                });
                                used_slots.push(slot.position);
                            }
                            Some(c) => out.warnings.push(format!(
                                "{}: «{}» de la plantilla tiene alimentos que ahora excluyes; no se propone.",
                                day.date, c.facts.meal_name
                            )),
                            None => out.warnings.push(format!(
                                "{}: una comida de la plantilla ya no está disponible.",
                                day.date
                            )),
                        }
                    }
                    filled.extend(used_slots);
                }
            }
        }
        // 2) Comidas guardadas puntuadas.
        for slot in slots {
            if filled.contains(&slot.position) {
                continue;
            }
            let prev_mains: Vec<(
                crate::domain::engine::food::CulinaryRole,
                std::collections::BTreeSet<String>,
            )> = if k == 0 {
                vec![]
            } else {
                rot_roles
                    .iter()
                    .map(|r| (*r, variety::day_mains(&items, &facts, k - 1, *r)))
                    .collect()
            };
            let best = allowed
                .iter()
                .map(|c| {
                    let f = &c.facts;
                    let mut score = -W_ENERGY
                        * rel_gap(
                            f.metric(PlanMetric::EnergyKcal).value,
                            slot.targets.energy_kcal,
                        )
                        - W_PROTEIN
                            * rel_gap(f.metric(PlanMetric::ProteinG).value, slot.targets.protein_g);
                    if c.favorite && rules.repeat_favorites {
                        score += FAVORITE_BONUS;
                    }
                    if let Some(max) = rules.max_repeats_per_week {
                        let used = items.iter().filter(|i| i.meal_id == f.meal_id).count() as u32;
                        if used >= max {
                            score -= REPEAT_PENALTY * f64::from(used + 1 - max);
                        }
                    }
                    for (role, prev) in &prev_mains {
                        if f.main_food(*role).is_some_and(|m| prev.contains(m)) {
                            score -= ROTATION_PENALTY;
                        }
                    }
                    (score, *c)
                })
                // Primer máximo en orden nombre/id: determinista.
                .fold(None::<(f64, &GenCandidate)>, |best, (s, c)| match best {
                    Some((bs, _)) if bs >= s => best,
                    _ => Some((s, c)),
                });
            match best {
                Some((_, c)) => {
                    out.entries.push(propose(
                        day,
                        slot,
                        c,
                        EntryOrigin::Generated,
                        None,
                        1.0,
                        0,
                        None,
                    ));
                    items.push(WeekItem {
                        day: k,
                        meal_id: c.facts.meal_id,
                        version_id: c.facts.version_id,
                    });
                }
                None => out.empty.push(EmptySlot {
                    date: day.date.clone(),
                    slot_position: slot.position,
                    slot_name: slot.name.clone(),
                    targets: slot.targets.clone(),
                }),
            }
        }
    }
    let excluded = candidates.iter().filter(|c| !c.allowed).count();
    if excluded > 0 {
        out.warnings.push(format!(
            "{excluded} comidas guardadas no se proponen porque tienen alimentos que excluyes o a los que eres alérgico."
        ));
    }
    out.variety = variety::warnings(days.len(), &items, &facts, rules);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::engine::food::CulinaryRole;
    use crate::domain::meals::NutrientValues;
    use crate::domain::planner::fixtures::{facts, with_foods};
    use crate::domain::planner::model::{Activity, CategoryTemplates, VarietyRules};

    fn slot(pos: usize, name: &str, kcal: f64, prot: f64) -> SlotDef {
        SlotDef {
            position: pos,
            name: name.into(),
            time_hhmm: format!("{:02}:00", 8 + pos * 5),
            targets: NutrientValues {
                energy_kcal: Some(kcal),
                protein_g: Some(prot),
                ..Default::default()
            },
        }
    }

    fn day(k: i64, occupied: Vec<usize>) -> GenDay {
        GenDay {
            date: format!("2026-12-{:02}", 14 + k),
            weekday: k,
            activities: vec![],
            occupied,
            existing: vec![],
        }
    }

    fn cand(f: VersionFacts, favorite: bool, allowed: bool) -> GenCandidate {
        GenCandidate {
            facts: f,
            favorite,
            allowed,
        }
    }

    #[test]
    fn rellena_solo_vacias_y_es_determinista() {
        let slots = vec![
            slot(0, "Desayuno", 400.0, 20.0),
            slot(1, "Comida", 700.0, 45.0),
        ];
        let cands = vec![
            cand(facts(1, "Tostadas", 420.0, 18.0, None), false, true),
            cand(facts(2, "Arroz con pollo", 690.0, 46.0, None), false, true),
        ];
        let days = vec![day(0, vec![1]), day(1, vec![])];
        let a = generate_week(
            &days,
            &slots,
            &cands,
            &BTreeMap::new(),
            &PlannerSettings::default(),
        );
        let b = generate_week(
            &days,
            &slots,
            &cands,
            &BTreeMap::new(),
            &PlannerSettings::default(),
        );
        assert_eq!(a, b);
        // Día 0: solo el desayuno (la comida ya estaba ocupada). Día 1: ambas.
        assert_eq!(a.entries.len(), 3);
        assert!(a
            .entries
            .iter()
            .all(|e| !(e.date == "2026-12-14" && e.slot_position == 1)));
        let d1_comida = a
            .entries
            .iter()
            .find(|e| e.date == "2026-12-15" && e.slot_position == 1)
            .unwrap();
        assert_eq!(d1_comida.meal_id, 2);
        assert_eq!(d1_comida.origin, EntryOrigin::Generated);
    }

    #[test]
    fn alimento_bloqueado_no_se_propone() {
        let slots = vec![slot(0, "Comida", 700.0, 45.0)];
        let cands = vec![
            cand(
                facts(1, "Pad thai con cacahuete", 700.0, 45.0, None),
                false,
                false,
            ),
            cand(facts(2, "Pasta", 500.0, 20.0, None), false, true),
        ];
        let p = generate_week(
            &[day(0, vec![])],
            &slots,
            &cands,
            &BTreeMap::new(),
            &PlannerSettings::default(),
        );
        assert_eq!(p.entries[0].meal_id, 2);
        assert!(p.warnings.iter().any(|w| w.contains("alérgico")));
        // Sin candidatos permitidos, la franja queda vacía.
        let p = generate_week(
            &[day(0, vec![])],
            &slots,
            &cands[..1],
            &BTreeMap::new(),
            &PlannerSettings::default(),
        );
        assert!(p.entries.is_empty());
        assert_eq!(p.empty.len(), 1);
    }

    #[test]
    fn plantilla_por_tipo_de_dia() {
        let slots = vec![
            slot(0, "Desayuno", 400.0, 20.0),
            slot(1, "Comida", 700.0, 45.0),
        ];
        let cands = vec![
            cand(facts(1, "Avena", 450.0, 20.0, None), false, true),
            cand(facts(2, "Arroz con pollo", 700.0, 45.0, None), false, true),
        ];
        let templates: BTreeMap<i64, Vec<GenTemplateEntry>> = [(
            7,
            vec![GenTemplateEntry {
                day_offset: 0,
                slot_position: 0,
                sort_order: 0,
                time_hhmm: Some("07:15".into()),
                meal_id: 1,
                servings: 1.5,
            }],
        )]
        .into();
        let settings = PlannerSettings {
            category_templates: CategoryTemplates {
                training: Some(7),
                ..Default::default()
            },
            ..Default::default()
        };
        let mut d = day(0, vec![]);
        d.activities = vec![DayActivity {
            activity: Activity::Strength,
            label: None,
        }];
        let p = generate_week(&[d, day(1, vec![])], &slots, &cands, &templates, &settings);
        assert_eq!(
            p.day_categories,
            vec![DayCategory::Training, DayCategory::Workday]
        );
        let t = p
            .entries
            .iter()
            .find(|e| e.date == "2026-12-14" && e.slot_position == 0)
            .unwrap();
        assert_eq!(
            (t.origin, t.servings, t.time_hhmm.as_str()),
            (EntryOrigin::Template, 1.5, "07:15")
        );
        assert_eq!(t.energy_kcal, Some(675.0));
    }

    #[test]
    fn favorita_unica_se_propone_con_aviso_de_rotacion() {
        let f = with_foods(
            facts(1, "Pollo con arroz", 700.0, 45.0, None),
            &[("pollo", CulinaryRole::Protein, 150.0)],
        );
        let settings = PlannerSettings {
            variety: VarietyRules {
                rotate_protein: true,
                ..Default::default()
            },
            ..Default::default()
        };
        let p = generate_week(
            &[day(0, vec![]), day(1, vec![])],
            &[slot(0, "Comida", 700.0, 45.0)],
            &[cand(f, true, true)],
            &BTreeMap::new(),
            &settings,
        );
        assert_eq!(p.entries.len(), 2);
        assert!(p
            .variety
            .iter()
            .any(|w| matches!(w, VarietyWarning::Rotation { day: 1, .. })));
    }

    #[test]
    fn variedad_desempata_sin_descartar() {
        let a = with_foods(
            facts(1, "A pollo", 700.0, 45.0, None),
            &[("pollo", CulinaryRole::Protein, 150.0)],
        );
        let b = with_foods(
            facts(2, "B pavo", 690.0, 44.0, None),
            &[("pavo", CulinaryRole::Protein, 150.0)],
        );
        let settings = PlannerSettings {
            variety: VarietyRules {
                rotate_protein: true,
                ..Default::default()
            },
            ..Default::default()
        };
        let p = generate_week(
            &[day(0, vec![]), day(1, vec![])],
            &[slot(0, "Comida", 700.0, 45.0)],
            &[cand(a, false, true), cand(b, false, true)],
            &BTreeMap::new(),
            &settings,
        );
        let ids: Vec<i64> = p.entries.iter().map(|e| e.meal_id).collect();
        assert_eq!(ids, vec![1, 2]);
    }
}
