## Context

El catálogo es un recurso de solo lectura (`resources/recipes/*.json`); los valores los calcula el motor con registros USDA. Lo que decide el usuario vive en SQLite.

## Decisions

1. **Preferencia de receta en tabla propia** (`recipe_preference`, migración 0012): `recipe_id` + `level` (`favorite` | `dislike`) + fecha. Sin fila = neutral. No tiene clave foránea porque las recetas no están en la BD; `db/recipes_repo` valida el ID contra el catálogo. Es independiente de las preferencias por alimento.
2. **Efecto en la semana** (`domain/planner/recipe_week.rs`): `FAVORITE_BONUS` suma a la puntuación, como criterio de producto de FOOD OS y no nutricional. Una receta descartada no es candidata ni sale entre las opciones de una franja. Una preferida nunca se salta un bloqueo por alergia o restricción.
3. **Recetas parecidas** (`domain/recipes/similarity.rs`): dos recetas del mismo tipo y formato son «casi iguales» si el índice de Jaccard de sus alimentos principales (sin condimentos, caldos, aceites, ajo, cebolla ni sésamo) es ≥ 0,75. Es una prueba del catálogo, no un cálculo en la app. La limpieza se hizo además a mano.
4. **Recetas retiradas**: `meals_repo::recipe_id_of` devuelve `None` si la receta ya no está en el catálogo, así la interfaz usa la comida guardada (ingredientes, pasos y valores), que es inmutable. `meal_recipe_origin` no se modifica.
5. **«Saludable» como criterio editorial**, no como declaración nutricional: base de verdura, fruta, legumbre, cereal integral y proteína poco procesada; poca miel o sirope; soja y caldo bajos en sal en las nuevas. Se revisaron energía, proteína, saturadas y sodio con los valores USDA.
6. **Datos de ingredientes nuevos**: los elaborados que dependen de la marca (salsa de ostras, hoisin, láminas de wonton…) llevan `brandDependent`, así no salen confirmados al revisar alérgenos.

## Risks

- Más recetas alargan la primera carga (se calcula una vez y se guarda en memoria): se mide en las pruebas.
- Las recetas sin foto con licencia libre muestran la ilustración, como hasta ahora.
