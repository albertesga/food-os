# Tasks

## 1. Documentación
- [x] 1.1 `fitness-science/references/nutrition-engine.md` (convenciones: fórmula base, rendimiento y retención, base de HC, EU1169-XIV, denominadores) y `docs/product/phase-3-nutrition-engine.md`; actualizar tabla de fases

## 2. Motor (domain/engine, Rust puro)
- [x] 2.1 Tipos de entrada (`CalcFood`, `QuantityInput`, `Amount` con estado known/trace/missing) y resolución de cantidad: unidades, raciones, % comestible, escurrido, crudo↔cocinado con rendimiento una sola vez y retención; tests con registros USDA
- [x] 2.2 Cálculo por ingrediente y de comida (totales, partial, por ración) con traza; tests de cantidades, raciones, ausentes y determinismo
- [x] 2.3 Distribución energética `eu1169_annex14` (base de HC, energía declarada, diferencia explicada); tests comida de referencia y plátano
- [x] 2.4 Composición del plato por rol o pesos de reparto (peso comestible, sin clasificar); tests
- [x] 2.5 Día (registrado/estimado/planificado/no registrado, objetivo/consumido/restante/%); tests
- [x] 2.6 Reparto por comida (igual, %, gramos fijos, manual, discrepancias) y registro de generación de objetivos con override; tests

## 3. Datos e IPC
- [x] 3.1 `db/calc_repo.rs`: cargar `CalcFood` desde un registro (nutrientes, raciones, % comestible, rendimientos, retenciones, rol); test con import real de SR Legacy (registros de referencia)
- [x] 3.2 Comandos `calculate_meal`, `summarize_day`, `distribute_meal_targets`, `generate_targets` y tipos TS en `src/lib/` (sin UI)

## 4. Verificación
- [x] 4.1 Revisión con `science-reviewer` y `tauri-security-reviewer`
- [x] 4.2 Verificar con scripts/check.sh en verde
