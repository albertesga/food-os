# Tasks

## 1. Documentación y datos
- [ ] 1.1 `docs/product/phase-8-shopping-meal-prep.md`, tabla de fases y CLAUDE.md
- [ ] 1.2 `data/food-safety/guidance.json` con las fichas verificadas (fuente, URL, fecha de consulta)

## 2. Datos
- [ ] 2.1 Migración `0007_shopping_meal_prep.sql` (listas, fuentes, líneas, preferencias por alimento, movimientos de despensa, precios, lotes, destinos, eventos) con triggers de inmutabilidad; tests

## 3. Dominio
- [ ] 3.1 `domain/shopping`: medida de compra por uso, agregación, grupos, despensa; tests
- [ ] 3.2 `domain/shopping`: costes (uso, comida, día, semana, comparación) y export Markdown/CSV; tests
- [ ] 3.3 `domain/prep`: batch cooking y selección de fichas de seguridad; tests

## 4. Repositorio e IPC
- [ ] 4.1 `db/shopping_repo.rs`: generar, listar, editar, favoritas, actualizar desde el plan, despensa/movimientos, precios; tests en memoria
- [ ] 4.2 `db/prep_repo.rs`: plan de batch, lotes y eventos; tests
- [ ] 4.3 `commands/{shopping,prep}.rs` (+ export con diálogo nativo), registro en `lib.rs`, `src/lib/{shopping,prep}.ts` con Zod

## 5. Interfaz
- [ ] 5.1 Pantalla «Compra»: generar por alcance, grupos, líneas, estados, despensa, edición, favoritas, actualizar, copiar/exportar, costes
- [ ] 5.2 Pantalla «Preparación»: tareas de batch, registrar lote, lotes con ficha de seguridad y eventos; precios y comparación de comidas
- [ ] 5.3 Tests Vitest + mockIPC

## 6. Verificación
- [ ] 6.1 Revisión con `tauri-security-reviewer` (export a fichero)
- [ ] 6.2 Verificar con scripts/check.sh en verde
