# Tasks

## 1. Documentación
- [x] 1.1 `docs/product/phase-5-food-preferences.md`, tabla de fases en `permanent-instructions.md` y estado en CLAUDE.md

## 2. Dominio (Rust puro, `domain/preferences/`)
- [x] 2.1 Modelo: niveles, ámbitos, tipos de exclusión, disponibilidad, estilos y texturas; resolución de preferencia más específica con regla ganadora; tests
- [x] 2.2 Exclusiones estrictas: ampliar `evaluate_food` (tipos, ámbitos, temporales, intolerancia estricta, registros sin revisar según D3); tests de «estricta siempre gana»
- [x] 2.3 Filtrado y ranking reutilizables (`filter_candidates`, `rank_candidates`) con prioridad de despensa; tests
- [x] 2.4 Sustituciones: similitud, puntuación con desglose y renormalización, consecuencias vía motor (mismos g e igual energía); tests
- [x] 2.5 Reglas de aprendizaje y sugerencias; tests (nunca toca exclusiones)

## 3. Datos e IPC
- [x] 3.1 Migración `0005_food_preferences.sql` con migración de `food_exclusion` y `food_favorite`; tests de conservación de datos de Fase 1/2
- [x] 3.2 `db/preferences_repo.rs`: CRUD de reglas, exclusiones, revisión de alérgenos, disponibilidad, despensa, atributos, preparación, eventos y sugerencias; edición masiva transaccional; `load_context`; tests
- [x] 3.3 `commands/preferences.rs` + `src/lib/preferences.ts`; validación de entrada
- [x] 3.4 Integración backend del constructor: violaciones en `evaluate_meal`, rechazo en `save_meal`, estado de preferencias en búsqueda, eventos de aprendizaje, `suggest_substitutions`; tests

## 4. Interfaz
- [x] 4.1 Gestor «Preferencias»: alimentos (búsqueda, categorías, filtros, selección múltiple y edición masiva), reglas por categoría/grupo/marca/estilo
- [x] 4.2 Exclusiones (tipos, ámbitos, temporales, revisión de alérgenos masiva), favoritos
- [x] 4.3 Despensa y disponibilidad; preparación y texturas; aprendizaje (interruptor, sugerencias, borrar historial)
- [x] 4.4 Constructor: insignias, bloqueados ocultos/deshabilitados, orden, «Sustituir» con consecuencias, aviso en comidas guardadas, «no me gustó»
- [x] 4.5 Tests Vitest + mockIPC del gestor y de sustituir

## 5. Verificación
- [x] 5.1 Revisión con `tauri-security-reviewer`
- [x] 5.2 Verificar con scripts/check.sh en verde
