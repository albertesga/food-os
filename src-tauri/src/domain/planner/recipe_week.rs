//! Semana de recetas con un botón (cambio simplify-happy-path). Lógica pura y determinista:
//! elige receta y raciones para cada franja vacía.
//!
//! Los pesos son criterio de FOOD OS para ordenar candidatas, no una recomendación nutricional.
//! Las raciones elegidas se muestran siempre al usuario.
use std::collections::HashMap;

use crate::domain::meals::{MealType, NutrientValues};
use crate::domain::recipes::RecipeKind;

pub const W_ENERGY: f64 = 1.0;
pub const W_PROTEIN: f64 = 0.5;
pub const W_AFFINITY: f64 = 0.6;
/// Cocinar una vez y comer dos: receta principal ya usada en los `REUSE_WINDOW_DAYS` anteriores.
pub const REUSE_BONUS: f64 = 0.45;
pub const REUSE_WINDOW_DAYS: usize = 2;
/// Desayunos y snacks: repetir el día siguiente no ahorra cocina, así que se alternan.
pub const NEXT_DAY_PENALTY: f64 = 0.35;
/// Empuje pequeño a las recetas con foto: ayudan a elegir. No es un criterio nutricional.
pub const PHOTO_BONUS: f64 = 0.2;
/// Recetas que el usuario ha marcado como preferidas. Criterio de producto, no nutricional.
pub const FAVORITE_BONUS: f64 = 0.5;
pub const SAME_PROTEIN_PENALTY: f64 = 0.2;
pub const OVER_TIME_PENALTY: f64 = 0.8;
/// Amplitud del desempate que cambia con la semilla («Otra propuesta»).
pub const JITTER: f64 = 0.35;
pub const SERVING_STEP: f64 = 0.5;
pub const MIN_SERVINGS: f64 = 0.5;
pub const MAX_SERVINGS: f64 = 2.0;

#[derive(Debug, Clone, PartialEq)]
pub struct RecipeCandidate {
    pub id: String,
    pub kind: RecipeKind,
    pub minutes: u32,
    pub energy_kcal: Option<f64>,
    pub protein_g: Option<f64>,
    pub affinity_pct: f64,
    /// Ingrediente proteico (o legumbre) de más peso, para no repetirlo dos días seguidos.
    pub main_protein: Option<String>,
    pub has_photo: bool,
    pub favorite: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WeekSlot {
    pub position: usize,
    pub meal_type: MealType,
    pub targets: NutrientValues,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct WeekDay {
    /// Franjas con alguna entrada: no se tocan.
    pub occupied: Vec<usize>,
    /// Recetas que ya están ese día (para la variedad).
    pub existing: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Pick {
    pub day: usize,
    pub slot_position: usize,
    pub recipe_id: String,
    pub servings: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WeekRules {
    /// Al usuario le vale repetir comidas (Fase 1, «Cocina»).
    pub repeat_ok: bool,
    pub max_minutes: Option<u32>,
    pub seed: u64,
}

pub fn is_main(k: RecipeKind) -> bool {
    !matches!(k, RecipeKind::Breakfast | RecipeKind::Snack)
}

/// Tipos de receta que encajan en una franja.
pub fn fits(slot: MealType, kind: RecipeKind) -> bool {
    match slot {
        MealType::Breakfast => kind == RecipeKind::Breakfast,
        MealType::Snack | MealType::PreWorkout | MealType::PostWorkout => kind == RecipeKind::Snack,
        MealType::MainMeal | MealType::Dinner | MealType::Other => is_main(kind),
    }
}

/// Raciones (pasos de 0,5 entre 0,5 y 2) que más acercan la energía al objetivo de la franja.
pub fn servings_for(energy_kcal: Option<f64>, target_kcal: Option<f64>) -> f64 {
    match (energy_kcal, target_kcal) {
        (Some(e), Some(t)) if e > 0.0 && t > 0.0 => {
            ((t / e / SERVING_STEP).round() * SERVING_STEP).clamp(MIN_SERVINGS, MAX_SERVINGS)
        }
        _ => 1.0,
    }
}

fn gap(value: Option<f64>, servings: f64, target: Option<f64>) -> f64 {
    match (value, target) {
        (Some(v), Some(t)) if t > 0.0 => (v * servings - t).abs() / t,
        (None, Some(t)) if t > 0.0 => 1.0,
        _ => 0.0,
    }
}

/// Desempate en [0, 1) que depende solo de la semilla y de la receta (FNV-1a).
fn jitter(seed: u64, id: &str) -> f64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325 ^ seed.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    for b in id.bytes() {
        h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
    }
    h ^= h >> 33;
    h = h.wrapping_mul(0xff51_afd7_ed55_8ccd);
    h ^= h >> 33;
    (h % 10_000) as f64 / 10_000.0
}

/// Puntuación de una receta para una franja sin mirar el resto de la semana, y sus raciones.
pub fn base_score(c: &RecipeCandidate, targets: &NutrientValues, rules: &WeekRules) -> (f64, f64) {
    let servings = servings_for(c.energy_kcal, targets.energy_kcal);
    let mut s = -W_ENERGY * gap(c.energy_kcal, servings, targets.energy_kcal)
        - W_PROTEIN * gap(c.protein_g, servings, targets.protein_g).min(1.0)
        + W_AFFINITY * c.affinity_pct / 100.0;
    if c.has_photo {
        s += PHOTO_BONUS;
    }
    if c.favorite {
        s += FAVORITE_BONUS;
    }
    if rules.max_minutes.is_some_and(|m| c.minutes > m) {
        s -= OVER_TIME_PENALTY;
    }
    (s, servings)
}

/// Máximo de apariciones de una receta en la semana.
fn cap(kind: RecipeKind, rules: &WeekRules) -> usize {
    match (is_main(kind), rules.repeat_ok) {
        (true, true) => 2,
        (true, false) => 1,
        (false, true) => 3,
        (false, false) => 2,
    }
}

/// Rellena las franjas vacías día a día. Devuelve las elecciones y las franjas sin candidata.
pub fn plan_week(
    days: &[WeekDay],
    slots: &[WeekSlot],
    candidates: &[RecipeCandidate],
    rules: &WeekRules,
) -> (Vec<Pick>, Vec<(usize, usize)>) {
    let mut sorted: Vec<&RecipeCandidate> = candidates.iter().collect();
    sorted.sort_by(|a, b| a.id.cmp(&b.id));
    let by_id: HashMap<&str, &RecipeCandidate> =
        sorted.iter().map(|c| (c.id.as_str(), *c)).collect();
    // Días en que aparece cada receta, incluidas las que ya estaban.
    let mut used: HashMap<&str, Vec<usize>> = HashMap::new();
    for (k, d) in days.iter().enumerate() {
        for id in &d.existing {
            if let Some(c) = by_id.get(id.as_str()) {
                used.entry(c.id.as_str()).or_default().push(k);
            }
        }
    }
    let mut picks = Vec::new();
    let mut empty = Vec::new();
    for (k, day) in days.iter().enumerate() {
        for slot in slots {
            if day.occupied.contains(&slot.position) {
                continue;
            }
            let score = |c: &RecipeCandidate| {
                let (mut s, servings) = base_score(c, &slot.targets, rules);
                s += JITTER * jitter(rules.seed, &c.id);
                let uses = used.get(c.id.as_str()).map_or(&[][..], Vec::as_slice);
                let recent = |window: usize| uses.iter().any(|d| *d < k && k - d <= window);
                if is_main(c.kind) && rules.repeat_ok && recent(REUSE_WINDOW_DAYS) {
                    s += REUSE_BONUS;
                }
                if !is_main(c.kind) && recent(1) {
                    s -= NEXT_DAY_PENALTY;
                }
                if is_main(c.kind) {
                    let clash = |other: &RecipeCandidate| {
                        other.id != c.id
                            && c.main_protein.is_some()
                            && other.main_protein == c.main_protein
                    };
                    let near = used
                        .iter()
                        .filter(|(_, ds)| ds.iter().any(|d| *d == k || *d + 1 == k))
                        .any(|(id, _)| clash(by_id[id]));
                    if near {
                        s -= SAME_PROTEIN_PENALTY;
                    }
                }
                (s, servings)
            };
            let count = |c: &RecipeCandidate| used.get(c.id.as_str()).map_or(0, Vec::len);
            let today =
                |c: &RecipeCandidate| used.get(c.id.as_str()).is_some_and(|ds| ds.contains(&k));
            let pool: Vec<&RecipeCandidate> = sorted
                .iter()
                .copied()
                .filter(|c| fits(slot.meal_type, c.kind))
                .collect();
            // Primero respetando el máximo semanal; si se agotan, se relaja antes de dejar un hueco.
            let choose = |strict: bool| {
                pool.iter()
                    .filter(|c| !strict || (!today(c) && count(c) < cap(c.kind, rules)))
                    .map(|c| {
                        let (s, servings) = score(c);
                        let extra = if strict { 0.0 } else { count(c) as f64 };
                        (s - extra, servings, *c)
                    })
                    // Primer máximo en orden de ID: determinista.
                    .fold(None::<(f64, f64, &RecipeCandidate)>, |best, x| match best {
                        Some(b) if b.0 >= x.0 => Some(b),
                        _ => Some(x),
                    })
            };
            match choose(true).or_else(|| choose(false)) {
                Some((_, servings, c)) => {
                    used.entry(by_id[c.id.as_str()].id.as_str())
                        .or_default()
                        .push(k);
                    picks.push(Pick {
                        day: k,
                        slot_position: slot.position,
                        recipe_id: c.id.clone(),
                        servings,
                    });
                }
                None => empty.push((k, slot.position)),
            }
        }
    }
    (picks, empty)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn cand(id: &str, kind: RecipeKind, kcal: f64, protein: &str) -> RecipeCandidate {
        RecipeCandidate {
            id: id.into(),
            kind,
            minutes: 20,
            energy_kcal: Some(kcal),
            protein_g: Some(30.0),
            affinity_pct: 50.0,
            main_protein: Some(protein.into()),
            has_photo: false,
            favorite: false,
        }
    }
    fn slot(position: usize, meal_type: MealType, kcal: f64) -> WeekSlot {
        WeekSlot {
            position,
            meal_type,
            targets: NutrientValues {
                energy_kcal: Some(kcal),
                ..Default::default()
            },
        }
    }
    fn pool() -> Vec<RecipeCandidate> {
        let mut v = vec![
            cand("oats", RecipeKind::Breakfast, 400.0, "yogurt"),
            cand("toast", RecipeKind::Breakfast, 350.0, "egg"),
            cand("omelette", RecipeKind::Breakfast, 380.0, "egg"),
            cand("nuts", RecipeKind::Snack, 200.0, "nuts"),
        ];
        for (i, p) in [
            "chicken", "salmon", "lentils", "tofu", "beef", "cod", "egg", "beans",
        ]
        .iter()
        .enumerate()
        {
            v.push(cand(
                &format!("main-{i}"),
                RecipeKind::Bowl,
                550.0 + i as f64,
                p,
            ));
            v.push(cand(
                &format!("soup-{i}"),
                RecipeKind::Spoon,
                500.0 + i as f64,
                p,
            ));
        }
        v
    }
    fn slots3() -> Vec<WeekSlot> {
        vec![
            slot(0, MealType::Breakfast, 500.0),
            slot(1, MealType::MainMeal, 800.0),
            slot(2, MealType::Dinner, 600.0),
        ]
    }
    const RULES: WeekRules = WeekRules {
        repeat_ok: true,
        max_minutes: None,
        seed: 1,
    };

    #[test]
    fn preferida_puntua_mas_que_una_equivalente() {
        let a = cand("a", RecipeKind::Bowl, 500.0, "tofu");
        let b = RecipeCandidate {
            favorite: true,
            ..a.clone()
        };
        let t = slot(1, MealType::MainMeal, 500.0).targets;
        assert!(base_score(&b, &t, &RULES).0 > base_score(&a, &t, &RULES).0);
        let days = vec![WeekDay::default()];
        let fav = RecipeCandidate {
            favorite: true,
            ..cand("z-fav", RecipeKind::Bowl, 800.0, "tofu")
        };
        let mut all = pool();
        all.push(fav);
        for seed in 0..20 {
            let rules = WeekRules { seed, ..RULES };
            let (picks, _) = plan_week(&days, &slots3(), &all, &rules);
            assert!(picks.iter().any(|p| p.recipe_id == "z-fav"), "{seed}");
        }
    }

    #[test]
    fn raciones_en_pasos_de_media_entre_media_y_dos() {
        assert_eq!(servings_for(Some(400.0), Some(600.0)), 1.5);
        assert_eq!(servings_for(Some(400.0), Some(2000.0)), 2.0);
        assert_eq!(servings_for(Some(400.0), Some(50.0)), 0.5);
        assert_eq!(servings_for(None, Some(600.0)), 1.0);
        assert_eq!(servings_for(Some(400.0), None), 1.0);
    }

    #[test]
    fn rellena_cada_franja_con_su_tipo_y_no_repite_en_el_dia() {
        let days = vec![WeekDay::default(); 7];
        let (picks, empty) = plan_week(&days, &slots3(), &pool(), &RULES);
        assert_eq!(picks.len(), 21);
        assert!(empty.is_empty());
        let kinds: HashMap<String, RecipeKind> =
            pool().into_iter().map(|c| (c.id, c.kind)).collect();
        for p in &picks {
            assert_eq!(
                p.slot_position == 0,
                kinds[&p.recipe_id] == RecipeKind::Breakfast
            );
        }
        for d in 0..7 {
            let ids: HashSet<_> = picks
                .iter()
                .filter(|p| p.day == d)
                .map(|p| &p.recipe_id)
                .collect();
            assert_eq!(ids.len(), 3, "día {d}");
        }
    }

    #[test]
    fn repetir_reduce_recetas_distintas_y_no_repetir_las_hace_unicas() {
        let days = vec![WeekDay::default(); 7];
        let mains = |repeat_ok: bool| {
            let (p, _) = plan_week(&days, &slots3(), &pool(), &WeekRules { repeat_ok, ..RULES });
            p.into_iter()
                .filter(|p| p.slot_position > 0)
                .map(|p| p.recipe_id)
                .collect::<HashSet<_>>()
                .len()
        };
        assert_eq!(mains(false), 14);
        assert!(mains(true) <= 9, "{}", mains(true));
    }

    #[test]
    fn respeta_ocupadas_y_deja_hueco_sin_candidatas() {
        let mut days = vec![WeekDay::default(); 2];
        days[0].occupied = vec![1];
        let only_breakfast: Vec<_> = pool()
            .into_iter()
            .filter(|c| c.kind == RecipeKind::Breakfast)
            .collect();
        let (picks, empty) = plan_week(&days, &slots3(), &only_breakfast, &RULES);
        assert_eq!(picks.len(), 2);
        assert_eq!(empty, vec![(0, 2), (1, 1), (1, 2)]);
    }

    #[test]
    fn determinista_y_la_semilla_cambia_la_propuesta() {
        let days = vec![WeekDay::default(); 7];
        let run = |seed| plan_week(&days, &slots3(), &pool(), &WeekRules { seed, ..RULES }).0;
        assert_eq!(run(1), run(1));
        assert_ne!(run(1), run(2));
    }

    #[test]
    fn la_afinidad_y_el_tiempo_pesan() {
        let mut c = vec![
            cand("a", RecipeKind::Bowl, 600.0, "x"),
            cand("b", RecipeKind::Bowl, 600.0, "y"),
        ];
        c[1].affinity_pct = 100.0;
        c[0].affinity_pct = 0.0;
        let one = |c: &[RecipeCandidate], max_minutes| {
            plan_week(
                &[WeekDay::default()],
                &[slot(0, MealType::Dinner, 600.0)],
                c,
                &WeekRules {
                    max_minutes,
                    ..RULES
                },
            )
            .0[0]
                .recipe_id
                .clone()
        };
        assert_eq!(one(&c, None), "b");
        c[1].minutes = 60;
        c[1].affinity_pct = 0.0;
        assert_eq!(one(&c, Some(30)), "a");
    }
}
