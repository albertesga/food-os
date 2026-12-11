## Context

Las fases 3-5 ya ofrecen: motor de cálculo puro (`domain/engine`), constructor y comidas versionadas (`meals_repo::evaluate`/`save_meal`), preferencias y restricciones (`preferences_repo::load_context` + `domain::preferences::evaluate`), mapeo curado concepto→USDA (`resources/concept-links-usda.csv`) y planificador sobre comidas guardadas. Las recetas deben reutilizar todo esto, no duplicarlo.

## Goals / Non-Goals

- Goals: ≥120 recetas originales con ingredientes citados a USDA; macros solo del motor; afinidad explicable; asesor con 10-20 ingredientes; guardar y planificar sin flujo nuevo.
- Non-Goals: editor de recetas, fotos de terceros sin licencia, recomendaciones con IA generativa, cifras científicas nuevas.

## Decisions

### 1. Recetas como recurso de solo lectura (capa: resources + domain)
`resources/recipes/ingredients.json` define claves de ingrediente (`chicken-breast-roasted` → `source_id`, `fdc_id`, `concept_id?`, `role`, `state`, nombre ES). `recipes.json` contiene las recetas, que referencian esas claves con gramos de porción comestible por ración. Se incrustan con `include_str!` y se validan al arrancar (y en test): claves existentes, gramos > 0, ≥1 paso, IDs únicos kebab-case. Ventaja: versionado en git, sin migración para el contenido, revisable. Alternativa descartada: tabla SQL sembrada (duplicaría datos y obligaría a migrar en cada ampliación).

### 2. Resolución y cálculo (capa: db)
`recipes_repo` resuelve cada ingrediente a `food.id` por `source_id + source_food_id` (registros importados, nunca conceptos). Construye un `MealDraft` (formato de plato de la receta, raciones, `QuantityInput` en g) y llama a `meals_repo::evaluate`. Si algún registro no está importado, la receta queda «Requiere importar <dataset>» y no muestra macros parciales como totales. La lista calcula energía y macros por ración de todas las recetas en una pasada y cachea el resultado en memoria (`AppState`) invalidado por la versión del catálogo de alimentos (recuento/última importación).

### 3. Afinidad (capa: domain/recipes/affinity.rs) — *criterio FOOD OS*, no científico
Para cada ingrediente se evalúa `preferences::evaluate` sobre sus `FoodFacts` (registro importado, o concepto si no hay registro).
- Si algún ingrediente está bloqueado (alergia, patrón, exclusión estricta) → `apta = false`, motivos listados, sin %.
- Puntuación por nivel: Favorito 1,0 · Me gusta 0,75 · Neutral 0,5 · No me gusta 0,1 (los mismos valores que `preferences::ranking::level_score`).
- Peso por ingrediente: `sqrt(gramos)` y ×0,5 para condimentos y grasas añadidas (evita que 5 g de aceite pesen como 150 g de pollo, sin ignorarlos).
- Afinidad = 100 × Σ wᵢsᵢ / Σ wᵢ, redondeada solo al mostrar. Se muestra con el desglose (qué ingredientes suben o bajan).
- Avisos de intolerancia no estricta: apta con aviso.
Se documenta en la UI como estimación de FOOD OS según tus preferencias.

### 4. Ingredientes preferidos y asesor (capa: db + domain/recipes/advisor.rs)
Migración `0010_recipes.sql`:
```sql
CREATE TABLE recipe_focus_ingredient (concept_id TEXT PRIMARY KEY REFERENCES food(id), position INTEGER NOT NULL, added_at TEXT NOT NULL);
CREATE TABLE meal_recipe_origin (meal_id INTEGER PRIMARY KEY REFERENCES meal(id), recipe_id TEXT NOT NULL, recipe_catalog_version TEXT NOT NULL, created_at TEXT NOT NULL);
```
Los preferidos son conceptos del catálogo (los 137 que ya conoce el usuario). Máximo 20 (validado en `commands` y en domain); con menos de 10 la UI avisa pero funciona.
Asesor: para cada receta apta, `cobertura` = fracción del peso (sin condimentos) aportada por ingredientes cuyo concepto es preferido; `puntuación = 0,6·cobertura + 0,4·afinidad/100`. Devuelve top N con: ingredientes preferidos que usa, los que faltan, y **adaptaciones**: para cada ingrediente no preferido cuyo rol coincide con un preferido no usado (y apto), propone «sustituir X por Y (misma cantidad)». La sustitución nunca se aplica sola: el usuario la acepta, se reconstruye el borrador y el motor recalcula. Los pasos de la receta se muestran tal cual, con una nota de la sustitución.

### 5. Guardar y planificar
«Guardar como comida» → `meals_repo::save_meal` con nombre, `instructions` = pasos numerados, etiqueta `receta` + tipo, y fila en `meal_recipe_origin`. La comida queda en Mis comidas y es planificable sin cambios en el planificador. «Abrir en el constructor» pasa el borrador al constructor existente.

### 6. Imágenes (decisión de Tito, 2026-12-11)
Foto real con licencia libre cuando exista; si no, ilustración. Fuente única: Wikimedia Commons (CC0, dominio público, CC BY, CC BY-SA; nunca NC/ND). Unsplash y Pexels se descartan porque su licencia no permite redistribuir una colección dentro de otra app. Cada foto se elige por búsqueda en la API de Commons y revisión visual; se guarda reducida (≤ 500 px, JPEG) en `public/recipe-photos/` y su atribución (título, autor, licencia, URL de licencia y de la página) en `resources/recipes/photos.json`. La app muestra autor y licencia con enlace junto a la foto y la rotula como «foto ilustrativa de un plato similar» (no es la receta exacta). Los créditos completos van en `public/recipe-photos/ATTRIBUTION.md`. Sin foto apta: ilustración SVG generada en el frontend con un sector igual por cada grupo presente (no representa proporciones ni superficie), rotulada «Ilustración». CSP sin cambios (`img-src 'self' data:`).

### 7. Frontend
`src/features/recipes/`: `RecipesView` (lista con filtros, orden por afinidad, tarjeta con ilustración, % y kcal/proteína), `RecipeDetail` (ingredientes con cantidades y procedencia, macros del motor, distribución de macros y composición del plato por separado, pasos, guardar/abrir en constructor), `FocusIngredients` (selector de 10-20 conceptos), `AdvisorPanel`. El frontend no recalcula nada.

## Risks / Trade-offs

- FDC ID erróneo o registro poco representativo → test contra los ZIP + descripción USDA visible en el detalle.
- Cálculo de 120+ recetas en cada apertura → caché en memoria; medir (objetivo < 1 s).
- Contenido extenso escrito a mano → validación estructural automática; revisión por muestreo de energía por ración (rango plausible 150-1200 kcal) en test.

## Migration Plan

`0010_recipes.sql` solo crea tablas nuevas; no toca datos existentes. Reversible borrando ambas tablas.
