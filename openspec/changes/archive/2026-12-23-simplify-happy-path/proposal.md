## Why

Tito (2026-12-23): «la aplicación es muy compleja y poco visual […] con más imágenes, vídeos embebidos y sin que sea tan compleja. Que el happy path sea claro». Hoy hay 12 pantallas al mismo nivel, la configuración inicial tiene 8 pasos y para llegar a «sé qué como esta semana» hay que guardar recetas una a una, planificarlas a mano, generar la lista y registrar en otra pantalla.

## What Changes

- **Un recorrido**: objetivo → semana → compra → cocinar → hecho. La navegación pasa de 12 destinos a 5: Hoy, Recetas, Semana, Compra y Progreso, más «Más» con todas las herramientas anteriores (constructor, generador, planificador avanzado, preparación, alimentos, preferencias, informes, perfil, datos). No se elimina ninguna función.
- **Inicio rápido** de 4 pantallas con fotos (objetivo, sobre ti, qué no comes, tus comidas) que usa los mismos comandos y validaciones. El asistente de 8 pasos queda como editor de «Perfil».
- **Semana con un botón**: `plan_recipe_week` rellena las franjas vacías con recetas aptas, ajustadas en raciones al objetivo de la franja, con afinidad, variedad y reutilización («cocina una vez, come dos»). Se puede pedir otra propuesta, cambiar una comida o fijar otra receta.
- **Modo cocina**: pasos a pantalla completa con foto o vídeo, ingredientes escalados a tus raciones, temporizador y «Me lo he comido» al terminar.
- **Vídeos embebidos**: clips de cocina de Wikimedia Commons con licencia libre, incluidos en la app (sin red), con autor y licencia visibles.
- **Más fotos** de recetas y, sin foto, la ilustración del plato con sus ingredientes en lugar de sectores de color.
- **Compra visual** por pasillos con nombres cortos y emoji; **Progreso** en una pantalla (energía de 7 días, peso).
- **Alergias y patrones**: se mantiene la exclusión estricta (decisión de Tito, Fase 5). Para no dejar la semana vacía, una pantalla reúne los ingredientes de recetas sin revisar con la propuesta de alérgenos y origen, y el usuario los confirma en bloque.
- Incluye las ramas de los PR #17 (nombres en español) y #13 (instalador de macOS).

Fuera de alcance: vídeos en streaming (YouTube), cuentas o red, cambios de fórmulas, migraciones de BD, voz, app móvil.

**Cambio sensible**: CSP (`media-src 'self' blob:` y `connect-src 'self'`, sin hosts externos) y una dependencia de fuente tipográfica (`@fontsource-variable/bricolage-grotesque`, OFL-1.1). Sin migraciones ni capabilities nuevas. Tito autorizó el 2026-12-23 no pausar para aprobar specs.

## Capabilities

### New Capabilities
- `simple-navigation`: cinco destinos, «Más» y pantalla «Hoy» con el siguiente paso.
- `weekly-autoplan`: semana de recetas con un botón, cambio de una comida y revisión de ingredientes.
- `cooking-mode`: preparación guiada a pantalla completa.
- `recipe-videos`: vídeos locales con licencia libre.

### Modified Capabilities
- `recipe-library`: ilustración del plato con sus ingredientes cuando no hay foto.
- `onboarding-flow`: inicio rápido de 4 pantallas; el asistente completo pasa a editor.

## Impact

- Rust: `domain/planner/recipe_week.rs`, `db/recipe_week_repo.rs`, `commands/recipe_week.rs`, `domain/recipes` (vídeos), vistas de plan, comidas y compra con `recipeId`, nombre corto y emoji.
- Frontend: `App.tsx`, `components/AppNav.tsx`, `features/{home,week,cook,progress,more,start}`, `features/recipes`, `features/shopping`, tokens en `index.css`.
- Recursos: `public/recipe-photos/`, `public/recipe-videos/`, `resources/recipes/{photos,videos}.json`.
