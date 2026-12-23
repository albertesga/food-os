use super::*;
use crate::commands::handlers::{save_daily_targets, save_meal_schedule};
use crate::db::preferences_repo::{review_foods, RestrictionReview};
use crate::db::recipes_repo::tests::imported_copy;
use crate::domain::engine::totals::find;
use crate::domain::meals::{MealInput, NutrientValues};
use crate::domain::nutrition::{DailyTargets, TargetMethod};
use std::collections::HashSet;

const MON: &str = "2026-12-14";
const WED: &str = "2026-12-16";
const SUN: &str = "2026-12-20";

fn meal(name: &str, time: &str, meal_type: MealType, share: f64) -> MealInput {
    MealInput {
        name: name.into(),
        time_hhmm: time.into(),
        meal_type,
        energy_share_pct: Some(share),
        manual: NutrientValues::default(),
    }
}

/// BD con las bases del primer arranque, objetivo de 2.000 kcal y tres comidas al día.
fn ready() -> Connection {
    let mut c = imported_copy();
    save_daily_targets(
        &mut c,
        DailyTargets {
            values: NutrientValues {
                energy_kcal: Some(2000.0),
                protein_g: Some(120.0),
                ..Default::default()
            },
            micronutrients: vec![],
            method: TargetMethod::Manual,
            estimate: None,
        },
    )
    .unwrap();
    save_meal_schedule(
        &mut c,
        vec![
            meal("Desayuno", "08:00", MealType::Breakfast, 25.0),
            meal("Comida", "14:00", MealType::MainMeal, 40.0),
            meal("Cena", "21:00", MealType::Dinner, 35.0),
        ],
    )
    .unwrap();
    c
}

fn entries(c: &Connection) -> Vec<planner_repo::EntryView> {
    planner_repo::get_plan(c, MON, SUN)
        .unwrap()
        .days
        .into_iter()
        .flat_map(|d| d.entries)
        .collect()
}

#[test]
fn crea_la_semana_desde_hoy_y_la_rehace_sin_tocar_lo_del_usuario() {
    let mut c = ready();
    let r = plan_recipe_week(&mut c, WED, WED, false, 1).unwrap();
    assert_eq!(r.week_start, MON);
    assert_eq!((r.created, r.replaced), (15, 0));
    assert!(r.empty_slots.is_empty());
    let first = entries(&c);
    assert!(first
        .iter()
        .all(|e| e.date.as_str() >= WED && e.recipe_id.is_some()));
    assert!(first.iter().all(|e| (0.5..=2.0).contains(&e.servings)));
    // Energía diaria razonablemente cerca del objetivo con raciones de media en media.
    for d in planner_repo::get_plan(&c, WED, SUN).unwrap().days {
        let kcal: f64 = d
            .entries
            .iter()
            .filter_map(|e| find(&e.values.metrics, "energy_kcal")?.value)
            .sum();
        assert!((1500.0..=2500.0).contains(&kcal), "{}: {kcal}", d.date);
    }

    // Volver a crear sin sustituir no añade nada.
    assert_eq!(
        plan_recipe_week(&mut c, WED, WED, false, 2)
            .unwrap()
            .created,
        0
    );

    // Una elección manual y una comida registrada sobreviven a «Otra propuesta».
    let lunch = first
        .iter()
        .find(|e| e.date == WED && e.slot_position == 1)
        .unwrap();
    let manual = plan_recipe(
        &mut c,
        PlanRecipeInput {
            date: WED.into(),
            slot_position: 1,
            recipe_id: "lentil-stew".into(),
            servings: None,
            replace_entry_id: Some(lunch.id),
        },
    )
    .unwrap();
    let breakfast = first
        .iter()
        .find(|e| e.date == WED && e.slot_position == 0)
        .unwrap();
    planner_repo::complete_entry(&mut c, breakfast.id).unwrap();
    let r = plan_recipe_week(&mut c, WED, WED, true, 7).unwrap();
    assert_eq!((r.created, r.replaced), (13, 13));
    let after = entries(&c);
    assert_eq!(after.len(), 15);
    assert!(after
        .iter()
        .any(|e| e.id == manual && e.recipe_id.as_deref() == Some("lentil-stew")));
    assert!(after
        .iter()
        .any(|e| e.id == breakfast.id && e.log_id.is_some()));
    let ids =
        |v: &[planner_repo::EntryView]| v.iter().map(|e| e.recipe_id.clone()).collect::<Vec<_>>();
    assert_ne!(ids(&first), ids(&after));

    // Cada receta se guarda una sola vez como comida.
    let (meals, recipes): (i64, i64) = c
        .query_row(
            "SELECT COUNT(*), COUNT(DISTINCT recipe_id) FROM meal_recipe_origin",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(meals, recipes);

    let e = plan_recipe_week(&mut c, MON, "2026-12-21", false, 1).unwrap_err();
    assert!(e.to_string().contains("ya ha pasado"), "{e}");
}

#[test]
fn opciones_de_una_franja_encajan_y_llevan_raciones() {
    let c = ready();
    let o = recipe_options(&c, 0, 10).unwrap();
    assert!(!o.is_empty() && o.len() <= 10);
    assert!(o
        .iter()
        .all(|o| o.recipe.kind == crate::domain::recipes::RecipeKind::Breakfast));
    assert!(recipe_options(&c, 9, 10).is_err());
}

#[test]
fn con_alergia_no_hay_semana_hasta_revisar_y_nada_prohibido_entra() {
    let mut c = ready();
    assert!(list_recipe_reviews(&c).unwrap().is_empty());
    c.execute("INSERT INTO food_allergy (allergen) VALUES ('milk')", [])
        .unwrap();
    let e = plan_recipe_week(&mut c, WED, WED, false, 1).unwrap_err();
    assert!(e.to_string().contains("alérgenos"), "{e}");

    let items = list_recipe_reviews(&c).unwrap();
    assert!(!items.is_empty());
    assert!(items
        .iter()
        .filter(|i| i.from_catalog)
        .all(|i| i.origin.is_some()));
    // Confirmar solo lo que viene del catálogo de la app, en grupos de mismo origen y alérgenos.
    let mut groups: HashMap<(String, Vec<String>), Vec<RecipeReviewItem>> = HashMap::new();
    for i in items.into_iter().filter(|i| i.from_catalog) {
        let key = (
            format!("{:?}", i.origin),
            i.allergens.iter().map(|a| a.as_str()).collect(),
        );
        groups.entry(key).or_default().push(i);
    }
    for g in groups.into_values() {
        review_foods(
            &mut c,
            RestrictionReview {
                origin: g[0].origin.unwrap(),
                allergens: g[0].allergens.clone(),
                food_ids: g.into_iter().map(|i| i.food_id).collect(),
            },
        )
        .unwrap();
    }
    let r = plan_recipe_week(&mut c, WED, WED, false, 1).unwrap();
    assert!(r.created > 0);
    let all = recipes_repo::list(&c).unwrap();
    let planned: HashSet<String> = entries(&c)
        .into_iter()
        .filter_map(|e| e.recipe_id)
        .collect();
    for r in all.iter().filter(|r| planned.contains(&r.id)) {
        assert!(r.fit.suitable && r.fit.needs_review.is_empty(), "{}", r.id);
    }
    let cheese = all
        .iter()
        .find(|r| {
            r.ingredient_names
                .iter()
                .any(|n| n.to_lowercase().contains("queso"))
        })
        .unwrap();
    assert!(plan_recipe(
        &mut c,
        PlanRecipeInput {
            date: WED.into(),
            slot_position: 1,
            recipe_id: cheese.id.clone(),
            servings: None,
            replace_entry_id: None,
        },
    )
    .is_err());
}
