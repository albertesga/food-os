# Design

## Contexto

- Cada entrada del plan (Fase 7) apunta a una `meal_version` inmutable cuyo `engine_result_json` contiene, por ingrediente, `entered`, `edible_as_weighed`, `record_amount`, la `conversion` (rendimiento de cocción con su origen) y los `steps`. Es la única fuente de cantidades: la lista no recalcula con datos actuales de alimentos.
- Fase 5: `pantry_item(food_id, quantity_g)` y `food_user_attribute.price_per_kg`/`prep_minutes`. Se reutilizan; no se duplican tablas.
- Plugin `dialog` ya inicializado y usado desde Rust (importación Fase 2): exportar no requiere capabilities ni dependencias.

## Capas

| Pieza | Capa |
|---|---|
| Medida de compra por uso, agregación, agrupación, descuento de despensa | `domain/shopping/{quantity,aggregate,groups}.rs` |
| Export Markdown/CSV (texto determinista, escapado CSV) | `domain/shopping/export.rs` |
| Batch cooking: candidatos, agrupación por alimento y método, tareas | `domain/prep/batch.rs` |
| Fichas de seguridad alimentaria y selección por alimento/método | `domain/prep/safety.rs` + `data/food-safety/guidance.json` (embebido con `include_str!`) |
| Costes por uso, comida, día, semana y comparación | `domain/shopping/cost.rs` |
| Persistencia | `db/shopping_repo.rs`, `db/prep_repo.rs` + `migrations/0007_shopping_meal_prep.sql` |
| IPC fino (incluye guardar fichero vía `tauri_plugin_dialog` + `std::fs::write`) | `commands/shopping.rs`, `commands/prep.rs` |
| UI | `src/features/shopping/`, `src/features/prep/`, `src/lib/shopping.ts`, `src/lib/prep.ts` |

Sin capabilities nuevas, sin dependencias nuevas, sin cambios de CSP. Sin fórmulas científicas nuevas.

## Medida de compra (por uso)

Factor de raciones de la entrada = raciones entrada / raciones versión. Para cada ingrediente:
1. Si el registro está por 100 ml → medida `ml` (sin conversión).
2. Gramos comestibles en crudo: si la conversión es `RawRecordWeighedCooked` → `record_amount`; si no hay conversión y el estado pesado no es cocinado → `edible_as_weighed`; si se pesó cocinado sin conversión (registro cocinado) → busca rendimiento del registro (`cooking_yield` con el registro como cocinado) o el `user_yield_pct` de la cantidad; si existe, crudo = cocinado × 100 / rendimiento; si no, la medida queda `cooked_edible` con aviso «sin rendimiento: compra según tu experiencia».
3. Peso en compra: si el registro tiene `edible_portion_pct` → crudo / (pct/100), medida `as_purchased`; si no, medida `raw_edible` («parte comestible; el registro no da % de desperdicio»). Escurridos con etiqueta → peso neto con líquido (`entered`).
4. Cada paso guarda su origen (fuente del rendimiento, registro, usuario).

Agregación: clave = (alimento, medida). Usos de distintas medidas para el mismo alimento se muestran como sublíneas separadas en la misma tarjeta, nunca sumadas. Nº de usos = nº de (entrada, ingrediente).

## Grupos

`vegetables | fruit | meat_poultry | fish_seafood | dairy | grains | legumes | oils_fats | other`. Orden: override del usuario → `food.category` (o la del concepto) con tabla fija (verduras y tubérculos → verduras; cereales → cereales; huevos, proteínas vegetales, frutos secos, salsas → otros…) → `food_group` USDA por nombre exacto (Poultry/Beef/Pork/Lamb… → carne; Finfish and Shellfish → pescado; Dairy and Egg → lácteos; Vegetables → verduras; Fruits → fruta; Cereal Grains and Pasta, Baked, Breakfast Cereals → cereales; Legumes → legumbres; Fats and Oils → aceites) → otros. Criterio de FOOD OS para ordenar la compra; no es una clasificación nutricional.

## Esquema (0007)

- `shopping_list(id, name, scope 'day'|'week'|'entries'|'plan'|'manual', date_from, date_to, favorite 0/1, source_list_id NULL, created_at, updated_at)`.
- `shopping_list_source(list_id, plan_entry_id, meal_version_id, servings)`: qué se usó al generar (instantánea).
- `shopping_list_item(id, list_id, food_id NULL, label, group_code, measure 'as_purchased'|'raw_edible'|'cooked_edible'|'ml'|'unit'|'free', required_qty NULL (calculada), uses INT, uses_json, manual_qty NULL, pantry_qty_at_generation, status 'need'|'available'|'purchased'|'used', purchased_qty NULL, removed 0/1, origin 'plan'|'manual', notes, sort_order, updated_at)`. Calculada y manual se guardan aparte: cambiar cantidad no pierde el cálculo.
- `shopping_food_pref(food_id PK, group_code NULL, preferred_unit NULL)`.
- `pantry_movement(id, food_id, delta_g, kind 'purchase'|'use'|'adjust', list_item_id NULL, created_at)`: solo INSERT (trigger). `pantry_item.quantity_g` sigue siendo el stock actual.
- `food_price(id, food_id, price REAL >0, per 'kg'|'l', currency TEXT, source_note, recorded_at)`: solo INSERT; vigente = último. Si no hay, se usa `food_user_attribute.price_per_kg` (etiqueta «precio de Preferencias»).
- `prep_batch(id, food_id NULL, label, method, prepared_on 'YYYY-MM-DD', quantity_g >0, storage 'fridge'|'freezer'|'pantry'|'other', expires_on NULL, guidance_id NULL, notes, created_at)`: inmutable (triggers UPDATE/DELETE).
- `prep_batch_meal(batch_id, plan_entry_id NULL, meal_id NULL)`: comidas destino, solo INSERT.
- `prep_batch_event(id, batch_id, kind 'consumed'|'discarded'|'note', note, created_at)`: solo INSERT.

## Seguridad alimentaria

`data/food-safety/guidance.json`, versionado en el repo, cada ficha con `id, title_es, applies_to {categories, states, keywords}, fridge, freezer, quality_only_freezer, conditions, handling[], source {name, publisher, url, retrieved_on}`. Contenido verificado el 2026-12-10:
- FoodSafety.gov Cold Food Storage Chart: nevera ≤ 40 °F (4 °C), congelador ≤ 0 °F (−18 °C); tiempos de congelador solo de calidad. Sobras de carne o ave cocinada 3–4 días / 2–6 meses; sopas y guisos 3–4 días / 2–3 meses; huevos duros 1 semana / no congelar. Arroz, pasta, verduras, legumbres cocidas, salsas y pescado cocinado **no** aparecen → sin plazo.
- USDA-FSIS «Steps to Keep Food Safe»: refrigerar en 2 h (1 h si > 90 °F/32 °C), recipientes poco profundos, recalentar a 165 °F (74 °C).
- AESAN, *Intoxicación y toxiinfección por Bacillus cereus* (14/01/2026): refrigerar inmediatamente cocinados y sobras, no más de 2 h a temperatura ambiente, no apilar recipientes al enfriar, recalentar ≥ 74 °C 15 s; la toxina emética no se destruye al recalentar (arroz cocido especialmente asociado).

Selección: por categoría del alimento + método (cocinado). El usuario puede elegir otra ficha. Una ficha sin plazo muestra «La fuente no indica un plazo para este alimento». La caducidad de un lote es la que introduce el usuario; la app no la calcula.

## Batch cooking

Candidatos = ingredientes de las entradas elegidas pesados o registrados en estado cocinado (`cooked/boiled/grilled/roasted/fried`), o con rol carbohidrato/proteína/legumbre/verdura cuya versión tiene conversión de rendimiento, más salsas (categoría `sauces_condiments`). Agrupa por (alimento o concepto, método). Cantidad = suma de gramos cocinados; crudo equivalente si hay rendimiento. Tareas ordenadas por método y por minutos (Fase 5; «sin dato» si falta). Son tareas sugeridas: no se guardan hasta registrar un lote.

## Costes

Coste de un uso = cantidad en compra (g) × precio/kg / 1000 (o ml × precio/l / 1000). Solo medidas `as_purchased`, `raw_edible` o `ml`; `cooked_edible` sin rendimiento = sin coste. Comida = suma por versión × factor; día/semana = suma de entradas planificadas. Con algún uso sin precio: «parcial (n de m)». Comparación: comidas guardadas elegidas, coste por ración, por 100 kcal y por 10 g de proteína (de la instantánea). Moneda: texto libre del usuario (por defecto «€»); sin conversión.

## Riesgos

- Rendimientos inexistentes en la base: muchas líneas quedarán en «comestible» o «cocinado». Es el comportamiento correcto (exactitud); la UI explica cómo añadir un rendimiento propio.
- El portapapeles en WKWebView requiere gesto de usuario; se usa `navigator.clipboard.writeText` con alternativa de selección de texto.
