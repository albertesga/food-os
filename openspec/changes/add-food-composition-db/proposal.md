# Proposal

## Why

La exactitud nutricional de FOOD OS depende de una base de datos de composición de alimentos real. La Fase 1 dejó un catálogo de 137 alimentos genéricos (nombre, categoría, rol culinario, alérgenos UE, origen) **sin valores nutricionales**. La Fase 2 (prompt 2 de Tito) pide el modelo canónico, la procedencia de cada dato, un motor de importación, búsqueda y alimentos personalizados, todo offline tras importar.

## What Changes

- **Modelo canónico normalizado** sobre la tabla `food` existente (se amplía con migración, no se reemplaza): tipo de registro (concepto de catálogo, genérico, producto comercial, personalizado), estado de preparación, marca, nombre científico, categoría/subcategoría, grupo de alimentos, rol culinario, alias y códigos de barras.
- **Nutrientes por 100 g (o 100 ml) de porción comestible** en una tabla fila-por-nutriente (`food_nutrient`) definida por `nutrient_definition` (energía kcal/kJ, macros, carbohidratos totales y disponibles por separado, azúcares, grasas por tipo, fibra, sodio, sal, minerales y vitaminas con su unidad). Un nutriente ausente es **ausente** (sin fila o estado `not_available`), nunca 0.
- **Estados de preparación** (crudo, cocinado, hervido, a la plancha, asado, frito, escurrido, congelado, seco/deshidratado, tal como se vende, sin especificar): arroz seco y arroz cocido son registros distintos. Porción comestible, rendimiento de cocción y factores de retención se guardan solo cuando una fuente los da.
- **Procedencia y calidad** por registro: fuente, ID original, fecha de obtención, última actualización de la fuente, tipo de fuente, estado de verificación, licencia, atribución, indicador de calidad y confianza. Regla de prioridad entre fuentes documentada y testeada. Sin fusiones automáticas por nombre parecido.
- **Histórico inmutable**: los valores nutricionales guardados no se actualizan ni borran (triggers); una corrección crea un registro nuevo que referencia al original.
- **Motor de importación**: CSV y JSON en plantilla canónica de FOOD OS, adaptadores de ficheros descargados de USDA FoodData Central (JSON) y Open Food Facts (CSV/JSONL), import masivo en streaming, normalización, validación de campos, detección de duplicados y conflictos, y un informe por trabajo de importación (importados, omitidos, errores, duplicados, campos que faltan). Nunca sobrescribe en silencio.
- **Búsqueda rápida** (índice FTS5 sin tildes): nombre, alias, categoría, grupo, código de barras, marca y características nutricionales, con filtros basados en umbrales del Reglamento (CE) 1924/2006 (alto en proteínas, alto en fibra, bajo en grasas saturadas, bajo en azúcares), ordenar por carbohidratos y rango de energía. Sin etiquetas de "sano/no sano".
- **Datasets USDA incluidos** (petición de Tito, 2026-12-10): los ZIP oficiales sin modificar de FoodData Central Foundation (2026-10-29), SR Legacy (2018-04) y FNDDS (2024-10-31), dominio público CC0, se guardan en `data/usda/` con su procedencia y SHA-256, se incrustan en la app y se importan con un botón, sin red.
- **Alimentos personalizados**: crear, introducir datos de etiqueta, raciones, duplicar, corregir (nueva versión) y favoritos, preservando el registro original.
- **UI**: pantalla "Base de alimentos" con buscador, ficha con procedencia, importador con informe y "Mis alimentos".
- Los 137 alimentos de la Fase 1 se conservan íntegros como **conceptos de catálogo** (tipo `concept`, estado `unspecified`, fuente `foodos-catalog`); los registros con nutrientes se pueden vincular a un concepto solo por acción explícita del usuario o mapeo curado con ID de fuente, nunca por similitud de nombre.

**Sensible**: migración de BD nueva, dependencias nuevas (crates `csv`, `zip`, `tauri-plugin-dialog`) y ~18 MB de datasets en el repositorio y licencias de datos de terceros.

Fuera de alcance:
- Adaptadores de API en línea (USDA FDC, Open Food Facts) y cualquier acceso a red: decisión de Tito del 2026-12-10, solo ficheros offline en esta fase.
- Constructor de platos, cálculo de platos, planes y seguimiento (Fases 3+).
- Datasets que no se pueden redistribuir o no caben en el repositorio: BEDCA (no autoriza redistribución ni uso no personal sin permiso expreso de AESAN/BEDCA), USDA Branded (187 MB comprimido, supera el límite de 100 MB por fichero de GitHub) y los volcados completos de Open Food Facts (varios GB). Se importan como ficheros del usuario.
- Adaptador BEDCA: BEDCA no ofrece descarga masiva oficial y su formato de exportación no se ha podido verificar desde este entorno. Queda pendiente hasta disponer de un fichero real; mientras tanto, la plantilla CSV canónica permite importar datos BEDCA obtenidos por el usuario para uso personal.
- Ficheros CSV multi-tabla de USDA (se usa la descarga JSON, equivalente y más pequeña).
- Fotos de producto de Open Food Facts (CC BY-SA, otra licencia).
- Cálculo de rendimientos o retenciones a partir de recetas (solo se almacenan los publicados por una fuente).

## Capabilities

### New Capabilities
- `food-composition`: modelo canónico de alimento, nutrientes por 100 g/100 ml de porción comestible, definiciones de nutrientes y unidades, estados de preparación, porciones, rendimientos de cocción y factores de retención.
- `food-provenance`: fuentes, licencias, atribución, verificación, calidad, confianza, regla de prioridad e inmutabilidad del histórico.
- `food-import`: importación CSV/JSON/masiva, adaptadores de USDA FDC y Open Food Facts, validación, duplicados, conflictos e informe de importación.
- `food-search`: búsqueda por texto, alias, categoría, grupo, código de barras, marca y nutrientes, con filtros.
- `custom-foods`: alimentos personalizados, datos de etiqueta, raciones, duplicar, corregir con versión y favoritos.

### Modified Capabilities
- `food-catalog`: el catálogo de la Fase 1 pasa a ser el conjunto de conceptos de catálogo dentro del modelo canónico; se elimina la prohibición de valores nutricionales "en esta fase" (los conceptos siguen sin valores propios).

## Impact

- `src-tauri/migrations/0003_food_composition.sql` (nueva), `src-tauri/src/domain/composition/` (modelo, nutrientes, validación, prioridad, duplicados, filtros), `src-tauri/src/import/` adaptadores, `src-tauri/src/db/foods_repo.rs`, comandos IPC nuevos.
- Frontend: `src/features/food-db/`, navegación entre onboarding/ajustes y base de alimentos.
- Dependencias (crates): `csv` (MIT/Unlicense), `zip` (MIT, solo descompresión deflate de los datasets incluidos), `tauri-plugin-dialog` (MIT/Apache-2.0, usado solo desde Rust: el diálogo de fichero lo abre el backend y la webview nunca envía rutas; no se añaden permisos a `capabilities/`).
- Documentación: `docs/data-sources.md` (licencias y atribución), ADR 0002 (modelo de datos de composición), referencia nueva `fitness-science/references/food-composition.md`.
