# Tasks

## 1. Documentación y dependencias
- [x] 1.1 `docs/product/phase-6-meal-generator.md`, tabla de fases, CLAUDE.md; ADR 0002 (solver `good_lp` + `microlp` tras trait propio)
- [x] 1.2 Añadir `good_lp` (sin features por defecto, feature `microlp`) y subir `rust-version` a 1.88

## 2. Dominio (`domain/generator/`)
- [x] 2.1 Modelo de petición/resultado, niveles, modos y pesos; validación; rol sugerido en Rust; tests
- [x] 2.2 Modelo MILP neutro + trait `MilpSolver` + implementación `microlp` con límite de tiempo; tests del adaptador
- [x] 2.3 Coeficientes desde el motor, construcción del modelo (cotas, roles, objetivos duros/blandos, penalizaciones) y verificación con el motor; tests
- [x] 2.4 Factibilidad: comprobaciones previas y diagnóstico elástico con conflictos explicados; tests de casos imposibles
- [x] 2.5 Alternativas con cortes de diversidad; tests (5 distintas, menos si no hay)
- [x] 2.6 Optimizar comida existente: acciones → petición, propuesta con antes/después; tests

## 3. Datos e IPC
- [x] 3.1 `db/generator_repo.rs`: candidatos permitidos con datos, preferencias, despensa, precio/tiempo, prefiltrado ≤ 40 por rol; tests con BD en memoria
- [x] 3.2 `commands/generator.rs` (`generate_meals`, `optimize_meal`) + `src/lib/generator.ts`

## 4. Interfaz
- [x] 4.1 Pantalla «Generador»: objetivos con nivel, ingredientes (seleccionar, preferir, excluir, bloquear, mín/máx), modo y pesos, resultados y conflictos, «Enviar al constructor»
- [x] 4.2 «Optimizar esta comida» en el constructor con vista previa antes/después y aplicar/descartar
- [x] 4.3 Tests Vitest + mockIPC del generador y de la vista previa

## 5. Verificación
- [ ] 5.1 Revisión con `tauri-security-reviewer` y `science-reviewer`
- [ ] 5.2 Verificar con scripts/check.sh en verde
