# Tasks

## 1. Documentación y decisiones
- [ ] 1.1 ADR 0002 (modelo de composición: ampliar `food`, nutrientes fila-por-valor, inmutabilidad) y ADR 0003 (red: según decisión de Tito)
- [ ] 1.2 `docs/data-sources.md` (licencias, atribución, condiciones BEDCA/USDA/OFF, cómo descargar e importar) y referencia `fitness-science/references/food-composition.md` (EU1169 anexo I y XIV, EU1924 anexo, GS1)

## 2. Esquema
- [ ] 2.1 Migración `0003_food_composition.sql`: columnas nuevas de `food`, tablas de referencia, nutrientes, alias, códigos de barras, porciones, rendimientos, retención, favoritos, importación, FTS5, índices y triggers de inmutabilidad
- [ ] 2.2 Seeds: fuentes y licencias, estados de preparación, definiciones de nutrientes y unidades, 13 categorías, mapeos USDA/OFF → nutriente canónico; `name_norm` de los 137 conceptos
- [ ] 2.3 Tests de migración: base de Fase 1 con preferencias y alergias se conserva; triggers rechazan UPDATE/DELETE de nutrientes; `list_foods` del onboarding sigue devolviendo 137 conceptos

## 3. Dominio (Rust puro)
- [ ] 3.1 Tipos canónicos (`CanonicalFood`, `NutrientValue` con estado, `PreparationState`, `Basis`, `FoodKind`), conversión de unidades de masa y sal↔sodio, con tests
- [ ] 3.2 Validación de registros (finitos, no negativos, ≤ 100 g/100 g, azúcares ≤ HC, saturada ≤ grasa, GTIN GS1) con tests
- [ ] 3.3 Regla de prioridad de fuentes, calidad/confianza por tipo de fuente y clasificación de duplicado/conflicto/posible duplicado, con tests
- [ ] 3.4 Filtros nutricionales EU1924 y conversión etiqueta-por-ración → 100 g, con tests

## 4. Importación
- [ ] 4.1 Lectores canónicos CSV y JSON/JSONL (crate `csv`) con errores por fila y tests
- [ ] 4.2 Lector USDA FDC JSON en streaming (Foundation, SR Legacy, FNDDS, Branded) con fixtures sintéticos y tests
- [ ] 4.3 Lectores Open Food Facts CSV (TSV) y JSONL con conversión de unidades g→mg/µg y tests
- [ ] 4.4 `ImportWriter`: lotes transaccionales, duplicados/conflictos/política, incidencias, recuento de nutrientes faltantes, trabajo de importación; tests de reimportación y conflicto
- [ ] 4.5 Comandos `list_food_sources`, `import_food_file` (diálogo nativo desde Rust con `tauri-plugin-dialog`, hilo de fondo), `get_import_job`, `list_import_jobs`, `list_import_issues`

## 5. Red (solo si Tito la aprueba)
- [ ] 5.1 Adaptadores API USDA FDC (búsqueda/detalle con clave del usuario) y Open Food Facts (código de barras), desactivados por defecto, con ajustes y tests con respuestas simuladas

## 6. Búsqueda y alimentos personalizados
- [ ] 6.1 Repositorio de búsqueda (FTS5 + filtros + código de barras + paginación) y comando `search_foods`; test de rendimiento `#[ignore]` con 500 000 filas
- [ ] 6.2 Comandos `get_food`, `create_custom_food`, `duplicate_food`, `correct_food`, `set_favorite`, `link_food_to_concept`, con tests de histórico intacto

## 7. Frontend
- [ ] 7.1 Navegación y pantalla de búsqueda con filtros, resultados y avisos de procedencia
- [ ] 7.2 Ficha de alimento (nutrientes con "sin dato", procedencia, porciones, acciones) y formulario de alimento personalizado (Zod)
- [ ] 7.3 Asistente de importación con licencia, progreso e informe; página de fuentes y atribuciones
- [ ] 7.4 Tests Vitest + mockIPC de búsqueda, ficha, formulario e informe de importación

## 8. Verificación
- [ ] 8.1 Revisión con `tauri-security-reviewer` y `science-reviewer`; verificar mapeos USDA/OFF con ficheros reales (pendiente si no hay acceso) y documentarlo
- [ ] 8.2 Verificar con scripts/check.sh en verde
