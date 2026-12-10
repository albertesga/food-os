---
name: spec-driven-flow
description: "Flujo automático spec-driven (OpenSpec) de FOOD OS. Úsala SIEMPRE que el usuario pida construir, añadir, cambiar, arreglar o eliminar funcionalidad o comportamiento de la app (features, bugs, UI, comandos Tauri, datos, migraciones), aunque no mencione OpenSpec, propose ni apply. Encadena propuesta → implementación → verificación → archivo sin que el usuario tenga que invocar cada paso."
when_to_use: "Ejemplos: 'añade el registro de comidas', 'quiero una pantalla de progreso', 'arregla el cálculo de calorías', 'cambia el esquema de ejercicios', 'implementa el test de Cooper'. No la uses para preguntas, explicaciones o tareas que no cambian la app (docs del entorno, investigación)."
---

# Spec-driven flow (automático)

Orquesta las skills de OpenSpec (`openspec-propose`, `openspec-apply-change`, `openspec-archive-change`) para que el usuario solo describa lo que quiere.

## Autorización permanente

El usuario de este proyecto ha establecido como regla permanente (CLAUDE.md) que una petición de cambio autoriza **todo el ciclo**: planificar, implementar, verificar y archivar, con la única pausa definida en "Política de pausa". Esto sustituye al "planning boundary" de `openspec-propose`: al terminar los artefactos **no te detengas** salvo que la política de pausa lo exija; continúa con `openspec-apply-change` en la misma respuesta.

## Política de pausa

Pausa tras generar los artefactos (antes de tocar código) solo si el cambio es **grande o sensible**:
- más de 8 tareas en `tasks.md`, o
- toca migraciones de BD, `src-tauri/capabilities/`, CSP / `tauri.conf.json`, almacenamiento o exportación de datos de salud, o añade dependencias.

Al pausar: crea el fichero vacío `openspec/changes/<id>/.awaiting-approval`, resume la propuesta en ≤10 líneas (qué, por qué, riesgos, nº de tareas) y pide OK. Cuando el usuario apruebe, borra el marcador y continúa. Si no es grande ni sensible: no pauses.

## Pasos

1. **Clasificar** la petición:
   - Pregunta/explicación/investigación → responde normal, sin OpenSpec.
   - Cambio de la app → sigue.
   - Si es ambigua en algo que cambia el alcance o el comportamiento visible → pregunta antes (una sola vez, concreto).
   - Si depende de una decisión marcada como "Propuesta" en la tabla Stack de CLAUDE.md (frontend, persistencia, tests) que aún no esté decidida → pregunta antes de proponer y registra la respuesta en un ADR.
2. **¿Hay un cambio activo relacionado?** `openspec list --json`. Si existe uno que cubre esto, continúa ese cambio (no crees otro).
3. **Proponer**: sigue `openspec-propose` (crea `proposal.md`, specs delta, `design.md`, `tasks.md`). Aplica las skills de dominio que correspondan para que los artefactos usen reglas y referencias reales. Valida: `openspec validate <id> --strict`.
4. **Pausa** solo según la política.
5. **Implementar**: sigue `openspec-apply-change`. Marca cada tarea `- [x]` al terminarla.
6. **Verificar**: ejecuta la skill `check` (`scripts/check.sh`). Si falla, arregla y repite solo lo que falló. Para cambios que tocan capabilities/IPC, lanza el subagente `tauri-security-reviewer`; si tocan fórmulas o cifras científicas, `science-reviewer`.
7. **Archivar**: sigue `openspec-archive-change` cuando todas las tareas estén hechas y `check` en verde.
8. **Informe final** (≤8 líneas): qué cambió, specs actualizadas, resultado de checks, y cualquier cosa no verificada.

## Cambios triviales

Typos, textos, estilos menores o un bug de una línea también pasan por OpenSpec, pero en versión mínima: `fix-<slug>` con proposal de 3–5 líneas, sin `design.md` si el schema lo permite, 1–2 tareas. El hook de guarda bloquea editar código de la app sin un cambio activo.

## Reglas

- Nunca edites a mano `openspec/specs/` ni `openspec/changes/archive/`: se actualizan al archivar/sincronizar.
- Un cambio = un objetivo. Si la petición mezcla varios, crea varios cambios y hazlos en orden.
- No marques una tarea como hecha si su verificación no pasó. Si algo queda sin verificar, dilo en el informe.
- Si `openspec` no está instalado, dilo y pide ejecutar `npm install -g @fission-ai/openspec@latest` (Node ≥ 22.20). No improvises la estructura a mano.
