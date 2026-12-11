## 1. Datos

- [x] 1.1 Migración `0010_recipes.sql` (preferidos, origen receta→comida) con test de migración
- [x] 1.2 `resources/recipes/ingredients.json`: claves de ingrediente con fuente, FDC ID, concepto, rol y estado
- [x] 1.3 `resources/recipes/recipes.json`: ≥120 recetas originales con cantidades y pasos
- [x] 1.4 Tests: estructura del catálogo y FDC ID existentes en los ZIP USDA
- [x] 1.5 Fotos de Wikimedia Commons con licencia libre revisadas a mano + `photos.json` + `ATTRIBUTION.md`; ilustración para el resto

## 2. Dominio y BD

- [x] 2.1 `domain/recipes`: modelo, carga y validación, construcción del `MealDraft`
- [x] 2.2 `domain/recipes/affinity.rs` con tests (neutral = 50 %, favorito sube, bloqueo = no apta)
- [x] 2.3 `domain/recipes/advisor.rs` con tests (cobertura, orden, adaptaciones del mismo rol)
- [x] 2.4 `db/recipes_repo.rs`: resolución a registros, cálculo con el motor y caché, preferidos, guardar como comida; tests con BD en memoria
- [x] 2.5 `commands/recipes.rs` + registro en `lib.rs`

## 3. Frontend

- [x] 3.1 `lib/recipes.ts` (tipos Zod + IPC) y navegación «Recetas»
- [x] 3.2 Lista con filtros, orden y tarjetas con ilustración
- [x] 3.3 Detalle: ingredientes, macros, composición, pasos, guardar/abrir en constructor
- [x] 3.4 Ingredientes preferidos y panel «Qué preparo» con adaptaciones
- [x] 3.5 Tests Vitest + mockIPC

## 4. Verificación

- [x] 4.1 Probar contra los ZIP reales: todas las recetas calculables, rango de kcal plausible, tiempo de lista < 1 s
- [x] 4.2 Verificar con scripts/check.sh en verde
