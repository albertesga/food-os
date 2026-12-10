## Why

Los 137 alimentos que el usuario elige en el onboarding son conceptos del catálogo sin valores nutricionales y, tras importar USDA, ningún registro con datos estaba vinculado a ellos.
Resultado en la app real: el generador devuelve «Imposible» a un usuario recién configurado, la pestaña «Favoritos» del constructor sale vacía, los roles culinarios del catálogo no llegan a los registros y buscar en español («pollo») no encuentra los registros USDA.
La spec `food-provenance` ya permite vincular por «un mapeo curado que cite el ID de fuente»; falta ese mapeo.

## What Changes

- Mapeo curado `src-tauri/resources/concept-links-usda.csv`: 200 vínculos de 128 conceptos a registros USDA Foundation / SR Legacy, cada uno con su FDC ID y la descripción de la fuente para revisión. Los 9 conceptos sin equivalente claro (jamón serrano, merluza, skyr, kéfir, leche sin lactosa, seitán, soja texturizada, tomate frito, pesto) quedan sin vincular.
- Al terminar cada importación se aplica el mapeo a lo importado en ese trabajo (solo vínculos vacíos; nunca pisa ni rehace uno del usuario). Acción explícita «Vincular con el catálogo» en Base de alimentos › Fuentes para bases ya importadas.
- La búsqueda encuentra un registro también por el nombre en español de su concepto vinculado.
- El conjunto que propone el generador incluye los registros vinculados a conceptos preferidos, en la despensa o que se suelen tener.
- «Favoritos» del constructor incluye los registros cuyo concepto es favorito.
- La biblioteca del constructor muestra el nombre del catálogo (español) con el de la fuente debajo.

Fuera de alcance: traducir los registros USDA, vínculos por similitud de nombre, cambios de esquema, dependencias, permisos o CSP. Añade un comando IPC propio (sin permisos de plugin). No es un cambio sensible.

## Capabilities

### New Capabilities

### Modified Capabilities
- `food-provenance`: el mapeo curado se aplica al importar y por acción explícita.
- `food-search`: búsqueda por el nombre del concepto vinculado.
- `meal-builder`: favoritos y nombre del catálogo en la biblioteca.
- `meal-generator`: conjunto propuesto desde el catálogo.

## Impact

- `src-tauri/resources/concept-links-usda.csv`, `src-tauri/src/db/catalog_links.rs` (nuevo), `foods_repo.rs`, `commands/food_db.rs`, `lib.rs` (comando `apply_catalog_links`).
- Frontend: `SourcesView.tsx`, `FoodLibrary.tsx`, `lib/foodDb.ts`.
