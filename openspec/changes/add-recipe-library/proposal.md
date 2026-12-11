## Why

FOOD OS permite construir platos desde cero, pero el usuario no tiene un punto de partida de platos típicos que pueda mirar, adaptar y planificar. Tito pide una biblioteca de recetas «muchas más de 100», al estilo de los fast-casual saludables (Honest Greens, Sweetgreen, Dig): bowls, ensaladas, platos calientes, wraps, platos de cuchara y desayunos, cada una con un % de afinidad según sus gustos, y un asesor que, a partir de 10-20 ingredientes preferidos, le diga qué preparar y cómo.

## What Changes

- **Biblioteca de recetas** incluida en la app (`src-tauri/resources/recipes/`): ≥120 recetas originales inspiradas en el estilo de esos restaurantes (no se copian nombres comerciales, textos ni fotos). Cada receta: nombre, tipo (bowl, ensalada, plato caliente, wrap/sándwich, cuchara, desayuno, snack), formato de plato, raciones, tiempo, dificultad, etiquetas, ingredientes con cantidad en gramos de porción comestible y estado (crudo/cocinado), rol culinario, y pasos de preparación.
- Cada ingrediente cita un registro USDA FoodData Central (fuente + FDC ID, CC0, ya incluido en `data/usda/`) y, cuando existe, su concepto del catálogo. Un test verifica que todos los FDC ID existen en los ZIP incluidos. Nunca se vincula por nombre.
- **Macros por el motor nutricional existente**: al ver una receta, se resuelven los registros importados y se calcula con `meals_repo::evaluate` (Fase 3/4). Si falta la base USDA importada, la receta lo dice y no muestra valores inventados.
- **% de afinidad** por receta según las preferencias de la Fase 5 (preferencia por alimento/concepto, grupo, categoría, preparación). Exclusiones y alergias la marcan «No apta» con motivo, nunca con un %.
- **Ingredientes preferidos (10-20)**: lista del usuario. El asesor ordena las recetas por uso de esos ingredientes + afinidad, explica por qué, y propone adaptaciones explícitas (sustituir un ingrediente por uno preferido del mismo rol con la misma cantidad, recalculado por el motor; el usuario lo confirma).
- **Guardar como comida** (Fase 4, nueva comida versionada con pasos en «preparación» y etiqueta `receta`) y desde ahí planificar (Fase 7). También «Abrir en el constructor» para ajustar cantidades antes de guardar.
- **Imagen**: ilustración generada del plato a partir de su composición por rol (no es una foto ni representa superficie). Fotos reales: ver design.md, pendiente de decisión.
- Pantalla nueva «Recetas» en la navegación (grupo Comidas), con filtros (tipo, apta, tiempo, etiqueta), búsqueda y orden por afinidad.

Fuera de alcance: recetas creadas por el usuario (ya cubierto por Mis comidas), traducción de registros USDA, fotos de terceros sin licencia clara, red, rendimiento cocción publicado (las cantidades se dan ya en el estado del registro citado), valoración por estrellas.

**Cambio sensible**: añade la migración `0010_recipes.sql` (ingredientes preferidos y origen receta→comida). Sin dependencias nuevas, sin permisos/capabilities ni cambios de CSP. No almacena ni exporta datos de salud nuevos.

## Capabilities

### New Capabilities
- `recipe-library`: catálogo de recetas incluido, procedencia de ingredientes, cálculo con el motor, guardado como comida.
- `recipe-affinity`: % de afinidad y aptitud según preferencias y restricciones.
- `recipe-advisor`: ingredientes preferidos (10-20), recomendaciones y adaptaciones.

### Modified Capabilities

## Impact

- Rust: `resources/recipes/*.json` (nuevo), `domain/recipes/` (modelo, afinidad, asesor), `db/recipes_repo.rs`, `commands/recipes.rs`, `lib.rs`, migración `0010_recipes.sql`.
- Frontend: `src/features/recipes/`, `src/lib/recipes.ts`, navegación en `App.tsx`.
- Datos: los ZIP USDA ya incluidos; sin datasets nuevos.
