# Tasks

## 1. Documentación
- [x] 1.1 `docs/product/phase-4-meal-builder.md` y tabla de fases en `permanent-instructions.md` y CLAUDE.md

## 2. Dominio (Rust puro)
- [x] 2.1 `domain/builder/model.rs`: formatos de plato, ingrediente del constructor con `locked`, conversión a `MealCalcInput`, ingredientes ajustables; tests
- [x] 2.2 `domain/builder/targets.rs`: objetivos (métrica, prioridad, margen), valores por ración y desviaciones g/kcal/%; tests con casos de la spec
- [x] 2.3 `domain/builder/snapshot.rs`: instantánea nutricional y de composición desde `MealResult`; tests

## 3. Datos e IPC
- [x] 3.1 Migración `0004_meals.sql` con triggers de inmutabilidad; tests de migración y de que UPDATE/DELETE fallan
- [x] 3.2 `db/meals_repo.rs`: guardar versión con recálculo, leer, listar/filtrar, duplicar, renombrar, detalles, favorito, etiquetas, imagen validada, recientes; tests
- [x] 3.3 `commands/meals.rs` (`evaluate_meal`, `save_meal`, `list_meals`, `get_meal`, `duplicate_meal`, `rename_meal`, `update_meal_details`, `set_meal_favorite`, `set_meal_tags`, `set_meal_image`, `list_recent_foods`) y `src/lib/meals.ts`

## 4. Interfaz
- [x] 4.1 Store del borrador (Zustand) y evaluación en tiempo real con debounce
- [x] 4.2 Biblioteca: búsqueda, categorías, favoritos, recientes, filtros, «+» rápido y arrastre
- [x] 4.3 Ingredientes: cantidad (campo, slider, raciones rápidas, unidad), estado pesado, rol, candado, detalle
- [x] 4.4 Ilustración SVG procedimental por formato, determinista y accesible
- [x] 4.5 Panel: totales, distribución de macros, composición por grupo con explicación, objetivos (obligatorio/preferencia, margen, precarga del plan) y feedback neutro
- [x] 4.6 Guardar / mis comidas: guardar, versión nueva, duplicar, renombrar, notas, preparación, raciones, etiquetas, imagen, favorito; navegación
- [x] 4.7 Tests Vitest + mockIPC del constructor y de guardar

## 5. Verificación
- [ ] 5.1 Revisión con `tauri-security-reviewer` y `science-reviewer`
- [ ] 5.2 Verificar con scripts/check.sh en verde
