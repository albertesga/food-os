## 1. Recursos

- [x] 1.1 Fotos de recetas revisadas de Wikimedia Commons y Flickr, `photos.json` y atribución
- [x] 1.2 Vídeos de Wikimedia Commons recortados a MP4 local, `videos.json` y atribución (3 vídeos en 7 recetas; ampliar es añadir entradas)
- [x] 1.3 ADR 0005 (vídeos locales) y CSP

## 2. Dominio y BD

- [x] 2.1 `domain/planner/recipe_week.rs` con tests (tipo de franja, raciones, ocupadas, reutilización, semilla)
- [x] 2.2 `db/recipe_week_repo.rs`: crear semana, rehacer, poner receta en franja, revisión de ingredientes; tests con BD
- [x] 2.3 Vídeos en el catálogo de recetas; `recipeId` en plan y comidas; nombre corto y emoji en compra
- [x] 2.4 Comandos IPC y registro

## 3. Frontend

- [x] 3.1 Identidad visual, navegación de 5 destinos y «Más»
- [x] 3.2 Inicio rápido de 4 pantallas y revisión de ingredientes
- [x] 3.3 Hoy
- [x] 3.4 Recetas: portada, tarjetas, ficha con vídeo e ilustración del plato
- [x] 3.5 Semana: rejilla con fotos, cambiar, otra propuesta
- [x] 3.6 Modo cocina con temporizador
- [x] 3.7 Compra por pasillos y Progreso
- [x] 3.8 Tests de Vitest de los flujos nuevos y adaptación de los existentes

## 4. Cierre

- [x] 4.0 Revisión de seguridad: alergia a un alimento concreto alcanza a lo que lo lleva, elaborados sin preseleccionar, «hoy» lo decide el backend
- [x] 4.1 Prueba en ventana real del recorrido completo
- [x] 4.2 README y CLAUDE.md al día
- [x] 4.3 Verificar con `scripts/check.sh` en verde
