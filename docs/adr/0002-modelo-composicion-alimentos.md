# ADR 0002 — Modelo de datos de composición de alimentos

- Estado: aceptado (propuesta de la Fase 2 aprobada por Tito el 2026-12-10)
- Fecha: 2026-12-10

## Contexto

La Fase 1 creó `food` con 137 conceptos sin nutrientes, referenciados por preferencias, exclusiones y alergias. La Fase 2 necesita valores reales de varias fuentes, con procedencia, estados de preparación e histórico que nunca se sobrescribe.

## Decisión

1. **Ampliar `food`** (migración 0003, solo `ADD COLUMN`) en lugar de crear otra tabla: los conceptos de la Fase 1 quedan como filas `kind = 'concept'` y las FK existentes siguen válidas. Los registros con datos (`generic`, `branded`, `custom`) se vinculan a un concepto solo por acción explícita (`concept_id`).
2. **Nutrientes fila-por-valor** (`food_nutrient`) definidos en `nutrient_definition` con unidad canónica (kcal, kJ, g, mg, µg). Un dato ausente es ausencia de fila o estado `not_available/trace/below_detection`, nunca 0.
3. **Inmutabilidad**: triggers impiden `UPDATE`/`DELETE` en `food_nutrient`, cambiar la procedencia de un registro con datos o borrarlo. Una corrección crea un registro `custom` con `derived_from_food_id` y marca el original con `superseded_by_food_id`. Las reimportaciones con valores distintos se omiten (por defecto) o crean `…@vN`.
4. **Fuentes con licencia** en `food_source` y regla de prioridad determinista en `domain::composition::priority`.
5. **Búsqueda** con FTS5 (`unicode61 remove_diacritics 2`) y filtros nutricionales en SQL equivalentes a `domain::composition::claims` (test de equivalencia).
6. **Sin red** (decisión de Tito, 2026-12-10): solo importación de ficheros. Los datasets USDA Foundation, SR Legacy y FNDDS (CC0) van en `data/usda/` sin modificar e incrustados en el binario (`include_bytes!`), importables offline. El diálogo de ficheros lo abre Rust con `tauri-plugin-dialog`; la webview nunca envía rutas y no se añaden permisos a `capabilities/`.

## Consecuencias

- (+) Fase 1 intacta; nuevos nutrientes sin cambiar el esquema; histórico garantizado por la BD.
- (+) Offline completo tras importar; ~18 MB más en el repo y en el binario.
- (−) Los conceptos de la Fase 1 no tienen valores hasta que el usuario vincule registros (no se vinculan por nombre).
- (−) Una corrección nunca "edita": el usuario ve versiones.
