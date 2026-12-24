# ADR 0005 — Vídeos de cocina locales

- Estado: aceptado (Tito pidió vídeos embebidos y autorizó avanzar sin aprobar cada propuesta, 2026-12-23)
- Fecha: 2026-12-23

## Contexto

El rediseño `simplify-happy-path` pide vídeos embebidos en las recetas. FOOD OS no tiene acceso a red (regla 4 de CLAUDE.md) y se distribuye solo para macOS (WKWebView).

## Decisión

1. **Vídeos incluidos en la app, no incrustados desde internet.** MP4 H.264 sin audio, 640×360, recortados a menos de un minuto, en `public/recipe-videos/` con su fotograma de portada. Solo licencias que permiten redistribuir y adaptar (dominio público, CC0, CC BY, CC BY-SA), con autor, licencia y página de origen en `videos.json`, en la ficha y en `ATTRIBUTION.md`.
2. **Reproducción desde un `blob:`.** El componente pide el fichero entero con `fetch` al propio origen y reproduce el `blob:`. WebKit pide los vídeos por rangos y el protocolo de recursos de Tauri no garantiza responderlos.
3. **CSP mínima.** Se añade `'self'` a `connect-src` (leer el fichero empaquetado) y `media-src 'self' blob:`. Ningún host remoto.
4. Cada vídeo se presenta como «técnica parecida», nunca como la elaboración exacta de la receta. `showsAnimalFoods` en `videos.json` marca los que enseñan carne, pescado, huevo o lácteos: no se asocian a recetas sin alimentos animales (lo comprueba una prueba).
5. **Descarga de originales**: Wikimedia Commons, de uno en uno y con un contacto en el `User-Agent` (la URL del repositorio, autorizada por Tito el 2026-12-23), como pide su política de robots.

## Alternativas descartadas

- **YouTube o Vimeo incrustados**: exigen red, abren la CSP a terceros y rompen el uso sin conexión. YouTube, además, rechaza reproductores sin cabecera `Referer` válida, que es el caso del origen `tauri://`.
- **Descargar los vídeos al usarlos**: exige una capability de red y un servidor propio.

## Consecuencias

- (+) Funcionan sin conexión y sin rastreo de terceros.
- (−) Cada vídeo suma entre 0,5 y 2 MB al instalador (unos 24 MB en total con `add-more-recipe-videos`).
- (−) La oferta con licencia libre es limitada: no todas las recetas tienen vídeo, y algunos llevan rótulos en inglés.
- Pendiente: comprobar la reproducción en WKWebView (macOS) con el instalador. En la ventana de prueba de Linux se usa WebKitGTK.
