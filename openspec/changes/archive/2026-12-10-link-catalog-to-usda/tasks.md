## 1. Datos y backend

- [x] 1.1 Mapeo curado `concept-links-usda.csv` (FDC ID + descripción de la fuente) y test de que cada fila cita un concepto y una fuente válidos
- [x] 1.2 Aplicar el mapeo al terminar cada importación (también a lo que dejó un primer arranque interrumpido), solo a registros sin vínculo; comando `apply_catalog_links`
- [x] 1.3 Búsqueda por nombre del concepto vinculado y favoritos por concepto (test con FDC 2646170)
- [x] 1.4 Conjunto propuesto del generador desde conceptos preferidos (test)

## 2. Frontend

- [x] 2.1 «Vincular con el catálogo» en Fuentes; biblioteca del constructor con nombre del catálogo

## 3. Verificación

- [x] 3.1 Verificar con scripts/check.sh en verde
