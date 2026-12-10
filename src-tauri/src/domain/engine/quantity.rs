//! Resolución de la cantidad introducida a gramos comestibles del estado del registro.
//! Una sola pasada: unidad → qué se pesó → estado en que se pesó. Cada paso queda en la traza.
use serde::{Deserialize, Serialize};

use super::food::CalcFood;
use crate::domain::composition::{Basis, PreparationState};
use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuantityUnit {
    G,
    Kg,
    Mg,
    /// Solo para registros con base por 100 ml.
    Ml,
    /// Nº de raciones definidas en el registro (`portion_label`).
    Portion,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MeasuredAs {
    /// Porción comestible (sin piel, hueso, etc.).
    #[default]
    Edible,
    /// Peso en compra, con desperdicio: se aplica el % comestible del registro.
    AsPurchased,
    /// Conserva pesada con su líquido: se aplica escurrido / neto de la etiqueta.
    NetWithLiquid,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuantityInput {
    pub amount: f64,
    pub unit: QuantityUnit,
    #[serde(default)]
    pub portion_label: Option<String>,
    #[serde(default)]
    pub measured_as: MeasuredAs,
    /// Peso neto declarado en la etiqueta (g), para `NetWithLiquid`.
    #[serde(default)]
    pub label_net_g: Option<f64>,
    /// Peso escurrido declarado en la etiqueta (g), para `NetWithLiquid`.
    #[serde(default)]
    pub label_drained_g: Option<f64>,
    /// Estado en que se pesó. `None` = el del registro.
    #[serde(default)]
    pub weighed_state: Option<PreparationState>,
    /// Rendimiento medido por el usuario (masa cocinada / masa cruda × 100). Tiene prioridad sobre
    /// el publicado.
    #[serde(default)]
    pub user_yield_pct: Option<f64>,
}

impl QuantityInput {
    pub fn grams(amount: f64) -> Self {
        QuantityInput {
            amount,
            unit: QuantityUnit::G,
            portion_label: None,
            measured_as: MeasuredAs::Edible,
            label_net_g: None,
            label_drained_g: None,
            weighed_state: None,
            user_yield_pct: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepKind {
    Unit,
    Portion,
    EdiblePortion,
    DrainedWeight,
    CookingYield,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    pub kind: StepKind,
    /// Multiplicador aplicado a la cantidad.
    pub factor: f64,
    /// Cantidad tras el paso (g o ml).
    pub amount_after: f64,
    /// Origen del factor: fuente + referencia, «etiqueta», «medido por el usuario» o el registro.
    pub origin: String,
    pub note: String,
}

/// Conversión de estado elegida una sola vez. No hay camino que aplique el rendimiento dos veces.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    tag = "kind"
)]
pub enum Conversion {
    None,
    /// Registro crudo, pesado cocinado en `cooked_state`: g_crudo = g_cocinado × 100 / rendimiento.
    /// Las retenciones de `cooked_state` se aplican después, por nutriente.
    RawRecordWeighedCooked {
        cooked_state: PreparationState,
        yield_pct: f64,
        origin: String,
    },
    /// Registro cocinado, pesado crudo: g_cocinado = g_crudo × rendimiento / 100. Sin retención.
    CookedRecordWeighedRaw {
        yield_pct: f64,
        origin: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Resolved {
    /// Cantidad tras la unidad (g o ml), antes de comestible/escurrido.
    pub entered: f64,
    /// Porción comestible en el estado en que se pesó (medida de la composición del plato).
    pub edible_as_weighed: f64,
    /// Gramos (o ml) del registro a los que se aplica `valor / 100`.
    pub record_amount: f64,
    pub conversion: Conversion,
    pub steps: Vec<Step>,
}

/// Tope de entrada: *criterio FOOD OS* para evitar desbordamientos (100 000 en la unidad elegida).
pub const MAX_AMOUNT: f64 = 100_000.0;
/// Rendimiento de cocción aceptado (%): *criterio FOOD OS* (1–1000 %).
pub const YIELD_RANGE: (f64, f64) = (1.0, 1000.0);

pub fn valid_yield(y: f64) -> bool {
    y.is_finite() && (YIELD_RANGE.0..=YIELD_RANGE.1).contains(&y)
}

pub fn is_cooked(s: PreparationState) -> bool {
    matches!(
        s,
        PreparationState::Cooked
            | PreparationState::Boiled
            | PreparationState::Grilled
            | PreparationState::Roasted
            | PreparationState::Fried
    )
}

fn positive_max(field: &str, v: f64, what: &str) -> AppResult<f64> {
    if v.is_finite() && v > 0.0 && v <= MAX_AMOUNT {
        Ok(v)
    } else {
        Err(AppError::validation(
            field,
            format!("{what} debe estar entre 0 y {MAX_AMOUNT} g."),
        ))
    }
}

pub fn resolve(food: &CalcFood, q: &QuantityInput, field: &str) -> AppResult<Resolved> {
    let f = |s: &str| format!("{field}.{s}");
    if !q.amount.is_finite() || q.amount < 0.0 || q.amount > MAX_AMOUNT {
        return Err(AppError::validation(
            f("amount"),
            format!("La cantidad debe estar entre 0 y {MAX_AMOUNT}."),
        ));
    }
    let mut steps = Vec::new();
    let record = format!("registro {}", food.id);

    // 1. Unidad → g (o ml).
    let entered = match (q.unit, food.basis) {
        (QuantityUnit::G, Basis::Per100g) => q.amount,
        (QuantityUnit::Kg, Basis::Per100g) | (QuantityUnit::Mg, Basis::Per100g) => {
            let factor = if q.unit == QuantityUnit::Kg {
                1000.0
            } else {
                0.001
            };
            let v = q.amount * factor;
            steps.push(Step {
                kind: StepKind::Unit,
                factor,
                amount_after: v,
                origin: "SI".into(),
                note: "Conversión de unidad a g.".into(),
            });
            v
        }
        (QuantityUnit::Ml, Basis::Per100ml) => q.amount,
        (QuantityUnit::Portion, _) => {
            let label = q.portion_label.as_deref().unwrap_or("").trim();
            let p = food
                .portions
                .iter()
                .find(|p| p.label == label && p.gram_weight.is_finite() && p.gram_weight > 0.0)
                .ok_or_else(|| {
                    AppError::validation(f("portionLabel"), "La ración no existe en el registro.")
                })?;
            // nº de raciones × gramaje de la ración completa, aunque la fuente la defina para una
            // cantidad distinta de 1 (p. ej. «100 milliliter» = 90,7 g en FDC 748608).
            let per = p.gram_weight;
            let v = q.amount * per;
            steps.push(Step {
                kind: StepKind::Portion,
                factor: per,
                amount_after: v,
                origin: record.clone(),
                note: format!("Ración «{}» = {} g.", p.label, per),
            });
            v
        }
        (QuantityUnit::Ml, Basis::Per100g) => {
            return Err(AppError::validation(
                f("unit"),
                "El registro está por 100 g y no hay densidad: introduce la cantidad en gramos.",
            ))
        }
        (_, Basis::Per100ml) => {
            return Err(AppError::validation(
                f("unit"),
                "El registro está por 100 ml y no hay densidad: introduce la cantidad en ml.",
            ))
        }
    };

    // 2. Qué se pesó.
    let edible = match q.measured_as {
        MeasuredAs::Edible => entered,
        MeasuredAs::AsPurchased => {
            let pct = food
                .edible_portion_pct
                .filter(|p| p.is_finite() && *p > 0.0 && *p <= 100.0)
                .ok_or_else(|| {
                    AppError::validation(
                        f("measuredAs"),
                        "El registro no tiene un % de porción comestible válido: pesa solo la parte comestible.",
                    )
                })?;
            let v = entered * pct / 100.0;
            steps.push(Step {
                kind: StepKind::EdiblePortion,
                factor: pct / 100.0,
                amount_after: v,
                origin: record.clone(),
                note: format!("Porción comestible {pct} %."),
            });
            v
        }
        MeasuredAs::NetWithLiquid => {
            if food.preparation_state != PreparationState::Drained {
                return Err(AppError::validation(
                    f("measuredAs"),
                    "El peso con líquido solo se usa con registros de producto escurrido.",
                ));
            }
            let net = positive_max(
                &f("labelNetG"),
                q.label_net_g.unwrap_or(f64::NAN),
                "El peso neto",
            )?;
            let drained = positive_max(
                &f("labelDrainedG"),
                q.label_drained_g.unwrap_or(f64::NAN),
                "El peso escurrido",
            )?;
            if drained > net {
                return Err(AppError::validation(
                    f("labelDrainedG"),
                    "El peso escurrido no puede superar el neto.",
                ));
            }
            let factor = drained / net;
            let v = entered * factor;
            steps.push(Step {
                kind: StepKind::DrainedWeight,
                factor,
                amount_after: v,
                origin: "etiqueta".into(),
                note: format!("Escurrido {drained} g / neto {net} g."),
            });
            v
        }
    };

    // 3. Estado en que se pesó.
    let weighed = q
        .weighed_state
        .filter(|s| *s != PreparationState::Unspecified)
        .unwrap_or(food.preparation_state);
    let rec = food.preparation_state;
    let conversion = if weighed == rec {
        Conversion::None
    } else if rec == PreparationState::Raw && is_cooked(weighed) {
        let (yield_pct, origin) = find_yield(food, q, Some(weighed), true, field)?;
        Conversion::RawRecordWeighedCooked {
            cooked_state: weighed,
            yield_pct,
            origin,
        }
    } else if is_cooked(rec) && weighed == PreparationState::Raw {
        let (yield_pct, origin) = find_yield(food, q, Some(rec), false, field)?;
        Conversion::CookedRecordWeighedRaw { yield_pct, origin }
    } else {
        return Err(AppError::validation(
            f("weighedState"),
            "No se puede convertir entre estos estados: elige un registro en el estado en que pesas el alimento.",
        ));
    };
    let record_amount = match &conversion {
        Conversion::None => edible,
        Conversion::RawRecordWeighedCooked {
            yield_pct, origin, ..
        } => {
            let factor = 100.0 / yield_pct;
            let v = edible * factor;
            steps.push(Step {
                kind: StepKind::CookingYield,
                factor,
                amount_after: v,
                origin: origin.clone(),
                note: format!("Rendimiento {yield_pct} %: equivalente en crudo."),
            });
            v
        }
        Conversion::CookedRecordWeighedRaw { yield_pct, origin } => {
            let factor = yield_pct / 100.0;
            let v = edible * factor;
            steps.push(Step {
                kind: StepKind::CookingYield,
                factor,
                amount_after: v,
                origin: origin.clone(),
                note: format!("Rendimiento {yield_pct} %: equivalente cocinado."),
            });
            v
        }
    };

    Ok(Resolved {
        entered,
        edible_as_weighed: edible,
        record_amount,
        conversion,
        steps,
    })
}

/// Rendimiento: el del usuario, o el publicado para este registro (como crudo o como cocinado) y método.
fn find_yield(
    food: &CalcFood,
    q: &QuantityInput,
    method: Option<PreparationState>,
    record_is_raw: bool,
    field: &str,
) -> AppResult<(f64, String)> {
    if let Some(y) = q.user_yield_pct {
        if !valid_yield(y) {
            return Err(AppError::validation(
                format!("{field}.userYieldPct"),
                format!(
                    "El rendimiento debe estar entre {} y {} %.",
                    YIELD_RANGE.0, YIELD_RANGE.1
                ),
            ));
        }
        return Ok((y, "medido por el usuario".into()));
    }
    food.yields
        .iter()
        .find(|y| {
            let side = if record_is_raw {
                y.raw_food_id.as_deref()
            } else {
                y.cooked_food_id.as_deref()
            };
            side == Some(food.id.as_str())
                && (y.method.is_none() || y.method == method)
                && valid_yield(y.yield_pct)
        })
        .map(|y| (y.yield_pct, format!("{} · {}", y.source_id, y.source_ref)))
        .ok_or_else(|| {
            AppError::validation(
                format!("{field}.weighedState"),
                "No hay rendimiento de cocción para este registro: usa un registro en el estado en que lo pesas o indica tu rendimiento medido.",
            )
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::engine::fixtures::*;
    use crate::domain::engine::food::CookingYield;

    #[test]
    fn kg_y_mg_a_gramos() {
        let r = resolve(
            &rice_raw(),
            &QuantityInput {
                unit: QuantityUnit::Kg,
                ..QuantityInput::grams(0.075)
            },
            "q",
        )
        .unwrap();
        assert!(close(r.record_amount, 75.0));
        let r = resolve(
            &rice_raw(),
            &QuantityInput {
                unit: QuantityUnit::Mg,
                ..QuantityInput::grams(75000.0)
            },
            "q",
        )
        .unwrap();
        assert!(close(r.record_amount, 75.0));
    }

    #[test]
    fn ml_sin_densidad_se_rechaza() {
        let q = QuantityInput {
            unit: QuantityUnit::Ml,
            ..QuantityInput::grams(100.0)
        };
        assert!(resolve(&olive_oil(), &q, "q").is_err());
    }

    #[test]
    fn racion_con_cantidad_distinta_de_uno() {
        let mut food = olive_oil();
        food.portions.push(crate::domain::composition::Portion {
            label: "100 milliliter".into(),
            amount: Some(100.0),
            unit: Some("milliliter".into()),
            gram_weight: 90.7,
        });
        let q = QuantityInput {
            unit: QuantityUnit::Portion,
            portion_label: Some("100 milliliter".into()),
            ..QuantityInput::grams(1.0)
        };
        let r = resolve(&food, &q, "q").unwrap();
        assert!(close(r.record_amount, 90.7), "{}", r.record_amount);
    }

    #[test]
    fn racion_del_registro() {
        let q = QuantityInput {
            unit: QuantityUnit::Portion,
            portion_label: Some("tablespoon".into()),
            ..QuantityInput::grams(2.0)
        };
        let r = resolve(&olive_oil(), &q, "q").unwrap();
        assert!(close(r.record_amount, 27.0));
        // 884 kcal/100 g × 27 g = 238,68 kcal
        let i = crate::domain::engine::ingredient::calculate_ingredient(
            &olive_oil(),
            &crate::domain::engine::ingredient::IngredientInput {
                food_id: olive_oil().id,
                quantity: q.clone(),
                role: None,
                allocation: vec![],
            },
            0,
        )
        .unwrap();
        assert!(close(i.value("energy_kcal").unwrap(), 238.68));
        let mut bad = q.clone();
        bad.portion_label = Some("cup".into());
        assert!(resolve(&olive_oil(), &bad, "q").is_err());
    }

    #[test]
    fn peso_en_compra_requiere_pct_comestible() {
        let q = QuantityInput {
            measured_as: MeasuredAs::AsPurchased,
            ..QuantityInput::grams(150.0)
        };
        assert!(resolve(&banana(), &q, "q").is_err());
        let mut b = banana();
        b.edible_portion_pct = Some(64.0); // dato de prueba
        let r = resolve(&b, &q, "q").unwrap();
        assert!(close(r.record_amount, 96.0));
        assert!(close(r.edible_as_weighed, 96.0));
    }

    #[test]
    fn conserva_con_liquido() {
        let q = QuantityInput {
            measured_as: MeasuredAs::NetWithLiquid,
            label_net_g: Some(400.0),
            label_drained_g: Some(240.0),
            ..QuantityInput::grams(400.0)
        };
        let r = resolve(&chickpeas_drained(), &q, "q").unwrap();
        assert!(close(r.record_amount, 240.0));
        // no aplicable a un registro que no es escurrido
        assert!(resolve(&rice_raw(), &q, "q").is_err());
    }

    #[test]
    fn crudo_pesado_cocido_con_rendimiento_del_usuario() {
        let q = QuantityInput {
            weighed_state: Some(PreparationState::Cooked),
            user_yield_pct: Some(300.0), // dato de prueba
            ..QuantityInput::grams(150.0)
        };
        let r = resolve(&rice_raw(), &q, "q").unwrap();
        assert!(close(r.record_amount, 50.0));
        assert!(close(r.edible_as_weighed, 150.0));
        assert_eq!(
            r.steps
                .iter()
                .filter(|s| s.kind == StepKind::CookingYield)
                .count(),
            1
        );
        assert_eq!(r.steps[0].origin, "medido por el usuario");
    }

    #[test]
    fn cocinado_pesado_cocinado_no_aplica_rendimiento() {
        let mut c = rice_cooked();
        c.yields.push(CookingYield {
            raw_food_id: Some(rice_raw().id),
            cooked_food_id: Some(c.id.clone()),
            method: None,
            yield_pct: 300.0, // dato de prueba
            source_id: "test".into(),
            source_ref: "prueba".into(),
        });
        let r = resolve(&c, &QuantityInput::grams(150.0), "q").unwrap();
        assert!(close(r.record_amount, 150.0));
        assert_eq!(r.conversion, Conversion::None);
        assert!(r.steps.is_empty());
        // pesado en crudo: rendimiento publicado una vez
        let q = QuantityInput {
            weighed_state: Some(PreparationState::Raw),
            ..QuantityInput::grams(50.0)
        };
        let r = resolve(&c, &q, "q").unwrap();
        assert!(close(r.record_amount, 150.0));
        assert_eq!(r.steps[0].origin, "test · prueba");
    }

    #[test]
    fn sin_rendimiento_o_transicion_no_soportada() {
        let q = QuantityInput {
            weighed_state: Some(PreparationState::Boiled),
            ..QuantityInput::grams(100.0)
        };
        assert!(resolve(&rice_raw(), &q, "q").is_err());
        let q = QuantityInput {
            weighed_state: Some(PreparationState::Dried),
            user_yield_pct: Some(50.0),
            ..QuantityInput::grams(100.0)
        };
        assert!(resolve(&rice_raw(), &q, "q").is_err());
    }

    #[test]
    fn conversion_en_json() {
        let c = Conversion::CookedRecordWeighedRaw {
            yield_pct: 300.0,
            origin: "x".into(),
        };
        assert_eq!(
            serde_json::to_value(&c).unwrap(),
            serde_json::json!({"kind": "cooked_record_weighed_raw", "yieldPct": 300.0, "origin": "x"})
        );
    }

    #[test]
    fn cantidades_no_validas() {
        assert!(resolve(&rice_raw(), &QuantityInput::grams(-1.0), "q").is_err());
        assert!(resolve(&rice_raw(), &QuantityInput::grams(f64::NAN), "q").is_err());
        assert!(resolve(&rice_raw(), &QuantityInput::grams(1e308), "q").is_err());
        let q = QuantityInput {
            weighed_state: Some(PreparationState::Cooked),
            user_yield_pct: Some(0.0),
            ..QuantityInput::grams(100.0)
        };
        assert!(resolve(&rice_raw(), &q, "q").is_err());
        // rendimiento publicado no válido: se ignora → sin rendimiento → error
        let mut r = rice_raw();
        r.yields.push(CookingYield {
            raw_food_id: Some(r.id.clone()),
            cooked_food_id: None,
            method: None,
            yield_pct: 0.0,
            source_id: "test".into(),
            source_ref: "prueba".into(),
        });
        let q = QuantityInput {
            weighed_state: Some(PreparationState::Cooked),
            ..QuantityInput::grams(100.0)
        };
        assert!(resolve(&r, &q, "q").is_err());
    }
}
