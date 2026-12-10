# Design

## Context

Repositorio sin código de app (solo entorno de Claude Code). CLAUDE.md fija capas `commands/ → domain/ → db/`, unidades SI, datos de salud solo en local y que el frontend no recalcula métricas científicas. Stack confirmado por Tito; persistencia `rusqlite` (ADR 0001). No se ha proporcionado ninguna base de datos de alimentos.

## Goals / Non-Goals

**Goals:**
- Esqueleto mínimo y modular que las fases 2–10 amplían sin reconstruir.
- Esquema relacional del perfil y la configuración, separado de futuros datos históricos.
- Reglas (validación, estimación, reparto, alimentos permitidos) en Rust puro con tests.

**Non-Goals:**
- Composición nutricional de alimentos, platos, planes, registros diarios.
- Fotografías de alimentos, red, cuentas, exportación.

## Decisions

### Capas

| Pieza | Capa |
|---|---|
| Wizard, tarjetas, sliders, drag-and-drop, borrador del paso | frontend (`src/features/onboarding`, Zustand para el borrador de UI, Zod para formularios) |
| Llamadas IPC y caché | frontend (`src/lib/ipc.ts` tipado + TanStack Query) |
| Comandos `get_onboarding_state`, `save_profile`, `save_goals`, `estimate_targets`, `save_daily_targets`, `save_meal_schedule`, `list_foods`, `set_food_preferences`, `save_restrictions`, `save_cooking_preferences`, `set_onboarding_step`, `complete_onboarding` | `src-tauri/src/commands/` (validan y delegan) |
| Validación de perfil, BMR/TDEE, propuesta de macros, % energía, reparto por comidas, regla de alimentos permitidos | `src-tauri/src/domain/` (sin `tauri`) |
| Repositorios y migraciones | `src-tauri/src/db/`, `src-tauri/migrations/0001_onboarding.sql`, `0002_food_catalog_seed.sql` |
| Permisos | `src-tauri/capabilities/default.json` solo con `core:default` (no se usa ningún plugin) |

### Modelo de datos (SQLite)

- `user_profile` (fila única `id = 1`): nickname, age_years, sex (NULL/female/male), height_cm, weight_kg, target_weight_kg, waist_cm, activity_level, occupation, daily_activity, training_days_per_week, weight_goal, mass_unit, length_unit, onboarding_step, onboarding_completed_at, updated_at.
- `nutrition_goal` (goal PK, is_primary).
- `daily_nutrition_target` (versionado, solo INSERT): id, created_at, energy_kcal, protein_g, carbs_g, fat_g, fiber_g, vegetables_g, fruit_g, method (`manual`/`estimated`), estimate_json (entradas, ecuación, PAL, ajuste).
- `micronutrient_target` (target_id → daily_nutrition_target, nutrient, amount, unit).
- `meal_schedule` (id, position, name, time_hhmm, meal_type, energy_share_pct).
- `meal_target` (meal_id PK/FK, energy_kcal, protein_g, carbs_g, fat_g, fiber_g, vegetables_g, fruit_g; NULL = sin asignar).
- `food` (id slug, name_es, category, culinary_role, origin, emoji, search_key) y `food_allergen` (food_id, allergen).
- `food_preference` (food_id PK, level: love/like/neutral/dislike). `food_exclusion` (food_id PK, reason = 'personal').
- `food_allergy` (allergen o food_id, strict siempre). `food_intolerance` (id, allergen/food_id/label, severity).
- `dietary_pattern` (fila única: pattern, custom_label).
- `cooking_preference` (fila única), `cooking_method` (method PK), `kitchen_equipment` (equipment PK).

Los objetivos diarios son versionados por el principio de historial; los demás datos de configuración son estado actual (no son registros históricos de comidas). Los registros históricos de fases futuras irán en tablas propias que guardarán copia de los valores usados, no referencias mutables.

Alternativa descartada: guardar todo el perfil como un JSON. Más simple, pero impide consultas, claves foráneas y migraciones finas.

### Migraciones
`PRAGMA user_version` + lista ordenada de SQL embebido; cada migración en una transacción; `foreign_keys = ON`. Una migración publicada no se edita.

### Catálogo inicial
~130 alimentos comunes escritos a mano: nombre, categoría, rol culinario primario (carbohydrate, protein, vegetable, fruit, added_fat, legume_mixed, condiment), alérgenos UE [EU1169-II] y origen. Sin valores nutricionales. Imagen = emoji del sistema (offline, sin licencias). Los alérgenos marcados son los evidentes del alimento genérico; la UI advierte que los productos comerciales pueden contener trazas y que hay que leer la etiqueta.

### Cálculos (domain/nutrition)
- BMR Mifflin-St Jeor [MSJ1990]; PAL FAO/OMS/UNU punto medio por categoría (1,55 · 1,85 · 2,20) [FAO2004]. Sin sexo: rango entre ambas ecuaciones.
- Ajuste por objetivo: déficit 10 % por defecto (0–25 %), nunca < BMR; superávit 5 % (0–10 %). *Criterio FOOD OS*, conservador, alineado con la regla de fitness-science de no superar 25 % de déficit ni bajar del BMR.
- Proteína 1,6 g/kg [MOR2018] si entrena fuerza ≥2 días o objetivo músculo/rendimiento; si no, 0,83 g/kg [EFSA2012]. Grasa 30 % energía (dentro de 20–35 % [EFSA2010] y ≤30 % [WHO2026]). HC = resto/4; se avisa si cae fuera de 45–60 % [EFSA2010]. Fibra 25 g [EFSA2010]. Fruta + verdura ≥400 g [WHO2026]; el reparto entre ambas lo elige el usuario (por defecto vacío).
- % energía con 4/4/9 kcal/g [EU1169-XIV]; nunca se fuerza a 100 % del objetivo.
- Reparto por comidas: kcal = % × objetivo diario; macros proporcionales al % salvo valor manual; suma ≤ 100 %.

### UI
Pantalla completa con barra lateral de pasos y barra de progreso; tarjetas seleccionables grandes, sliders con valor numérico editable, buscador de alimentos con chips de categoría, selección múltiple con barra de acciones, drag-and-drop con `@dnd-kit` (accesible por teclado). Tema claro cálido, tipografía del sistema. Gráfico de anillo (Recharts) para la distribución de macros en el resumen.

### Seguridad
CSP estricta sin orígenes remotos; sin plugins ni permisos extra; todos los comandos validan en Rust; SQL siempre parametrizado; los datos de salud no se escriben en logs.

## Risks / Trade-offs

- [Alérgenos del catálogo incompletos para productos comerciales] → aviso en UI; solo alimentos genéricos; revisión por `science-reviewer`.
- [Ecuaciones con error individual grande] → etiqueta de estimación, rango, edición libre, recomendación de recalibrar con la evolución del peso.
- [Sin GUI en CI/contenedor] → tests de dominio y db con `cargo test`, de UI con Vitest + mockIPC; build de Tauri compilado en CI.
- [Emojis distintos por sistema operativo] → aceptable en Fase 1; fotos con licencia más adelante.

## Migration Plan

Primera versión: la app crea la BD en el directorio de datos de la app y aplica 0001–0002. Rollback: borrar el fichero (no hay datos previos que preservar).
