-- 0005: preferencias alimentarias avanzadas y filtros dietéticos (FOOD OS Fase 5).
-- Conserva los datos de las fases 1 y 2: `food_preference` sigue siendo la preferencia por alimento;
-- `food_exclusion` (Fase 1) pasa a `exclusion_rule` y `food_favorite` (Fase 2) a «Favorito» (`love`).
-- Alergias (`food_allergy`), intolerancias (`food_intolerance`) y patrón (`dietary_pattern`) siguen
-- donde estaban. Datos de salud: solo locales.

-- ── Preferencias blandas por ámbito ────────────────────────────────────────
CREATE TABLE preference_rule (
  id          INTEGER PRIMARY KEY AUTOINCREMENT,
  scope       TEXT NOT NULL CHECK (scope IN ('food_preparation', 'category', 'food_group', 'brand', 'preparation')),
  scope_value TEXT NOT NULL CHECK (length(scope_value) BETWEEN 1 AND 200),
  -- Estado de preparación del registro para `food_preparation`; '' en el resto.
  qualifier   TEXT NOT NULL DEFAULT '',
  level       TEXT NOT NULL CHECK (level IN ('love', 'like', 'neutral', 'dislike')),
  updated_at  TEXT NOT NULL,
  UNIQUE (scope, scope_value, qualifier)
);

-- ── Exclusiones estrictas ──────────────────────────────────────────────────
CREATE TABLE exclusion_rule (
  id          INTEGER PRIMARY KEY AUTOINCREMENT,
  kind        TEXT NOT NULL CHECK (kind IN ('medical', 'religious_ethical', 'personal', 'temporary')),
  scope       TEXT NOT NULL CHECK (scope IN ('food', 'category', 'food_group', 'brand', 'preparation', 'allergen', 'origin')),
  scope_value TEXT NOT NULL CHECK (length(scope_value) BETWEEN 1 AND 200),
  note        TEXT CHECK (note IS NULL OR length(note) <= 500),
  ends_on     TEXT CHECK (ends_on IS NULL OR ends_on GLOB '[0-9][0-9][0-9][0-9]-[0-1][0-9]-[0-3][0-9]'),
  created_at  TEXT NOT NULL,
  CHECK ((kind = 'temporary') = (ends_on IS NOT NULL))
);
CREATE UNIQUE INDEX exclusion_rule_unique ON exclusion_rule (kind, scope, scope_value);

INSERT INTO exclusion_rule (kind, scope, scope_value, created_at)
  SELECT 'personal', 'food', food_id, updated_at FROM food_exclusion;
DROP TABLE food_exclusion;

ALTER TABLE food_intolerance ADD COLUMN strict INTEGER NOT NULL DEFAULT 0 CHECK (strict IN (0, 1));

-- Favorito (Fase 2) → preferencia «Favorito», sin pisar valoraciones ni exclusiones explícitas.
INSERT INTO food_preference (food_id, level, updated_at)
  SELECT food_id, 'love', created_at FROM food_favorite
  WHERE food_id NOT IN (SELECT food_id FROM food_preference)
    AND food_id NOT IN (SELECT scope_value FROM exclusion_rule WHERE scope = 'food');
DROP TABLE food_favorite;

-- Revisión de alérgenos y origen de un registro hecha por el usuario (decisión de Tito, opción A).
CREATE TABLE food_restriction_review (
  food_id        TEXT PRIMARY KEY REFERENCES food (id),
  origin         TEXT NOT NULL CHECK (origin IN ('plant', 'dairy', 'egg', 'fish_seafood', 'meat', 'other_animal')),
  allergens_json TEXT NOT NULL DEFAULT '[]',
  reviewed_at    TEXT NOT NULL
);

-- ── Atributos del usuario, disponibilidad y despensa ───────────────────────
CREATE TABLE food_user_attribute (
  food_id      TEXT PRIMARY KEY REFERENCES food (id),
  price_per_kg REAL CHECK (price_per_kg IS NULL OR price_per_kg > 0),
  prep_minutes INTEGER CHECK (prep_minutes IS NULL OR prep_minutes BETWEEN 0 AND 600),
  updated_at   TEXT NOT NULL
);

CREATE TABLE food_availability (
  food_id    TEXT PRIMARY KEY REFERENCES food (id),
  status     TEXT NOT NULL CHECK (status IN ('always', 'usually', 'buy_when_needed', 'unavailable')),
  updated_at TEXT NOT NULL
);

CREATE TABLE pantry_item (
  food_id    TEXT PRIMARY KEY REFERENCES food (id),
  quantity_g REAL CHECK (quantity_g IS NULL OR quantity_g > 0),
  note       TEXT CHECK (note IS NULL OR length(note) <= 200),
  added_at   TEXT NOT NULL
);

-- ── Preparación y textura ──────────────────────────────────────────────────
CREATE TABLE prep_settings (
  id             INTEGER PRIMARY KEY CHECK (id = 1),
  max_complexity TEXT CHECK (max_complexity IS NULL OR max_complexity IN ('simple', 'moderate', 'elaborate')),
  textures_json  TEXT NOT NULL DEFAULT '[]',
  updated_at     TEXT NOT NULL
);

-- ── Aprendizaje ────────────────────────────────────────────────────────────
CREATE TABLE learning_settings (
  id      INTEGER PRIMARY KEY CHECK (id = 1),
  enabled INTEGER NOT NULL CHECK (enabled IN (0, 1))
);
INSERT INTO learning_settings (id, enabled) VALUES (1, 1);

-- Solo INSERT (el usuario puede borrar todo el historial desde el gestor).
CREATE TABLE preference_event (
  id            INTEGER PRIMARY KEY AUTOINCREMENT,
  kind          TEXT NOT NULL CHECK (kind IN ('meal_saved', 'meal_repeated', 'food_removed', 'food_replaced', 'meal_disliked')),
  food_id       TEXT REFERENCES food (id),
  other_food_id TEXT REFERENCES food (id),
  meal_id       INTEGER REFERENCES meal (id),
  created_at    TEXT NOT NULL
);
CREATE INDEX preference_event_food ON preference_event (food_id);
CREATE TRIGGER preference_event_no_update BEFORE UPDATE ON preference_event
BEGIN SELECT RAISE(ABORT, 'preference events are append-only'); END;

CREATE TABLE preference_suggestion (
  id             INTEGER PRIMARY KEY AUTOINCREMENT,
  food_id        TEXT NOT NULL REFERENCES food (id),
  proposed_level TEXT NOT NULL CHECK (proposed_level IN ('love', 'like', 'neutral', 'dislike')),
  rule           TEXT NOT NULL,
  reason         TEXT NOT NULL,
  evidence       INTEGER NOT NULL,
  status         TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'accepted', 'rejected')),
  created_at     TEXT NOT NULL,
  decided_at     TEXT,
  UNIQUE (food_id, rule)
);
