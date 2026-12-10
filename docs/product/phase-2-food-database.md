# Fase 2 — Base de composición de alimentos e importación

Estado: implementada. Especificación en `openspec/specs/` (food-composition, food-provenance, food-import, food-search, custom-foods, food-catalog); decisiones en `docs/adr/0002-modelo-composicion-alimentos.md`; fuentes y licencias en `docs/data-sources.md`.

- Modelo canónico por 100 g/ml de parte comestible, con estado de preparación, procedencia, calidad y estado por valor. Un valor ausente nunca es 0.
- Los 137 alimentos de la Fase 1 se conservan como `kind='concept'` y se pueden vincular a registros con valores.
- Importación offline (CSV/JSON canónico, USDA FDC JSON, OFF CSV/JSONL) con validación, detección de duplicados, informe y sin sobrescritura.
- Datasets USDA (Foundation, SR Legacy, FNDDS; CC0) incluidos en `data/usda/` e importables sin red.
- No incluido: BEDCA (licencia no comercial y sin descarga oficial), USDA Branded y OFF (no verificados con fichero real; sin red en la app).
- Búsqueda FTS5 con filtros de nutrientes según umbrales del Reglamento (CE) 1924/2006; sin etiquetas «sano/no sano».
- No se ha probado todavía en una ventana Tauri real.

## Pendiente (revisión de seguridad)
- Límite de longitud de línea/registro en lectores CSV/JSONL (hoy solo hay tope de 4 GiB por fichero).
- `cargo audit` sobre zip, csv, rfd y tauri-plugin-dialog.
- CSP con `style-src 'unsafe-inline'` heredada de la Fase 1.
