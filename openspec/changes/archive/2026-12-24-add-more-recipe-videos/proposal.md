## Why

Tito pidió «vídeos embebidos» (2026-12-23) y el rediseño salió con solo 3 clips en 7 recetas, porque Wikimedia limita las descargas anónimas. Tito autorizó ese mismo día identificarse ante Wikimedia con la URL del repositorio para bajar los que faltan.

## What Changes

- Más clips de cocina de Wikimedia Commons (dominio público, CC0, CC BY, CC BY-SA), revisados uno a uno, recortados a menos de un minuto y sin audio, con su portada, su crédito y las recetas en las que se muestran.
- El catálogo comprueba que cada vídeo y su portada existen en la app y que ninguna receta apunta a dos vídeos.
- Regla editorial: un vídeo no enseña un ingrediente que contradiga la receta (por ejemplo, carne en una receta sin alimentos animales).

Fuera de alcance: vídeos desde internet, grabar vídeos propios, un vídeo distinto por receta, cambios en el reproductor.

No es un cambio sensible: sin migraciones, capabilities, CSP ni dependencias.

## Capabilities

### New Capabilities

Ninguna.

### Modified Capabilities
- `recipe-videos`: coherencia del vídeo con la receta e integridad de los ficheros.

## Impact

`src-tauri/resources/recipes/videos.json`, `public/recipe-videos/`, `src-tauri/src/domain/recipes/mod.rs` (pruebas del catálogo), README. El instalador crece entre 0,5 y 1,5 MB por vídeo.
