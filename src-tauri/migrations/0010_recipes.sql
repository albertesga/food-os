-- 0010: biblioteca de recetas (cambio add-recipe-library).
-- Las recetas son un recurso de solo lectura incluido en la app (resources/recipes/); aquí solo se
-- guarda lo que decide el usuario. Nada de esta migración modifica tablas anteriores.

-- Ingredientes preferidos del usuario (conceptos del catálogo), máximo 20.
CREATE TABLE recipe_focus_ingredient (
  concept_id TEXT PRIMARY KEY REFERENCES food (id),
  position   INTEGER NOT NULL CHECK (position >= 0),
  added_at   TEXT NOT NULL
);
CREATE TRIGGER recipe_focus_ingredient_max BEFORE INSERT ON recipe_focus_ingredient
WHEN (SELECT count(*) FROM recipe_focus_ingredient) >= 20
BEGIN SELECT RAISE(ABORT, 'max 20 focus ingredients'); END;

-- Origen de una comida guardada desde una receta (histórico: solo INSERT).
CREATE TABLE meal_recipe_origin (
  meal_id                INTEGER PRIMARY KEY REFERENCES meal (id),
  recipe_id              TEXT NOT NULL CHECK (length(recipe_id) BETWEEN 1 AND 120),
  recipe_catalog_version TEXT NOT NULL,
  adaptations_json       TEXT NOT NULL DEFAULT '[]',
  created_at             TEXT NOT NULL
);
CREATE INDEX meal_recipe_origin_recipe ON meal_recipe_origin (recipe_id);
CREATE TRIGGER meal_recipe_origin_no_update BEFORE UPDATE ON meal_recipe_origin
BEGIN SELECT RAISE(ABORT, 'recipe origin is immutable'); END;
CREATE TRIGGER meal_recipe_origin_no_delete BEFORE DELETE ON meal_recipe_origin
BEGIN SELECT RAISE(ABORT, 'recipe origin is immutable'); END;
