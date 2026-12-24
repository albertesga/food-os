//! Biblioteca de recetas (cambio add-recipe-library). Lógica pura: sin `tauri` ni BD.
//!
//! Las recetas son un recurso de solo lectura incluido en la app (`resources/recipes/`). Cada
//! ingrediente cita un registro USDA FoodData Central (fuente + FDC ID) y, si existe, su concepto
//! del catálogo. Los valores nutricionales NO están aquí: los calcula el motor (`domain::engine`)
//! con los registros importados.
pub mod advisor;
pub mod affinity;
pub mod similarity;

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use crate::domain::builder::{BuilderIngredient, MealDraft, PlateFormat};
use crate::domain::engine::quantity::QuantityInput;
use crate::domain::engine::CulinaryRole;
use crate::domain::foods::{Allergen, Origin};
use crate::error::{AppError, AppResult};

const INGREDIENTS_JSON: &str = include_str!("../../../resources/recipes/ingredients.json");
const RECIPES_JSON: &str = include_str!("../../../resources/recipes/recipes.json");
const PHOTOS_JSON: &str = include_str!("../../../resources/recipes/photos.json");
const VIDEOS_JSON: &str = include_str!("../../../resources/recipes/videos.json");

/// Fuentes que la app incluye y que una receta puede citar.
pub const SOURCES: &[&str] = &["usda-fdc-foundation", "usda-fdc-sr-legacy"];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecipeIngredientDef {
    pub key: String,
    pub source_id: String,
    pub fdc_id: String,
    #[serde(default)]
    pub concept_id: Option<String>,
    pub role: CulinaryRole,
    pub name_es: String,
    /// Origen y alérgenos por la naturaleza del alimento (Reglamento (UE) 1169/2011, anexo II),
    /// para los que no tienen concepto en el catálogo. Sin dato en los elaborados cuya composición
    /// depende de la marca. Es una propuesta para la revisión del usuario, nunca la sustituye.
    #[serde(default)]
    pub origin: Option<Origin>,
    #[serde(default)]
    pub allergens: Vec<Allergen>,
    /// Otros conceptos del catálogo que lleva, de los que procede o que son la misma especie
    /// (pimentón → pimiento, caldo → cebolla). Solo sirven para alergias, intolerancias y
    /// exclusiones médicas o religiosas a un alimento concreto: añaden bloqueos, nunca los quitan.
    #[serde(default)]
    pub related_concept_ids: Vec<String>,
    /// Elaborado cuya composición cambia con la marca (pan, hummus): en la revisión no sale
    /// marcado aunque el catálogo tenga una propuesta.
    #[serde(default)]
    pub brand_dependent: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecipeKind {
    Bowl,
    Salad,
    WarmPlate,
    Spoon,
    Wrap,
    Breakfast,
    Snack,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Difficulty {
    Easy,
    Medium,
}

/// Lo que el usuario ha decidido sobre una receta. Sin marca = ninguna de las dos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecipePreference {
    Favorite,
    Dislike,
}

impl RecipePreference {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Favorite => "favorite",
            Self::Dislike => "dislike",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "favorite" => Some(Self::Favorite),
            "dislike" => Some(Self::Dislike),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecipeItem {
    pub key: String,
    /// Porción comestible por ración, en g, en el estado del registro citado.
    pub grams: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Recipe {
    pub id: String,
    pub name: String,
    pub kind: RecipeKind,
    pub format: PlateFormat,
    pub servings: f64,
    pub minutes: u32,
    pub difficulty: Difficulty,
    pub tags: Vec<String>,
    pub ingredients: Vec<RecipeItem>,
    pub steps: Vec<String>,
}

/// Foto con licencia libre (Wikimedia Commons o Flickr) y su atribución. Sin foto → ilustración.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecipePhoto {
    /// Fichero servido por el frontend (`public/recipe-photos/`).
    pub file: String,
    pub title: String,
    pub author: String,
    pub license: String,
    #[serde(default)]
    pub license_url: Option<String>,
    pub source_url: String,
}

/// Vídeo local con licencia libre (Wikimedia Commons) que ilustra una técnica de la receta
/// (ADR 0005). Se sirve desde `public/recipe-videos/`: la app no se conecta a internet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecipeVideo {
    pub id: String,
    /// Qué se ve, en español.
    pub title: String,
    /// `<id>.mp4`; el fotograma de portada es `<id>.jpg`.
    pub file: String,
    pub poster: String,
    pub author: String,
    pub license: String,
    #[serde(default)]
    pub license_url: Option<String>,
    pub source_url: String,
}

#[derive(Debug, Clone, Deserialize)]
struct VideoEntry {
    #[serde(flatten)]
    video: RecipeVideo,
    /// Recetas en las que se muestra.
    recipes: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct VideosFile {
    videos: Vec<VideoEntry>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct IngredientsFile {
    catalog_version: String,
    ingredients: Vec<RecipeIngredientDef>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RecipesFile {
    catalog_version: String,
    recipes: Vec<Recipe>,
}

#[derive(Debug)]
pub struct Catalog {
    pub version: String,
    pub ingredients: HashMap<String, RecipeIngredientDef>,
    pub recipes: Vec<Recipe>,
    pub photos: HashMap<String, RecipePhoto>,
    /// Por ID de receta.
    pub videos: HashMap<String, RecipeVideo>,
}

impl Catalog {
    pub fn recipe(&self, id: &str) -> AppResult<&Recipe> {
        self.recipes
            .iter()
            .find(|r| r.id == id)
            .ok_or_else(|| AppError::validation("recipeId", "Receta desconocida."))
    }

    pub fn def(&self, key: &str) -> &RecipeIngredientDef {
        // `validate` garantiza que toda clave usada existe.
        &self.ingredients[key]
    }
}

pub const MIN_RECIPES: usize = 550;
/// Sitios de los que proceden las fotos: página con autor y licencia.
const PHOTO_SITES: [&str; 2] = [
    "https://commons.wikimedia.org/",
    "https://www.flickr.com/photos/",
];
pub const MAX_GRAMS: f64 = 1000.0;

fn is_slug(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 120
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn is_web_url(u: &str) -> bool {
    u.starts_with("https://") || u.starts_with("http://")
}

/// Comprueba la estructura del catálogo: IDs únicos, claves existentes, gramos y pasos.
pub fn validate(c: &Catalog) -> AppResult<()> {
    let err = |m: String| Err(AppError::State(format!("catálogo de recetas: {m}")));
    for d in c.ingredients.values() {
        if !SOURCES.contains(&d.source_id.as_str()) || d.fdc_id.parse::<u64>().is_err() {
            return err(format!("ingrediente {} con fuente no válida", d.key));
        }
    }
    let mut ids = HashSet::new();
    for r in &c.recipes {
        if !is_slug(&r.id) || !ids.insert(r.id.as_str()) {
            return err(format!("ID de receta no válido o repetido: {}", r.id));
        }
        if r.name.trim().is_empty() || r.steps.iter().all(|s| s.trim().is_empty()) {
            return err(format!("{} sin nombre o sin pasos", r.id));
        }
        if r.ingredients.len() < 2 || r.servings <= 0.0 {
            return err(format!("{} necesita ≥2 ingredientes y raciones > 0", r.id));
        }
        for i in &r.ingredients {
            if !c.ingredients.contains_key(&i.key) {
                return err(format!("{}: ingrediente desconocido {}", r.id, i.key));
            }
            if !(i.grams > 0.0 && i.grams <= MAX_GRAMS) {
                return err(format!("{}: cantidad no válida de {}", r.id, i.key));
            }
        }
    }
    for (id, p) in &c.photos {
        if !ids.contains(id.as_str()) {
            return err(format!("foto de receta inexistente: {id}"));
        }
        let file_ok = p.file.strip_suffix(".jpg").is_some_and(is_slug);
        if !file_ok
            || !PHOTO_SITES.iter().any(|s| p.source_url.starts_with(s))
            || p.license_url.as_deref().is_some_and(|u| !is_web_url(u))
        {
            return err(format!("foto de {id} con fichero o URL no válidos"));
        }
    }
    for (id, v) in &c.videos {
        if !ids.contains(id.as_str()) {
            return err(format!("vídeo de receta inexistente: {id}"));
        }
        if !is_slug(&v.id)
            || v.file != format!("{}.mp4", v.id)
            || v.poster != format!("{}.jpg", v.id)
            || !v.source_url.starts_with("https://commons.wikimedia.org/")
            || v.license_url.as_deref().is_some_and(|u| !is_web_url(u))
        {
            return err(format!("vídeo {} con fichero o URL no válidos", v.id));
        }
    }
    Ok(())
}

fn parse() -> AppResult<Catalog> {
    let bad = |e: serde_json::Error| AppError::State(format!("catálogo de recetas ilegible: {e}"));
    let ing: IngredientsFile = serde_json::from_str(INGREDIENTS_JSON).map_err(bad)?;
    let rec: RecipesFile = serde_json::from_str(RECIPES_JSON).map_err(bad)?;
    let photos: HashMap<String, RecipePhoto> = serde_json::from_str(PHOTOS_JSON).map_err(bad)?;
    let videos: VideosFile = serde_json::from_str(VIDEOS_JSON).map_err(bad)?;
    if ing.catalog_version != rec.catalog_version {
        return Err(AppError::State(
            "catálogo de recetas: versiones distintas".into(),
        ));
    }
    let c = Catalog {
        version: rec.catalog_version,
        ingredients: ing
            .ingredients
            .into_iter()
            .map(|d| (d.key.clone(), d))
            .collect(),
        recipes: rec.recipes,
        photos,
        videos: videos
            .videos
            .into_iter()
            .flat_map(|e| {
                let video = e.video;
                e.recipes.into_iter().map(move |r| (r, video.clone()))
            })
            .collect(),
    };
    validate(&c)?;
    Ok(c)
}

/// Catálogo incluido en la app, validado una vez.
pub fn catalog() -> AppResult<&'static Catalog> {
    static CATALOG: OnceLock<Result<Catalog, String>> = OnceLock::new();
    CATALOG
        .get_or_init(|| parse().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| AppError::State(e.clone()))
}

/// Ingredientes del recetario que citan un registro (fuente + ID en la fuente).
pub fn defs_for_source(
    source_id: &str,
    fdc_id: &str,
) -> AppResult<&'static [&'static RecipeIngredientDef]> {
    type ById = HashMap<&'static str, Vec<&'static RecipeIngredientDef>>;
    static INDEX: OnceLock<HashMap<&'static str, ById>> = OnceLock::new();
    let c = catalog()?;
    let index = INDEX.get_or_init(|| {
        let mut m: HashMap<&str, ById> = HashMap::new();
        for d in c.ingredients.values() {
            let by_id = m.entry(&d.source_id).or_default();
            by_id.entry(&d.fdc_id).or_default().push(d);
        }
        m
    });
    let found = index.get(source_id).and_then(|m| m.get(fdc_id));
    Ok(found.map_or(&[], Vec::as_slice))
}

/// Ingrediente de una receta, quizá adaptado (sustituido por otro registro del mismo rol).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Substitution {
    /// Posición del ingrediente en la receta.
    pub position: usize,
    /// Registro de alimento (id de `food`) que lo sustituye, con la misma cantidad.
    pub food_id: String,
}

/// Borrador del constructor a partir de la receta: `food_ids[i]` es el registro resuelto del
/// ingrediente i (o de su sustituto). Cantidades en g de porción comestible, sin redondear.
pub fn draft(r: &Recipe, c: &Catalog, food_ids: &[String]) -> MealDraft {
    MealDraft {
        format: r.format,
        servings: r.servings,
        ingredients: r
            .ingredients
            .iter()
            .zip(food_ids)
            .map(|(it, id)| BuilderIngredient {
                food_id: id.clone(),
                quantity: QuantityInput::grams(it.grams * r.servings),
                role: Some(c.def(&it.key).role),
                allocation: Vec::new(),
                locked: false,
            })
            .collect(),
        targets: Vec::new(),
        margin_pct: crate::domain::builder::model::DEFAULT_MARGIN_PCT,
    }
}

/// Pasos numerados para el campo «preparación» de la comida guardada.
pub fn instructions(r: &Recipe, notes: &[String]) -> String {
    let mut out: Vec<String> = r
        .steps
        .iter()
        .enumerate()
        .map(|(i, s)| format!("{}. {}", i + 1, s))
        .collect();
    for n in notes {
        out.push(format!("Adaptación: {n}"));
    }
    out.join("\n")
}

pub fn kind_tag(k: RecipeKind) -> &'static str {
    match k {
        RecipeKind::Bowl => "bowl",
        RecipeKind::Salad => "ensalada",
        RecipeKind::WarmPlate => "plato-caliente",
        RecipeKind::Spoon => "cuchara",
        RecipeKind::Wrap => "wrap",
        RecipeKind::Breakfast => "desayuno",
        RecipeKind::Snack => "snack",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalogo_incluido_valido_y_suficiente() {
        let c = catalog().unwrap();
        assert!(c.recipes.len() >= MIN_RECIPES, "{}", c.recipes.len());
        for r in &c.recipes {
            assert!(!r.steps.is_empty(), "{}", r.id);
            assert!(r.minutes > 0, "{}", r.id);
        }
        let kinds: HashSet<_> = c.recipes.iter().map(|r| r.kind).collect();
        assert_eq!(kinds.len(), 7);
        let names: HashSet<_> = c.recipes.iter().map(|r| r.name.to_lowercase()).collect();
        assert_eq!(names.len(), c.recipes.len(), "nombres repetidos");
        let light = [RecipeKind::Breakfast, RecipeKind::Snack];
        let count = |f: &dyn Fn(&Recipe) -> bool| c.recipes.iter().filter(|r| f(r)).count();
        assert!(count(&|r| light.contains(&r.kind)) >= 200);
        assert!(count(&|r| r.tags.iter().any(|t| t == "súper-chino")) >= 60);
    }

    /// Los elaborados cuya composición depende de la marca se dejan sin datos a propósito: los
    /// rellena el usuario. El resto lleva concepto del catálogo o datos propios, nunca ambos.
    #[test]
    fn alergenos_propios_solo_donde_no_hay_concepto() {
        let c = catalog().unwrap();
        let mut unknown: Vec<&str> = vec![];
        for d in c.ingredients.values() {
            assert!(
                d.origin.is_none() || d.concept_id.is_none(),
                "{} con datos duplicados",
                d.key
            );
            assert!(d.origin.is_some() || d.allergens.is_empty(), "{}", d.key);
            if d.origin.is_none() && d.concept_id.is_none() {
                unknown.push(&d.key);
            }
        }
        assert!(unknown.len() <= 18, "{unknown:?}");
        assert_eq!(
            c.def("barley-cooked").allergens,
            vec![Allergen::GlutenCereals]
        );
        assert!(c.def("rice-noodles-cooked").allergens.is_empty());
        assert_eq!(c.def("feta").allergens, vec![Allergen::Milk]);
    }

    #[test]
    fn conceptos_citados_existen_en_el_catalogo() {
        let conn = crate::db::open_in_memory();
        for d in catalog().unwrap().ingredients.values() {
            for cid in d.concept_id.iter().chain(&d.related_concept_ids) {
                let kind: String = conn
                    .query_row("SELECT kind FROM food WHERE id = ?1", [cid], |r| r.get(0))
                    .unwrap_or_else(|_| panic!("concepto inexistente {cid}"));
                assert_eq!(kind, "concept");
            }
        }
    }

    #[test]
    fn validacion_detecta_errores() {
        let c = catalog().unwrap();
        let mut bad = Catalog {
            version: c.version.clone(),
            ingredients: c.ingredients.clone(),
            recipes: vec![c.recipes[0].clone()],
            photos: HashMap::new(),
            videos: HashMap::new(),
        };
        bad.recipes[0].ingredients[0].grams = 0.0;
        assert!(validate(&bad).is_err());
        bad.recipes[0].ingredients[0].grams = 10.0;
        bad.recipes[0].ingredients[0].key = "no-existe".into();
        assert!(validate(&bad).is_err());
    }

    /// Duración en segundos según la cabecera `mvhd` (versión 0) de un MP4.
    fn mp4_seconds(bytes: &[u8]) -> f64 {
        let at = bytes.windows(4).position(|w| w == b"mvhd").expect("mvhd") + 4;
        assert_eq!(bytes[at], 0, "mvhd de versión distinta de 0");
        let u32_at = |o: usize| u32::from_be_bytes(bytes[at + o..at + o + 4].try_into().unwrap());
        f64::from(u32_at(16)) / f64::from(u32_at(12))
    }

    #[test]
    fn videos_incluidos_breves_y_sin_recetas_repetidas() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../public/recipe-videos");
        let credits = std::fs::read_to_string(dir.join("ATTRIBUTION.md")).unwrap();
        let file: VideosFile = serde_json::from_str(VIDEOS_JSON).unwrap();
        let mut recipes = HashSet::new();
        for e in &file.videos {
            let v = &e.video;
            let mp4 =
                std::fs::read(dir.join(&v.file)).unwrap_or_else(|_| panic!("falta {}", v.file));
            assert!(mp4_seconds(&mp4) < 60.0, "{} dura 60 s o más", v.file);
            assert!(dir.join(&v.poster).is_file(), "falta {}", v.poster);
            assert!(
                !v.author.trim().is_empty() && !v.license.trim().is_empty(),
                "{}",
                v.id
            );
            assert!(credits.contains(&v.source_url), "{} sin crédito", v.id);
            assert!(!e.recipes.is_empty(), "{} sin recetas", v.id);
            for r in &e.recipes {
                assert!(recipes.insert(r), "{r} tiene más de un vídeo");
            }
        }
    }

    /// `showsAnimalFoods` marca los vídeos en los que se ve carne, pescado, huevo o lácteos.
    #[test]
    fn recetas_vegetales_sin_videos_con_alimentos_animales() {
        let conn = crate::db::open_in_memory();
        let c = catalog().unwrap();
        let has_animal = |recipe: &str| {
            c.recipe(recipe).unwrap().ingredients.iter().any(|i| {
                let d = c.def(&i.key);
                let concept_origin = d.concept_id.as_ref().and_then(|cid| {
                    conn.query_row("SELECT origin FROM food WHERE id = ?1", [cid], |r| {
                        r.get::<_, Option<String>>(0)
                    })
                    .unwrap()
                });
                d.origin.is_some_and(|o| o != Origin::Plant)
                    || concept_origin.is_some_and(|o| o != "plant")
            })
        };
        assert!(has_animal("chicken-plate-veg") && !has_animal("black-bean-tacos"));
        let file: serde_json::Value = serde_json::from_str(VIDEOS_JSON).unwrap();
        for v in file["videos"].as_array().unwrap() {
            let shows = v["showsAnimalFoods"]
                .as_bool()
                .unwrap_or_else(|| panic!("{} sin showsAnimalFoods", v["id"]));
            for r in v["recipes"].as_array().unwrap() {
                let r = r.as_str().unwrap();
                assert!(!shows || has_animal(r), "{r} es vegetal y {} no", v["id"]);
            }
        }
    }

    #[test]
    fn borrador_conserva_cantidades_y_roles() {
        let c = catalog().unwrap();
        let r = c.recipe("lentil-stew").unwrap();
        let ids: Vec<String> = (0..r.ingredients.len()).map(|i| format!("f{i}")).collect();
        let d = draft(r, c, &ids);
        assert_eq!(d.ingredients.len(), r.ingredients.len());
        assert_eq!(d.ingredients[0].quantity.amount, r.ingredients[0].grams);
        assert_eq!(d.ingredients[0].role, Some(CulinaryRole::LegumeMixed));
        assert!(instructions(r, &[]).starts_with("1. "));
    }
}
