//! Normalización y validación de registros importados o introducidos por el usuario.
use super::gtin;
use super::label::derive_salt_sodium;
use super::model::*;
use super::nutrients::{convert, find, Unit};
use super::text;

#[derive(Debug, Clone, PartialEq)]
pub struct Issue {
    pub field: String,
    pub message: String,
}

fn issue(field: &str, message: impl Into<String>) -> Issue {
    Issue {
        field: field.into(),
        message: message.into(),
    }
}

/// Resultado: registro canónico + avisos, o errores que impiden guardarlo.
pub type Normalized = Result<(CanonicalFood, Vec<Issue>), Vec<Issue>>;

pub struct Defaults {
    pub source_id: String,
    pub kind: FoodKind,
}

pub fn normalize(draft: FoodDraft, defaults: &Defaults) -> Normalized {
    let mut errors = Vec::new();
    let mut warnings = Vec::new();

    let name = text::clean(&draft.name);
    if name.is_empty() {
        errors.push(issue("name", "El nombre es obligatorio."));
    } else if name.chars().count() > 300 {
        errors.push(issue("name", "El nombre supera 300 caracteres."));
    }
    let basis = draft.basis.unwrap_or(Basis::Per100g);

    let mut nutrients: Vec<NutrientValue> = Vec::new();
    for raw in draft.nutrients {
        let Some(def) = find(&raw.code) else {
            errors.push(issue(
                &raw.code,
                format!("Nutriente desconocido: {}.", raw.code),
            ));
            continue;
        };
        if nutrients.iter().any(|n| n.code == raw.code) {
            errors.push(issue(&raw.code, "Nutriente repetido en el mismo registro."));
            continue;
        }
        let value = match (raw.status.needs_value(), raw.value) {
            (true, None) => {
                errors.push(issue(&raw.code, "Falta el valor."));
                continue;
            }
            (false, _) => None,
            (true, Some(v)) => {
                if !v.is_finite() {
                    errors.push(issue(&raw.code, "El valor debe ser un número finito."));
                    continue;
                }
                if v < 0.0 {
                    // P. ej., USDA publica algunos "carbohidratos por diferencia" negativos (valor
                    // calculado). Se descarta solo ese nutriente (queda sin dato, nunca 0) y se avisa.
                    warnings.push(issue(
                        &raw.code,
                        format!("Valor negativo en la fuente ({v}): se descarta este nutriente y queda sin dato."),
                    ));
                    continue;
                }
                let from = match raw.unit.as_deref() {
                    None => def.unit,
                    Some(u) => match Unit::parse(u) {
                        Some(u) => u,
                        None => {
                            errors.push(issue(&raw.code, format!("Unidad no admitida: {u}.")));
                            continue;
                        }
                    },
                };
                match convert(v, from, def.unit) {
                    Some(c) => Some(c),
                    None => {
                        errors.push(issue(
                            &raw.code,
                            format!(
                                "La unidad {} no es convertible a {}.",
                                from.as_str(),
                                def.unit.as_str()
                            ),
                        ));
                        continue;
                    }
                }
            }
        };
        if let (Some(v), Basis::Per100g, Unit::G) = (value, basis, def.unit) {
            if v > 100.0 {
                errors.push(issue(
                    &raw.code,
                    "Un componente no puede superar 100 g por 100 g.",
                ));
                continue;
            }
        }
        nutrients.push(NutrientValue {
            code: raw.code,
            value,
            status: raw.status,
            derivation: raw.derivation,
        });
    }

    let mut barcodes = Vec::new();
    for b in draft.barcodes {
        let b = gtin::normalize(&b);
        if b.is_empty() {
            continue;
        }
        if !gtin::is_valid(&b) {
            errors.push(issue(
                "barcode",
                format!("Código de barras no válido (GTIN, dígito de control GS1): {b}."),
            ));
        } else if !barcodes.contains(&b) {
            barcodes.push(b);
        }
    }

    if let Some(p) = draft.edible_portion_pct {
        if !(p > 0.0 && p <= 100.0) {
            errors.push(issue(
                "edible_portion_pct",
                "La porción comestible debe estar entre 0 y 100 %.",
            ));
        }
    }
    let mut portions = Vec::new();
    for p in draft.portions {
        if p.gram_weight.is_finite() && p.gram_weight > 0.0 && !p.label.trim().is_empty() {
            portions.push(Portion {
                label: text::clean(&p.label),
                ..p
            });
        } else {
            warnings.push(issue(
                "portion",
                "Porción sin nombre o sin masa en g: se ignora.",
            ));
        }
    }
    let category = draft.category.filter(|c| !c.trim().is_empty());
    if let Some(c) = &category {
        if !CATEGORIES.contains(&c.as_str()) {
            errors.push(issue("category", format!("Categoría desconocida: {c}.")));
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }

    let mut food = CanonicalFood {
        source_id: draft
            .source_id
            .unwrap_or_else(|| defaults.source_id.clone()),
        source_food_id: draft
            .source_food_id
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()),
        name_norm: text::normalize(&name),
        name,
        source_name: draft.source_name,
        kind: draft.kind.unwrap_or(defaults.kind),
        preparation_state: draft
            .preparation_state
            .unwrap_or(PreparationState::Unspecified),
        basis,
        brand: draft
            .brand
            .map(|b| text::clean(&b))
            .filter(|b| !b.is_empty()),
        scientific_name: draft.scientific_name.filter(|s| !s.trim().is_empty()),
        barcodes,
        category,
        food_group: draft
            .food_group
            .map(|g| text::clean(&g))
            .filter(|g| !g.is_empty()),
        aliases: draft
            .aliases
            .iter()
            .map(|a| text::clean(a))
            .filter(|a| !a.is_empty())
            .collect(),
        nutrients,
        portions,
        source_updated_at: draft.source_updated_at,
        edible_portion_pct: draft.edible_portion_pct,
        notes: draft.notes,
    };
    derive_salt_sodium(&mut food.nutrients);
    warnings.extend(coherence(&food));
    Ok((food, warnings))
}

/// Coherencia básica. Son avisos, no errores: los datos oficiales pueden diferir por redondeo
/// o por métodos analíticos distintos, y no se descartan por ello.
pub fn coherence(food: &CanonicalFood) -> Vec<Issue> {
    let mut w = Vec::new();
    let v = |c: &str| food.value(c);
    if let (Some(s), Some(c)) = (
        v("sugars"),
        v("carbohydrate_total")
            .or(v("carbohydrate_available"))
            .or(v("carbohydrate_label")),
    ) {
        if s > c {
            w.push(issue("sugars", "Los azúcares superan a los carbohidratos."));
        }
    }
    if let (Some(s), Some(f)) = (v("fat_saturated"), v("fat_total")) {
        if s > f {
            w.push(issue(
                "fat_saturated",
                "La grasa saturada supera a la grasa total.",
            ));
        }
    }
    w
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(code: &str, value: f64, unit: &str) -> RawNutrient {
        RawNutrient {
            code: code.into(),
            value: Some(value),
            unit: Some(unit.into()),
            status: ValueStatus::Reported,
            derivation: None,
        }
    }
    fn defaults() -> Defaults {
        Defaults {
            source_id: "user".into(),
            kind: FoodKind::Custom,
        }
    }
    fn draft(nutrients: Vec<RawNutrient>) -> FoodDraft {
        FoodDraft {
            name: " Yogur   natural ".into(),
            nutrients,
            ..Default::default()
        }
    }

    #[test]
    fn unidad_desconocida_es_error() {
        let e = normalize(draft(vec![raw("vitamin_d", 100.0, "ng")]), &defaults()).unwrap_err();
        assert_eq!(e[0].field, "vitamin_d");
    }

    #[test]
    fn convierte_unidades_y_limpia_nombre() {
        let (f, _) = normalize(draft(vec![raw("sodium", 0.05, "g")]), &defaults()).unwrap();
        assert_eq!(f.name, "Yogur natural");
        assert_eq!(f.name_norm, "yogur natural");
        assert_eq!(f.value("sodium"), Some(50.0));
        // Sal calculada a partir del sodio [EU1169-I].
        assert!((f.value("salt").unwrap() - 0.125).abs() < 1e-12);
    }

    #[test]
    fn mas_de_100_g_es_error() {
        let e = normalize(draft(vec![raw("fat_total", 120.0, "g")]), &defaults()).unwrap_err();
        assert_eq!(e[0].field, "fat_total");
    }

    #[test]
    fn negativo_se_descarta_con_aviso_y_no_es_cero() {
        let (f, w) = normalize(
            draft(vec![
                raw("carbohydrate_total", -0.4, "g"),
                raw("protein", 20.0, "g"),
            ]),
            &defaults(),
        )
        .unwrap();
        assert_eq!(w[0].field, "carbohydrate_total");
        assert!(f.nutrients.iter().all(|n| n.code != "carbohydrate_total"));
    }

    #[test]
    fn energia_kj_no_se_convierte_a_kcal() {
        let e = normalize(draft(vec![raw("energy_kcal", 400.0, "kJ")]), &defaults()).unwrap_err();
        assert_eq!(e[0].field, "energy_kcal");
    }

    #[test]
    fn traza_sin_valor_y_ausente_no_es_cero() {
        let mut t = raw("sugars", 0.0, "g");
        t.value = None;
        t.status = ValueStatus::Trace;
        let (f, _) = normalize(draft(vec![t, raw("protein", 3.5, "g")]), &defaults()).unwrap();
        assert_eq!(f.value("sugars"), None);
        assert_eq!(
            f.nutrients
                .iter()
                .find(|n| n.code == "sugars")
                .unwrap()
                .status,
            ValueStatus::Trace
        );
        assert!(f.nutrients.iter().all(|n| n.code != "fiber"));
    }

    #[test]
    fn incoherencias_son_avisos() {
        let (_, w) = normalize(
            draft(vec![
                raw("carbohydrate_total", 4.0, "g"),
                raw("sugars", 4.5, "g"),
            ]),
            &defaults(),
        )
        .unwrap();
        assert_eq!(w.len(), 1);
    }

    #[test]
    fn codigo_de_barras_invalido() {
        let mut d = draft(vec![]);
        d.barcodes = vec!["4006381333932".into()];
        assert_eq!(normalize(d, &defaults()).unwrap_err()[0].field, "barcode");
    }
}
