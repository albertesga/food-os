## Context

`food.name_es` de registros importados contiene la descripción original (inglés) y está protegido por el trigger `food_provenance_immutable`. Hay que mostrar español sin romper la procedencia.

## Decisions

- **db**: migración 0011 `ALTER TABLE food ADD COLUMN display_name_es TEXT` (el trigger no la cubre). `db/food_names.rs` aplica el TSV curado (mismo patrón que `catalog_links`): al arrancar y tras cada importación; solo rellena si `name_es` coincide con el original del TSV. Reescribe `food_fts.name` con el español y añade el original a `aliases`.
- **Recurso**: TSV `source_id \t fdc_id \t original \t es`, generado con un traductor por segmentos (las descripciones USDA son listas separadas por comas) revisado y un diccionario de términos; cada fila conserva el original. Sin traducción automática en tiempo de ejecución ni red.
- **Grupos**: columna `food_group.name_es` (misma migración) rellenada desde `resources/i18n/food-groups-es.tsv`; `food_group.name` queda en el original porque `domain::shopping` clasifica por él.
- **Raciones (frontend, solo presentación)**: la etiqueta de ración es la clave con la que se guardan las cantidades (`portion_label`), así que no se toca en BD ni en IPC. `src/lib/portionLabel.ts` traduce el texto visible con un diccionario cerrado; si falta un término muestra el original. No es lógica científica. Tests Vitest.
- **db (lecturas)**: las consultas que devuelven nombres para mostrar usan `COALESCE(f.display_name_es, f.name_es)` (cálculo, búsqueda, ficha, compra, preferencias, recetas, granos integrales). Las que clasifican por texto en inglés (grupo de compra, hints de revisión) siguen leyendo el original. Los nombres guardados en registros de ingesta no se reescriben: al leerlos se muestra la traducción si el nombre guardado coincide con el original. Exportación: alimentos con `display_name_es`; ingredientes de comidas con `food_name` (mostrado) y `food_name_original`. La importación por nombre acepta ambos.
- **frontend**: la ficha del alimento muestra el nombre original cuando difiere (`nameOriginal`).

## Risks / Trade-offs

- Calidad de traducción de 13.649 nombres: se prioriza fidelidad literal; los segmentos dudosos o nombres de marca (McDONALD'S…) se dejan en original.
- Tamaño del recurso (~1,5 MB) embebido en el binario: aceptable.
