# Motor de cálculo nutricional — convenciones (FOOD OS Fase 3)

Código: `src-tauri/src/domain/engine/`. Factores de energía: [EU1169-XIV] (`formulas.md`). Definiciones de HC totales/disponibles: `food-composition.md` ([EU1169-I], [USDA-FDC]).

| Regla | Definición | Origen |
|---|---|---|
| Fórmula base | `cantidad = valor por 100 g (o 100 ml) × g (o ml) comestibles / 100` | Definición de la base por 100 g de porción comestible (Fase 2) |
| Porción comestible | `g comestibles = g en compra × % comestible / 100`; sin % del registro → error, nunca 100 % | Campo `edible_portion_pct` de la fuente |
| Peso escurrido | `g escurridos = g con líquido × escurrido declarado / neto declarado` (etiqueta) | Datos de etiqueta introducidos por el usuario |
| Rendimiento de cocción | `rendimiento % = masa cocinada / masa cruda × 100`. Registro crudo pesado cocinado: `g crudo = g cocinado × 100 / rendimiento`. Registro cocinado pesado crudo: `g cocinado = g crudo × rendimiento / 100` | Definición de la spec `food-composition` (Fase 2) |
| Retención | `valor = valor del crudo × g crudo / 100 × retención % / 100`, solo al pasar de registro crudo a alimento cocinado | Factores de `nutrient_retention_factor` con su fuente |
| Una sola aplicación | El rendimiento se aplica como máximo una vez; un registro cocinado pesado cocinado no lleva factores | Regla del prompt 3 |
| Energía de macros | `kcal = g × factor`; HC 4, proteína 4, grasa 9; fibra 2 y alcohol 7 solo para explicar la diferencia con la energía declarada | [EU1169-XIV] |
| Base de HC | disponibles → etiqueta → totales (con aviso: incluyen fibra). No se resta la fibra | [EU1169-I], [USDA-FDC] |
| % de macros | `kcal macro / (kcal P + kcal HC + kcal G)`; denominador etiquetado; sin % ni diferencia si falta algún macro | `formulas.md` |
| Composición del plato | `% grupo = g comestibles del grupo / g comestibles totales de la comida` (incluye sin clasificar) | Instrucciones permanentes (medida explícita, no superficie) |

Notas:
- Ningún factor de rendimiento, retención ni % comestible está sembrado en la BD. Los tests que los usan los marcan como **dato de prueba**.
- La energía declarada de USDA SR Legacy puede usar factores Atwater específicos por alimento (p. ej., plátano FDC 173944: proteína/grasa/HC 3,36/8,37/3,6 kcal/g en `nutrientConversionFactors` del JSON incluido), por eso difiere de 4/4/9. Se conserva y se explica, no se corrige.
- Topes de entrada (*criterio FOOD OS*, no científicos): cantidad ≤ 100 000 en la unidad elegida; rendimiento 1–1000 %; retención 0–100 %; % comestible 0–100 %. Un factor de la BD fuera de rango se ignora.
