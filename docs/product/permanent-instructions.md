# FOOD OS — Permanent project instructions

> Fuente: mensaje de Tito del 2026-12-10 ("FOOD OS — MASTER IMPLEMENTATION PROMPTS").
> Se aplican en **las diez fases** de implementación. Este fichero es la referencia; CLAUDE.md y `openspec/config.yaml` lo resumen.
> Fase actual y estado: ver la tabla "Fases" al final.

## Product vision

FOOD OS is a personal nutrition operating system and visual meal constructor.
It is not a traditional recipe application, a calorie counter or a generic meal-planning tool.

Core experience:

1. Define nutritional requirements.
2. Select foods the user enjoys.
3. Choose a meal and its nutritional targets.
4. Assemble a plate using individual ingredients.
5. Automatically calculate nutritional values.
6. Adjust ingredient quantities to achieve the desired targets.
7. Save meals and reuse them.
8. Organize meals into a daily and weekly plan.
9. Monitor nutritional adherence and progress.

## Five permanent product principles

1. **Simplicity**: meals should be easy to construct, prepare and repeat.
2. **Personalization**: the user controls foods, quantities, preferences and objectives.
3. **Accuracy**: calculations must use real food-composition data, not AI-generated nutritional estimates.
4. **Flexibility**: users can add, replace, lock and remove ingredients at any time.
5. **Historical data**: never overwrite historical meal records, nutritional values or daily logs.

## Important nutritional distinction

Maintain two separate nutritional visualizations.

**A. Macronutrient distribution** — percentage of energy from carbohydrates, protein and fat. Display grams and calories as well as percentages.

**B. Food composition** — track carbohydrate-rich ingredients, protein-rich ingredients, vegetables, fruit, added fats, legumes and other mixed foods.

- Food-group classifications can overlap nutritionally. Use a **primary culinary role** for the plate-composition visualization and retain all nutritional contributions in the macro calculations.
- If showing percentages of ingredient composition, explicitly state whether they represent edible ingredient weight, serving allocation or another defined measure. Do not present ingredient-weight percentages as the percentage of the plate's physical surface area.
- Do not claim that a universal percentage distribution is optimal for every person or every meal.

## Technical principles

- Desktop application using Tauri 2.
- React, TypeScript, Vite, Tailwind CSS, shadcn/ui, Lucide icons.
- SQLite, Zustand, Zod, TanStack Query when useful, Recharts.
- Modular architecture.
- Works offline for core functions.
- Deterministic nutritional calculations.
- AI must never invent nutritional values or silently modify ingredient quantities.
- Use migrations and preserve historical records.
- Do not rebuild the project from scratch between phases.

## Fases

| Fase | Nombre | Estado |
|---|---|---|
| 1 | Onboarding nutricional | Implementada ([detalle](phase-1-onboarding.md)) |
| 2 | Base de composición de alimentos | Implementada ([detalle](phase-2-food-database.md)) |
| 3 | Motor de cálculo nutricional | Implementada ([detalle](phase-3-nutrition-engine.md)) |
| 4 | Constructor interactivo de platos | Implementada ([detalle](phase-4-meal-builder.md)) |
| 5 | Preferencias alimentarias y filtros | Implementada ([detalle](phase-5-food-preferences.md)) |
| 6 | Generador automático de comidas | Implementada ([detalle](phase-6-meal-generator.md)) |
| 7 | Planificador diario y semanal | Implementada ([detalle](phase-7-meal-planner.md)) |
| 8 | Lista de la compra y meal prep | Implementada ([detalle](phase-8-shopping-meal-prep.md)) |
| 9–10 | Según los prompts maestros de Tito | No empezar sin petición explícita |

Regla: al terminar una fase, **no empezar la siguiente automáticamente**.
