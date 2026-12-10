# Design

## Context

- Motor de cálculo (Fase 3, `domain::engine`): nutrientes por ingrediente = valor por 100 g × gramos comestibles / 100. Para un registro y una forma de medir fijos, **es lineal en la cantidad**, lo que permite un modelo lineal exacto.
- Objetivos y desviaciones (Fase 4, `domain::builder::targets`): métricas `energy_kcal`, `protein_g`, `carbohydrate_g`, `fat_g`, `fiber_g`, `vegetables_g`, `fruit_g`; prioridad `mandatory`/`preference`.
- Preferencias (Fase 5, `domain::preferences` + `preferences_repo::load_context`): `evaluate` da `allowed` (exclusiones estrictas, alergias, registros sin revisar), nivel, disponibilidad y despensa; atributos de usuario `price_per_kg` y `prep_minutes`.

## Decisión 1: solver (sensible: dependencia nueva)

Investigado el 2026-12-10:

| Opción | Licencia | Rust | Empaquetado macOS | MILP |
|---|---|---|---|---|
| Google OR-Tools 9.12 | Apache 2.0 | Sin soporte oficial (C++, Python, Java, .NET) [1]; crates de terceros sin mantenimiento | FFI a C++ y binarios de ~decenas de MB | Sí (CP-SAT, SCIP…) |
| HiGHS vía `highs`/`highs-sys` | MIT | Bindings vía `good_lp` | Compila C++ con CMake: requiere Xcode CLT + CMake en cada build [3] | Sí, muy robusto |
| `good_lp` 1.16 + `microlp` 0.9 | MIT / Apache 2.0 | Rust puro | Sin compilador C ni librerías del sistema [2] | Sí (branch & bound) [4] |
| `clarabel` | Apache 2.0 | Rust puro | Fácil | No admite enteras [2] |

**Elegido: `good_lp` + `microlp` detrás de un trait propio.** Offline, sin toolchain C, binario universal macOS sin pasos extra, licencias permisivas. Riesgos documentados por el autor de `microlp` [4]: no garantiza optimalidad ni ausencia de bugs en problemas mal condicionados; mitigación: (a) escalado de coeficientes (gramos y valores por gramo, ratio < 1e6), (b) modelos pequeños (≤ 40 candidatos prefiltrados), (c) **verificación de cada solución con el motor**, (d) estado `unreliable` ante cualquier error del solver. Si `microlp` se queda corto, se cambia a HiGHS activando la feature `highs` de `good_lp` (mismo código de modelo) aceptando CMake en el build.

Prototipo (40 alimentos sintéticos, 5 ingredientes máx., 5 objetivos, cortes de diversidad): 5 alternativas en 0,4–1,4 s cada una en release.

Fuentes: [1] https://developers.google.com/optimization/install · [2] https://docs.rs/crate/good_lp (README: tabla de solvers) · [3] https://docs.rs/crate/highs-sys · [4] https://docs.rs/crate/microlp

## Decisión 2: capas

- `domain/generator/` (Rust puro, sin `tauri` ni BD):
  - `model.rs`: `GenerationRequest`, `Constraint` con nivel `hard | preferred | optional`, modos, pesos, `GenerationResult`, `Solution`, `Conflict`.
  - `milp.rs`: modelo MILP neutro (`LinearModel`: variables, cotas, restricciones, objetivo) y `trait MilpSolver { fn solve(&self, m: &LinearModel, limits) -> SolverOutcome }`.
  - `microlp_solver.rs`: única implementación; único fichero que importa `good_lp`.
  - `build.rs` (constructor del modelo), `feasibility.rs` (comprobaciones previas + diagnóstico elástico), `alternatives.rs` (cortes de diversidad), `optimize.rs` (acciones de «Optimizar esta comida»), `roles.rs` (rol sugerido, portado de `roles.ts`).
- `db/generator_repo.rs`: carga candidatos (registros con nutrientes, `CalcFood`, `FoodFacts`, atributos de usuario) y el contexto de preferencias.
- `commands/generator.rs`: `generate_meals`, `optimize_meal` (validan, delegan, mapean errores).
- Frontend: `src/lib/generator.ts` (Zod + invoke), `src/features/generator/` (pantalla), diálogo de vista previa en `meal-builder`. El frontend no calcula nada.
- Sin migración, sin capabilities nuevas, sin cambios de CSP.

## Decisión 3: modelo

Para cada candidato i: `x_i` gramos (continua, en el estado del registro) y `y_i ∈ {0,1}`.
- Coeficientes por gramo `a_{k,i}` obtenidos **del motor**: `calculate_meal` del ingrediente solo a 100 g y `targets::actual` / 100. Un candidato sin dato para una métrica con objetivo queda fuera (motivo visible); si es bloqueado, el resultado es `unreliable`.
- `min_i · y_i ≤ x_i ≤ max_i · y_i`; bloqueados: `x_i = q_i`, `y_i = 1`. `Σ y_i ≤ N_max`.
- Roles: `Σ_{i∈rol r} y_i ≥ 1` para cada rol de la estructura pedida; verdura/fruta en g = `Σ_{i∈rol} x_i`.
- Objetivo k con valor T_k: `Σ a_{k,i} x_i − d⁺_k + d⁻_k = T_k`, `d⁺,d⁻ ≥ 0`. Obligatorio: además `|Σ a x − T| ≤ margen·T` (margen de la Fase 4, ±5 % por defecto). Preferido u opcional: término `w_k · (d⁺_k + d⁻_k) / T_k` en el objetivo (opcional con peso reducido).
- Penalizaciones: preferencia (`(1 − level_score) · y_i`), nº de ingredientes (`Σ y`), tiempo (`prep_minutes · y`), coste (`price_per_kg/1000 · x`), cantidad excesiva (tramo por encima de un umbral por ingrediente), despensa (bonificación con `y`). Precio/tiempo ausentes no penalizan y se indica «sin dato».
- Pesos por modo = **criterio de FOOD OS**, no recomendación científica; editables en «Personalizado». No hay pesos iguales por defecto: equilibrado prioriza energía y proteína.
- Límite de tiempo por solución (2 s por defecto); si salta con solución → `feasible`.

## Decisión 4: factibilidad y explicación

1. Comprobaciones previas: mín > máx, bloqueados excluidos o duplicados, bloqueados que ya superan un máximo obligatorio, nº de bloqueados > máximo de ingredientes, ningún candidato para un rol requerido, candidatos insuficientes, todos sin dato para una métrica obligatoria, cotas que hacen inalcanzable una métrica (Σ máx alcanzable < objetivo − margen, o Σ mínimos > objetivo + margen).
2. Si el solver dice infactible: modelo elástico (cada restricción dura del modelo con holgura penalizada fuerte; las exclusiones no son restricciones, no se pueden relajar). Las holguras > 0 identifican las restricciones en conflicto y su magnitud («faltan 12 g de proteína con 450 kcal como máximo»).
3. Solución verificada con el motor: si alguna métrica difiere del modelo más de la tolerancia numérica (1e-6 relativo + 1e-3 absoluto) o un obligatorio queda fuera de margen → `unreliable`.

## Decisión 5: diversidad

Tras cada solución S se añade `Σ_{i∈S} y_i ≤ |S| − d` (d = 1 por defecto, «distintas en al menos d ingredientes»; los bloqueados no cuentan). Se para al llegar a 5 o cuando no hay más combinaciones factibles; se informa de cuántas se encontraron.

## Decisión 6: optimizar comida existente

Convierte el `MealDraft` en petición: candidatos = ingredientes actuales (bloqueados fijos, resto con mín/máx), más candidatos permitidos si la acción lo pide (añadir fibra, sustituir). Acciones = cambios de cotas/objetivos/pesos. Devuelve un `MealDraft` propuesto + evaluación del motor antes y después; nada se aplica sin confirmación en la UI. Ingredientes medidos en ml o raciones se tratan como bloqueados (solo se optimiza en gramos).

## Riesgos

- `microlp` puede fallar en casos degenerados → estado `unreliable` explícito y verificación con motor. Swap a HiGHS previsto.
- Rendimiento con muchos candidatos → prefiltrado a ≤ 40 por ranking de la Fase 5, cubriendo cada rol.
- Rol culinario heurístico (nombre/grupo USDA): editable en el constructor; afecta a estructura y a gramos de verdura/fruta, no a nutrientes.
