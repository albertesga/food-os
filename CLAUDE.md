# FOOD OS

App de escritorio (Tauri 2) de fitness y nutrición: registro de comidas y entrenamientos, programación de entrenamiento, evaluaciones físicas y analítica de progreso. Datos locales, offline-first.

> Estado: entorno de Claude Code preparado. **La app aún no está iniciada.** No generes código de la app sin que se pida explícitamente.

## Stack

| Capa | Elección | Estado |
|---|---|---|
| Shell de escritorio | Tauri 2 (Rust) | Decidido |
| Frontend | React + TypeScript + Vite | Propuesta, confirmar antes de scaffold |
| Persistencia | SQLite local (`tauri-plugin-sql` o `rusqlite` en Rust) | Propuesta, decidir con ADR |
| Lógica de dominio | Rust puro, sin dependencias de Tauri | Decidido |
| Tests | `cargo test` (dominio), Vitest + `@tauri-apps/api/mocks` (frontend) | Propuesta |

Si cambias una decisión de esta tabla, escribe un ADR en `docs/adr/NNNN-titulo.md`.

## Arquitectura (objetivo)

```
food-os/
├── src/                      # Frontend (UI, estado de vista; sin lógica científica)
├── src-tauri/
│   ├── src/
│   │   ├── main.rs           # Solo llama a lib::run()
│   │   ├── lib.rs            # Builder, plugins, manage(state), generate_handler!
│   │   ├── commands/         # Capa IPC fina: valida entrada, llama a domain/, mapea errores
│   │   ├── domain/           # Lógica pura y testeable: nutrition, training, assessments, analytics
│   │   ├── db/               # Repositorios + migraciones versionadas
│   │   └── error.rs          # Error único con thiserror + Serialize
│   ├── capabilities/         # Un fichero JSON por capability, mínimo privilegio
│   └── tauri.conf.json
├── docs/adr/
└── .claude/                  # settings.json (plugins) + skills/
```

Reglas de capas:
1. `domain/` no importa `tauri`. Toda fórmula científica vive aquí, con test y comentario que cite su fuente.
2. `commands/` no contiene lógica de negocio: deserializa, valida, delega, devuelve `Result<T, AppError>`.
3. El frontend nunca recalcula métricas científicas; las pide por IPC.
4. Sin acceso a red por defecto. Cualquier petición remota requiere ADR y capability explícita.

## Convenciones de datos (compartidas por todas las skills)

- **Unidades internas SI/métricas**: masa en kg, altura en cm, energía en kcal, distancia en m, tiempo en s, FC en lpm. Conversión a imperial solo en la UI.
- **Fechas**: ISO 8601; instantes en UTC, días de calendario como fecha local `YYYY-MM-DD`.
- **IDs de ejercicios**: slug kebab-case en inglés y estable (`barbell-back-squat`). Los nombres visibles se traducen.
- **Redondeo**: solo en presentación. Se almacena el valor sin redondear.
- **Datos de salud**: son categoría especial (RGPD art. 9). Se guardan solo en local; nunca se envían ni se registran en logs.

## Reglas para Claude

- Responde en español, conciso. Si una decisión de producto o arquitectura no está clara, **pregunta** antes de implementar.
- Usa la skill que corresponda (lista abajo). Si una tarea cruza dominios, combina skills; cada una es independiente.
- **No inventes**: ni APIs de Tauri, ni nombres de permisos, ni fórmulas, ni citas. Si no puedes verificarlo en la documentación oficial o en `references/` de la skill, dilo y márcalo como pendiente de verificar.
- Las cifras científicas deben salir de `references/` de la skill correspondiente. No cites DOIs/PMIDs que no estén allí o que no hayas comprobado.
- FOOD OS no diagnostica ni prescribe tratamiento médico. Ante señales de riesgo (dolor torácico, embarazo, patologías, TCA), la app muestra aviso y recomienda profesional sanitario.
- Antes de dar por terminada una tarea de código: skill `check` (`scripts/check.sh`: fmt, clippy, tests, lint, typecheck, `openspec validate`).
- Commits: Conventional Commits (`feat:`, `fix:`, `docs:`, `refactor:`, `test:`, `chore:`).

## Flujo de trabajo: spec-driven automático (OpenSpec)

**Regla permanente del usuario**: cualquier petición que cambie la app (feature, bug, UI, datos, comandos) sigue la skill `spec-driven-flow` sin que el usuario escriba propose/apply/archive. La petición autoriza el ciclo completo: proponer → implementar → verificar → archivar.

**Política de pausa** (decidida por el usuario 2026-12-10): pausa tras la propuesta y espera OK **solo** si el cambio tiene >8 tareas o toca migraciones de BD, capabilities/permisos, CSP/`tauri.conf.json`, datos de salud (almacenamiento/exportación) o añade dependencias. Si no, sigue sin parar.

- OpenSpec 2.x (`@fission-ai/openspec`, MIT). Specs vivas en `openspec/specs/`, cambios en `openspec/changes/`, contexto y reglas en `openspec/config.yaml`.
- Skills de OpenSpec generadas por `openspec init` en `.agents/skills/` (enlazadas desde `.claude/skills/`). Regenerar con `openspec update`; no editarlas a mano.

## Harness (`.claude/`)

| Pieza | Qué hace |
|---|---|
| Hook `SessionStart` | Muestra cambios OpenSpec activos y su progreso |
| Hook `UserPromptSubmit` | Si el mensaje parece una petición de cambio, recuerda el flujo spec-driven |
| Hook `PreToolUse` (Edit/Write) | Bloquea editar código de la app sin cambio activo o con cambio esperando aprobación; protege `openspec/specs/`, archivo y secretos |
| Hook `PostToolUse` (Edit/Write) | Formatea con rustfmt / prettier si están disponibles |
| Hook `Stop` | Si una implementación quedó a medias, pide continuar (una vez) |
| Skill `check` | `scripts/check.sh` |
| Subagente `tauri-security-reviewer` | Revisa capabilities, CSP, IPC y SQL del cambio |
| Subagente `science-reviewer` | Contrasta fórmulas y citas con `references/` |

Los hooks usan solo Node (requisito de Tauri), sin dependencias.

## Skills del proyecto (`.claude/skills/`)

| Skill | Úsala para |
|---|---|
| `tauri-desktop-engineering` | Arquitectura Tauri 2, comandos IPC, estado, capabilities/permisos, plugins, SQLite, empaquetado |
| `fitness-science` | Gasto energético, macros, proteína, composición corporal, fórmulas fisiológicas |
| `exercise-library` | Modelo de datos y catálogo de ejercicios, músculos, patrones, equipamiento |
| `training-programming` | Diseño de rutinas, volumen, intensidad, progresión, periodización |
| `fitness-assessments` | Protocolos de test (1RM, antropometría, cardio), cribado PAR-Q+ |
| `performance-analytics` | Métricas de carga, tendencias, e1RM, cambio significativo, gráficas de progreso |
| `spec-driven-flow` | Orquesta OpenSpec automáticamente para cualquier cambio de la app |
| `check` | Verificación completa (Rust, frontend, OpenSpec) |

## Plugins oficiales (`.claude/settings.json`)

`frontend-design`, `feature-dev`, `pr-review-toolkit`, `plugin-dev` del marketplace `claude-plugins-official`. Declararlos en el repo no los instala: cada máquina ejecuta una vez `scripts/setup.sh`.

- `feature-dev`: sus agentes de exploración y arquitectura pueden usarse dentro de la fase de propuesta; el flujo manda `spec-driven-flow`.
- `frontend-design`: UI con criterio visual; respeta el sistema de diseño que definamos.
- `pr-review-toolkit`: revisión de PRs antes de merge.
- `plugin-dev`: solo para crear/modificar skills, hooks o plugins de Claude Code.
