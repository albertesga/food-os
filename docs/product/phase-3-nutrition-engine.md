# Fase 3 — Motor de cálculo nutricional

Estado: implementada. Especificación en `openspec/specs/` (nutrition-calculation, macro-energy-distribution, plate-composition, daily-nutrition, meal-target-distribution, target-generation); convenciones en `.claude/skills/fitness-science/references/nutrition-engine.md`.

- Rust puro en `src-tauri/src/domain/engine/`, sin IA, sin red, sin reloj: misma entrada → mismo resultado (test bit a bit).
- Cálculo por ingrediente a partir de los registros por 100 g/ml: unidades (g, kg, mg, ml si la base es por 100 ml, raciones del registro), porción comestible, peso escurrido, crudo↔cocinado con rendimiento (una vez) y retención (solo desde crudo). Traza por paso con el origen de cada factor.
- Valores ausentes: `missing`/`partial`, nunca 0. Trazas señaladas.
- Comida: totales por ingrediente y comida, por ración y total.
- Distribución energética con convención `eu1169_annex14` y denominador «energía de proteína + HC + grasa»; energía declarada conservada y diferencia explicada.
- Composición del plato por rol culinario o pesos de reparto, en peso comestible, con parte sin clasificar.
- Día: consumido (solo registrado), estimado y planificado por separado; comidas sin registrar no cuentan como 0 y el restante es provisional.
- Reparto por comida: igual, %, gramos fijos y manual; discrepancias visibles sin reajuste.
- Generación de objetivos: registro con ecuación, entradas, supuestos, incertidumbre y sobrescritura manual; sin IMC.
- IPC: `calculate_meal`, `summarize_day`, `distribute_meal_targets`, `generate_targets` (`src/lib/engine.ts`). Sin UI ni persistencia en esta fase.

## Casos de referencia
Registros reales de USDA SR Legacy 2018-04 (CC0, `data/usda/`): arroz blanco crudo 168877 y cocido 168878, pollo asado 171477, brócoli crudo 170379 y hervido 169967, aceite de oliva 171413, garbanzos escurridos 173800, plátano 173944. Comida de referencia (arroz crudo 75 g, pollo 150 g, brócoli hervido 200 g, aceite 10 g): 679,65 kcal, 56,6075 g de proteína; macros 673,9 kcal (226,43 / 297,44 / 150,03).

## Limitaciones
- Sin tablas publicadas de rendimiento/retención cargadas: crudo↔cocinado requiere un registro en el estado pesado o el rendimiento medido por el usuario.
- La mayoría de registros USDA solo traen HC totales; la distribución lo avisa.
- Sin densidades: ml solo para registros por 100 ml.
