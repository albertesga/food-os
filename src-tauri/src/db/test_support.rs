//! Utilidades de prueba compartidas por los repositorios de la Fase 8 (BD en memoria).
use rusqlite::Connection;

use super::foods_repo::{create_job, run_import, ConflictPolicy, ImportSpec};
use super::meals_repo::{save_meal, SaveMealInput};
use super::open_in_memory;
use super::planner_repo::{add_entry, AddEntryInput};
use super::repo;
use crate::domain::builder::{BuilderIngredient, MealDraft, PlateFormat};
use crate::domain::composition::PreparationState;
use crate::domain::engine::food::CulinaryRole;
use crate::domain::engine::quantity::QuantityInput;
use crate::domain::meals::{allocate, MealInput, MealType, NutrientValues};

/// Registros de prueba (valores redondos, no de una fuente). `edible_portion_pct` en el pollo.
const CSV: &str = "source_food_id,name,preparation_state,category,food_group,edible_portion_pct,energy_kcal,protein,carbohydrate_total,fat_total\n\
    t-pollo,Pollo crudo,raw,meat_poultry,,,120,22,0,3\n\
    t-arroz,Arroz crudo,raw,cereals_grains,,,360,7,80,1\n\
    t-brocoli,Brócoli,raw,,Vegetables and Vegetable Products,80,34,3,7,0.4\n\
    t-salsa,Salsa de tomate,as_sold,sauces_condiments,,,80,1.5,10,4\n";

pub const POLLO: &str = "user:t-pollo";
pub const ARROZ: &str = "user:t-arroz";
pub const BROCOLI: &str = "user:t-brocoli";
pub const SALSA: &str = "user:t-salsa";
pub const MON: &str = "2026-12-14";
pub const TUE: &str = "2026-12-15";
pub const FRI: &str = "2026-12-18";

pub fn setup() -> Connection {
    let mut c = open_in_memory();
    let job = create_job(
        &c,
        &ImportSpec {
            source_id: "user".into(),
            format: "canonical_csv".into(),
            file_name: "t.csv".into(),
            conflict_policy: ConflictPolicy::Skip,
            license_accepted: true,
        },
    )
    .unwrap();
    run_import(&c, job, ConflictPolicy::Skip, |sink| {
        crate::import::read(
            crate::import::ImportFormat::CanonicalCsv,
            CSV.as_bytes(),
            sink,
        )
    })
    .unwrap();
    let ids: Vec<String> = c
        .prepare("SELECT id FROM food WHERE source_id = 'user' ORDER BY id")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(ids, [ARROZ, BROCOLI, POLLO, SALSA], "ids de prueba");
    // Rendimiento de cocción del arroz (prueba): 250 % hervido.
    c.execute(
        "INSERT INTO cooking_yield (raw_food_id, cooked_food_id, method, yield_pct, source_id, source_ref)
         VALUES (?1, NULL, 'boiled', 250, 'user', 'prueba')",
        [ARROZ],
    )
    .unwrap();
    let meals = ["Desayuno", "Comida", "Cena"]
        .iter()
        .enumerate()
        .map(|(k, n)| MealInput {
            name: (*n).into(),
            time_hhmm: format!("{:02}:00", 8 + k * 6),
            meal_type: MealType::Other,
            energy_share_pct: None,
            manual: NutrientValues::default(),
        })
        .collect();
    let plan = allocate(meals, None).unwrap();
    let tx = c.transaction().unwrap();
    repo::save_meals(&tx, &plan).unwrap();
    tx.commit().unwrap();
    c
}

pub fn ing(id: &str, g: f64, weighed: Option<PreparationState>) -> BuilderIngredient {
    let mut q = QuantityInput::grams(g);
    q.weighed_state = weighed;
    BuilderIngredient {
        food_id: id.into(),
        quantity: q,
        role: Some(CulinaryRole::Other),
        allocation: vec![],
        locked: false,
    }
}

pub fn meal(
    c: &mut Connection,
    name: &str,
    servings: f64,
    ingredients: Vec<BuilderIngredient>,
) -> i64 {
    save_meal(
        c,
        SaveMealInput {
            meal_id: None,
            name: name.into(),
            draft: MealDraft {
                format: PlateFormat::Plate,
                servings,
                ingredients,
                targets: vec![],
                margin_pct: 5.0,
            },
            notes: None,
            instructions: None,
            tags: vec![],
        },
    )
    .unwrap()
    .id
}

pub fn plan(
    c: &mut Connection,
    date: &str,
    slot: usize,
    meal_id: i64,
    servings: Option<f64>,
) -> i64 {
    add_entry(
        c,
        AddEntryInput {
            date: date.into(),
            slot_position: slot,
            meal_id,
            servings,
            time_hhmm: None,
        },
    )
    .unwrap()
}
