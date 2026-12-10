# Proposal

## Why

FOOD OS necesita conocer al usuario antes de construir platos: perfil, objetivos, número y horario de comidas, alimentos que le gustan y restricciones. Es la Fase 1 del plan maestro de Tito y la base configurable de los cálculos nutricionales de fases posteriores. El repositorio aún no tiene código de app, así que este cambio también crea el esqueleto Tauri 2 + React.

## What Changes

- Esqueleto de la app: Tauri 2 (Rust) + React + TypeScript + Vite + Tailwind CSS + componentes estilo shadcn/ui + Lucide; Zustand, Zod, TanStack Query.
- Base de datos SQLite local (`rusqlite`, ADR 0001) con migraciones versionadas y un catálogo inicial de alimentos **sin valores nutricionales** (nombre, categoría, rol culinario, alérgenos UE, origen animal). Los valores de composición llegarán en una fase posterior desde una base de datos real.
- Onboarding en 8 pasos visuales con indicador de progreso: perfil, objetivos, objetivos diarios, comidas, restricciones, preferencias de alimentos, cocina, resumen (restricciones antes que alimentos para que el explorador ya muestre los bloqueos).
- Estimación opcional de energía (Mifflin-St Jeor × PAL FAO/OMS/UNU) etiquetada como estimación, con método explicado y editable.
- Alergias como restricción estricta; intolerancias con gravedad; patrón dietético; preferencias personales separadas.
- Edición posterior de toda la configuración desde una pantalla de ajustes; persistencia tras reiniciar.
- Objetivos diarios versionados: guardar un cambio crea una versión nueva y no sobrescribe la anterior.

**Sensible**: crea migraciones de BD, guarda datos de salud (peso, cintura, alergias), añade dependencias (npm y crates) y define `tauri.conf.json`/CSP y capabilities.

Fuera de alcance:
- Valores nutricionales de alimentos, constructor de platos, cálculo de platos, plan semanal, seguimiento (Fases 2+).
- Fotos reales de alimentos (se usan emojis del sistema como imagen; fotos con licencia en una fase posterior).
- Sincronización, cuentas o red. Exportación de datos.
- Recomendaciones automáticas de alimentos (solo se deja la regla de filtrado por alergias/patrón lista y probada).

## Capabilities

### New Capabilities
- `user-profile`: datos personales, antropometría, actividad, unidades preferidas y objetivos (principal y secundarios).
- `nutrition-targets`: objetivos diarios de energía, macros, fibra, verdura, fruta y micronutrientes opcionales; estimación documentada; versionado histórico.
- `meal-schedule`: 2–6 comidas con nombre, hora, tipo, orden y objetivos por comida repartidos desde el día.
- `food-catalog`: catálogo local de alimentos por categoría con búsqueda, alérgenos y rol culinario.
- `food-preferences`: valoración de alimentos (encanta / gusta / neutral / no gusta / excluir).
- `dietary-restrictions`: alergias estrictas, intolerancias con gravedad, patrón dietético y su efecto sobre los alimentos permitidos.
- `cooking-preferences`: tiempo máximo, métodos, batch cooking, frío/caliente, equipamiento, presupuesto, nº de ingredientes y repetición.
- `onboarding-flow`: asistente por pasos, resumen final editable, confirmación y edición posterior.

### Modified Capabilities
- (ninguna; no hay specs previas)

## Impact

- Código nuevo: `src/` (frontend), `src-tauri/` (Rust: `commands/`, `domain/`, `db/`, `migrations/`, `capabilities/`), `package.json`, `vite.config.ts`, `index.html`.
- Dependencias nuevas (npm): react, react-dom, @tauri-apps/api, @tauri-apps/cli, vite, @vitejs/plugin-react, typescript, tailwindcss, @tailwindcss/vite, zustand, zod, @tanstack/react-query, lucide-react, @dnd-kit/core, @dnd-kit/sortable, recharts (gráfico de distribución de macros del resumen), class-variance-authority, clsx, tailwind-merge, vitest, @testing-library/react, jsdom, eslint.
- Dependencias nuevas (crates): tauri 2, tauri-build 2, serde, serde_json, thiserror, rusqlite (bundled).
- Datos: fichero SQLite en el directorio de datos de la app (local, nunca se envía).
- Documentación: README, ADR 0001, `docs/product/`.
