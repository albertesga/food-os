//! Cálculo por ingrediente: cantidad = valor por 100 × cantidad del registro / 100 (× retención).
use serde::{Deserialize, Serialize};

use super::food::{CalcFood, CulinaryRole, FoodRef};
use super::quantity::{resolve, Conversion, QuantityInput, Step};
use super::totals::{Amount, AmountStatus};
use crate::domain::composition::nutrients::NUTRIENTS;
use crate::domain::composition::ValueStatus;
use crate::error::{AppError, AppResult};

/// Reparto explícito de un ingrediente entre roles (composición del plato).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoleShare {
    pub role: CulinaryRole,
    pub pct: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IngredientInput {
    pub food_id: String,
    pub quantity: QuantityInput,
    /// Rol elegido por el usuario; si falta, el del registro.
    #[serde(default)]
    pub role: Option<CulinaryRole>,
    /// Pesos de reparto (suman 100 %). Si hay, sustituyen al rol.
    #[serde(default)]
    pub allocation: Vec<RoleShare>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IngredientResult {
    pub position: usize,
    pub food: FoodRef,
    pub quantity: QuantityInput,
    /// Cantidad tras la unidad (g o ml).
    pub entered: f64,
    /// Porción comestible tal como se pesó (g o ml).
    pub edible_as_weighed: f64,
    /// Cantidad del registro usada en `valor / 100`.
    pub record_amount: f64,
    pub conversion: Conversion,
    pub steps: Vec<Step>,
    pub role: Option<CulinaryRole>,
    pub allocation: Vec<RoleShare>,
    /// Un elemento por nutriente definido, en el orden de `NUTRIENTS`.
    pub nutrients: Vec<Amount>,
    pub warnings: Vec<String>,
}

impl IngredientResult {
    pub fn amount(&self, code: &str) -> Option<&Amount> {
        self.nutrients.iter().find(|a| a.code == code)
    }
    pub fn value(&self, code: &str) -> Option<f64> {
        self.amount(code)
            .filter(|a| a.status == AmountStatus::Known)
            .and_then(|a| a.value)
    }
}

fn validate_allocation(a: &[RoleShare], field: &str) -> AppResult<()> {
    if a.is_empty() {
        return Ok(());
    }
    let mut sum = 0.0;
    for (i, s) in a.iter().enumerate() {
        if !s.pct.is_finite() || !(0.0..=100.0).contains(&s.pct) {
            return Err(AppError::validation(
                format!("{field}.allocation.{i}.pct"),
                "Cada peso de reparto debe estar entre 0 y 100 %.",
            ));
        }
        if a[..i].iter().any(|o| o.role == s.role) {
            return Err(AppError::validation(
                format!("{field}.allocation"),
                "Hay roles repetidos en el reparto.",
            ));
        }
        sum += s.pct;
    }
    if (sum - 100.0).abs() > 1e-6 {
        return Err(AppError::validation(
            format!("{field}.allocation"),
            format!("Los pesos de reparto suman {sum} %; deben sumar 100 %."),
        ));
    }
    Ok(())
}

pub fn calculate_ingredient(
    food: &CalcFood,
    input: &IngredientInput,
    position: usize,
) -> AppResult<IngredientResult> {
    let field = format!("ingredients.{position}");
    if input.food_id != food.id {
        return Err(AppError::validation(
            format!("{field}.foodId"),
            "El registro no corresponde al ingrediente.",
        ));
    }
    validate_allocation(&input.allocation, &field)?;
    let r = resolve(food, &input.quantity, &format!("{field}.quantity"))?;
    let cooked_from_raw = match &r.conversion {
        Conversion::RawRecordWeighedCooked { cooked_state, .. } => Some(*cooked_state),
        _ => None,
    };
    let unit_scale = r.record_amount / 100.0;
    let mut warnings = Vec::new();
    let mut without_retention = 0;

    let nutrients: Vec<Amount> = NUTRIENTS
        .iter()
        .map(|d| {
            let nv = food.nutrient(d.code);
            let (status, base) = match nv {
                Some(n) if n.status.needs_value() && n.value.is_some() => {
                    (AmountStatus::Known, n.value)
                }
                Some(n) if matches!(n.status, ValueStatus::Trace | ValueStatus::BelowDetection) => {
                    (AmountStatus::Trace, None)
                }
                _ => (AmountStatus::Missing, None),
            };
            let mut a = Amount {
                code: d.code.into(),
                unit: d.unit.as_str().into(),
                value: base.map(|v| v * unit_scale),
                status,
                retention_pct: None,
                retention_origin: None,
                retention_missing: false,
            };
            if let (Some(state), AmountStatus::Known) = (cooked_from_raw, status) {
                match food.retention.iter().find(|f| {
                    f.preparation_state == state
                        && f.nutrient_code == d.code
                        && f.retention_pct.is_finite()
                        && (0.0..=100.0).contains(&f.retention_pct)
                }) {
                    Some(f) => {
                        a.value = a.value.map(|v| v * f.retention_pct / 100.0);
                        a.retention_pct = Some(f.retention_pct);
                        a.retention_origin = Some(format!("{} · {}", f.source_id, f.source_ref));
                    }
                    None => {
                        a.retention_missing = true;
                        without_retention += 1;
                    }
                }
            }
            a
        })
        .collect();

    if without_retention > 0 {
        warnings.push(format!(
            "Calculado desde el registro crudo: {without_retention} nutrientes sin factor de retención (se usa el valor del crudo)."
        ));
    }
    let role = if input.allocation.is_empty() {
        input.role.or(food.culinary_role)
    } else {
        None
    };
    Ok(IngredientResult {
        position,
        food: food.food_ref(),
        quantity: input.quantity.clone(),
        entered: r.entered,
        edible_as_weighed: r.edible_as_weighed,
        record_amount: r.record_amount,
        conversion: r.conversion,
        steps: r.steps,
        role,
        allocation: input.allocation.clone(),
        nutrients,
        warnings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::composition::{NutrientValue, PreparationState};
    use crate::domain::engine::fixtures::*;
    use crate::domain::engine::food::RetentionFactor;

    fn input(food: &CalcFood, q: QuantityInput) -> IngredientInput {
        IngredientInput {
            food_id: food.id.clone(),
            quantity: q,
            role: None,
            allocation: vec![],
        }
    }

    #[test]
    fn arroz_crudo_75_g() {
        // 365 × 75 / 100 = 273,75 kcal; 7,13 × 0,75 = 5,3475 g; 80 × 0,75 = 60 g
        let f = rice_raw();
        let r = calculate_ingredient(&f, &input(&f, QuantityInput::grams(75.0)), 0).unwrap();
        assert!(close(r.value("energy_kcal").unwrap(), 273.75));
        assert!(close(r.value("protein").unwrap(), 5.3475));
        assert!(close(r.value("carbohydrate_total").unwrap(), 60.0));
        assert!(close(r.value("iron").unwrap(), 4.31 * 0.75));
        assert_eq!(r.food.source_food_id.as_deref(), Some("168877"));
        assert_eq!(r.nutrients.len(), NUTRIENTS.len());
    }

    #[test]
    fn la_cantidad_escala_linealmente() {
        let f = rice_raw();
        let a = calculate_ingredient(&f, &input(&f, QuantityInput::grams(75.0)), 0).unwrap();
        let b = calculate_ingredient(&f, &input(&f, QuantityInput::grams(150.0)), 0).unwrap();
        assert!(close(b.value("energy_kcal").unwrap(), 547.5));
        for (x, y) in a.nutrients.iter().zip(&b.nutrients) {
            match (x.value, y.value) {
                (Some(x), Some(y)) => assert!(close(y, 2.0 * x)),
                (None, None) => {}
                _ => panic!("estado distinto"),
            }
        }
    }

    #[test]
    fn ausente_y_traza() {
        let mut f = rice_cooked();
        f.nutrients.push(NutrientValue {
            code: "iodine".into(),
            value: None,
            status: ValueStatus::Trace,
            derivation: None,
        });
        let r = calculate_ingredient(&f, &input(&f, QuantityInput::grams(100.0)), 0).unwrap();
        let na = r.amount("sodium").unwrap();
        assert_eq!((na.value, na.status), (None, AmountStatus::Missing));
        assert_eq!(r.amount("iodine").unwrap().status, AmountStatus::Trace);
    }

    #[test]
    fn conserva_garbanzos() {
        // 400 g con líquido × 240/400 = 240 g; 139 × 2,4 = 333,6 kcal; 246 × 2,4 = 590,4 mg Na
        let f = chickpeas_drained();
        let q = QuantityInput {
            measured_as: super::super::quantity::MeasuredAs::NetWithLiquid,
            label_net_g: Some(400.0),
            label_drained_g: Some(240.0),
            ..QuantityInput::grams(400.0)
        };
        let r = calculate_ingredient(&f, &input(&f, q), 0).unwrap();
        assert!(close(r.value("energy_kcal").unwrap(), 333.6));
        assert!(close(r.value("sodium").unwrap(), 590.4));
    }

    #[test]
    fn platano_en_compra() {
        // dato de prueba: 64 % comestible → 96 g; 89 × 0,96 = 85,44 kcal
        let mut f = banana();
        f.edible_portion_pct = Some(64.0);
        let q = QuantityInput {
            measured_as: super::super::quantity::MeasuredAs::AsPurchased,
            ..QuantityInput::grams(150.0)
        };
        let r = calculate_ingredient(&f, &input(&f, q), 0).unwrap();
        assert!(close(r.value("energy_kcal").unwrap(), 85.44));
    }

    #[test]
    fn crudo_frente_a_cocido() {
        // Registro crudo pesado cocido, rendimiento de prueba 300 % → 50 g crudo → 182,5 kcal.
        let raw = rice_raw();
        let q = QuantityInput {
            weighed_state: Some(PreparationState::Cooked),
            user_yield_pct: Some(300.0),
            ..QuantityInput::grams(150.0)
        };
        let a = calculate_ingredient(&raw, &input(&raw, q), 0).unwrap();
        assert!(close(a.value("energy_kcal").unwrap(), 182.5));
        assert!(!a.warnings.is_empty()); // sin retenciones
        assert!(a.amount("energy_kcal").unwrap().retention_missing);
        // Registro cocido 150 g → 195 kcal, sin rendimiento ni retención.
        let c = rice_cooked();
        let b = calculate_ingredient(&c, &input(&c, QuantityInput::grams(150.0)), 0).unwrap();
        assert!(close(b.value("energy_kcal").unwrap(), 195.0));
        assert!(b.warnings.is_empty());
    }

    #[test]
    fn retencion_solo_desde_crudo() {
        // Datos de prueba: rendimiento 100 %, retención de vitamina C 50 % al hervir.
        let mut raw = broccoli_raw();
        raw.retention.push(RetentionFactor {
            preparation_state: PreparationState::Boiled,
            nutrient_code: "vitamin_c".into(),
            retention_pct: 50.0,
            source_id: "test".into(),
            source_ref: "dato de prueba".into(),
        });
        let q = QuantityInput {
            weighed_state: Some(PreparationState::Boiled),
            user_yield_pct: Some(100.0),
            ..QuantityInput::grams(100.0)
        };
        let r = calculate_ingredient(&raw, &input(&raw, q), 0).unwrap();
        assert!(close(r.value("vitamin_c").unwrap(), 44.6));
        assert_eq!(r.amount("vitamin_c").unwrap().retention_pct, Some(50.0));
        // El registro hervido ya incluye la retención: no se aplica.
        let mut boiled = broccoli_boiled();
        boiled.retention = raw.retention.clone();
        let r =
            calculate_ingredient(&boiled, &input(&boiled, QuantityInput::grams(100.0)), 0).unwrap();
        assert!(close(r.value("vitamin_c").unwrap(), 64.9));
        assert_eq!(r.amount("vitamin_c").unwrap().retention_pct, None);
    }

    #[test]
    fn reparto_debe_sumar_100() {
        let f = chickpeas_drained();
        let mut i = input(&f, QuantityInput::grams(100.0));
        i.allocation = vec![
            RoleShare {
                role: CulinaryRole::LegumeMixed,
                pct: 60.0,
            },
            RoleShare {
                role: CulinaryRole::Protein,
                pct: 30.0,
            },
        ];
        assert!(calculate_ingredient(&f, &i, 0).is_err());
        i.allocation[1].pct = 40.0;
        let r = calculate_ingredient(&f, &i, 0).unwrap();
        assert_eq!(r.role, None);
    }
}
