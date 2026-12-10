# Design

## Contexto

- Horario (`meal_schedule`) y objetivos por franja (`meal_target`) de la Fase 1 son configuración actual: `save_meals` los reemplaza enteros y los ids cambian. Por eso el plan **no** referencia ids de `meal_schedule`: guarda la **posición** de la franja y copia nombre y hora.
- Objetivo diario: `daily_nutrition_target` versionado (solo INSERT). Para un día se usa la versión vigente al final de ese día (`created_at <= fecha 23:59:59 local→UTC`, si no hay, la primera); para días futuros, la actual.
- Comidas guardadas: `meal_version` inmutable con `engine_result_json` (resultado completo del motor Fase 3), `meal_nutrient_snapshot` (total y por ración) y `meal_group_composition` (g por rol). Los valores del plan salen de esa instantánea: no se recalcula con datos de alimentos actuales.

## Capas

| Pieza | Capa |
|---|---|
| Modelo de plan, operaciones (mover, intercambiar, copiar), validaciones | `domain/planner/model.rs` |
| Totales de entrada y día a partir de la instantánea (escalado por raciones con los tipos `Total` del motor), comparación con objetivos, tolerancia | `domain/planner/totals.rs` |
| Reglas de entrenamiento (Δ por etiqueta) | `domain/planner/training.rs` |
| Variedad: métricas y puntuación | `domain/planner/variety.rs` |
| Generar semana (determinista) | `domain/planner/generate.rs` |
| Resumen semanal (medias, cobertura, repetidos, esfuerzo) | `domain/planner/summary.rs` |
| Persistencia y consultas | `db/planner_repo.rs` + `migrations/0006_meal_planner.sql` |
| IPC fino | `commands/planner.rs` |
| UI | `src/features/planner/` + `src/lib/planner.ts` |

Sin capabilities nuevas, sin dependencias nuevas, sin cambios de CSP.

## Esquema (0006)

- `plan_entry(id, date TEXT 'YYYY-MM-DD', slot_position INT ≥0, sort_order INT, time_hhmm, slot_name, meal_id → meal, meal_version_id → meal_version, servings REAL >0 ≤ 20, status 'planned'|'skipped', origin 'manual'|'template'|'generated'|'copy', created_at, updated_at)`. CHECK que la versión pertenece a la comida (trigger).
- `meal_log(id, date, slot_position, slot_name, time_hhmm, meal_id, meal_version_id, servings, plan_entry_id NULL, logged_at)`: **inmutable** (triggers que abortan UPDATE/DELETE).
- `meal_log_void(log_id PK → meal_log, voided_at, reason)`: anulación añadida; inmutable.
- Trigger: `plan_entry` no admite UPDATE ni DELETE si tiene un `meal_log` no anulado (completada = bloqueada).
- `plan_day(date PK, note, updated_at)` y `plan_day_activity(date, activity 'strength'|'padel'|'running'|'rest'|'other_sport', label NULL, PRIMARY KEY(date, activity))`.
- `plan_template(id, name, kind 'day'|'week', category 'general'|'workday'|'training'|'rest' NULL si semana, created_at, updated_at)` y `plan_template_entry(template_id, day_offset 0–6, slot_position, sort_order, time_hhmm NULL, meal_id → meal, servings)`. Las plantillas apuntan a la comida (no a la versión): al aplicarlas se fija la **última** versión en ese momento. Son configuración: se pueden editar y borrar.
- `planner_settings(id=1, settings_json, updated_at)`: tolerancia (%), tamaño de ración de fruta (g, sin valor por defecto), reglas de variedad, reglas de entrenamiento, plantilla por tipo de día.

## Estados

`planned` → `completed` (existe `meal_log` vigente) o `skipped` (mutable, reversible). Deshacer completada = insertar `meal_log_void`; la entrada vuelve a ser editable y el log anulado se conserva. Los totales de «consumido» solo cuentan logs no anulados.

## Nutrición

- Por entrada: `MealResult` de la versión × (raciones de la entrada / raciones de la versión). Se escalan valores con el mismo estado (`complete`/`partial`/`missing`) que da el motor; nunca se rellena un faltante con 0. Composición: g por rol de `meal_group_composition` × mismo factor, etiquetada «peso comestible».
- Día: suma con `engine::totals::sum_total_lists`; HC con la base del motor. Filas: energía, proteína, HC, grasa, fibra, verdura (g), fruta (g y raciones si el usuario fijó g/ración).
- Comparación: objetivo diario (± Δ de reglas de entrenamiento configuradas) vs planificado. Estado por fila: `under` / `ok` / `over` según tolerancia (por defecto 10 %, criterio de FOOD OS configurable, no recomendación científica). También suma de objetivos por franja (Fase 1) vs diario: sin asignar o sobreasignado. Nada se fuerza.
- No se usa ninguna fórmula científica nueva: solo agregación. La única referencia citada es el aviso de fruta y verdura (≥400 g/día, [WHO2026] en `fitness-science/references/formulas.md`), que no se muestra como objetivo salvo que el usuario lo tenga fijado.

## Generar semana (determinista)

1. Para cada día del rango (máx. 7 al generar, 12 semanas al repetir plantillas) y cada franja vacía: si el día tiene plantilla asignada por tipo (entrenamiento/descanso/laborable/general según etiquetas y día de la semana, configurable) se usa su entrada para esa franja.
2. Si sigue vacía: candidatos = comidas guardadas (última versión) cuyos alimentos están todos permitidos por la Fase 5 (`preferences_repo::verdicts`). Puntuación = −|kcal − objetivo kcal franja|/objetivo − ½·|prot − objetivo|/objetivo + bonus favorita (si «repetir favoritas») − penalizaciones de variedad (solo las activadas). Empate → nombre, id. Penalizaciones suaves: nunca descartan una comida, así no se antepone la variedad a la preferencia.
3. Resultado = vista previa con avisos; `apply_plan_preview` lo escribe en una transacción, comprobando que las franjas siguen vacías.
4. Franja sin candidato: la UI ofrece «Generar con el optimizador» (`generate_meals` de la Fase 6 con los objetivos de la franja); al confirmar se guarda como comida con `save_meal` y se asigna.

## Variedad

- Proteína/verdura/base de HC principal de una versión = ingrediente con más g del rol correspondiente.
- Rotar: penaliza repetir la misma principal en días consecutivos. Máx. repeticiones: penaliza superar N usos de la misma comida en la semana. Mínimo de grupos por día: aviso si el día tiene menos roles distintos (excluyendo condimento/otros).

## Esfuerzo de preparación

Comidas distintas a preparar en la semana y suma de `prep_minutes` de la Fase 5 por comida distinta (una vez por comida, criterio de batch cooking). Si algún ingrediente no tiene minutos: «parcial (n de m)». Es una estimación con datos del usuario, no un tiempo real.

## Riesgos

- Drag and drop HTML5: en macOS funciona en la webview de Tauri; en Windows requiere `dragDropEnabled: false` (no aplica: solo macOS). Siempre hay alternativa con botones.
- Comida con alimento ahora bloqueado ya planificada: se avisa en la entrada; no se quita en silencio.
