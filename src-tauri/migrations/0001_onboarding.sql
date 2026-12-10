-- 0001: esquema del onboarding nutricional (FOOD OS Fase 1).
-- Unidades SI: kg, cm, kcal, g. Valores sin redondear. Instantes en UTC ISO 8601.
-- La configuración del perfil vive separada de los registros históricos de comidas (fases futuras).

CREATE TABLE user_profile (
  id                     INTEGER PRIMARY KEY CHECK (id = 1),
  nickname               TEXT NOT NULL,
  age_years              INTEGER NOT NULL CHECK (age_years BETWEEN 18 AND 100),
  sex                    TEXT CHECK (sex IN ('female', 'male')),
  height_cm              REAL NOT NULL CHECK (height_cm BETWEEN 120 AND 230),
  weight_kg              REAL NOT NULL CHECK (weight_kg BETWEEN 30 AND 300),
  target_weight_kg       REAL CHECK (target_weight_kg BETWEEN 30 AND 300),
  waist_cm               REAL CHECK (waist_cm BETWEEN 40 AND 200),
  activity_level         TEXT NOT NULL,
  occupation             TEXT,
  daily_activity         TEXT NOT NULL,
  training_days_per_week INTEGER NOT NULL CHECK (training_days_per_week BETWEEN 0 AND 7),
  strength_training      INTEGER NOT NULL DEFAULT 0 CHECK (strength_training IN (0, 1)),
  weight_goal            TEXT NOT NULL,
  mass_unit              TEXT NOT NULL DEFAULT 'kg' CHECK (mass_unit IN ('kg', 'lb')),
  length_unit            TEXT NOT NULL DEFAULT 'cm' CHECK (length_unit IN ('cm', 'in')),
  updated_at             TEXT NOT NULL
);

-- Progreso del asistente (independiente del perfil para poder guardarlo antes de crear el perfil).
CREATE TABLE onboarding_state (
  id           INTEGER PRIMARY KEY CHECK (id = 1),
  step         INTEGER NOT NULL DEFAULT 0,
  completed_at TEXT
);
INSERT INTO onboarding_state (id, step) VALUES (1, 0);

CREATE TABLE nutrition_goal (
  goal       TEXT PRIMARY KEY,
  is_primary INTEGER NOT NULL CHECK (is_primary IN (0, 1))
);
CREATE UNIQUE INDEX nutrition_goal_one_primary ON nutrition_goal (is_primary) WHERE is_primary = 1;

-- Versionado: solo INSERT. La versión vigente es la de mayor id.
CREATE TABLE daily_nutrition_target (
  id            INTEGER PRIMARY KEY AUTOINCREMENT,
  created_at    TEXT NOT NULL,
  energy_kcal   REAL NOT NULL CHECK (energy_kcal > 0),
  protein_g     REAL CHECK (protein_g >= 0),
  carbs_g       REAL CHECK (carbs_g >= 0),
  fat_g         REAL CHECK (fat_g >= 0),
  fiber_g       REAL CHECK (fiber_g >= 0),
  vegetables_g  REAL CHECK (vegetables_g >= 0),
  fruit_g       REAL CHECK (fruit_g >= 0),
  method        TEXT NOT NULL CHECK (method IN ('manual', 'estimated')),
  estimate_json TEXT
);
CREATE TRIGGER daily_nutrition_target_no_update BEFORE UPDATE ON daily_nutrition_target
BEGIN SELECT RAISE(ABORT, 'daily_nutrition_target es histórico: inserta una versión nueva'); END;
CREATE TRIGGER daily_nutrition_target_no_delete BEFORE DELETE ON daily_nutrition_target
BEGIN SELECT RAISE(ABORT, 'daily_nutrition_target es histórico: no se borra'); END;

CREATE TABLE micronutrient_target (
  target_id INTEGER NOT NULL REFERENCES daily_nutrition_target (id),
  nutrient  TEXT NOT NULL,
  amount    REAL NOT NULL CHECK (amount >= 0),
  unit      TEXT NOT NULL,
  PRIMARY KEY (target_id, nutrient)
);

CREATE TABLE meal_schedule (
  id               INTEGER PRIMARY KEY AUTOINCREMENT,
  position         INTEGER NOT NULL,
  name             TEXT NOT NULL,
  time_hhmm        TEXT NOT NULL,
  meal_type        TEXT NOT NULL,
  energy_share_pct REAL CHECK (energy_share_pct BETWEEN 0 AND 100)
);

-- NULL = sin asignar. *_manual = 1 si el usuario fijó el valor a mano (no se recalcula por %).
CREATE TABLE meal_target (
  meal_id      INTEGER PRIMARY KEY REFERENCES meal_schedule (id) ON DELETE CASCADE,
  energy_kcal  REAL,
  protein_g    REAL,
  carbs_g      REAL,
  fat_g        REAL,
  fiber_g      REAL,
  vegetables_g REAL,
  fruit_g      REAL,
  manual_json  TEXT NOT NULL DEFAULT '{}'
);

CREATE TABLE food (
  id            TEXT PRIMARY KEY,
  name_es       TEXT NOT NULL,
  category      TEXT NOT NULL,
  culinary_role TEXT NOT NULL,
  origin        TEXT NOT NULL,
  emoji         TEXT NOT NULL,
  sort_order    INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE food_allergen (
  food_id  TEXT NOT NULL REFERENCES food (id),
  allergen TEXT NOT NULL,
  PRIMARY KEY (food_id, allergen)
);

CREATE TABLE food_preference (
  food_id    TEXT PRIMARY KEY REFERENCES food (id),
  level      TEXT NOT NULL CHECK (level IN ('love', 'like', 'neutral', 'dislike')),
  updated_at TEXT NOT NULL
);
CREATE TABLE food_exclusion (
  food_id    TEXT PRIMARY KEY REFERENCES food (id),
  reason     TEXT NOT NULL DEFAULT 'personal' CHECK (reason = 'personal'),
  updated_at TEXT NOT NULL
);

-- Alergia estricta: a un alérgeno UE o a un alimento concreto (exactamente uno).
CREATE TABLE food_allergy (
  id       INTEGER PRIMARY KEY AUTOINCREMENT,
  allergen TEXT,
  food_id  TEXT REFERENCES food (id),
  CHECK ((allergen IS NULL) <> (food_id IS NULL))
);
CREATE UNIQUE INDEX food_allergy_unique ON food_allergy (COALESCE(allergen, ''), COALESCE(food_id, ''));

CREATE TABLE food_intolerance (
  id       INTEGER PRIMARY KEY AUTOINCREMENT,
  allergen TEXT,
  food_id  TEXT REFERENCES food (id),
  label    TEXT,
  severity TEXT NOT NULL CHECK (severity IN ('mild', 'moderate', 'severe')),
  CHECK ((allergen IS NOT NULL) + (food_id IS NOT NULL) + (label IS NOT NULL) = 1)
);

CREATE TABLE dietary_pattern (
  id           INTEGER PRIMARY KEY CHECK (id = 1),
  pattern      TEXT NOT NULL,
  custom_label TEXT
);

CREATE TABLE cooking_preference (
  id                  INTEGER PRIMARY KEY CHECK (id = 1),
  max_prep_time       TEXT NOT NULL,
  batch_cooking       TEXT NOT NULL,
  temperature         TEXT NOT NULL,
  budget              TEXT NOT NULL,
  ingredients_per_meal INTEGER NOT NULL CHECK (ingredients_per_meal BETWEEN 2 AND 12),
  repeat_meals_ok     INTEGER NOT NULL CHECK (repeat_meals_ok IN (0, 1))
);
CREATE TABLE cooking_method (method TEXT PRIMARY KEY);
CREATE TABLE kitchen_equipment (equipment TEXT PRIMARY KEY);
