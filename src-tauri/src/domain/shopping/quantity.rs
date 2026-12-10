//! Medida de compra de un uso (un ingrediente de una entrada del plan). Parte del resultado del motor
//! guardado en la versión (cantidad introducida, porción comestible, conversión de estado y sus
//! orígenes) y solo deshace pasos con factores conocidos. Todas las operaciones son lineales, así que
//! el factor de raciones se aplica al final.
use serde::{Deserialize, Serialize};

use super::ShoppingGroup;
use crate::domain::composition::{Basis, PreparationState};
use crate::domain::engine::food::CookingYield;
use crate::domain::engine::ingredient::IngredientResult;
use crate::domain::engine::quantity::{is_cooked, valid_yield, Conversion, MeasuredAs};

/// Datos del alimento que necesita la compra (los carga `db::shopping_repo`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FoodInfo {
    pub id: String,
    pub name: String,
    /// Concepto del catálogo (agrupa registros del mismo alimento en batch cooking).
    pub concept_id: Option<String>,
    pub concept_name: Option<String>,
    pub category: Option<String>,
    pub concept_category: Option<String>,
    /// Nombre del grupo según la fuente (p. ej. USDA «Poultry Products»).
    pub source_group: Option<String>,
    pub preparation_state: PreparationState,
    pub basis: Basis,
    pub edible_portion_pct: Option<f64>,
    pub yields: Vec<CookingYield>,
    pub group_override: Option<ShoppingGroup>,
    pub preferred_unit: Option<DisplayUnit>,
    pub prep_minutes: Option<u32>,
}

impl FoodInfo {
    /// Categoría efectiva (registro, si no, concepto).
    pub fn effective_category(&self) -> Option<&str> {
        self.category
            .as_deref()
            .or(self.concept_category.as_deref())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Measure {
    /// Peso en compra (con desperdicio), con el % comestible del registro.
    AsPurchased,
    /// Parte comestible sin cocinar: el registro no da % de desperdicio.
    RawEdible,
    /// Peso cocinado: falta el rendimiento para llevarlo a crudo.
    CookedEdible,
    /// Tal como se pesó en un estado sin conversión (p. ej. escurrido o peso neto de etiqueta).
    AsWeighed,
    Ml,
    /// Producto añadido a mano con unidad libre.
    Free,
}

impl Measure {
    pub fn code(self) -> &'static str {
        match self {
            Self::AsPurchased => "as_purchased",
            Self::RawEdible => "raw_edible",
            Self::CookedEdible => "cooked_edible",
            Self::AsWeighed => "as_weighed",
            Self::Ml => "ml",
            Self::Free => "free",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        [
            Self::AsPurchased,
            Self::RawEdible,
            Self::CookedEdible,
            Self::AsWeighed,
            Self::Ml,
            Self::Free,
        ]
        .into_iter()
        .find(|m| m.code() == s)
    }
    pub fn label_es(self) -> &'static str {
        match self {
            Self::AsPurchased => "peso en compra",
            Self::RawEdible => "parte comestible",
            Self::CookedEdible => "cocinado",
            Self::AsWeighed => "tal como se pesó",
            Self::Ml => "volumen",
            Self::Free => "unidad libre",
        }
    }
    /// Unidad base almacenada.
    pub fn base_unit(self) -> &'static str {
        match self {
            Self::Ml => "ml",
            Self::Free => "",
            _ => "g",
        }
    }
    /// Si la cantidad se puede descontar de la despensa (en g, o ml para volumen).
    pub fn pantry_comparable(self) -> bool {
        !matches!(self, Self::CookedEdible | Self::Free)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DisplayUnit {
    G,
    Kg,
    Ml,
    L,
}

impl DisplayUnit {
    pub fn code(self) -> &'static str {
        match self {
            Self::G => "g",
            Self::Kg => "kg",
            Self::Ml => "ml",
            Self::L => "l",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        [Self::G, Self::Kg, Self::Ml, Self::L]
            .into_iter()
            .find(|u| u.code() == s)
    }
}

/// Convierte una cantidad base (g o ml) a la unidad preferida si es compatible; si no, la base.
pub fn to_display(qty: f64, measure: Measure, pref: Option<DisplayUnit>) -> (f64, &'static str) {
    match (measure.base_unit(), pref) {
        ("g", Some(DisplayUnit::Kg)) => (qty / 1000.0, "kg"),
        ("ml", Some(DisplayUnit::L)) => (qty / 1000.0, "l"),
        (b, _) => (qty, b),
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PurchaseStep {
    pub note: String,
    pub origin: String,
}

/// De dónde sale un uso: entrada del plan, fecha, franja y comida.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UseOrigin {
    pub entry_id: i64,
    pub date: String,
    pub slot_name: String,
    pub meal_name: String,
    /// Raciones de la entrada / raciones de la versión.
    pub factor: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PurchaseUse {
    pub origin: UseOrigin,
    pub measure: Measure,
    pub qty: f64,
    pub steps: Vec<PurchaseStep>,
    pub warning: Option<String>,
}

/// Rendimiento (masa cocinada / cruda × 100) para un registro **cocinado** pesado cocinado: el del
/// usuario en esa cantidad o el publicado con el registro en el lado cocinado.
fn cooked_record_yield(food: &FoodInfo, ing: &IngredientResult) -> Option<(f64, String)> {
    if let Some(y) = ing.quantity.user_yield_pct.filter(|y| valid_yield(*y)) {
        return Some((y, "medido por el usuario".into()));
    }
    food.yields
        .iter()
        .find(|y| y.cooked_food_id.as_deref() == Some(food.id.as_str()) && valid_yield(y.yield_pct))
        .map(|y| (y.yield_pct, format!("{} · {}", y.source_id, y.source_ref)))
}

fn fmt(v: f64) -> String {
    let r = (v * 10.0).round() / 10.0;
    if r.fract() == 0.0 {
        format!("{r:.0}")
    } else {
        format!("{r:.1}")
    }
}

/// Medida de compra de un ingrediente con el factor de raciones aplicado.
pub fn purchase_use(food: &FoodInfo, ing: &IngredientResult, origin: UseOrigin) -> PurchaseUse {
    let f = origin.factor;
    let mut steps = Vec::new();
    let done = |measure, qty: f64, steps, warning| PurchaseUse {
        origin: origin.clone(),
        measure,
        qty: qty * f,
        steps,
        warning,
    };
    if food.basis == Basis::Per100ml {
        return done(Measure::Ml, ing.entered, steps, None);
    }
    if ing.quantity.measured_as == MeasuredAs::NetWithLiquid {
        steps.push(PurchaseStep {
            note: "Peso neto del envase con su líquido.".into(),
            origin: "etiqueta".into(),
        });
        return done(Measure::AsWeighed, ing.entered, steps, None);
    }
    let weighed = ing
        .quantity
        .weighed_state
        .filter(|s| *s != PreparationState::Unspecified)
        .unwrap_or(food.preparation_state);
    // 1. Gramos comestibles sin cocinar.
    let raw = match &ing.conversion {
        Conversion::RawRecordWeighedCooked {
            yield_pct, origin, ..
        } => {
            steps.push(PurchaseStep {
                note: format!(
                    "{} g cocinados con rendimiento {} % → {} g en crudo.",
                    fmt(ing.edible_as_weighed),
                    fmt(*yield_pct),
                    fmt(ing.record_amount)
                ),
                origin: origin.clone(),
            });
            ing.record_amount
        }
        Conversion::CookedRecordWeighedRaw { .. } => ing.edible_as_weighed,
        Conversion::None if is_cooked(weighed) => match cooked_record_yield(food, ing) {
            Some((y, o)) => {
                let v = ing.edible_as_weighed * 100.0 / y;
                steps.push(PurchaseStep {
                    note: format!(
                        "{} g cocinados con rendimiento {} % → {} g en crudo.",
                        fmt(ing.edible_as_weighed),
                        fmt(y),
                        fmt(v)
                    ),
                    origin: o,
                });
                v
            }
            None => {
                return done(
                    Measure::CookedEdible,
                    ing.edible_as_weighed,
                    steps,
                    Some(
                        "Cantidad en cocinado: no hay rendimiento de cocción para pasarla a crudo. Indica tu rendimiento medido en la comida o compra según tu experiencia."
                            .into(),
                    ),
                )
            }
        },
        Conversion::None if weighed == PreparationState::Drained => {
            return done(
                Measure::AsWeighed,
                ing.edible_as_weighed,
                steps,
                Some("Peso escurrido: el envase pesa más (mira el peso neto de la etiqueta).".into()),
            )
        }
        Conversion::None => ing.edible_as_weighed,
    };
    // 2. Peso en compra con el % comestible del registro.
    match food
        .edible_portion_pct
        .filter(|p| p.is_finite() && *p > 0.0 && *p <= 100.0)
    {
        Some(p) => {
            let v = raw * 100.0 / p;
            steps.push(PurchaseStep {
                note: format!("Porción comestible {} % → {} g en compra.", fmt(p), fmt(v)),
                origin: format!("registro {}", food.id),
            });
            done(Measure::AsPurchased, v, steps, None)
        }
        None => done(Measure::RawEdible, raw, steps, None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::shopping::fixtures::*;

    #[test]
    fn crudo_sin_desperdicio_queda_en_comestible() {
        let f = info("pollo", "Pollo");
        let u = purchase_use(&f, &ing_raw("pollo", 150.0), origin(1, 1.0));
        assert_eq!(u.measure, Measure::RawEdible);
        assert_eq!(u.qty, 150.0);
        assert!(u.warning.is_none());
    }

    #[test]
    fn porcion_comestible_lleva_a_peso_en_compra() {
        let mut f = info("pollo", "Pollo");
        f.edible_portion_pct = Some(80.0);
        let u = purchase_use(&f, &ing_raw("pollo", 80.0), origin(1, 1.0));
        assert_eq!(u.measure, Measure::AsPurchased);
        assert!((u.qty - 100.0).abs() < 1e-9);
        assert_eq!(u.steps.len(), 1);
    }

    #[test]
    fn pesado_cocinado_con_rendimiento_del_motor() {
        let f = info("arroz", "Arroz");
        // 200 g cocinados, rendimiento 250 % → 80 g crudos.
        let u = purchase_use(
            &f,
            &ing_cooked_from_raw("arroz", 200.0, 250.0),
            origin(1, 1.0),
        );
        assert_eq!(u.measure, Measure::RawEdible);
        assert!((u.qty - 80.0).abs() < 1e-9);
        assert!(u.steps[0].origin.contains("usda"));
    }

    #[test]
    fn registro_cocinado_sin_rendimiento_no_se_inventa() {
        let mut f = info("pollo-asado", "Pollo asado");
        f.preparation_state = PreparationState::Roasted;
        f.edible_portion_pct = Some(50.0);
        let u = purchase_use(&f, &ing_in_record_state(&f, 120.0), origin(1, 1.0));
        assert_eq!(u.measure, Measure::CookedEdible);
        assert_eq!(u.qty, 120.0);
        assert!(u.warning.is_some());
    }

    #[test]
    fn registro_cocinado_con_rendimiento_publicado() {
        let mut f = info("pollo-asado", "Pollo asado");
        f.preparation_state = PreparationState::Roasted;
        f.yields = vec![yield_(None, Some("pollo-asado"), 75.0)];
        let u = purchase_use(&f, &ing_in_record_state(&f, 150.0), origin(1, 1.0));
        assert_eq!(u.measure, Measure::RawEdible);
        assert!((u.qty - 200.0).abs() < 1e-9);
    }

    #[test]
    fn rendimiento_del_usuario_tiene_prioridad() {
        let mut f = info("pollo-asado", "Pollo asado");
        f.preparation_state = PreparationState::Roasted;
        f.yields = vec![yield_(None, Some("pollo-asado"), 75.0)];
        let mut i = ing_in_record_state(&f, 150.0);
        i.quantity.user_yield_pct = Some(60.0);
        let u = purchase_use(&f, &i, origin(1, 1.0));
        assert!((u.qty - 250.0).abs() < 1e-9);
        assert_eq!(u.steps[0].origin, "medido por el usuario");
    }

    #[test]
    fn factor_de_raciones() {
        let f = info("arroz", "Arroz");
        let u = purchase_use(&f, &ing_raw("arroz", 200.0), origin(1, 0.5));
        assert_eq!(u.qty, 100.0);
    }

    #[test]
    fn volumen_y_unidades_de_presentacion() {
        let mut f = info("leche", "Leche");
        f.basis = Basis::Per100ml;
        let u = purchase_use(&f, &ing_raw("leche", 250.0), origin(1, 2.0));
        assert_eq!((u.measure, u.qty), (Measure::Ml, 500.0));
        assert_eq!(
            to_display(1500.0, Measure::RawEdible, Some(DisplayUnit::Kg)),
            (1.5, "kg")
        );
        assert_eq!(
            to_display(500.0, Measure::Ml, Some(DisplayUnit::L)),
            (0.5, "l")
        );
        assert_eq!(
            to_display(500.0, Measure::Ml, Some(DisplayUnit::Kg)),
            (500.0, "ml")
        );
    }
}
