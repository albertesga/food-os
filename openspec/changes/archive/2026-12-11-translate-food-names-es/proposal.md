## Why

Los registros importados de USDA FoodData Central (Foundation 424, SR Legacy 7.793, FNDDS 5.432 = 13.649) guardan su descripción original en inglés en `food.name_es`, y esos nombres aparecen tal cual en búsqueda, constructor, Mis comidas, planificador, compra, panel, informes y exportaciones. También salen en inglés los grupos de alimentos USDA (197) y las etiquetas de ración («1 cup, chopped»). Tito (2026-12-11): «hay muchas comidas/ingredientes que salen en inglés. traduce».

## What Changes

- Nueva columna `food.display_name_es` (migración 0011) con el nombre en español para mostrar. `name_es` (nombre original de la fuente) no cambia: sigue siendo inmutable (principio de histórico y procedencia).
- Recurso curado `src-tauri/resources/i18n/usda-names-es.tsv` (fuente, FDC ID, nombre original, nombre en español) que se aplica al arrancar y tras cada importación USDA, solo si el nombre original coincide (si USDA cambia la descripción, no se aplica una traducción desactualizada).
- Toda la UI, informes y exportaciones muestran `COALESCE(display_name_es, name_es)`. Las exportaciones incluyen además el nombre original.
- Búsqueda: el índice FTS usa el nombre en español y añade el original en inglés como alias, para buscar en ambos idiomas.
- Grupos de alimentos USDA: columna `food_group.name_es` con diccionario curado. Etiquetas de ración: traducción solo visual en el frontend con diccionario cerrado (la etiqueta original sigue siendo la clave guardada); lo que no está en el diccionario se muestra en el original.
- La traducción nunca toca valores nutricionales, cantidades ni FDC ID. Si una traducción es dudosa, se deja el original.

Cambio **sensible**: toca migración de BD y exportación.

## Capabilities

### New Capabilities
- `food-name-translation`: nombres, grupos y raciones de fuentes en inglés mostrados en español conservando el original.

### Modified Capabilities
- `food-search`: el escenario «Nombre del catálogo en español» pasa a mostrar el nombre traducido.

## Impact

- `src-tauri/migrations/0011_food_display_name.sql`, `db/mod.rs`, `db/food_names.rs` (nuevo), repos que leen `name_es`, `src/lib/portionLabel.ts` (nuevo), recursos TSV.
- Sin dependencias nuevas, sin capabilities ni CSP.
- Fuera de alcance: OFF/BEDCA/Branded y alimentos personalizados (ya los nombra el usuario); nombres de comidas guardadas por el usuario; textos de UI ya en español; snapshots históricos de registros ya guardados (se muestran con el nombre traducido del alimento si existe, sin reescribirlos).
