//! Costes estimados con precios introducidos por el usuario. Siempre son estimaciones: un uso sin
//! precio o con medida no valorable no cuenta como 0 en silencio, marca el total como parcial.
use serde::{Deserialize, Serialize};

use super::{Measure, PurchaseUse};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PricePer {
    Kg,
    L,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PriceSource {
    /// Historial de precios de la compra (Fase 8).
    PriceHistory,
    /// `price_per_kg` de Preferencias alimentarias (Fase 5).
    Preferences,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Price {
    pub value: f64,
    pub per: PricePer,
    pub currency: String,
    pub source: PriceSource,
    pub source_note: Option<String>,
    pub recorded_on: Option<String>,
}

/// Coste de una cantidad en la unidad base de la medida (g o ml). `None` si no se puede valorar.
pub fn cost_of(measure: Measure, qty: f64, price: Option<&Price>) -> Option<f64> {
    let p = price?;
    match (measure, p.per) {
        (Measure::AsPurchased | Measure::RawEdible | Measure::AsWeighed, PricePer::Kg)
        | (Measure::Ml, PricePer::L) => Some(qty * p.value / 1000.0),
        _ => None,
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CostSum {
    /// Suma de lo valorado (estimación).
    pub value: f64,
    pub priced: usize,
    pub total: usize,
    /// Moneda del primer precio; `mixed` si hay varias.
    pub currency: Option<String>,
    pub mixed_currency: bool,
}

impl CostSum {
    pub fn partial(&self) -> bool {
        self.priced < self.total
    }
    pub fn add(&mut self, c: Option<f64>, currency: Option<&str>) {
        self.total += 1;
        if let Some(v) = c {
            self.value += v;
            self.priced += 1;
            match (&self.currency, currency) {
                (None, Some(cur)) => self.currency = Some(cur.to_string()),
                (Some(a), Some(b)) if a != b => self.mixed_currency = true,
                _ => {}
            }
        }
    }
    pub fn merge(&mut self, o: &CostSum) {
        self.value += o.value;
        self.priced += o.priced;
        self.total += o.total;
        match (&self.currency, &o.currency) {
            (None, Some(c)) => self.currency = Some(c.clone()),
            (Some(a), Some(b)) if a != b => self.mixed_currency = true,
            _ => {}
        }
        self.mixed_currency |= o.mixed_currency;
    }
}

/// Coste de un conjunto de usos con un buscador de precios por alimento.
pub fn uses_cost<'a>(
    uses: impl IntoIterator<Item = (&'a str, &'a PurchaseUse)>,
    price: impl Fn(&str) -> Option<&'a Price>,
) -> CostSum {
    let mut s = CostSum::default();
    for (food_id, u) in uses {
        let p = price(food_id);
        s.add(cost_of(u.measure, u.qty, p), p.map(|p| p.currency.as_str()));
    }
    s
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MealCostComparison {
    pub meal_id: i64,
    pub meal_name: String,
    pub version_no: i64,
    pub cost: CostSum,
    pub per_serving: Option<f64>,
    pub per_100_kcal: Option<f64>,
    pub per_10g_protein: Option<f64>,
}

/// Métricas de comparación. Solo con coste completo (sin precios que falten) y valores conocidos.
pub fn compare_metrics(
    cost: &CostSum,
    servings: f64,
    kcal: Option<f64>,
    protein_g: Option<f64>,
) -> (Option<f64>, Option<f64>, Option<f64>) {
    if cost.partial() || cost.total == 0 || cost.mixed_currency {
        return (None, None, None);
    }
    let v = cost.value;
    let per = |d: Option<f64>, k: f64| d.filter(|d| *d > 0.0).map(|d| v / d * k);
    (
        (servings > 0.0).then(|| v / servings),
        per(kcal, 100.0),
        per(protein_g, 10.0),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::shopping::fixtures::*;
    use crate::domain::shopping::purchase_use;

    fn kg(v: f64) -> Price {
        Price {
            value: v,
            per: PricePer::Kg,
            currency: "€".into(),
            source: PriceSource::PriceHistory,
            source_note: None,
            recorded_on: Some("2026-12-10".into()),
        }
    }

    #[test]
    fn linea_450_g_a_8_eur_kg() {
        let c = cost_of(Measure::RawEdible, 450.0, Some(&kg(8.0))).unwrap();
        assert!((c - 3.6).abs() < 1e-9);
        assert_eq!(cost_of(Measure::CookedEdible, 450.0, Some(&kg(8.0))), None);
        assert_eq!(cost_of(Measure::Ml, 450.0, Some(&kg(8.0))), None);
        assert_eq!(cost_of(Measure::RawEdible, 450.0, None), None);
    }

    #[test]
    fn parcial_dos_de_tres() {
        let f = info("a", "A");
        let us = [
            purchase_use(&f, &ing_raw("a", 100.0), origin(1, 1.0)),
            purchase_use(&f, &ing_raw("b", 100.0), origin(1, 1.0)),
            purchase_use(&f, &ing_raw("c", 100.0), origin(1, 1.0)),
        ];
        let p = kg(10.0);
        let s = uses_cost([("a", &us[0]), ("b", &us[1]), ("c", &us[2])], |id| {
            (id != "c").then_some(&p)
        });
        assert_eq!((s.priced, s.total), (2, 3));
        assert!(s.partial());
        assert!((s.value - 2.0).abs() < 1e-9);
        assert_eq!(
            compare_metrics(&s, 1.0, Some(500.0), Some(30.0)),
            (None, None, None)
        );
    }

    #[test]
    fn metricas_de_comparacion() {
        let mut s = CostSum::default();
        s.add(Some(3.0), Some("€"));
        let (ps, k, p) = compare_metrics(&s, 2.0, Some(600.0), Some(40.0));
        assert_eq!(ps, Some(1.5));
        assert!((k.unwrap() - 0.5).abs() < 1e-9);
        assert!((p.unwrap() - 0.75).abs() < 1e-9);
        let mut m = CostSum::default();
        m.add(Some(1.0), Some("$"));
        s.merge(&m);
        assert!(s.mixed_currency);
    }
}
