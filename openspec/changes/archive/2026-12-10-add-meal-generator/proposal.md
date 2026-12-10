# Proposal

## Why

La Fase 6 (prompt 6 de Tito, 2026-12-10) pide la inteligencia diferencial de FOOD OS: generar composiciones de comida a partir de objetivos nutricionales e ingredientes elegidos mediante **optimización matemática**, no pidiendo cantidades a un LLM. Hoy el constructor (Fase 4) calcula y compara con objetivos, y la Fase 5 deja listos el filtrado y el ranking (`domain::preferences`), pero no existe ni el generador ni el ajuste automático de cantidades.

## What Changes

- **Motor de optimización** en Rust (`domain/generator/`): modelo de programación lineal entera mixta (MILP) con cantidades en gramos como variables continuas y selección de ingrediente como binarias; objetivo = suma ponderada de desviaciones normalizadas respecto a los objetivos más penalizaciones (preferencia, nº de ingredientes, tiempo de preparación, coste, cantidad excesiva). Pesos configurables por modo y por el usuario.
- **Interfaz de solver reemplazable** (`trait MilpSolver`): el modelo es propio y neutro; la primera implementación usa `good_lp` + `microlp` (Rust puro). Cambiar a HiGHS u otro no toca dominio ni UI.
- **Entradas**: objetivos de energía, proteína, HC, grasa, fibra, verdura y fruta (cada uno obligatorio, preferido u opcional), alimentos disponibles/seleccionados, preferidos, excluidos, bloqueados con cantidad, mínimos y máximos por ingrediente, máximo de ingredientes, tiempo de preparación máximo, preferencia de presupuesto, formato del plato y estructura por roles (p. ej., HC + proteína + verdura + grasa añadida).
- **Restricciones duras**: alergias y exclusiones estrictas de la Fase 5 se aplican **antes** del modelo (los alimentos bloqueados nunca son variables), por lo que no hay forma de relajarlas. Mínimos/máximos del usuario, estado de preparación válido y objetivos marcados obligatorios son restricciones del modelo.
- **Factibilidad**: estados `optimal`, `feasible` (factible pero no probado óptimo, p. ej., por límite de tiempo), `infeasible` y `unreliable` (sin solución fiable: error numérico, datos ausentes, verificación con el motor fallida). Cuando no es factible, comprobaciones previas deterministas y un modelo elástico explican qué restricciones chocan y cuánto. Nunca se devuelve en silencio una comida incorrecta.
- **Varias alternativas**: hasta 5 (o las que existan), distintas mediante cortes de «no repetir combinación» que obligan a cambiar al menos un número configurable de ingredientes.
- **Verificación con el motor de la Fase 3**: cada solución se recalcula con `calculate_meal` + `evaluate_targets`; los valores mostrados son los del motor, no los del modelo.
- **Modos**: equilibrado, alta proteína, alta fibra, presupuesto, mínimo de ingredientes, usar despensa y personalizado.
- **«Optimizar esta comida»** en el constructor: conservar bloqueados, subir/bajar/sustituir un ingrediente, optimizar el resto, añadir fibra, subir proteína, bajar energía o cambiar el reparto de macros. Siempre **vista previa** con antes/después; solo se aplica si el usuario confirma.
- **Pantalla «Generador»** y «Enviar al constructor» para editar y guardar cualquier solución.
- Comandos IPC `generate_meals` y `optimize_meal`.

**Sensible** según la política: añade dependencias (`good_lp`, `microlp`) y sube `rust-version` a 1.88 (requisito de `microlp`). Más de 8 tareas. No toca migraciones, capabilities, CSP ni almacenamiento de datos de salud (la generación no persiste nada; se guarda solo desde el constructor).

## Fuera de alcance

- Fase 7 y siguientes (plan diario/semanal, adherencia, lista de la compra).
- Recetas elaboradas o pasos de cocinado: solo combinaciones modulares de ingredientes.
- Restricciones de equipamiento: no hay dato de equipamiento ni de método por registro; se documenta como pendiente. El tiempo de preparación y el coste usan solo lo que el usuario introdujo en la Fase 5 (`prep_minutes`, `price_per_kg`).
- Persistir ajustes del generador o soluciones (no hay migración): se guardan como comida desde el constructor.
- Cualquier valor nutricional generado por IA o LLM.
- Builds o pruebas en Windows/Linux: solo macOS.
