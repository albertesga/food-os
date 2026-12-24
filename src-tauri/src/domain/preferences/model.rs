//! Modelo de preferencias (Fase 5): niveles blandos por ámbito, exclusiones estrictas tipadas,
//! disponibilidad y la regla única de evaluación de un alimento (`evaluate`).
//!
//! Orden de evaluación: primero las exclusiones estrictas (alergia, intolerancia estricta, médica,
//! religiosa/ética o patrón, personal, temporal, datos sin verificar); después la preferencia blanda.
//! Una exclusión estricta siempre gana a cualquier preferencia.
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

use crate::domain::composition::enum_parse;
use crate::domain::foods::{
    Allergen, Block, BlockKind, DietaryPattern, FoodStatus, IntoleranceWarning, Origin,
    PreferenceLevel, Restrictions, Severity,
};
use crate::error::{AppError, AppResult};

pub const MAX_VALUE_LEN: usize = 200;
pub const MAX_NOTE_LEN: usize = 500;

/// Estilos de preparación del prompt 5. Los que existen como `preparation_state` de un registro se
/// aplican a ese registro; horneado, vapor, frío y templado no tienen dato en los registros.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrepStyle {
    Raw,
    Cooked,
    Grilled,
    Baked,
    Steamed,
    Boiled,
    Roasted,
    Cold,
    Warm,
}

impl PrepStyle {
    pub const ALL: [PrepStyle; 9] = [
        PrepStyle::Raw,
        PrepStyle::Cooked,
        PrepStyle::Grilled,
        PrepStyle::Baked,
        PrepStyle::Steamed,
        PrepStyle::Boiled,
        PrepStyle::Roasted,
        PrepStyle::Cold,
        PrepStyle::Warm,
    ];

    /// Estilo correspondiente al estado de preparación de un registro, si lo hay.
    pub fn from_state(state: &str) -> Option<PrepStyle> {
        match state {
            "raw" => Some(PrepStyle::Raw),
            "cooked" => Some(PrepStyle::Cooked),
            "grilled" => Some(PrepStyle::Grilled),
            "boiled" => Some(PrepStyle::Boiled),
            "roasted" => Some(PrepStyle::Roasted),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuleScope {
    /// Alimento + estado de preparación (`qualifier`), p. ej. pollo + frito.
    FoodPreparation,
    Category,
    FoodGroup,
    Brand,
    /// Estilo de preparación (`PrepStyle`).
    Preparation,
}

/// Preferencia blanda en un ámbito distinto del alimento (el alimento usa `food_preference`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreferenceRule {
    pub scope: RuleScope,
    pub value: String,
    #[serde(default)]
    pub qualifier: Option<String>,
    pub level: PreferenceLevel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExclusionKind {
    Medical,
    ReligiousEthical,
    Personal,
    Temporary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExclusionScope {
    Food,
    Category,
    FoodGroup,
    Brand,
    Preparation,
    Allergen,
    Origin,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExclusionRule {
    #[serde(default)]
    pub id: Option<i64>,
    pub kind: ExclusionKind,
    pub scope: ExclusionScope,
    pub value: String,
    #[serde(default)]
    pub note: Option<String>,
    /// Último día (local, `YYYY-MM-DD`) en que aplica. Obligatorio solo en las temporales.
    #[serde(default)]
    pub ends_on: Option<String>,
}

fn is_iso_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
        && (1..=12).contains(&s[5..7].parse::<u8>().unwrap_or(0))
        && (1..=31).contains(&s[8..10].parse::<u8>().unwrap_or(0))
}

impl ExclusionRule {
    pub fn validated(mut self) -> AppResult<Self> {
        self.value = self.value.trim().to_string();
        if self.value.is_empty() || self.value.chars().count() > MAX_VALUE_LEN {
            return Err(AppError::validation(
                "value",
                "Indica a qué se aplica la exclusión.",
            ));
        }
        match self.scope {
            ExclusionScope::Allergen if Allergen::parse(&self.value).is_none() => {
                return Err(AppError::validation("value", "Alérgeno desconocido."));
            }
            ExclusionScope::Origin if enum_parse::<Origin>(&self.value).is_none() => {
                return Err(AppError::validation("value", "Origen desconocido."));
            }
            ExclusionScope::Preparation if enum_parse::<PrepStyle>(&self.value).is_none() => {
                return Err(AppError::validation(
                    "value",
                    "Estilo de preparación desconocido.",
                ));
            }
            _ => {}
        }
        self.note = self
            .note
            .take()
            .map(|n| n.trim().chars().take(MAX_NOTE_LEN).collect::<String>())
            .filter(|n| !n.is_empty());
        match (self.kind, &self.ends_on) {
            (ExclusionKind::Temporary, Some(d)) if is_iso_date(d) => {}
            (ExclusionKind::Temporary, _) => {
                return Err(AppError::validation(
                    "endsOn",
                    "Una exclusión temporal necesita fecha de fin (AAAA-MM-DD).",
                ));
            }
            (_, Some(_)) => self.ends_on = None,
            _ => {}
        }
        Ok(self)
    }

    /// ¿Aplica hoy? Las temporales vencidas se conservan pero no bloquean.
    pub fn active_on(&self, today: &str) -> bool {
        self.ends_on.as_deref().is_none_or(|end| today <= end)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Availability {
    Always,
    Usually,
    BuyWhenNeeded,
    Unavailable,
}

/// Procedencia de los alérgenos y el origen de un registro.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DataStatus {
    /// Concepto del catálogo FOOD OS (alérgenos y origen definidos en la Fase 1).
    Catalog,
    /// Revisado por el usuario.
    Reviewed,
    /// Sin revisar: los alérgenos y el origen conocidos pueden estar incompletos.
    Unverified,
}

/// Datos de un alimento necesarios para evaluarlo. Lo construye `db::preferences_repo`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FoodFacts {
    pub id: String,
    pub name: String,
    pub concept_id: Option<String>,
    /// Otros conceptos que lleva o de los que procede (`recipes::RecipeIngredientDef`).
    #[serde(default)]
    pub related: Vec<String>,
    pub category: Option<String>,
    pub food_group_id: Option<String>,
    pub brand: Option<String>,
    pub preparation_state: String,
    /// Alérgenos efectivos: propios ∪ concepto vinculado ∪ revisión del usuario.
    pub allergens: Vec<Allergen>,
    /// Origen conocido (concepto o revisión). `None` = desconocido.
    pub origin: Option<Origin>,
    pub data_status: DataStatus,
}

impl FoodFacts {
    fn is(&self, id: &str) -> bool {
        self.id == id || self.concept_id.as_deref() == Some(id)
    }

    /// Es ese alimento, lo lleva o procede de él. Para restricciones de salud o religiosas.
    fn involves(&self, id: &str) -> bool {
        self.is(id) || self.related.iter().any(|r| r == id)
    }
}

/// Todo lo que el usuario ha decidido. Se carga una vez y sirve para evaluar muchos alimentos.
#[derive(Debug, Clone, Default)]
pub struct PreferenceContext {
    pub restrictions: Restrictions,
    pub exclusions: Vec<ExclusionRule>,
    /// Preferencia por alimento (tabla `food_preference` de la Fase 1).
    pub food_levels: HashMap<String, PreferenceLevel>,
    pub rules: Vec<PreferenceRule>,
    pub availability: HashMap<String, Availability>,
    pub pantry: HashSet<String>,
    /// Día local `YYYY-MM-DD` para las exclusiones temporales.
    pub today: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LevelSource {
    pub scope: String,
    pub value: String,
    #[serde(default)]
    pub qualifier: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Verdict {
    pub allowed: bool,
    pub allergy_blocked: bool,
    pub blocks: Vec<Block>,
    pub warnings: Vec<IntoleranceWarning>,
    /// Preferencia blanda efectiva (nunca `Exclude`: las exclusiones van en `blocks`).
    pub level: PreferenceLevel,
    /// Regla que decidió `level`; `None` = neutral por defecto.
    pub level_source: Option<LevelSource>,
    pub availability: Option<Availability>,
    pub in_pantry: bool,
    pub data_status: DataStatus,
}

impl Verdict {
    pub fn status(&self) -> FoodStatus {
        FoodStatus {
            allowed: self.allowed,
            allergy_blocked: self.allergy_blocked,
            blocks: self.blocks.clone(),
            warnings: self.warnings.clone(),
        }
    }
}

fn severity_es(s: Severity) -> &'static str {
    match s {
        Severity::Mild => "leve",
        Severity::Moderate => "moderada",
        Severity::Severe => "grave",
    }
}

fn origin_es(o: Origin) -> &'static str {
    match o {
        Origin::Plant => "vegetal",
        Origin::Dairy => "lácteo",
        Origin::Egg => "huevo",
        Origin::FishSeafood => "pescado o marisco",
        Origin::Meat => "carne",
        Origin::OtherAnimal => "otro origen animal",
    }
}

fn kind_label(k: ExclusionKind) -> (&'static str, BlockKind) {
    match k {
        ExclusionKind::Medical => ("Restricción médica", BlockKind::Medical),
        ExclusionKind::ReligiousEthical => {
            ("Restricción religiosa/ética", BlockKind::ReligiousEthical)
        }
        ExclusionKind::Personal => ("Excluido por preferencia personal", BlockKind::Exclusion),
        ExclusionKind::Temporary => ("Exclusión temporal", BlockKind::Temporary),
    }
}

fn eq_ci(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

fn exclusion_matches(r: &ExclusionRule, f: &FoodFacts) -> bool {
    match r.scope {
        ExclusionScope::Food => match r.kind {
            ExclusionKind::Medical | ExclusionKind::ReligiousEthical => f.involves(&r.value),
            // Un gusto o una pausa se refieren al alimento, no a todo lo que lo lleva.
            ExclusionKind::Personal | ExclusionKind::Temporary => f.is(&r.value),
        },
        ExclusionScope::Category => f.category.as_deref() == Some(r.value.as_str()),
        ExclusionScope::FoodGroup => f.food_group_id.as_deref() == Some(r.value.as_str()),
        ExclusionScope::Brand => f.brand.as_deref().is_some_and(|b| eq_ci(b, &r.value)),
        ExclusionScope::Preparation => PrepStyle::from_state(&f.preparation_state)
            .is_some_and(|s| enum_parse::<PrepStyle>(&r.value) == Some(s)),
        ExclusionScope::Allergen => {
            Allergen::parse(&r.value).is_some_and(|a| f.allergens.contains(&a))
        }
        ExclusionScope::Origin => {
            enum_parse::<Origin>(&r.value).is_some_and(|o| f.origin == Some(o))
        }
    }
}

/// ¿Depende alguna restricción activa de saber qué lleva el registro? También la alergia a un
/// alimento concreto: un registro sin revisar puede llevarlo sin decirlo.
pub fn needs_verified_data(ctx: &PreferenceContext) -> bool {
    let r = &ctx.restrictions;
    !r.allergies.allergens.is_empty()
        || !r.allergies.food_ids.is_empty()
        || !matches!(
            r.pattern.pattern,
            DietaryPattern::Omnivore | DietaryPattern::Other
        )
        || r.intolerances
            .iter()
            .any(|i| i.strict && (i.allergen.is_some() || i.food_id.is_some()))
        || ctx.exclusions.iter().any(|e| {
            e.active_on(&ctx.today)
                && matches!(e.scope, ExclusionScope::Allergen | ExclusionScope::Origin)
        })
}

/// Preferencia blanda efectiva: gana el ámbito más específico.
/// Orden: alimento+estado → alimento (registro, luego concepto) → marca → grupo → categoría → estilo.
pub fn resolve_level(
    f: &FoodFacts,
    ctx: &PreferenceContext,
) -> (PreferenceLevel, Option<LevelSource>) {
    let src = |scope: &str, value: &str, q: Option<&str>| LevelSource {
        scope: scope.into(),
        value: value.into(),
        qualifier: q.map(str::to_string),
    };
    let rule = |scope: RuleScope, pred: &dyn Fn(&PreferenceRule) -> bool| {
        ctx.rules.iter().find(|r| r.scope == scope && pred(r))
    };
    for id in [Some(f.id.as_str()), f.concept_id.as_deref()]
        .into_iter()
        .flatten()
    {
        if let Some(r) = rule(RuleScope::FoodPreparation, &|r| {
            r.value == id && r.qualifier.as_deref() == Some(f.preparation_state.as_str())
        }) {
            return (
                r.level,
                Some(src("food_preparation", id, r.qualifier.as_deref())),
            );
        }
    }
    for id in [Some(f.id.as_str()), f.concept_id.as_deref()]
        .into_iter()
        .flatten()
    {
        if let Some(l) = ctx.food_levels.get(id) {
            if *l != PreferenceLevel::Exclude {
                return (*l, Some(src("food", id, None)));
            }
        }
    }
    if let Some(b) = &f.brand {
        if let Some(r) = rule(RuleScope::Brand, &|r| eq_ci(&r.value, b)) {
            return (r.level, Some(src("brand", &r.value, None)));
        }
    }
    if let Some(g) = &f.food_group_id {
        if let Some(r) = rule(RuleScope::FoodGroup, &|r| &r.value == g) {
            return (r.level, Some(src("food_group", g, None)));
        }
    }
    if let Some(c) = &f.category {
        if let Some(r) = rule(RuleScope::Category, &|r| &r.value == c) {
            return (r.level, Some(src("category", c, None)));
        }
    }
    if let Some(style) = PrepStyle::from_state(&f.preparation_state) {
        if let Some(r) = rule(RuleScope::Preparation, &|r| {
            enum_parse::<PrepStyle>(&r.value) == Some(style)
        }) {
            return (r.level, Some(src("preparation", &r.value, None)));
        }
    }
    (PreferenceLevel::Neutral, None)
}

/// Regla única de alimentos permitidos (sustituye a `foods::evaluate_food` de la Fase 1).
/// Constructor, sustituciones y generador MUST usarla.
pub fn evaluate(f: &FoodFacts, ctx: &PreferenceContext) -> Verdict {
    let r = &ctx.restrictions;
    let mut blocks = Vec::new();
    for a in &f.allergens {
        if r.allergies.allergens.contains(a) {
            blocks.push(Block {
                kind: BlockKind::Allergy,
                message: format!("Contiene {} (alergia)", a.label_es()),
            });
        }
    }
    if r.allergies.food_ids.iter().any(|id| f.is(id)) {
        blocks.push(Block {
            kind: BlockKind::Allergy,
            message: format!("Alergia declarada a {}", f.name.to_lowercase()),
        });
    } else if r.allergies.food_ids.iter().any(|id| f.involves(id)) {
        blocks.push(Block {
            kind: BlockKind::Allergy,
            message: "Lleva o puede llevar un alimento al que tienes alergia".into(),
        });
    }
    if f.data_status == DataStatus::Unverified && needs_verified_data(ctx) {
        blocks.push(Block {
            kind: BlockKind::UnverifiedData,
            message: "Sin datos de alérgenos verificados: revísalo antes de usarlo".into(),
        });
    }
    let allergy_blocked = blocks
        .iter()
        .any(|b| matches!(b.kind, BlockKind::Allergy | BlockKind::UnverifiedData));
    let mut warnings = Vec::new();
    for it in &r.intolerances {
        let hit = it.allergen.is_some_and(|a| f.allergens.contains(&a))
            || it.food_id.as_deref().is_some_and(|id| f.involves(id));
        if !hit {
            continue;
        }
        let what = it
            .allergen
            .map(|a| a.label_es().to_string())
            .unwrap_or_else(|| f.name.to_lowercase());
        let message = format!("Intolerancia {} a {what}", severity_es(it.severity));
        if it.strict {
            blocks.push(Block {
                kind: BlockKind::Intolerance,
                message: format!("{message} (estricta)"),
            });
        } else {
            warnings.push(IntoleranceWarning {
                severity: it.severity,
                message,
            });
        }
    }
    if let Some(o) = f.origin {
        if !r.pattern.pattern.allows(o) {
            blocks.push(Block {
                kind: BlockKind::Pattern,
                message: format!(
                    "No compatible con patrón {} ({})",
                    r.pattern.pattern.label_es(),
                    origin_es(o)
                ),
            });
        }
    }
    for e in ctx
        .exclusions
        .iter()
        .filter(|e| e.active_on(&ctx.today) && exclusion_matches(e, f))
    {
        let (label, kind) = kind_label(e.kind);
        let message = match (&e.ends_on, &e.note) {
            (Some(end), _) => format!("{label} hasta {end}"),
            (None, Some(n)) if e.kind != ExclusionKind::Personal => format!("{label}: {n}"),
            _ => label.to_string(),
        };
        if !blocks.iter().any(|b| b.message == message) {
            blocks.push(Block { kind, message });
        }
    }
    let (level, level_source) = resolve_level(f, ctx);
    Verdict {
        allowed: blocks.is_empty(),
        allergy_blocked,
        blocks,
        warnings,
        level,
        level_source,
        availability: ctx.availability.get(&f.id).copied(),
        in_pantry: ctx.pantry.contains(&f.id),
        data_status: f.data_status,
    }
}

/// Una alergia (o falta de datos verificados con alergias) impide valorar como Favorito,
/// Preferido o Neutral.
pub fn check_level_allowed(f: &FoodFacts, v: &Verdict, level: PreferenceLevel) -> AppResult<()> {
    let has_allergy = v.blocks.iter().any(|b| b.kind == BlockKind::Allergy);
    if has_allergy
        && matches!(
            level,
            PreferenceLevel::Love | PreferenceLevel::Like | PreferenceLevel::Neutral
        )
    {
        let why = v
            .blocks
            .iter()
            .find(|b| b.kind == BlockKind::Allergy)
            .map(|b| b.message.clone())
            .unwrap_or_default();
        return Err(AppError::validation(
            format!("food.{}", f.id),
            format!("{}: {why}. No se puede marcar como preferido.", f.name),
        ));
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::domain::foods::Intolerance;

    pub fn facts(id: &str, origin: Option<Origin>, allergens: &[Allergen]) -> FoodFacts {
        FoodFacts {
            id: id.into(),
            name: id.into(),
            concept_id: None,
            related: vec![],
            category: None,
            food_group_id: None,
            brand: None,
            preparation_state: "unspecified".into(),
            allergens: allergens.to_vec(),
            origin,
            data_status: DataStatus::Catalog,
        }
    }

    pub fn ctx() -> PreferenceContext {
        PreferenceContext {
            today: "2026-12-15".into(),
            ..Default::default()
        }
    }

    fn with_allergy(a: &[Allergen]) -> PreferenceContext {
        let mut c = ctx();
        c.restrictions.allergies.allergens = a.to_vec();
        c
    }

    #[test]
    fn alergia_bloquea_con_aviso() {
        let v = evaluate(
            &facts("walnuts", Some(Origin::Plant), &[Allergen::TreeNuts]),
            &with_allergy(&[Allergen::TreeNuts]),
        );
        assert!(!v.allowed && v.allergy_blocked);
        assert_eq!(v.blocks[0].message, "Contiene frutos de cáscara (alergia)");
    }

    #[test]
    fn estricta_gana_a_favorito_en_cualquier_ambito() {
        let mut c = with_allergy(&[Allergen::TreeNuts]);
        let mut f = facts("walnuts", Some(Origin::Plant), &[Allergen::TreeNuts]);
        f.category = Some("nuts_seeds".into());
        c.rules.push(PreferenceRule {
            scope: RuleScope::Category,
            value: "nuts_seeds".into(),
            qualifier: None,
            level: PreferenceLevel::Love,
        });
        c.food_levels
            .insert("walnuts".into(), PreferenceLevel::Love);
        let v = evaluate(&f, &c);
        assert!(!v.allowed);
        assert_eq!(v.level, PreferenceLevel::Love);
        assert!(check_level_allowed(&f, &v, PreferenceLevel::Love).is_err());
        assert!(check_level_allowed(&f, &v, PreferenceLevel::Exclude).is_ok());
    }

    #[test]
    fn lo_que_lleva_un_alimento_solo_cuenta_para_salud_o_religion() {
        let mut paprika = facts("usda:paprika", Some(Origin::Plant), &[]);
        paprika.related = vec!["bell-pepper".into()];
        let mut c = ctx();
        c.restrictions.allergies.food_ids = vec!["bell-pepper".into()];
        let v = evaluate(&paprika, &c);
        assert!(!v.allowed && v.allergy_blocked);

        let rule = |kind| ExclusionRule {
            id: None,
            kind,
            scope: ExclusionScope::Food,
            value: "bell-pepper".into(),
            ends_on: None,
            note: None,
        };
        for (kind, blocked) in [
            (ExclusionKind::Medical, true),
            (ExclusionKind::ReligiousEthical, true),
            (ExclusionKind::Personal, false),
        ] {
            let mut c = ctx();
            c.exclusions = vec![rule(kind)];
            assert_eq!(!evaluate(&paprika, &c).allowed, blocked, "{kind:?}");
        }
    }

    #[test]
    fn alergia_a_alimento_concreto_y_a_concepto() {
        let mut c = ctx();
        c.restrictions.allergies.food_ids = vec!["kiwi".into()];
        let mut f = facts("usda-1", Some(Origin::Plant), &[]);
        f.concept_id = Some("kiwi".into());
        assert!(evaluate(&f, &c).allergy_blocked);
    }

    #[test]
    fn intolerancia_avisa_o_bloquea_si_es_estricta() {
        let mut c = ctx();
        c.restrictions.intolerances.push(Intolerance {
            allergen: Some(Allergen::Milk),
            food_id: None,
            label: None,
            severity: Severity::Mild,
            strict: false,
        });
        let f = facts("plain-yogurt", Some(Origin::Dairy), &[Allergen::Milk]);
        let v = evaluate(&f, &c);
        assert!(v.allowed);
        assert_eq!(v.warnings[0].message, "Intolerancia leve a leche");
        c.restrictions.intolerances[0].strict = true;
        let v = evaluate(&f, &c);
        assert!(!v.allowed && v.blocks[0].kind == BlockKind::Intolerance);
    }

    #[test]
    fn varios_motivos() {
        let mut c = with_allergy(&[Allergen::Milk]);
        c.restrictions.pattern.pattern = DietaryPattern::Vegan;
        c.exclusions.push(ExclusionRule {
            id: None,
            kind: ExclusionKind::Personal,
            scope: ExclusionScope::Food,
            value: "fresh-cheese".into(),
            note: None,
            ends_on: None,
        });
        let v = evaluate(
            &facts("fresh-cheese", Some(Origin::Dairy), &[Allergen::Milk]),
            &c,
        );
        let kinds: Vec<_> = v.blocks.iter().map(|b| b.kind).collect();
        assert_eq!(
            kinds,
            vec![BlockKind::Allergy, BlockKind::Pattern, BlockKind::Exclusion]
        );
        assert!(v.blocks[1].message.contains("vegano"));
    }

    #[test]
    fn exclusion_personal_no_es_alergia() {
        let mut c = ctx();
        c.exclusions.push(ExclusionRule {
            id: None,
            kind: ExclusionKind::Personal,
            scope: ExclusionScope::Food,
            value: "prawns".into(),
            note: None,
            ends_on: None,
        });
        let v = evaluate(
            &facts(
                "prawns",
                Some(Origin::FishSeafood),
                &[Allergen::Crustaceans],
            ),
            &c,
        );
        assert!(!v.allowed && !v.allergy_blocked);
    }

    #[test]
    fn temporal_caduca_sin_borrarse() {
        let rule = ExclusionRule {
            id: None,
            kind: ExclusionKind::Temporary,
            scope: ExclusionScope::Food,
            value: "coffee".into(),
            note: None,
            ends_on: Some("2026-12-20".into()),
        }
        .validated()
        .unwrap();
        let mut c = ctx();
        c.exclusions.push(rule);
        let f = facts("coffee", Some(Origin::Plant), &[]);
        assert!(!evaluate(&f, &c).allowed);
        c.today = "2026-12-21".into();
        assert!(evaluate(&f, &c).allowed);
    }

    #[test]
    fn temporal_sin_fecha_no_valida() {
        let r = ExclusionRule {
            id: None,
            kind: ExclusionKind::Temporary,
            scope: ExclusionScope::Food,
            value: "coffee".into(),
            note: None,
            ends_on: None,
        };
        assert!(r.validated().is_err());
    }

    #[test]
    fn religiosa_por_grupo_y_por_origen() {
        let mut c = ctx();
        c.exclusions.push(ExclusionRule {
            id: None,
            kind: ExclusionKind::ReligiousEthical,
            scope: ExclusionScope::FoodGroup,
            value: "usda-group-pork".into(),
            note: None,
            ends_on: None,
        });
        let mut f = facts("ham", Some(Origin::Meat), &[]);
        f.food_group_id = Some("usda-group-pork".into());
        let v = evaluate(&f, &c);
        assert_eq!(v.blocks[0].kind, BlockKind::ReligiousEthical);
        let mut c = ctx();
        c.exclusions.push(ExclusionRule {
            id: None,
            kind: ExclusionKind::Medical,
            scope: ExclusionScope::Origin,
            value: "meat".into(),
            note: Some("Indicado por mi médico".into()),
            ends_on: None,
        });
        assert!(
            evaluate(&facts("ham", Some(Origin::Meat), &[]), &c).blocks[0]
                .message
                .contains("Indicado por mi médico")
        );
    }

    #[test]
    fn sin_revisar_bloquea_solo_si_hay_restricciones_que_dependen_de_datos() {
        let mut f = facts("usda-1", None, &[]);
        f.data_status = DataStatus::Unverified;
        assert!(evaluate(&f, &ctx()).allowed);
        let v = evaluate(&f, &with_allergy(&[Allergen::Milk]));
        assert!(!v.allowed && v.allergy_blocked);
        assert_eq!(v.blocks[0].kind, BlockKind::UnverifiedData);
        let mut c = ctx();
        c.restrictions.pattern.pattern = DietaryPattern::Vegan;
        assert!(!evaluate(&f, &c).allowed);
        f.data_status = DataStatus::Reviewed;
        f.origin = Some(Origin::Plant);
        assert!(evaluate(&f, &c).allowed);
    }

    #[test]
    fn pollo_si_pollo_frito_no() {
        let mut c = ctx();
        c.food_levels
            .insert("chicken".into(), PreferenceLevel::Like);
        c.rules.push(PreferenceRule {
            scope: RuleScope::FoodPreparation,
            value: "chicken".into(),
            qualifier: Some("fried".into()),
            level: PreferenceLevel::Dislike,
        });
        let mut roast = facts("usda-roast", Some(Origin::Meat), &[]);
        roast.concept_id = Some("chicken".into());
        roast.preparation_state = "roasted".into();
        let mut fried = roast.clone();
        fried.id = "usda-fried".into();
        fried.preparation_state = "fried".into();
        let a = evaluate(&roast, &c);
        let b = evaluate(&fried, &c);
        assert_eq!(a.level, PreferenceLevel::Like);
        assert_eq!(a.level_source.unwrap().scope, "food");
        assert_eq!(b.level, PreferenceLevel::Dislike);
        assert_eq!(b.level_source.unwrap().scope, "food_preparation");
    }

    #[test]
    fn categoria_frente_a_alimento_y_estilo() {
        let mut c = ctx();
        c.rules.push(PreferenceRule {
            scope: RuleScope::Category,
            value: "fish_seafood".into(),
            qualifier: None,
            level: PreferenceLevel::Dislike,
        });
        c.rules.push(PreferenceRule {
            scope: RuleScope::Preparation,
            value: "raw".into(),
            qualifier: None,
            level: PreferenceLevel::Dislike,
        });
        c.food_levels.insert("salmon".into(), PreferenceLevel::Love);
        let mut salmon = facts("salmon", Some(Origin::FishSeafood), &[Allergen::Fish]);
        salmon.category = Some("fish_seafood".into());
        let mut hake = salmon.clone();
        hake.id = "hake".into();
        assert_eq!(evaluate(&salmon, &c).level, PreferenceLevel::Love);
        assert_eq!(evaluate(&hake, &c).level, PreferenceLevel::Dislike);
        let mut carrot = facts("carrot", Some(Origin::Plant), &[]);
        carrot.preparation_state = "raw".into();
        assert_eq!(evaluate(&carrot, &c).level, PreferenceLevel::Dislike);
    }
}
