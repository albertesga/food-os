# Design

## Capas

| Pieza | Capa | Fichero |
|---|---|---|
| Formatos de plato, ingrediente del constructor (`locked`, rol, cantidad), qué es ajustable | domain | `src-tauri/src/domain/builder/model.rs` |
| Objetivos de comida (métrica, valor, obligatorio/preferencia, margen) y desviaciones | domain | `domain/builder/targets.rs` |
| Instantánea nutricional y de composición a partir de `MealResult` | domain | `domain/builder/snapshot.rs` |
| Migración 0004 (tablas de comidas, inmutabilidad por triggers) | db | `src-tauri/migrations/0004_meals.sql` |
| Repositorio de comidas (versiones, metadatos, favoritos, etiquetas, imagen, recientes) | db | `src-tauri/src/db/meals_repo.rs` |
| Comandos IPC finos | commands | `src-tauri/src/commands/meals.rs` |
| Tipos TS y cliente IPC | frontend | `src/lib/meals.ts` |
| Pantalla, estado del borrador (Zustand), biblioteca, plato, panel | frontend | `src/features/meal-builder/` |
| Ilustración procedimental del plato (SVG) | frontend (solo presentación) | `src/features/meal-builder/plate/` |

`domain/builder/` no importa `tauri` ni `rusqlite`. No hay cambios en capabilities, CSP ni dependencias. Sin fórmulas científicas nuevas: todo el cálculo nutricional es el del motor de la Fase 3 (`domain::engine`); los factores 4/4/9 kcal/g para expresar desviaciones en kcal salen de la convención `eu1169_annex14` ya implementada (`engine/energy.rs`, referencia `fitness-science/references/nutrition-engine.md`).

## Cálculo en tiempo real

- El borrador vive en un store Zustand (`ingredients[]`, `format`, `servings`, `targets[]`). Cada cambio dispara `evaluate_meal(meal, targets)` con TanStack Query (clave = entrada serializada, `placeholderData` = resultado anterior, debounce ~120 ms en el slider). La UI no suma ni multiplica nutrientes: solo redondea al mostrar.
- `evaluate_meal` = `calculate_meal` (Fase 3) + `compare_targets`. Si un ingrediente no se puede calcular (p. ej., pesado cocinado sin rendimiento), el error de validación lleva `ingredients.N…`: la UI marca ese ingrediente, muestra el mensaje y mantiene el último resultado válido.
- Ración por defecto al añadir: la primera ración del registro si existe; si no, 100 g. *Criterio FOOD OS.*

## Objetivos y desviaciones (`domain/builder/targets.rs`)

- Métricas: `energy_kcal`, `protein_g`, `carbohydrate_g`, `fat_g`, `fiber_g`, `vegetables_g`, `fruit_g`. Cada objetivo: `value > 0`, `priority ∈ {mandatory, preference}`.
- Valor real **por ración** (el objetivo es lo que come una persona): energía y fibra de `perServing`; proteína, HC y grasa de los gramos de la distribución energética (misma base de HC que el %), divididos por raciones; verdura y fruta = g del grupo `vegetable` / `fruit` de la composición del plato, divididos por raciones.
- Desviación: `diff = real − objetivo` (en g o kcal), `diff_kcal = diff × factor` (4 proteína/HC, 9 grasa; energía: el propio diff; fibra, verdura y fruta: sin kcal, para no contar dos veces la fibra incluida en HC totales), `diff_pct = diff / objetivo × 100`.
- Estado: `within` si `|diff_pct| ≤ margen`, `below` / `above` en otro caso; `no_data` si el valor es ausente; `partial` señalado si el total es parcial. Margen por defecto ±5 %, editable 0–50 % por el usuario. *Criterio FOOD OS, no recomendación científica.*
- Cumplimiento global: «obligatorios dentro del margen: n/m». Sin puntuaciones, sin colores de semáforo.

## Ilustración dinámica del plato

No hay fotografías con licencia en el repo y una imagen fija no puede reflejar los ingredientes. Se genera un SVG por render:

- **Contenedor por formato**: plato (vista cenital con borde), bowl / bowl caliente (cuenco con profundidad; el caliente añade vapor), ensalada (base de hojas repartida y toppings encima), plato frío (tono frío), wrap (tortilla en corte transversal con franjas), sándwich (vista lateral por capas entre dos panes), batido (vaso con capas), libre (bandeja con grupos).
- **Zonas**: un sector o capa por ingrediente, agrupados por rol; tamaño proporcional al peso comestible con un mínimo visible. Leyenda fija: «Ilustración orientativa; el tamaño sigue el peso comestible y no representa % de superficie. Los % están en el panel de composición».
- **Piezas procedimentales** por rol y categoría (granos, dados, láminas, hojas, ramilletes, rodajas, legumbres, hilo de aceite, puntos de condimento). Número de piezas ∝ gramos (con tope). Color por palabras clave del nombre (tomate → rojo, brócoli → verde…) o, si no hay coincidencia, por categoría con variación de tono determinista.
- **Determinismo visual**: PRNG con semilla `hash(foodId, posición)`: misma comida → misma imagen; añadir un ingrediente no reordena los demás. Animaciones cortas de entrada y `prefers-reduced-motion` respetado.
- Accesible: `role="img"` con descripción textual de los ingredientes y gramos.

## Persistencia (migración 0004)

Nombre de tabla `meal_target` ya existe (objetivos por franja de la Fase 1): la entidad MealTarget se guarda en `meal_version_target`.

| Entidad | Tabla | Mutabilidad |
|---|---|---|
| Meal | `meal` (id, name, notes, instructions, created_at, updated_at, duplicated_from_meal_id) | Metadatos editables (nombre, notas, preparación); `updated_at` |
| MealVersion | `meal_version` (id, meal_id, version_no, plate_format, servings, target_margin_pct, created_at, engine_result_json) | **Inmutable** (triggers sin UPDATE/DELETE; la versión se sella al escribir la instantánea y `recursive_triggers` hace que REPLACE dispare los de borrado) |
| MealIngredient | `meal_ingredient` (version_id, position, food_id, role, locked) | Inmutable |
| MealIngredientQuantity | `meal_ingredient_quantity` (version_id, position, amount, unit, portion_label, measured_as, weighed_state, user_yield_pct, label_net_g, label_drained_g, edible_amount) | Inmutable |
| MealTarget | `meal_version_target` (version_id, metric, value, priority) | Inmutable |
| MealNutrientSnapshot | `meal_nutrient_snapshot` (version_id, scope total/per_serving/ingredient, position, code, unit, value, status) | Inmutable |
| MealGroupComposition | `meal_group_composition` (version_id, role, grams, pct; fila `unclassified`) | Inmutable |
| MealFavorite | `meal_favorite` (meal_id, created_at) | Preferencia: se añade/quita |
| MealTag | `meal_tag` (meal_id, tag) | Preferencia: se añade/quita |
| MealImage | `meal_image` (meal_id, mime, data BLOB, created_at) | Reemplazable |

- **Histórico**: guardar un plato existente crea una versión nueva; las anteriores siguen legibles (`get_meal(id, version)`). El backend recalcula con el motor dentro de la transacción y guarda la instantánea; nunca confía en cifras enviadas por la UI. Los registros de alimentos ya son inmutables (Fase 2), así que la referencia `food_id` es estable. No hay borrado de comidas en esta fase.
- **Nombre, notas, preparación, etiquetas, favorito e imagen** son metadatos de la comida, no registros nutricionales: se editan en sitio (decisión de diseño; si Tito prefiere versionarlos también, se mueve a `meal_version`).
- **Duplicar**: crea una comida nueva («copia de …») con una versión 1 idéntica a la actual del original, recalculada, y `duplicated_from_meal_id`.
- **Imagen**: el usuario elige un fichero con `<input type="file">`; la UI la reduce a ≤1024 px JPEG con canvas y la envía como data URL; el backend valida MIME (`image/jpeg|png|webp`), base64 y tamaño ≤ 2 MB. Se muestra como `data:` (permitido por la CSP actual). No requiere permisos de `fs` ni `dialog`.
- **Recientes**: `list_recent_foods(limit)` = alimentos distintos de las versiones guardadas, ordenados por fecha descendente. Sin tabla extra.
- Límites (*criterio FOOD OS*): nombre ≤ 120 caracteres, notas/preparación ≤ 10 000, ≤ 20 etiquetas de ≤ 40 caracteres, ingredientes y raciones con los topes del motor.

## Navegación

`App.tsx` añade la vista «Platos» (constructor + mis comidas) y la abre por defecto cuando el onboarding está completo.

## Riesgos

- Rendimiento de IPC en el slider: mitigado con debounce y resultado previo como placeholder; el motor es O(ingredientes × nutrientes).
- Registros USDA sin rol culinario (`unassigned`): el ingrediente aparece «sin clasificar» hasta que el usuario elige rol; la UI sugiere el rol del concepto vinculado si existe (lo hace ya el cargador).
- La ilustración no es una foto realista: se comunica como ilustración.
