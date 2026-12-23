## Context

El dominio (motor, preferencias, planificador, compra, seguimiento) funciona y está probado. El problema es de producto: demasiados destinos y ningún camino entre ellos.

## Goals / Non-Goals

**Goals:** que un usuario nuevo tenga su semana con fotos en menos de 2 minutos; que «Hoy» diga siempre cuál es el siguiente paso; conservar todas las funciones.
**Non-Goals:** cambiar cálculos, esquema de BD o reglas de alergias.

## Decisions

1. **Semana desde recetas (domain puro).** `domain/planner/recipe_week.rs` recibe franjas con tipo y objetivo, candidatas (tipo, kcal, proteína, afinidad, minutos, proteína principal) y ocupación. Puntuación de criterio propio de FOOD OS, no una recomendación nutricional: desviación de energía tras elegir raciones (0,5–2 en pasos de 0,5) + 0,5 × desviación de proteína − 0,6 × afinidad + variedad − reutilización. Determinista para una semilla; «Otra propuesta» cambia la semilla.
   - Desayuno: recetas de desayuno. Snack, pre y post-entreno: snacks. Resto: bowls, ensaladas, platos calientes, cuchara y wraps.
   - Si al usuario le vale repetir, una receta principal se reutiliza una vez en los 2 días siguientes; si no, cada principal sale como máximo una vez.
   - Solo recetas aptas (`fit.suitable`). Las raciones se muestran siempre; nunca se cambian en silencio.
2. **Una comida guardada por receta** (`db/recipe_week_repo.rs`): se reutiliza la comida cuyo origen es esa receta sin adaptaciones y que sigue en su versión 1; si no existe, se crea con `save_as_meal`. No hay migración.
3. **Rehacer** borra solo entradas `planned` de origen `generated` desde hoy; no toca manuales, completadas, omitidas ni días pasados.
4. **Alergias**: `list_recipe_reviews` devuelve los registros de recetas pendientes de revisar. Con concepto vinculado se propone su origen y alérgenos; sin concepto, sin preselección: el usuario decide o la receta queda fuera. Escribe con `review_food_restrictions` existente.
5. **Vídeos locales, no YouTube.** La app es offline (ADR 0004) y los iframes de YouTube fallan en WKWebView con origen `tauri://` (Error 153, falta `Referer`). MP4 H.264 sin audio, recortados, en `public/recipe-videos/`. El protocolo `tauri://` no garantiza peticiones `Range`, que WebKit exige para `<video>`: el componente hace `fetch` del recurso y usa un `blob:`. ADR 0005.
6. **CSP**: `connect-src` añade `'self'` y se declara `media-src 'self' blob:`. Ningún host externo.
7. **Frontend**: vista única en `App.tsx` con 5 destinos y subvistas de «Más». Estado de modo cocina en Zustand. El planificador avanzado se conserva dentro de «Más».
8. **Identidad**: fondo claro neutro, fotografía como protagonista, verde de marca para estado, tomate para la acción principal, Bricolage Grotesque en títulos y fuente del sistema en texto.

## Risks / Trade-offs

- [Tamaño del instalador por vídeos] → clips ≤45 s a 640 px, objetivo ≤1,5 MB cada uno.
- [Fotos de un plato parecido] → rótulo «plato similar» y crédito.
- [Revisión en bloque de alérgenos demasiado rápida] → sin preselección si no hay concepto; los alérgenos propuestos se ven en cada fila; aviso de revisar etiquetas.
