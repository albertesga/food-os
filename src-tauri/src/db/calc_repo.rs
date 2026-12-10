//! Carga de registros de alimentos para el motor de cálculo (`domain::engine`). Solo lectura.
use rusqlite::{params, Connection, OptionalExtension};

use super::foods_repo::{conv, load_values};
use crate::domain::composition::{Portion, PreparationState};
use crate::domain::engine::meal::FoodIndex;
use crate::domain::engine::{CalcFood, CookingYield, CulinaryRole, RetentionFactor};
use crate::error::{AppError, AppResult};

type FoodRow = (
    String,
    String,
    String,
    Option<String>,
    String,
    String,
    Option<f64>,
    String,
    Option<String>,
    Option<String>,
    String,
);

pub fn load_calc_food(conn: &Connection, id: &str) -> AppResult<CalcFood> {
    let row: Option<FoodRow> = conn
        .prepare_cached(
            "SELECT f.id, f.name_es, f.source_id, f.source_food_id, f.preparation_state, f.basis,
                    f.edible_portion_pct, f.culinary_role, c.culinary_role, f.food_group_id, f.kind
             FROM food f LEFT JOIN food c ON c.id = f.concept_id
             WHERE f.id = ?1",
        )?
        .query_row([id], |r| {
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
        })
        .optional()?;
    let Some((
        id,
        name,
        source_id,
        source_food_id,
        state,
        basis,
        edible,
        role,
        concept_role,
        group,
        kind,
    )) = row
    else {
        return Err(AppError::validation(
            "foodId",
            format!("No existe el alimento {id}."),
        ));
    };
    if kind == "concept" {
        return Err(AppError::validation(
            "foodId",
            "Es un concepto de catálogo sin valores nutricionales: elige un registro con datos.",
        ));
    }
    let preparation_state: PreparationState = conv(state)?;
    let portions = conn
        .prepare_cached(
            "SELECT label, amount, unit, gram_weight FROM food_portion WHERE food_id = ?1 ORDER BY id",
        )?
        .query_map([&id], |r| {
            Ok(Portion {
                label: r.get(0)?,
                amount: r.get(1)?,
                unit: r.get(2)?,
                gram_weight: r.get(3)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let yields = conn
        .prepare_cached(
            "SELECT raw_food_id, cooked_food_id, method, yield_pct, source_id, source_ref
             FROM cooking_yield WHERE raw_food_id = ?1 OR cooked_food_id = ?1 ORDER BY id",
        )?
        .query_map([&id], |r| {
            let method: Option<String> = r.get(2)?;
            Ok(CookingYield {
                raw_food_id: r.get(0)?,
                cooked_food_id: r.get(1)?,
                method: method.map(conv).transpose()?,
                yield_pct: r.get(3)?,
                source_id: r.get(4)?,
                source_ref: r.get(5)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let retention = conn
        .prepare_cached(
            "SELECT preparation_state, nutrient_code, retention_pct, source_id, source_ref
             FROM nutrient_retention_factor
             WHERE (food_group_id IS NOT NULL AND food_group_id = ?1)
                OR (food_description IS NOT NULL AND food_description = ?2)
             ORDER BY id",
        )?
        .query_map(params![group, name], |r| {
            Ok(RetentionFactor {
                preparation_state: conv(r.get(0)?)?,
                nutrient_code: r.get(1)?,
                retention_pct: r.get(2)?,
                source_id: r.get(3)?,
                source_ref: r.get(4)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let nutrients = load_values(conn, &id)?;
    Ok(CalcFood {
        nutrients,
        name,
        source_id,
        source_food_id,
        preparation_state,
        basis: conv(basis)?,
        edible_portion_pct: edible,
        culinary_role: CulinaryRole::parse(&role)
            .or_else(|| concept_role.as_deref().and_then(CulinaryRole::parse)),
        portions,
        yields,
        retention,
        id,
    })
}

pub const MAX_FOODS: usize = 200;

/// Carga los registros pedidos (sin repetir) en un índice ordenado.
pub fn load_index<'a>(
    conn: &Connection,
    ids: impl IntoIterator<Item = &'a str>,
) -> AppResult<FoodIndex> {
    let mut index = FoodIndex::new();
    for id in ids {
        if !index.contains_key(id) {
            if index.len() >= MAX_FOODS {
                return Err(AppError::validation(
                    "foodId",
                    format!("Máximo {MAX_FOODS} alimentos distintos por cálculo."),
                ));
            }
            index.insert(id.to_string(), load_calc_food(conn, id)?);
        }
    }
    Ok(index)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::foods_repo::{create_job, run_import, ConflictPolicy, ImportSpec};
    use crate::db::open_in_memory;
    use crate::domain::engine::ingredient::IngredientInput;
    use crate::domain::engine::meal::{calculate_meal, MealCalcInput};
    use crate::domain::engine::quantity::QuantityInput;
    use crate::domain::engine::totals::find;
    use crate::import::{self, ImportFormat};

    /// Valores reales de USDA SR Legacy (FDC 168877 y 168878), por 100 g.
    const CSV: &str = "source_food_id,name,preparation_state,energy_kcal,protein,carbohydrate_total,fiber,fat_total\n\
        168877,\"Rice, white, long-grain, regular, raw, enriched\",raw,365,7.13,80.0,1.3,0.66\n\
        168878,\"Rice, white, long-grain, regular, enriched, cooked\",cooked,130,2.69,28.2,0.4,0.28\n";

    fn setup() -> Connection {
        let c = open_in_memory();
        let job = create_job(
            &c,
            &ImportSpec {
                source_id: "usda-fdc-sr-legacy".into(),
                format: "canonical_csv".into(),
                file_name: "ref.csv".into(),
                conflict_policy: ConflictPolicy::Skip,
                license_accepted: true,
            },
        )
        .unwrap();
        let j = run_import(&c, job, ConflictPolicy::Skip, |sink| {
            import::read(ImportFormat::CanonicalCsv, CSV.as_bytes(), sink)
        })
        .unwrap();
        assert_eq!(j.imported, 2, "{j:?}");
        c
    }

    const RAW: &str = "usda-fdc-sr-legacy:168877";
    const COOKED: &str = "usda-fdc-sr-legacy:168878";

    #[test]
    fn carga_registro_con_procedencia_y_sin_rol() {
        let c = setup();
        let f = load_calc_food(&c, RAW).unwrap();
        assert_eq!(f.source_food_id.as_deref(), Some("168877"));
        assert_eq!(f.preparation_state, PreparationState::Raw);
        assert_eq!(f.culinary_role, None); // importado: `unassigned`
        assert_eq!(f.nutrient("energy_kcal").unwrap().value, Some(365.0));
        // vinculado a un concepto → rol del concepto
        c.execute(
            "UPDATE food SET concept_id = 'white-rice' WHERE id = ?1",
            [RAW],
        )
        .unwrap();
        let f = load_calc_food(&c, RAW).unwrap();
        assert_eq!(f.culinary_role, Some(CulinaryRole::Carbohydrate));
    }

    #[test]
    fn conceptos_e_inexistentes_se_rechazan() {
        let c = setup();
        assert!(load_calc_food(&c, "white-rice").is_err());
        assert!(load_calc_food(&c, "no-existe").is_err());
    }

    #[test]
    fn rendimiento_publicado_desde_la_bd() {
        // Fila de prueba en `cooking_yield` (no es un dato publicado).
        let c = setup();
        c.execute(
            "INSERT INTO cooking_yield (raw_food_id, cooked_food_id, method, yield_pct, source_id, source_ref)
             VALUES (?1, ?2, 'cooked', 300, 'user', 'dato de prueba')",
            [RAW, COOKED],
        )
        .unwrap();
        c.execute(
            "INSERT INTO food_portion (food_id, label, amount, unit, gram_weight, source_id)
             VALUES (?1, 'cup', 1, 'cup', 158, 'usda-fdc-sr-legacy')",
            [COOKED],
        )
        .unwrap();
        let foods = load_index(&c, [RAW, COOKED, RAW]).unwrap();
        assert_eq!(foods.len(), 2);
        let input = MealCalcInput {
            ingredients: vec![
                IngredientInput {
                    food_id: RAW.into(),
                    quantity: QuantityInput {
                        weighed_state: Some(PreparationState::Cooked),
                        ..QuantityInput::grams(150.0)
                    },
                    role: None,
                    allocation: vec![],
                },
                IngredientInput {
                    food_id: COOKED.into(),
                    quantity: QuantityInput {
                        unit: crate::domain::engine::quantity::QuantityUnit::Portion,
                        portion_label: Some("cup".into()),
                        ..QuantityInput::grams(1.0)
                    },
                    role: None,
                    allocation: vec![],
                },
            ],
            servings: 1.0,
        };
        let m = calculate_meal(&input, &foods).unwrap();
        // 150 g cocido → 50 g crudo → 182,5 kcal; 1 taza cocida = 158 g → 205,4 kcal
        assert!((m.ingredients[0].value("energy_kcal").unwrap() - 182.5).abs() < 1e-9);
        assert_eq!(m.ingredients[0].steps[0].origin, "user · dato de prueba");
        assert!((m.ingredients[1].value("energy_kcal").unwrap() - 205.4).abs() < 1e-9);
        assert!((find(&m.total, "energy_kcal").unwrap().value.unwrap() - 387.9).abs() < 1e-9);
    }
}
