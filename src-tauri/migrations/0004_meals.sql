-- 0004: comidas guardadas del constructor de platos (FOOD OS Fase 4).
-- La composición y la instantánea nutricional viven en versiones inmutables (`meal_version` y
-- tablas hijas). Nombre, notas, preparación, etiquetas, favorito e imagen son metadatos editables.
-- `meal_target` ya existe (objetivos por franja, Fase 1): la entidad MealTarget es `meal_version_target`.

CREATE TABLE meal (
  id                      INTEGER PRIMARY KEY AUTOINCREMENT,
  name                    TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 120),
  notes                   TEXT CHECK (notes IS NULL OR length(notes) <= 10000),
  instructions            TEXT CHECK (instructions IS NULL OR length(instructions) <= 10000),
  duplicated_from_meal_id INTEGER REFERENCES meal (id),
  created_at              TEXT NOT NULL,
  updated_at              TEXT NOT NULL
);
CREATE TRIGGER meal_no_delete BEFORE DELETE ON meal
BEGIN SELECT RAISE(ABORT, 'meals are never deleted'); END;

CREATE TABLE meal_version (
  id                INTEGER PRIMARY KEY AUTOINCREMENT,
  meal_id           INTEGER NOT NULL REFERENCES meal (id),
  version_no        INTEGER NOT NULL CHECK (version_no >= 1),
  plate_format      TEXT NOT NULL CHECK (plate_format IN (
                      'salad', 'bowl', 'plate', 'warm_bowl', 'cold_plate', 'wrap', 'sandwich', 'smoothie', 'custom')),
  servings          REAL NOT NULL CHECK (servings > 0),
  target_margin_pct REAL NOT NULL CHECK (target_margin_pct BETWEEN 0 AND 50),
  -- Resultado completo del motor (traza incluida), tal como se calculó al guardar.
  engine_result_json TEXT NOT NULL,
  created_at        TEXT NOT NULL,
  UNIQUE (meal_id, version_no)
);
CREATE INDEX meal_version_meal ON meal_version (meal_id, version_no);

CREATE TABLE meal_ingredient (
  version_id      INTEGER NOT NULL REFERENCES meal_version (id),
  position        INTEGER NOT NULL CHECK (position >= 0),
  food_id         TEXT NOT NULL REFERENCES food (id),
  role            TEXT CHECK (role IS NULL OR role IN (
                    'carbohydrate', 'protein', 'vegetable', 'fruit', 'added_fat', 'legume_mixed', 'condiment', 'other')),
  allocation_json TEXT NOT NULL DEFAULT '[]',
  locked          INTEGER NOT NULL DEFAULT 0 CHECK (locked IN (0, 1)),
  PRIMARY KEY (version_id, position)
);
CREATE INDEX meal_ingredient_food ON meal_ingredient (food_id);

CREATE TABLE meal_ingredient_quantity (
  version_id      INTEGER NOT NULL,
  position        INTEGER NOT NULL,
  amount          REAL NOT NULL CHECK (amount > 0),
  unit            TEXT NOT NULL CHECK (unit IN ('g', 'kg', 'mg', 'ml', 'portion')),
  portion_label   TEXT,
  measured_as     TEXT NOT NULL CHECK (measured_as IN ('edible', 'as_purchased', 'net_with_liquid')),
  weighed_state   TEXT,
  user_yield_pct  REAL,
  label_net_g     REAL,
  label_drained_g REAL,
  -- Porción comestible tal como se pesó (g o ml), según el motor al guardar.
  edible_amount   REAL NOT NULL,
  PRIMARY KEY (version_id, position),
  FOREIGN KEY (version_id, position) REFERENCES meal_ingredient (version_id, position)
);

CREATE TABLE meal_version_target (
  version_id INTEGER NOT NULL REFERENCES meal_version (id),
  metric     TEXT NOT NULL CHECK (metric IN (
               'energy_kcal', 'protein_g', 'carbohydrate_g', 'fat_g', 'fiber_g', 'vegetables_g', 'fruit_g')),
  value      REAL NOT NULL CHECK (value > 0),
  priority   TEXT NOT NULL CHECK (priority IN ('mandatory', 'preference')),
  PRIMARY KEY (version_id, metric)
);

CREATE TABLE meal_nutrient_snapshot (
  version_id    INTEGER NOT NULL REFERENCES meal_version (id),
  scope         TEXT NOT NULL CHECK (scope IN ('total', 'per_serving', 'ingredient')),
  position      INTEGER NOT NULL,  -- -1 para total y por ración
  nutrient_code TEXT NOT NULL REFERENCES nutrient_definition (code),
  unit          TEXT NOT NULL,
  value         REAL,
  status        TEXT NOT NULL,
  PRIMARY KEY (version_id, scope, position, nutrient_code)
) WITHOUT ROWID;

CREATE TABLE meal_group_composition (
  version_id INTEGER NOT NULL REFERENCES meal_version (id),
  role       TEXT NOT NULL,
  grams      REAL NOT NULL,
  pct        REAL,
  PRIMARY KEY (version_id, role)
) WITHOUT ROWID;

CREATE TABLE meal_favorite (
  meal_id    INTEGER PRIMARY KEY REFERENCES meal (id),
  created_at TEXT NOT NULL
);

CREATE TABLE meal_tag (
  meal_id INTEGER NOT NULL REFERENCES meal (id),
  tag     TEXT NOT NULL CHECK (length(tag) BETWEEN 1 AND 40),
  PRIMARY KEY (meal_id, tag)
) WITHOUT ROWID;
CREATE INDEX meal_tag_tag ON meal_tag (tag);

CREATE TABLE meal_image (
  meal_id    INTEGER PRIMARY KEY REFERENCES meal (id),
  mime       TEXT NOT NULL CHECK (mime IN ('image/jpeg', 'image/png', 'image/webp')),
  data       BLOB NOT NULL,
  created_at TEXT NOT NULL
);

-- Histórico inmutable: las versiones y todo lo que cuelga de ellas no se modifica ni se borra.
CREATE TRIGGER meal_version_no_update BEFORE UPDATE ON meal_version
BEGIN SELECT RAISE(ABORT, 'meal versions are immutable'); END;
CREATE TRIGGER meal_version_no_delete BEFORE DELETE ON meal_version
BEGIN SELECT RAISE(ABORT, 'meal versions are immutable'); END;
CREATE TRIGGER meal_ingredient_no_update BEFORE UPDATE ON meal_ingredient
BEGIN SELECT RAISE(ABORT, 'meal versions are immutable'); END;
CREATE TRIGGER meal_ingredient_no_delete BEFORE DELETE ON meal_ingredient
BEGIN SELECT RAISE(ABORT, 'meal versions are immutable'); END;
CREATE TRIGGER meal_ingredient_quantity_no_update BEFORE UPDATE ON meal_ingredient_quantity
BEGIN SELECT RAISE(ABORT, 'meal versions are immutable'); END;
CREATE TRIGGER meal_ingredient_quantity_no_delete BEFORE DELETE ON meal_ingredient_quantity
BEGIN SELECT RAISE(ABORT, 'meal versions are immutable'); END;
CREATE TRIGGER meal_version_target_no_update BEFORE UPDATE ON meal_version_target
BEGIN SELECT RAISE(ABORT, 'meal versions are immutable'); END;
CREATE TRIGGER meal_version_target_no_delete BEFORE DELETE ON meal_version_target
BEGIN SELECT RAISE(ABORT, 'meal versions are immutable'); END;
CREATE TRIGGER meal_nutrient_snapshot_no_update BEFORE UPDATE ON meal_nutrient_snapshot
BEGIN SELECT RAISE(ABORT, 'meal versions are immutable'); END;
CREATE TRIGGER meal_nutrient_snapshot_no_delete BEFORE DELETE ON meal_nutrient_snapshot
BEGIN SELECT RAISE(ABORT, 'meal versions are immutable'); END;
CREATE TRIGGER meal_group_composition_no_update BEFORE UPDATE ON meal_group_composition
BEGIN SELECT RAISE(ABORT, 'meal versions are immutable'); END;
CREATE TRIGGER meal_group_composition_no_delete BEFORE DELETE ON meal_group_composition
BEGIN SELECT RAISE(ABORT, 'meal versions are immutable'); END;

-- Una versión queda sellada al escribir su instantánea (lo último que se inserta): no admite filas nuevas.
CREATE TRIGGER meal_ingredient_sealed BEFORE INSERT ON meal_ingredient
WHEN EXISTS (SELECT 1 FROM meal_nutrient_snapshot WHERE version_id = NEW.version_id)
BEGIN SELECT RAISE(ABORT, 'meal versions are immutable'); END;
CREATE TRIGGER meal_ingredient_quantity_sealed BEFORE INSERT ON meal_ingredient_quantity
WHEN EXISTS (SELECT 1 FROM meal_nutrient_snapshot WHERE version_id = NEW.version_id)
BEGIN SELECT RAISE(ABORT, 'meal versions are immutable'); END;
CREATE TRIGGER meal_version_target_sealed BEFORE INSERT ON meal_version_target
WHEN EXISTS (SELECT 1 FROM meal_nutrient_snapshot WHERE version_id = NEW.version_id)
BEGIN SELECT RAISE(ABORT, 'meal versions are immutable'); END;
CREATE TRIGGER meal_group_composition_sealed BEFORE INSERT ON meal_group_composition
WHEN EXISTS (SELECT 1 FROM meal_nutrient_snapshot WHERE version_id = NEW.version_id)
BEGIN SELECT RAISE(ABORT, 'meal versions are immutable'); END;
