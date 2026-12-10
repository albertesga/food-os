# Design

## Capas

| Pieza | Capa | Fichero |
|---|---|---|
| Tipos de entrada del motor (`CalcFood`, `QuantityInput`), resolución de cantidad, cálculo por ingrediente | domain | `src-tauri/src/domain/engine/{food,quantity,ingredient}.rs` |
| Comida, totales, raciones | domain | `engine/meal.rs` |
| Distribución energética (convención UE) | domain | `engine/energy.rs` |
| Composición del plato | domain | `engine/plate.rs` |
| Día: agregación y comparación con objetivos | domain | `engine/daily.rs` |
| Reparto de objetivos por comida | domain | `engine/distribution.rs` |
| Registro de generación de objetivos | domain | `engine/targets.rs` (envuelve `nutrition::estimate_energy`) |
| Validación de entrada (rangos, topes: cantidad ≤ 100 000, rendimiento 1–1000 %, retención 0–100 %; *criterio FOOD OS*) | domain + commands (antes de leer la BD) | `engine/{quantity,meal,daily}.rs`, `commands/engine.rs` |
| Cargador de registros para el motor | db | `src-tauri/src/db/calc_repo.rs` |
| Comandos IPC finos | commands | `src-tauri/src/commands/engine.rs` |

Frontend: solo tipos y cliente IPC en `src/lib/engine.ts` (sin pantallas). Sin cambios en migraciones, capabilities, CSP ni dependencias. `domain/engine/` no importa `tauri` ni `rusqlite`.

## Convenciones de cálculo

- **Fórmula base**: `cantidad = valor_por_100 × gramos_comestibles / 100` (o ml si la base es por 100 ml). Los valores se guardan sin redondear; se redondea solo en la UI.
- **Ausente ≠ 0**: cada cantidad lleva estado `known`, `trace` (traza / bajo detección) o `missing`. Un total suma solo los conocidos y lista los ingredientes sin dato (`partial`); si ninguno tiene dato, el total es `missing` (valor `None`). Las trazas no vuelven incompleto el total, pero se señalan.
- **Determinismo**: sin estado global, sin reloj, sin aleatoriedad; sumas en el orden de entrada. Misma entrada → misma salida bit a bit (test).

### Resolución de la cantidad (una sola pasada, traza por paso)

1. **Unidad → masa introducida**: `g`, `kg`, `mg`; `ml` solo si el registro es por 100 ml; `portion` = nº × `gram_weight` de una ración del propio registro. Otra combinación → error de validación (sin densidades inventadas).
2. **Qué se pesó** (`measured_as`):
   - `edible`: ya es porción comestible.
   - `as_purchased`: × `edible_portion_pct / 100` del registro; si falta → error "sin % comestible", nunca se asume 100 %.
   - `net_with_liquid` (conserva): × `peso_escurrido_declarado / peso_neto_declarado` (ambos de la etiqueta, entrada del usuario). Solo válido si el registro es `drained`.
3. **Estado en que se pesó** (`weighed_state`, por defecto el del registro):
   - Igual al del registro → sin factor. Esto incluye registro cocinado pesado cocinado: **el rendimiento no se aplica** (evita aplicarlo dos veces).
   - Registro crudo, pesado cocinado: `g_crudo = g_cocinado × 100 / rendimiento_%`; se aplican retenciones por nutriente si existen (`× retención_% / 100`).
   - Registro cocinado, pesado crudo: `g_cocinado = g_crudo × rendimiento_% / 100`; **sin retención** (el registro cocinado ya la incluye).
   - Rendimiento: el que indique el usuario (medido) o el de `cooking_yield` para ese registro y método. Sin rendimiento → error "sin rendimiento: usa el registro cocinado o indica tu rendimiento". Otras transiciones (p. ej., congelado ↔ seco) → error.
   - Los factores (rendimiento y retención) se eligen una sola vez en un `enum Conversion` y se aplican en un único punto, de modo que no hay camino de código que los encadene.
4. Sin retención para un nutriente al convertir crudo→cocinado → se calcula sin ella y la cantidad lleva la marca `retention_missing`.

### Energía y macros (convención `eu1169_annex14`)

Factores [EU1169-XIV]: HC 4, proteína 4, grasa 9, fibra 2, alcohol 7 kcal/g.

- HC por ingrediente: `carbohydrate_available` → `carbohydrate_label` → `carbohydrate_total` (USDA "by difference", incluye fibra). La base usada se informa por ingrediente; si alguna es `total`, el resultado lo avisa (sobreestima la energía de HC respecto a la convención UE). Nunca se resta la fibra para fabricar HC disponibles (regla de Fase 2).
- `% macro = kcal_macro / (kcal_P + kcal_HC + kcal_G)`; el denominador se etiqueta «Energía de proteína + hidratos de carbono + grasa» (`DENOMINATOR_LABEL`). Si algún macro o la energía declarada están incompletos, no se calculan % ni diferencia.
- Se informa también la energía declarada (suma de `energy_kcal` de los registros, con su estado de completitud), la diferencia `declarada − macros` y los componentes conocidos que la explican (fibra × 2 si los HC son disponibles, alcohol × 7). El resto queda como "no explicado", con la nota de que la fuente puede usar factores específicos (p. ej., USDA SR Legacy para plátano: P/G/HC 3,36/8,37/3,6 kcal/g). Nada se reescala.

### Composición del plato

Roles = los de la Fase 1 (`carbohydrate`, `protein`, `vegetable`, `fruit`, `added_fat`, `legume_mixed`, `condiment`) + `other`. Rol por ingrediente: entrada del usuario → rol del registro → rol del concepto vinculado → sin clasificar. Alternativa: pesos de reparto explícitos por ingrediente (deben sumar 100 %; si no, error). Medida: **peso comestible en g**. Denominador = peso comestible total de la comida (incluida la parte sin clasificar, que se muestra aparte). Sin objetivos ni "% ideal".

### Día

Entrada: franjas de comida con estado `logged`, `estimated`, `planned`, `not_logged` y sus ingredientes. Consumido = suma de `logged`; estimado y planificado se suman aparte. Si hay alguna franja `not_logged` o algún total parcial, el día es `incomplete` y el "restante" se marca como provisional. % alcanzado = consumido / objetivo × 100 (sin tope).

### Reparto por comida

Modos: `equal` (objetivo / n), `percentage` (por comida, de la energía y de cada macro), `fixed` (gramos fijos de una comida) y `manual` por comida, que gana sobre el modo. Salida: objetivos por comida, suma y diferencia con el día por nutriente, y lista de discrepancias (`over`/`under`; solo se ignora el ruido de coma flotante, tolerancia relativa 1e-9). No reescala. Se reutiliza `MealType` de la Fase 1.

### Generación de objetivos

`generate_targets(profile, goals, adjustment_pct, override)` devuelve `TargetRecord`: ecuación (`Mifflin-St Jeor × PAL FAO/OMS/UNU`), entradas (sexo, edad, peso, altura, PAL), supuestos (punto medio de PAL, sin sexo → rango, límites de ajuste de la Fase 1), incertidumbre cualitativa (ecuación poblacional; ajustar con la evolución real 2–4 semanas, regla de la skill `fitness-science`) y, si hay `override`, el valor manual con la estimación conservada al lado. No se calcula ni usa el IMC.

## Trazabilidad

Cada `IngredientResult` incluye `food_ref` (ID interno, nombre, fuente, ID en la fuente, estado de preparación, base), la cantidad introducida, los gramos resueltos y la lista de pasos (`Step { kind, factor, source }`). Los factores de rendimiento y retención citan su fuente (`source_id` + `source_ref`) o "medido por el usuario".

## Casos de referencia

USDA SR Legacy (CC0): arroz blanco crudo (FDC 168877) y cocido (168878), pechuga de pollo asada (171477), brócoli hervido (169967), aceite de oliva (171413), garbanzos en conserva escurridos (173800), plátano crudo (173944). Valores copiados del JSON incluido en `data/usda/`. Rendimientos, retenciones y % comestible usados en tests son **entradas de prueba**, etiquetadas como tales; no se presentan como datos científicos.

## Riesgos

- La mayoría de registros USDA solo traen HC totales: los % de macros con convención UE llevarán aviso. Es correcto y visible, no se oculta.
- Sin tablas de rendimiento cargadas, crudo↔cocinado depende del rendimiento del usuario o de elegir el registro cocinado. Se documenta.
