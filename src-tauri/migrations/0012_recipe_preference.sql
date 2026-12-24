-- 0012: recetas preferidas y descartadas (cambio expand-healthy-recipes).
-- El catálogo de recetas es un recurso de la app, no una tabla: el ID se valida en db/recipes_repo.rs.
-- Sin fila = sin marcar. Independiente de food_preference (preferencias por alimento).
CREATE TABLE recipe_preference (
  recipe_id  TEXT PRIMARY KEY CHECK (length(recipe_id) BETWEEN 1 AND 120),
  level      TEXT NOT NULL CHECK (level IN ('favorite', 'dislike')),
  updated_at TEXT NOT NULL
);
