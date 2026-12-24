use super::*;
use crate::commands::food_db::first_run_import;
use crate::db::open_in_memory;
use crate::import::bundled;
use std::io::Read;
use std::sync::OnceLock;

/// FDC IDs presentes en un ZIP USDA incluido (búsqueda de `"fdcId": N` sin parsear el JSON).
fn fdc_ids(dataset: &str) -> HashSet<String> {
    let d = bundled::find(dataset).unwrap();
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(d.bytes)).unwrap();
    let mut s = String::new();
    z.by_index(0).unwrap().read_to_string(&mut s).unwrap();
    let mut out = HashSet::new();
    let pat = "\"fdcId\":";
    let mut rest = s.as_str();
    while let Some(i) = rest.find(pat) {
        rest = &rest[i + pat.len()..];
        let n: String = rest
            .trim_start()
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .collect();
        out.insert(n);
    }
    out
}

#[test]
fn todos_los_fdc_id_existen_en_los_zip_incluidos() {
    let foundation = fdc_ids("usda-foundation-2026-10");
    let sr = fdc_ids("usda-sr-legacy-2018-04");
    for d in catalog().unwrap().ingredients.values() {
        let set = match d.source_id.as_str() {
            "usda-fdc-foundation" => &foundation,
            _ => &sr,
        };
        assert!(
            set.contains(&d.fdc_id),
            "{} → {} {}",
            d.key,
            d.source_id,
            d.fdc_id
        );
    }
}

/// BD con Foundation + SR Legacy importadas (las bases del primer arranque).
fn imported() -> &'static std::sync::Mutex<Connection> {
    static DB: OnceLock<std::sync::Mutex<Connection>> = OnceLock::new();
    DB.get_or_init(|| {
        let c = open_in_memory();
        first_run_import(&c, &crate::commands::food_db::FIRST_RUN).unwrap();
        std::sync::Mutex::new(c)
    })
}

/// Copia independiente de `imported()`, para pruebas que escriben.
pub(crate) fn imported_copy() -> Connection {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("foodos-test-{}-{n}.db", std::process::id()));
    let _ = std::fs::remove_file(&path);
    imported()
        .lock()
        .unwrap()
        .execute("VACUUM INTO ?1", [path.to_str().unwrap()])
        .unwrap();
    let c = Connection::open(&path).unwrap();
    // Con el diario en memoria se puede borrar ya el fichero: vive hasta cerrar la conexión.
    c.execute_batch(
        "PRAGMA journal_mode = MEMORY; PRAGMA foreign_keys = ON; PRAGMA recursive_triggers = ON;",
    )
    .unwrap();
    let _ = std::fs::remove_file(&path);
    c
}

#[test]
fn sin_bases_importadas_no_hay_valores() {
    let c = open_in_memory();
    let all = list(&c).unwrap();
    assert!(all.len() >= recipes::MIN_RECIPES);
    assert!(all
        .iter()
        .all(|r| r.per_serving.is_none() && !r.missing_sources.is_empty()));
    let d = detail(&c, "lentil-stew", &[]).unwrap();
    assert!(d.evaluation.is_none());
    // Sin preferencias: todo neutral → 50 %.
    assert!((d.fit.affinity_pct.unwrap() - 50.0).abs() < 1e-9);
    let mut c = c;
    let e = save_as_meal(
        &mut c,
        SaveRecipeInput {
            recipe_id: "lentil-stew".into(),
            ..Default::default()
        },
    )
    .unwrap_err();
    assert!(e.to_string().contains("Importa"), "{e}");
}

#[test]
fn todas_las_recetas_se_calculan_con_valores_plausibles() {
    let c = imported().lock().unwrap();
    let t = std::time::Instant::now();
    let all = list(&c).unwrap();
    let first = t.elapsed();
    for r in &all {
        assert!(
            r.missing_sources.is_empty(),
            "{}: {:?}",
            r.id,
            r.missing_sources
        );
        let n = r.per_serving.as_ref().unwrap_or_else(|| panic!("{}", r.id));
        let kcal = n
            .energy_kcal
            .unwrap_or_else(|| panic!("{} sin energía", r.id));
        assert!((80.0..=1200.0).contains(&kcal), "{}: {kcal} kcal", r.id);
        assert!(n.protein_g.is_some(), "{}", r.id);
    }
    let t = std::time::Instant::now();
    list(&c).unwrap();
    let cached = t.elapsed();
    eprintln!("lista: primera {first:?}, con caché {cached:?}");
}

#[test]
fn preferencias_cambian_afinidad_y_alergia_bloquea() {
    let c = imported().lock().unwrap();
    c.execute(
        "INSERT OR REPLACE INTO food_preference (food_id, level, updated_at) VALUES ('chicken-breast', 'love', '2026-12-11T00:00:00Z')",
        [],
    )
    .unwrap();
    let pollo = detail(&c, "chicken-plate-veg", &[]).unwrap();
    assert!(pollo.fit.affinity_pct.unwrap() > 50.0);
    assert!(pollo.fit.raises.iter().any(|n| n.contains("pollo")));
    c.execute("INSERT INTO food_allergy (allergen) VALUES ('fish')", [])
        .unwrap();
    let salmon = detail(&c, "salmon-asparagus-plate", &[]).unwrap();
    assert!(!salmon.fit.suitable);
    assert_eq!(salmon.fit.affinity_pct, None);
    assert!(
        salmon
            .fit
            .blocks
            .iter()
            .any(|b| b.message.contains("alergia")),
        "{:?}",
        salmon.fit
    );
    // Con alergias, los registros sin revisar piden revisión pero no son «No apta».
    let veg = detail(&c, "gazpacho", &[]).unwrap();
    assert!(veg.fit.blocks.is_empty(), "{:?}", veg.fit.blocks);
    assert!(veg.fit.affinity_pct.is_some());
    c.execute("DELETE FROM food_allergy", []).unwrap();
    c.execute("DELETE FROM food_preference", []).unwrap();
}

#[test]
fn preferidos_recomiendan_y_adaptan() {
    let mut c = imported().lock().unwrap();
    let focus: Vec<String> = [
        "chicken-breast",
        "quinoa",
        "avocado",
        "spinach",
        "chickpeas",
        "sweet-potato",
        "salmon",
        "tomato",
        "lemon",
        "egg",
        "tofu",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    let f = set_focus(&mut c, &focus).unwrap();
    assert_eq!(f.len(), 11);
    let recs = recommend(&c, 20).unwrap();
    assert!(!recs.is_empty());
    assert!(recs[0].coverage > 0.3, "{:?}", recs[0].coverage);
    assert!(!recs[0].recipe.focus_uses.is_empty());
    // El pollo ya es preferido: propone cambiar la patata por quinoa (mismo rol, misma cantidad).
    let d = detail(&c, "chicken-plate-veg", &[]).unwrap();
    let a = d
        .adaptations
        .iter()
        .find(|a| a.adaptation.to_concept_id == "quinoa");
    if let Some(a) = a {
        let sub = Substitution {
            position: a.adaptation.position,
            food_id: a.to_food_id.clone().unwrap(),
        };
        let adapted = detail(&c, "chicken-plate-veg", std::slice::from_ref(&sub)).unwrap();
        assert!(adapted.ingredients[sub.position].substituted);
        assert_eq!(adapted.ingredients[sub.position].grams, a.adaptation.grams);
        let saved = save_as_meal(
            &mut c,
            SaveRecipeInput {
                recipe_id: "chicken-plate-veg".into(),
                substitutions: vec![sub],
                name: None,
            },
        )
        .unwrap();
        assert!(saved.tags.contains(&"receta".to_string()));
        let origin: String = c
            .query_row(
                "SELECT recipe_id FROM meal_recipe_origin WHERE meal_id = ?1",
                [saved.id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(origin, "chicken-plate-veg");
    } else {
        panic!("sin adaptación propuesta: {:?}", d.adaptations);
    }
    // Límite de 20.
    let many: Vec<String> = c
        .prepare("SELECT id FROM food WHERE kind = 'concept' LIMIT 21")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert!(set_focus(&mut c, &many)
        .unwrap_err()
        .to_string()
        .contains("20"));
    set_focus(&mut c, &[]).unwrap();
}

#[test]
fn guardar_receta_crea_comida_con_preparacion() {
    let mut c = imported().lock().unwrap();
    let m = save_as_meal(
        &mut c,
        SaveRecipeInput {
            recipe_id: "gazpacho".into(),
            ..Default::default()
        },
    )
    .unwrap();
    let r = catalog().unwrap().recipe("gazpacho").unwrap();
    assert_eq!(m.name, r.name);
    assert!(m.instructions.as_deref().unwrap().starts_with("1. "));
    assert_eq!(m.version.draft.ingredients.len(), r.ingredients.len());
}

#[test]
fn marcar_receta_preferida_o_descartada() {
    let c = open_in_memory();
    let mark = |id: &str| {
        list(&c)
            .unwrap()
            .into_iter()
            .find(|r| r.id == id)
            .unwrap()
            .preference
    };
    assert_eq!(mark("gazpacho"), None);
    set_preference(&c, "gazpacho", Some(RecipePreference::Favorite)).unwrap();
    assert_eq!(mark("gazpacho"), Some(RecipePreference::Favorite));
    set_preference(&c, "gazpacho", Some(RecipePreference::Dislike)).unwrap();
    assert_eq!(
        detail(&c, "gazpacho", &[]).unwrap().preference,
        Some(RecipePreference::Dislike)
    );
    set_preference(&c, "gazpacho", None).unwrap();
    set_preference(&c, "gazpacho", None).unwrap();
    assert_eq!(mark("gazpacho"), None);
    assert!(set_preference(&c, "no-existe", Some(RecipePreference::Favorite)).is_err());
    let foods: i64 = c
        .query_row("SELECT COUNT(*) FROM food_preference", [], |r| r.get(0))
        .unwrap();
    assert_eq!(foods, 0);
}

#[test]
fn comida_de_una_receta_retirada_usa_su_copia() {
    let mut c = imported_copy();
    let m = save_as_meal(
        &mut c,
        SaveRecipeInput {
            recipe_id: "gazpacho".into(),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(m.recipe_id.as_deref(), Some("gazpacho"));
    let other = save_as_meal(
        &mut c,
        SaveRecipeInput {
            recipe_id: "lentil-stew".into(),
            ..Default::default()
        },
    )
    .unwrap();
    // El origen es inmutable: se simula una versión anterior insertando otro ID.
    c.execute_batch("DROP TRIGGER meal_recipe_origin_no_update")
        .unwrap();
    c.execute(
        "UPDATE meal_recipe_origin SET recipe_id = 'tofu-poke-bowl' WHERE meal_id = ?1",
        [other.id],
    )
    .unwrap();
    assert_eq!(meals_repo::recipe_id_of(&c, other.id).unwrap(), None);
    assert_eq!(meals_repo::recipe_id_of(&c, m.id).unwrap(), m.recipe_id);
}
