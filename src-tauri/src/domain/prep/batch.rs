//! Batch cooking: qué ingredientes de las comidas elegidas se pueden cocinar juntos, cuánto y en qué
//! orden. Las cantidades salen del resultado del motor guardado en la versión.
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::domain::composition::PreparationState;
use crate::domain::engine::ingredient::IngredientResult;
use crate::domain::engine::quantity::{is_cooked, Conversion};
use crate::domain::shopping::{FoodInfo, UseOrigin};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrepMethod {
    Boiled,
    Roasted,
    Grilled,
    Fried,
    Cooked,
    /// Salsas y aliños: se preparan juntos.
    Sauce,
    /// Se cocina, pero la comida no indica cómo (pesado en crudo).
    Unspecified,
}

impl PrepMethod {
    pub fn code(self) -> &'static str {
        match self {
            Self::Boiled => "boiled",
            Self::Roasted => "roasted",
            Self::Grilled => "grilled",
            Self::Fried => "fried",
            Self::Cooked => "cooked",
            Self::Sauce => "sauce",
            Self::Unspecified => "unspecified",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        [
            Self::Boiled,
            Self::Roasted,
            Self::Grilled,
            Self::Fried,
            Self::Cooked,
            Self::Sauce,
            Self::Unspecified,
        ]
        .into_iter()
        .find(|m| m.code() == s)
    }
    fn from_state(s: PreparationState) -> Option<Self> {
        Some(match s {
            PreparationState::Boiled => Self::Boiled,
            PreparationState::Roasted => Self::Roasted,
            PreparationState::Grilled => Self::Grilled,
            PreparationState::Fried => Self::Fried,
            PreparationState::Cooked => Self::Cooked,
            _ => return None,
        })
    }
}

/// Categorías que normalmente se cocinan antes de comer aunque la comida se haya pesado en crudo
/// (*criterio FOOD OS*). Verdura y fruta crudas no: pueden ser ensalada.
const COOKED_BEFORE_EATING: [&str; 5] = [
    "cereals_grains",
    "potatoes_tubers",
    "legumes",
    "meat_poultry",
    "fish_seafood",
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchUse {
    pub origin: UseOrigin,
    pub cooked_g: Option<f64>,
    pub raw_g: Option<f64>,
}

/// Si el ingrediente se cocina, su método y cantidades (con el factor de raciones aplicado).
pub fn batch_use(
    food: &FoodInfo,
    ing: &IngredientResult,
    origin: UseOrigin,
) -> Option<(PrepMethod, BatchUse)> {
    let f = origin.factor;
    let weighed = ing
        .quantity
        .weighed_state
        .filter(|s| *s != PreparationState::Unspecified)
        .unwrap_or(food.preparation_state);
    let cat = food.effective_category();
    let (method, cooked, raw) = match &ing.conversion {
        Conversion::RawRecordWeighedCooked { cooked_state, .. } => (
            PrepMethod::from_state(*cooked_state)?,
            Some(ing.edible_as_weighed),
            Some(ing.record_amount),
        ),
        Conversion::CookedRecordWeighedRaw { .. } => (
            PrepMethod::from_state(food.preparation_state)?,
            Some(ing.record_amount),
            Some(ing.edible_as_weighed),
        ),
        Conversion::None if is_cooked(weighed) => {
            let raw = ing
                .quantity
                .user_yield_pct
                .or_else(|| {
                    food.yields
                        .iter()
                        .find(|y| y.cooked_food_id.as_deref() == Some(food.id.as_str()))
                        .map(|y| y.yield_pct)
                })
                .filter(|y| crate::domain::engine::quantity::valid_yield(*y))
                .map(|y| ing.edible_as_weighed * 100.0 / y);
            (
                PrepMethod::from_state(weighed)?,
                Some(ing.edible_as_weighed),
                raw,
            )
        }
        Conversion::None if cat == Some("sauces_condiments") => {
            (PrepMethod::Sauce, Some(ing.edible_as_weighed), None)
        }
        Conversion::None
            if matches!(
                weighed,
                PreparationState::Raw | PreparationState::Dried | PreparationState::Unspecified
            ) && cat.is_some_and(|c| COOKED_BEFORE_EATING.contains(&c)) =>
        {
            (PrepMethod::Unspecified, None, Some(ing.edible_as_weighed))
        }
        Conversion::None => return None,
    };
    Some((
        method,
        BatchUse {
            origin,
            cooked_g: cooked.map(|v| v * f),
            raw_g: raw.map(|v| v * f),
        },
    ))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchTask {
    /// Concepto del catálogo si existe; si no, el registro.
    pub key: String,
    pub food_id: String,
    pub label: String,
    pub category: Option<String>,
    pub method: PrepMethod,
    /// Suma de gramos cocinados; `None` si ningún uso la da.
    pub cooked_g: Option<f64>,
    /// Equivalente en crudo; `raw_partial` si algún uso no lo tiene.
    pub raw_g: Option<f64>,
    pub raw_partial: bool,
    pub cooked_partial: bool,
    pub minutes: Option<u32>,
    pub uses: Vec<BatchUse>,
    pub guidance_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MethodGroup {
    pub method: PrepMethod,
    pub tasks: Vec<BatchTask>,
    /// Suma de minutos de las tareas con dato.
    pub minutes: u32,
    /// Tareas sin minutos (no cuentan como 0).
    pub without_minutes: usize,
}

/// Agrupa por (concepto o alimento, método). Orden: método, minutos (desc., sin dato al final),
/// nombre.
pub fn plan_batches(items: Vec<(&FoodInfo, PrepMethod, BatchUse)>) -> Vec<MethodGroup> {
    let mut map: BTreeMap<(String, PrepMethod), BatchTask> = BTreeMap::new();
    for (food, method, u) in items {
        let key = food.concept_id.clone().unwrap_or_else(|| food.id.clone());
        let t = map
            .entry((key.clone(), method))
            .or_insert_with(|| BatchTask {
                key,
                food_id: food.id.clone(),
                label: food
                    .concept_name
                    .clone()
                    .unwrap_or_else(|| food.name.clone()),
                category: food.effective_category().map(Into::into),
                method,
                cooked_g: None,
                raw_g: None,
                raw_partial: false,
                cooked_partial: false,
                minutes: food.prep_minutes,
                uses: vec![],
                guidance_id: None,
            });
        if t.minutes.is_none() {
            t.minutes = food.prep_minutes;
        }
        t.uses.push(u);
    }
    let mut groups: BTreeMap<PrepMethod, MethodGroup> = BTreeMap::new();
    for (_, mut t) in map {
        let sum = |f: fn(&BatchUse) -> Option<f64>| {
            let known: Vec<f64> = t.uses.iter().filter_map(f).collect();
            let partial = !known.is_empty() && known.len() < t.uses.len();
            ((!known.is_empty()).then(|| known.iter().sum()), partial)
        };
        (t.cooked_g, t.cooked_partial) = sum(|u| u.cooked_g);
        (t.raw_g, t.raw_partial) = sum(|u| u.raw_g);
        t.guidance_id =
            super::safety::guidance_for(t.category.as_deref(), t.method).map(|g| g.id.clone());
        let g = groups.entry(t.method).or_insert_with(|| MethodGroup {
            method: t.method,
            tasks: vec![],
            minutes: 0,
            without_minutes: 0,
        });
        match t.minutes {
            Some(m) => g.minutes += m,
            None => g.without_minutes += 1,
        }
        g.tasks.push(t);
    }
    let mut out: Vec<MethodGroup> = groups.into_values().collect();
    for g in &mut out {
        g.tasks.sort_by(|a, b| {
            let ka = (
                a.minutes.is_none(),
                std::cmp::Reverse(a.minutes),
                a.label.to_lowercase(),
            );
            let kb = (
                b.minutes.is_none(),
                std::cmp::Reverse(b.minutes),
                b.label.to_lowercase(),
            );
            ka.cmp(&kb)
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::shopping::fixtures::*;

    #[test]
    fn arroz_en_tres_comidas() {
        let mut arroz = info("arroz", "Arroz");
        arroz.category = Some("cereals_grains".into());
        arroz.prep_minutes = Some(20);
        let items: Vec<_> = [(1, 150.0), (2, 200.0), (3, 150.0)]
            .into_iter()
            .map(|(e, g)| {
                let (m, u) = batch_use(
                    &arroz,
                    &ing_cooked_from_raw("arroz", g, 250.0),
                    origin(e, 1.0),
                )
                .unwrap();
                (&arroz, m, u)
            })
            .collect();
        let groups = plan_batches(items);
        assert_eq!(groups.len(), 1);
        let t = &groups[0].tasks[0];
        assert_eq!(t.method, PrepMethod::Boiled);
        assert!((t.cooked_g.unwrap() - 500.0).abs() < 1e-9);
        assert!((t.raw_g.unwrap() - 200.0).abs() < 1e-9);
        assert_eq!(t.uses.len(), 3);
        assert_eq!(groups[0].minutes, 20);
        assert_eq!(t.guidance_id.as_deref(), Some("cooked-rice-starch"));
    }

    #[test]
    fn verdura_cruda_no_es_tarea_y_pollo_crudo_si() {
        let mut lechuga = info("lechuga", "Lechuga");
        lechuga.category = Some("vegetables".into());
        assert!(batch_use(&lechuga, &ing_raw("lechuga", 80.0), origin(1, 1.0)).is_none());
        let mut pollo = info("pollo", "Pollo");
        pollo.category = Some("meat_poultry".into());
        let (m, u) = batch_use(&pollo, &ing_raw("pollo", 150.0), origin(1, 2.0)).unwrap();
        assert_eq!(m, PrepMethod::Unspecified);
        assert_eq!((u.cooked_g, u.raw_g), (None, Some(300.0)));
    }

    #[test]
    fn sin_minutos_no_cuenta_como_cero() {
        let mut a = info("a", "Lentejas");
        a.category = Some("legumes".into());
        let mut b = info("b", "Garbanzos");
        b.category = Some("legumes".into());
        b.prep_minutes = Some(40);
        let (ma, ua) = batch_use(&a, &ing_raw("a", 70.0), origin(1, 1.0)).unwrap();
        let (mb, ub) = batch_use(&b, &ing_raw("b", 70.0), origin(2, 1.0)).unwrap();
        let g = plan_batches(vec![(&a, ma, ua), (&b, mb, ub)]);
        assert_eq!(g[0].minutes, 40);
        assert_eq!(g[0].without_minutes, 1);
        assert_eq!(g[0].tasks[0].label, "Garbanzos");
        assert_eq!(g[0].tasks[1].minutes, None);
    }

    #[test]
    fn concepto_agrupa_registros_y_marca_parcial() {
        let mut a = info("pollo-crudo", "Pollo crudo");
        a.concept_id = Some("chicken".into());
        a.concept_name = Some("Pollo".into());
        a.category = Some("meat_poultry".into());
        let mut b = a.clone();
        b.id = "pollo-asado".into();
        b.preparation_state = PreparationState::Grilled;
        let mut i1 = ing_raw("pollo-crudo", 100.0);
        i1.quantity.weighed_state = Some(PreparationState::Grilled);
        let (m1, u1) = batch_use(&a, &i1, origin(1, 1.0)).unwrap(); // a la plancha sin rendimiento
        let (m2, u2) = batch_use(&b, &ing_in_record_state(&b, 120.0), origin(2, 1.0)).unwrap();
        assert_eq!((m1, m2), (PrepMethod::Grilled, PrepMethod::Grilled));
        let g = plan_batches(vec![(&a, m1, u1), (&b, m2, u2)]);
        let t = &g[0].tasks[0];
        assert_eq!(t.label, "Pollo");
        assert_eq!(t.uses.len(), 2);
        assert!((t.cooked_g.unwrap() - 220.0).abs() < 1e-9);
        assert_eq!(t.raw_g, None);
    }
}
