## Why

Tito pide (2026-12-24) más de 200 recetas saludables nuevas y otras más de 200 de desayuno y merienda, primando lo sencillo; recetas con productos de supermercado chino; poder decidir si una receta es de sus preferidas o no; y quitar las repetidas o muy parecidas.

## What Changes

- Catálogo de recetas ampliado: más de 200 nuevas de comida y cena, más de 200 nuevas de desayuno y merienda y unas 70 con productos de supermercado chino, etiquetadas `súper-chino`. Ingredientes nuevos citados a USDA (Foundation y SR Legacy) con origen y alérgenos.
- Se retiran del catálogo las recetas repetidas o casi iguales y una prueba impide que vuelvan a entrar.
- Cada receta puede marcarse como preferida o como «no me gusta». Las preferidas tienen filtro y fila propios y pesan más al crear la semana; las que no gustan no se proponen ni aparecen en la portada.
- Filtro «Súper chino» y «Pocos ingredientes» en Recetas. «Snacks» pasa a llamarse «Meriendas».
- Las comidas planificadas o registradas con una receta retirada conservan su copia guardada y se siguen viendo y cocinando.

Fuera de alcance: recetas creadas por el usuario, precios o disponibilidad por tienda, aprender preferencias de forma automática, cambiar la afinidad por ingredientes.

Cambio **sensible**: añade la migración 0012 (tabla nueva, sin tocar las existentes). Tito autorizó el 2026-12-23 avanzar sin aprobar cada propuesta.

## Capabilities

### New Capabilities
- `recipe-preferences`: marcar recetas como preferidas o descartadas y su efecto.

### Modified Capabilities
- `recipe-library`: tamaño, variedad y retirada de recetas parecidas.
- `weekly-autoplan`: preferidas y descartadas al proponer.

## Impact

`src-tauri/resources/recipes/`, `public/recipe-photos/`, `migrations/0012_recipe_preference.sql`, `domain/recipes`, `domain/planner/recipe_week.rs`, `db/recipes_repo.rs`, `db/recipe_week_repo.rs`, `db/meals_repo.rs`, `commands/recipes.rs`, `src/features/recipes/`, `src/features/week/`. Sin dependencias, capabilities ni CSP nuevas.
