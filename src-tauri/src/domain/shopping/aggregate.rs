//! Agregación por (alimento, medida) y descuento de la despensa.
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{group_for, FoodInfo, Measure, PurchaseUse, ShoppingGroup};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShoppingLine {
    pub food_id: String,
    pub label: String,
    pub group: ShoppingGroup,
    pub measure: Measure,
    /// Cantidad total en la unidad base de la medida (g o ml).
    pub qty: f64,
    pub uses: Vec<PurchaseUse>,
    pub warnings: Vec<String>,
}

/// Suma usos por alimento y medida. Medidas distintas del mismo alimento quedan en líneas aparte
/// (nunca se suman). Orden: grupo, nombre, medida.
pub fn aggregate(uses: Vec<(&FoodInfo, PurchaseUse)>) -> Vec<ShoppingLine> {
    let mut map: BTreeMap<(String, Measure), ShoppingLine> = BTreeMap::new();
    for (food, u) in uses {
        let line = map
            .entry((food.id.clone(), u.measure))
            .or_insert_with(|| ShoppingLine {
                food_id: food.id.clone(),
                label: food.name.clone(),
                group: group_for(food),
                measure: u.measure,
                qty: 0.0,
                uses: vec![],
                warnings: vec![],
            });
        line.qty += u.qty;
        if let Some(w) = &u.warning {
            if !line.warnings.contains(w) {
                line.warnings.push(w.clone());
            }
        }
        line.uses.push(u);
    }
    let mut out: Vec<ShoppingLine> = map.into_values().collect();
    out.sort_by(|a, b| {
        (a.group, a.label.to_lowercase(), a.measure).cmp(&(
            b.group,
            b.label.to_lowercase(),
            b.measure,
        ))
    });
    out
}

/// Stock de la despensa para un alimento.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind", content = "qty")]
pub enum PantryStock {
    None,
    /// En la despensa sin cantidad: no se descuenta solo.
    Unknown,
    Quantity(f64),
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Remaining {
    /// Cantidad que cuenta (fijada por el usuario o calculada).
    pub needed: Option<f64>,
    /// Descontado de la despensa.
    pub from_pantry: f64,
    pub to_buy: Option<f64>,
    /// La despensa tiene el alimento pero no se pudo descontar (sin cantidad o medida no comparable).
    pub pantry_not_applied: bool,
}

/// por comprar = max(0, necesaria − despensa − comprada). La despensa solo se descuenta si la medida
/// es comparable (no en cocinado).
pub fn remaining(
    needed: Option<f64>,
    measure: Measure,
    pantry: PantryStock,
    purchased: Option<f64>,
) -> Remaining {
    let (from_pantry, not_applied) = match pantry {
        PantryStock::None => (0.0, false),
        PantryStock::Unknown => (0.0, true),
        PantryStock::Quantity(q) if measure.pantry_comparable() => (q.max(0.0), false),
        PantryStock::Quantity(_) => (0.0, true),
    };
    let to_buy = needed.map(|n| {
        let from = from_pantry.min(n);
        (n - from - purchased.unwrap_or(0.0)).max(0.0)
    });
    Remaining {
        needed,
        from_pantry: needed.map(|n| from_pantry.min(n)).unwrap_or(0.0),
        to_buy,
        pantry_not_applied: not_applied,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::shopping::fixtures::*;
    use crate::domain::shopping::purchase_use;

    #[test]
    fn pollo_lunes_martes_viernes() {
        let mut pollo = info("pollo", "Pollo");
        pollo.category = Some("meat_poultry".into());
        let arroz = info("arroz", "Arroz");
        let uses = vec![
            (
                &pollo,
                purchase_use(&pollo, &ing_raw("pollo", 150.0), origin(1, 1.0)),
            ),
            (
                &pollo,
                purchase_use(&pollo, &ing_raw("pollo", 180.0), origin(2, 1.0)),
            ),
            (
                &pollo,
                purchase_use(&pollo, &ing_raw("pollo", 120.0), origin(3, 1.0)),
            ),
            (
                &arroz,
                purchase_use(
                    &arroz,
                    &ing_cooked_from_raw("arroz", 200.0, 250.0),
                    origin(1, 1.0),
                ),
            ),
        ];
        let lines = aggregate(uses);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].label, "Pollo");
        assert_eq!(lines[0].group, ShoppingGroup::MeatPoultry);
        assert!((lines[0].qty - 450.0).abs() < 1e-9);
        assert_eq!(lines[0].uses.len(), 3);
        assert_eq!(lines[1].group, ShoppingGroup::Other);
    }

    #[test]
    fn medidas_distintas_no_se_suman() {
        let mut f = info("pollo-asado", "Pollo asado");
        f.preparation_state = crate::domain::composition::PreparationState::Roasted;
        let mut raw = ing_in_record_state(&f, 100.0);
        raw.quantity.weighed_state = Some(crate::domain::composition::PreparationState::Raw);
        raw.conversion = crate::domain::engine::quantity::Conversion::CookedRecordWeighedRaw {
            yield_pct: 75.0,
            origin: "x".into(),
        };
        let lines = aggregate(vec![
            (
                &f,
                purchase_use(&f, &ing_in_record_state(&f, 150.0), origin(1, 1.0)),
            ),
            (&f, purchase_use(&f, &raw, origin(2, 1.0))),
        ]);
        assert_eq!(lines.len(), 2);
        assert_ne!(lines[0].measure, lines[1].measure);
        assert_eq!(lines.iter().filter(|l| !l.warnings.is_empty()).count(), 1);
    }

    #[test]
    fn despensa_descuenta_y_no_baja_de_cero() {
        let r = remaining(
            Some(450.0),
            Measure::RawEdible,
            PantryStock::Quantity(200.0),
            None,
        );
        assert_eq!(r.to_buy, Some(250.0));
        assert_eq!(r.from_pantry, 200.0);
        let r = remaining(
            Some(450.0),
            Measure::RawEdible,
            PantryStock::Quantity(200.0),
            Some(300.0),
        );
        assert_eq!(r.to_buy, Some(0.0));
        let r = remaining(
            Some(100.0),
            Measure::RawEdible,
            PantryStock::Quantity(500.0),
            None,
        );
        assert_eq!((r.to_buy, r.from_pantry), (Some(0.0), 100.0));
    }

    #[test]
    fn despensa_sin_cantidad_o_cocinado_no_se_descuenta_sola() {
        let r = remaining(Some(450.0), Measure::RawEdible, PantryStock::Unknown, None);
        assert_eq!(r.to_buy, Some(450.0));
        assert!(r.pantry_not_applied);
        let r = remaining(
            Some(450.0),
            Measure::CookedEdible,
            PantryStock::Quantity(500.0),
            None,
        );
        assert_eq!(r.to_buy, Some(450.0));
        assert!(r.pantry_not_applied);
    }
}
