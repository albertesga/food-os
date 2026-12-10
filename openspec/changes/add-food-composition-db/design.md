# Design

## Context

- Ver `proposal.md` (Why). Persistencia: `rusqlite` solo en `db/` (ADR 0001), migraciones `NNNN_*.sql` con `PRAGMA user_version`; una migración publicada no se edita.
- La Fase 1 creó `food` (id slug, `name_es`, `category`, `culinary_role`, `origin`, `emoji`, `sort_order`) + `food_allergen`, y tablas que la referencian (`food_preference`, `food_exclusion`, `food_allergy`, `food_intolerance`). 137 filas, sin nutrientes.
- El repositorio es **público**. Licencias verificadas (2026-12-10):
  - USDA FoodData Central: "public domain and not copyrighted", CC0 1.0 (FDC API Guide). Descargas JSON: Foundation ≈ 9 MB, SR Legacy ≈ 205 MB, FNDDS ≈ 64 MB, Branded ≈ 3 GB (descomprimidos).
  - Open Food Facts: base de datos ODbL, contenidos DbCL, imágenes CC BY-SA; exige atribución (página "License: be on the legal side" de la documentación de la API).
  - BEDCA: "no puede ser reproducida sin clara indicación de la fuente original", cita "AESAN/BEDCA Base de Datos Española de Composición de Alimentos v1.0 (2010)", datos no modificables en su significado; uso no personal/educativo/no comercial requiere autorización expresa (bedca.net/bdpub/UsoBD.pdf). Sin descarga masiva oficial (datos.gob.es, solicitud sin respuesta de formato).
- Los ZIP JSON de USDA (Foundation 2026-10-29, SR Legacy 2018-04, FNDDS 2024-10-31) se descargaron de fdc.nal.usda.gov el 2026-12-10 y se inspeccionaron: claves raíz `FoundationFoods`, `SRLegacyFoods`, `SurveyFoods`; cada alimento con `fdcId`, `description`, `dataType`, `publicationDate`, `foodCategory.description` o `wweiaFoodCategory.wweiaFoodCategoryDescription`, `foodPortions[]` (`gramWeight`, `amount`, `measureUnit`, `modifier`, `portionDescription`) y `foodNutrients[]` (`nutrient.{id, number, name, unitName}`, `amount`, `foodNutrientDerivation.{code, description}`). En Foundation, solo 95 de 424 alimentos traen energía 1008; 279 traen energía Atwater (2047 general, 2048 específica).
- No hay acceso de red a bedca.net ni openfoodfacts.org desde el entorno de desarrollo: el lector OFF se escribe contra `data-fields.txt` y se prueba con fixtures sintéticos marcados como tales.

## Goals / Non-Goals

Goals: esquema normalizado y extensible; importación segura y trazable en streaming; búsqueda < 200 ms; reglas deterministas en `domain/` con tests.

Non-Goals: recalcular energía a partir de macros (se guarda la energía que declara la fuente); conversión crudo↔cocinado; sincronización en la nube.

## Decisions

### D1. Ampliar `food` en vez de crear otra tabla de alimentos (capa: db)
`ALTER TABLE food ADD COLUMN …` para: `kind` (`concept|generic|branded|custom`, default `concept`), `preparation_state` (default `unspecified`, FK a `food_preparation_state`), `basis` (`per_100g|per_100ml`), `concept_id` (FK `food`, vínculo explícito a un concepto de catálogo), `scientific_name`, `brand`, `subcategory_id`, `food_group_id`, `source_id` (FK `food_source`, default `foodos-catalog`), `source_food_id`, `obtained_at`, `source_updated_at`, `verification_status`, `quality` (`A|B|C|D`), `confidence` (`high|medium|low`), `edible_portion_pct`, `derived_from_food_id`, `superseded_by_food_id`, `import_job_id`, `name_norm`, `created_at`.
- Por qué: las FK de preferencias, exclusiones y alergias de la Fase 1 siguen intactas y los 137 conceptos quedan como filas `concept` sin tocar.
- Alternativa descartada: tabla `food_item` separada; duplicaría identidad, alérgenos y preferencias.
- Los IDs nuevos son `"<fuente>:<id-fuente>"` (`usda-fdc:171287`, `off:3017620422003`) y, si hay conflicto de versión, `…@v2`; personalizados `custom:<n>`.
- `list_foods` del onboarding filtra `kind = 'concept'` (comportamiento de Fase 1 sin cambios).

### D2. Nutrientes fila-por-valor (capa: db + domain)
- `nutrient_definition(code PK, name_es, unit, nutrient_group, infoods_tag, sort_order)`. Códigos estables en inglés snake_case (`energy_kcal`, `protein`, `carbohydrate_total`, `carbohydrate_available`, `sugars`, `fat_total`, `fat_saturated`, `fat_monounsaturated`, `fat_polyunsaturated`, `fiber`, `sodium`, `salt`, `calcium`, …, `vitamin_b12`). Unidades: `kcal`, `kJ`, `g`, `mg`, `µg`. `carbohydrate_total` (por diferencia, incluye fibra: USDA) y `carbohydrate_available` (definición UE 1169/2011 anexo I) son nutrientes distintos; nunca se convierten entre sí.
- El mapeo de códigos externos a canónicos vive en Rust (`import/usda.rs`, `import/off.rs`), verificado contra los ID de nutriente reales del JSON de USDA (p. ej., 1003 proteína, 1004 grasa total, 1005 HC por diferencia, 1008 energía kcal, 1062 energía kJ, 2000 azúcares totales, 1079 fibra, 1093 sodio, 1258/1292/1293 grasas saturada/mono/poli, 1106 vitamina A RAE, 1114 vitamina D µg, 1109 vitamina E, 1185 vitamina K1, 1177 folato). Alternativas por orden cuando falta el principal: energía 1008 → 2048 → 2047 (la derivación registra cuál), azúcares 2000 → 1063, fibra 1079 → 2033, grasa 1004 → 1085.
- `food_nutrient(food_id, nutrient_code, value REAL NULL, status, derivation, PRIMARY KEY(food_id, nutrient_code))` con `status ∈ {reported, calculated, label, trace, below_detection, not_available}` (`reported` = valor dado por la fuente; su derivación original, p. ej. "USDA A: Analytical", se guarda literal en `derivation`); `CHECK (value IS NOT NULL OR status IN ('trace','below_detection','not_available'))`. Triggers `BEFORE UPDATE`/`BEFORE DELETE` → `RAISE(ABORT)`.
- Conversión de unidades solo dentro de masa (g↔mg↔µg) y kJ/kcal no se convierten: si la fuente da solo kJ se guarda solo kJ. Excepción: OFF expresa minerales/vitaminas en g (data-fields.txt) → se convierten a mg/µg canónicos.
- Sal↔sodio: `salt = sodium × 2,5` [EU1169-I-11], solo cuando falta uno de los dos, con `status = calculated`. Referencia nueva en `fitness-science/references/food-composition.md`.

### D3. Clasificación, porciones, rendimientos y retención (capa: db)
- `food_category(id, name_es, parent_id)` — sembrada con las 13 categorías de la Fase 1; subcategorías como hijos. `food_group(id, name, source_id)` — grupos de las fuentes (p. ej., categoría USDA, categoría OFF) creados al importar; no se inventan agrupaciones.
- `food_preparation_state(code, name_es)`: `unspecified, raw, cooked, boiled, grilled, roasted, fried, drained, frozen, dried, as_sold`.
- `food_alias(food_id, alias, alias_norm, lang)`, `food_barcode(barcode, food_id, PK(barcode, food_id))` con validación GS1 (dígito de control módulo 10) en domain.
- `food_portion(id, food_id, label, amount, unit, gram_weight, source_id)`; `cooking_yield(id, raw_food_id, cooked_food_id, method, yield_pct, source_id, source_ref)`; `nutrient_retention_factor(id, food_group_id, preparation_state, nutrient_code, retention_pct, source_id, source_ref)`. Tablas vacías salvo lo que traiga una fuente.
- `food_favorite(food_id PK, created_at)`.

### D4. Fuentes, prioridad y calidad (capa: domain + db)
`food_source(id, name, source_type, license, license_url, attribution, redistribution, priority, homepage)` sembrada con: `foodos-catalog`, `bedca` (tipo `official_generic_local`), `usda-fdc-foundation` y `usda-fdc-sr-legacy` (`official_analytical`), `usda-fdc-fndds` (`official_compiled`), `usda-fdc-branded` (`manufacturer_label`), `off` (`crowdsourced`), `user` (`user_entered`).
`domain::composition::priority::rank(records, context)` ordena: verificación `verified` primero dentro de tipo 1; tipo de fuente según la regla del spec; con código de barras, `manufacturer_label` > genéricos; desempates por fecha de obtención más reciente y luego ID (determinista). Calidad y confianza iniciales por tipo de fuente (tabla en `domain`), editables solo creando versión.

### D5. Motor de importación (capa: domain para normalizar/validar; `import/` para leer formatos; db para escribir)
- Trait `RecordReader: Iterator<Item = Result<RawFoodRecord, RowError>>` por formato: `canonical_csv` (crate `csv`, cabeceras `name, preparation_state, basis, brand, barcode, category, source_food_id, <nutrient_code>[unit]`), `canonical_json` (array o JSONL), `usda_json` (streaming con `serde_json::Deserializer` + `DeserializeSeed` sobre el array `FoundationFoods|SRLegacyFoods|SurveyFoods|BrandedFoods`), `off_csv` (TSV de exportación) y `off_jsonl`.
- `domain::composition::normalize` convierte `RawFoodRecord` → `CanonicalFood` (unidades, estado, nombre normalizado) y `validate` devuelve errores por campo (no negativos, finitos, ≤ 100 g/100 g, azúcares ≤ carbohidratos, saturada ≤ grasa, GTIN válido).
- `db::foods_repo::ImportWriter` escribe en lotes de 1 000 por transacción, detecta duplicados (fuente + ID fuente → compara valores), conflictos (política `skip` por defecto | `new_version`), y posibles duplicados (código de barras o `name_norm`+estado+marca en otra fuente) como incidencia `warning`.
- `food_import_job` + `food_import_issue(job_id, row_ref, kind ∈ {error, duplicate, conflict, possible_duplicate}, field, message)` y recuento de nutrientes faltantes por código (JSON en el job).
- El estado de preparación de USDA/OFF se infiere solo de campos estructurados o de palabras explícitas de la descripción de la fuente ("raw", "cooked", "boiled", "dry"…); si no, `unspecified`. Nunca se infiere de otro registro.
- Comando `import_food_file(source_id, format, conflict_policy, license_accepted)`: el **backend** abre el diálogo nativo con `tauri-plugin-dialog` (API Rust `DialogExt`), lee el fichero y ejecuta la importación en un hilo; la webview nunca envía rutas. Progreso por `get_import_job(id)` (sondeo). Sin permisos nuevos en `capabilities/` (los permisos del plugin solo aplican a su API JS, que no se usa).

### D6. Búsqueda (capa: db + domain)
- Tabla virtual FTS5 `food_fts(name, aliases, brand, content='')` con tokenizer `unicode61 remove_diacritics 2` y consultas por prefijo (`term*`); mantenida por la capa de escritura. Filtros por columnas indexadas (`kind`, `category`, `food_group_id`, `preparation_state`, `source_id`, `brand`) y `food_barcode(barcode)`.
- Filtros nutricionales en `domain::composition::claims` (umbrales del Reglamento (CE) 1924/2006, anexo, [EU1924]) aplicados en SQL con los valores de `food_nutrient` vía `JOIN` pivotado sobre los nutrientes requeridos; % de energía de proteína con 4 kcal/g y grasas saturadas con 9 kcal/g [EU1169-XIV] sobre la energía declarada en kcal. Si falta energía en kcal o el nutriente, no cumple. Sólidos/líquidos según `basis`.
- Índices: `food(kind)`, `food(category)`, `food(preparation_state)`, `food(source_id, source_food_id)` UNIQUE parcial, `food(brand)`, `food(concept_id)`, `food_nutrient(nutrient_code, value)`.
- Rendimiento verificado con un test `#[ignore]` de 500 000 filas sintéticas.

### D7. Alimentos personalizados (capa: domain + db)
- `create_custom_food(input)`: normaliza etiqueta por ración → por 100 g/ml (`valor × 100 / ración`), guarda la porción, calcula sal/sodio si falta uno.
- `correct_food(food_id, changes)`: crea `custom:<n>` con `derived_from_food_id` = original, copia los valores no cambiados con su derivación original y marca el original con `superseded_by_food_id` (único campo de procedencia que se puede actualizar; un trigger impide cambiar el resto de columnas de procedencia de filas no `concept`).
- `duplicate_food(food_id)`: igual, sin marcar sustitución.

### D8. Frontend (capa: frontend)
`src/features/food-db/`: `FoodSearch` (buscador, filtros, resultados paginados con fuente, estado de preparación y aviso de colaborativo), `FoodDetail` (nutrientes con "sin dato", procedencia, licencia, porciones, vincular a concepto, duplicar/corregir/favorito), `ImportWizard` (fuente → licencia → formato → política de conflicto → progreso → informe), `CustomFoodForm` (Zod), `SourcesPage` (atribuciones). Navegación simple en `App.tsx` entre "Configuración" (onboarding/ajustes) y "Base de alimentos". El frontend no calcula nada nutricional: solo muestra y redondea.

### D9b. Datasets incluidos (capa: data + import)
`data/usda/` contiene los ZIP oficiales sin modificar y `data/README.md` (URL, fecha de descarga, SHA-256, licencia CC0, cita recomendada). Se incrustan con `include_bytes!` (sin tocar `tauri.conf.json`) y el comando `import_bundled_dataset(dataset_id)` los importa por streaming desde el ZIP en memoria. Un test importa Foundation real completo.

### D9. Sin red (decidido por Tito, 2026-12-10)
La Fase 2 importa solo ficheros descargados por el usuario. No hay adaptadores de API ni cliente HTTP; las API de USDA FDC y Open Food Facts quedan para una fase posterior con su propio ADR.

## Risks / Trade-offs

- [Formato real de USDA/OFF distinto al documentado] → parsers tolerantes (campos desconocidos ignorados, errores por fila); tarea de verificación con un fichero real descargado por Tito antes de archivar.
- [Mapeo de números de nutriente USDA erróneo] → mapeo en una sola tabla, test que compara con un extracto real de `nutrient.csv`; hasta entonces marcado "pendiente de verificar".
- [Bases grandes (USDA Branded, 3 GB)] → streaming + lotes; FTS sin contenido duplicado.
- [Licencia OFF ODbL share-alike] → los datos solo se guardan en local; si en el futuro se exportan/redistribuyen, deben ir bajo ODbL con atribución (documentado en `docs/data-sources.md`).
- [Usuario sin datos tras instalar] → pantalla vacía con instrucciones para descargar e importar USDA Foundation/SR Legacy.

## Migration Plan

`0003_food_composition.sql`: solo `CREATE` y `ALTER TABLE … ADD COLUMN` + seeds de referencia (fuentes, estados, nutrientes, categorías, mapeos de códigos). Rellena `name_norm` de los 137 conceptos. Test de migración sobre una base de Fase 1 con preferencias/alergias: todo se conserva. Rollback: no destructivo; versiones anteriores de la app ignoran columnas/tablas nuevas.

## Open Questions

- Formato de exportación de BEDCA (XML de su servicio de consulta): se añadirá un adaptador cuando haya un fichero real.
