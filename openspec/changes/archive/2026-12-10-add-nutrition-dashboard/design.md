# Design

## Contexto

- `meal_version` (Fase 4) es inmutable con `engine_result_json` y `meal_nutrient_snapshot`; `meal_log` (Fase 7) registra versión × raciones y bloquea la entrada del plan; `meal_log_void` anula.
- El motor (Fase 3) calcula una comida (`MealCalcInput` → `MealResult`) con totales tipados (`Total`: valor + estado completo/parcial/sin dato + alimentos con faltantes). `engine::daily` ya separa registrado/estimado/planificado/sin registrar.
- Objetivo diario versionado (`daily_nutrition_target`) y micronutrientes opcionales (`micronutrient_target`); tolerancia en `planner_settings` (Fase 7, 10 % por defecto, criterio FOOD OS).

## Capas

| Pieza | Capa |
|---|---|
| Modelo de registro, validaciones, diff plan↔real por ingrediente | `domain/tracking/intake.rs` |
| Agregación diaria (consumido/estimado/planificado), grupos, micronutrientes con cobertura | `domain/tracking/day.rs` |
| Analítica: periodos, medias semanales/mensuales, media móvil 7 d, frecuencia, favoritas, variedad, adherencia | `domain/tracking/analytics.rs` |
| Medidas corporales: validación, series y media móvil | `domain/tracking/body.rs` |
| Persistencia | `db/tracking_repo.rs` + `migrations/0008_nutrition_tracking.sql` |
| IPC fino | `commands/tracking.rs` |
| UI | `src/features/dashboard/` + `src/lib/tracking.ts` (Recharts) |

Sin capabilities nuevas, sin dependencias nuevas, sin CSP.

## Esquema (0008)

- `intake_entry(id, date, time_hhmm, slot_position NULL, slot_name NULL, source 'plan'|'saved_meal'|'built'|'food', value_kind 'consumed'|'estimated'|'imported', meal_id NULL, meal_version_id NULL, servings NULL, plan_entry_id NULL, meal_log_id NULL → meal_log, replaces_id NULL → intake_entry, engine_result_json, logged_at)`. Solo INSERT.
- `intake_item(entry_id, position, food_id, food_name, source_id, source_food_id, preparation_state, role, amount, unit, measured_as, edible_amount, change 'as_planned'|'quantity'|'substituted'|'added'|'removed', planned_food_id NULL, planned_edible_amount NULL)`. Solo INSERT. Las filas `removed` tienen cantidad 0 y no entran en el cálculo (registran el diff).
- `intake_nutrient(entry_id, nutrient_code, unit, value NULL, status, missing_count, item_count)`: total del registro. Solo INSERT; sellado como en la Fase 4.
- `intake_void(entry_id PK, voided_at, reason)`, `intake_note(id, entry_id NULL, date NULL, text ≤ 1000, created_at)`: solo INSERT.
- `body_measurement(id, date, kind 'weight'|'waist'|'hip'|'chest'|'arm'|'thigh'|'neck'|'other', label NULL (solo other), value REAL > 0, unit 'kg'|'cm', note NULL, created_at)` + `body_measurement_void`. Solo INSERT. Rango de entrada: peso 30–300 kg y cintura 40–200 cm (formulas.md, criterio FOOD OS del perfil); resto de perímetros 10–300 cm.
- `food_whole_grain(food_id PK → food, set_by 'catalog'|'user', created_at)`: editable (es clasificación, no histórico). Seed: `brown-rice`, `wholewheat-pasta`, `wholegrain-bread` con `catalog`. Un registro hereda la marca de su `concept_id`. En el registro de ingesta se copia la marca en el momento (columna `whole_grain` en `intake_item`, NULL = sin clasificar) para que el histórico no cambie.

## Flujos

- **Registrar plan**: carga la versión × raciones como borrador de ingredientes; el usuario puede cambiar cantidades, sustituir, añadir o quitar. Se calcula con `meals_repo::evaluate` (motor + base actual), se guarda la instantánea, se escribe `meal_log` de la Fase 7 (bloqueo) y se enlaza. Si no cambió nada: `change = as_planned` y los valores coinciden con el plan.
- **Comida guardada / construida / alimento suelto**: mismo cálculo; sin entrada de plan (cuenta como «no planificada»). «Guardar también como comida» llama a `save_meal` de la Fase 4.
- **Corregir**: nueva entrada con `replaces_id`, anulación de la anterior y de su `meal_log` en la misma transacción.
- **Omitir**: `plan_entry.status = skipped` (Fase 7) + nota opcional.

## Agregación y reglas

- Consumido = registros no anulados `consumed`; estimado = `estimated`; importado = `imported`; cada uno aparte. Planificado = entradas del plan del día (incluidas las ya registradas, valor planificado). Pendiente = planificadas sin registro ni omisión.
- Suma con `engine::totals` (un faltante mantiene `partial`, nunca 0). `meal_log` heredados sin `intake_entry` se leen desde la instantánea de su versión (igual que la Fase 7).
- Día completo = todas las franjas del horario registradas u omitidas; si no, restante y adherencia «provisional».
- Micronutrientes: valor con estado y `n de m` alimentos con dato. Estado `partial` → «al menos X»; sin datos → «sin dato». Nunca etiqueta de carencia; % del objetivo solo si hay objetivo y el estado es completo; si es parcial se muestra «≥ X %».
- Grupos: g de peso comestible por rol culinario (Fase 3) e integral por la marca copiada. Medida indicada siempre.
- Analítica: medias sobre días con algún registro (se indica cuántos días y cuántos incompletos); semana ISO lunes–domingo, mes natural. Tendencia = media móvil simple de 7 valores disponibles (`performance-analytics/references/metrics.md`, «Media móvil simple 7 d»). Adherencia = días con valor dentro de ± tolerancia del objetivo / días con registro completo, por objetivo (no se combina). Variedad = alimentos distintos por semana. Favoritas = comidas guardadas más registradas.
- Peso: serie diaria (si hay varias en un día, la última no anulada) y media móvil 7 d; aviso fijo sobre fluctuaciones. Ninguna fórmula nueva: solo agregación y SMA (referencia citada).

## Riesgos

- Volumen: «todo el tiempo» con años de registros. Las consultas agregan por día en SQL sobre `intake_nutrient` (índice por fecha) y el dominio trabaja con series diarias; límite de 3660 días por consulta.
- Dos tablas de consumido (`meal_log` y `intake_entry`): se mantiene el enlace en la misma transacción y un test cubre la coherencia de anulaciones.
