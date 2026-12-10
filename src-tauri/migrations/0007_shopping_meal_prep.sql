-- 0007: lista de la compra, despensa, precios y batch cooking (FOOD OS Fase 8).
-- Las listas son instantáneas del plan: generarlas o editarlas no toca `plan_entry`.
-- Movimientos de despensa, precios y lotes de preparación son histórico (solo INSERT).

CREATE TABLE shopping_list (
  id             INTEGER PRIMARY KEY AUTOINCREMENT,
  name           TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 80),
  scope          TEXT NOT NULL CHECK (scope IN ('day', 'week', 'entries', 'plan', 'manual')),
  date_from      TEXT CHECK (date_from IS NULL OR date_from GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
  date_to        TEXT CHECK (date_to IS NULL OR date_to GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
  favorite       INTEGER NOT NULL DEFAULT 0 CHECK (favorite IN (0, 1)),
  source_list_id INTEGER REFERENCES shopping_list (id),
  archived       INTEGER NOT NULL DEFAULT 0 CHECK (archived IN (0, 1)),
  created_at     TEXT NOT NULL,
  updated_at     TEXT NOT NULL
);

-- Entradas del plan usadas al generar (sin FK a plan_entry: la entrada puede quitarse luego).
CREATE TABLE shopping_list_source (
  list_id         INTEGER NOT NULL REFERENCES shopping_list (id) ON DELETE CASCADE,
  plan_entry_id   INTEGER NOT NULL,
  meal_version_id INTEGER NOT NULL REFERENCES meal_version (id),
  servings        REAL NOT NULL CHECK (servings > 0),
  PRIMARY KEY (list_id, plan_entry_id)
) WITHOUT ROWID;

CREATE TABLE shopping_list_item (
  id               INTEGER PRIMARY KEY AUTOINCREMENT,
  list_id          INTEGER NOT NULL REFERENCES shopping_list (id) ON DELETE CASCADE,
  food_id          TEXT REFERENCES food (id),
  label            TEXT NOT NULL CHECK (length(label) BETWEEN 1 AND 120),
  group_code       TEXT NOT NULL CHECK (group_code IN (
                     'vegetables', 'fruit', 'meat_poultry', 'fish_seafood', 'dairy', 'grains',
                     'legumes', 'oils_fats', 'other')),
  measure          TEXT NOT NULL CHECK (measure IN (
                     'as_purchased', 'raw_edible', 'cooked_edible', 'as_weighed', 'ml', 'free')),
  required_qty     REAL CHECK (required_qty IS NULL OR required_qty >= 0),
  uses             INTEGER NOT NULL DEFAULT 0 CHECK (uses >= 0),
  uses_json        TEXT NOT NULL DEFAULT '[]',
  warnings_json    TEXT NOT NULL DEFAULT '[]',
  manual_qty       REAL CHECK (manual_qty IS NULL OR manual_qty >= 0),
  free_unit        TEXT CHECK (free_unit IS NULL OR length(free_unit) <= 20),
  status           TEXT NOT NULL DEFAULT 'need' CHECK (status IN ('need', 'available', 'purchased', 'used')),
  purchased_qty    REAL CHECK (purchased_qty IS NULL OR purchased_qty >= 0),
  checked          INTEGER NOT NULL DEFAULT 0 CHECK (checked IN (0, 1)),
  removed          INTEGER NOT NULL DEFAULT 0 CHECK (removed IN (0, 1)),
  origin           TEXT NOT NULL CHECK (origin IN ('plan', 'manual')),
  notes            TEXT CHECK (notes IS NULL OR length(notes) <= 200),
  sort_order       INTEGER NOT NULL DEFAULT 0,
  updated_at       TEXT NOT NULL
);
CREATE INDEX shopping_list_item_list ON shopping_list_item (list_id, group_code, sort_order);

CREATE TABLE shopping_food_pref (
  food_id        TEXT PRIMARY KEY REFERENCES food (id),
  group_code     TEXT CHECK (group_code IS NULL OR group_code IN (
                   'vegetables', 'fruit', 'meat_poultry', 'fish_seafood', 'dairy', 'grains',
                   'legumes', 'oils_fats', 'other')),
  preferred_unit TEXT CHECK (preferred_unit IS NULL OR preferred_unit IN ('g', 'kg', 'ml', 'l')),
  updated_at     TEXT NOT NULL
);

CREATE TABLE shopping_settings (
  id       INTEGER PRIMARY KEY CHECK (id = 1),
  currency TEXT NOT NULL DEFAULT '€' CHECK (length(currency) BETWEEN 1 AND 8)
);
INSERT INTO shopping_settings (id, currency) VALUES (1, '€');

-- ── Despensa: historial de movimientos (el stock actual sigue en pantry_item) ─
CREATE TABLE pantry_movement (
  id           INTEGER PRIMARY KEY AUTOINCREMENT,
  food_id      TEXT NOT NULL REFERENCES food (id),
  delta_g      REAL NOT NULL CHECK (delta_g <> 0),
  kind         TEXT NOT NULL CHECK (kind IN ('purchase', 'use', 'adjust')),
  list_item_id INTEGER,
  created_at   TEXT NOT NULL
);
CREATE INDEX pantry_movement_food ON pantry_movement (food_id, id);
CREATE TRIGGER pantry_movement_no_update BEFORE UPDATE ON pantry_movement
BEGIN SELECT RAISE(ABORT, 'pantry_movement es histórico: no se modifica'); END;
CREATE TRIGGER pantry_movement_no_delete BEFORE DELETE ON pantry_movement
BEGIN SELECT RAISE(ABORT, 'pantry_movement es histórico: no se borra'); END;

-- ── Precios introducidos por el usuario (historial; vigente = último) ──────
CREATE TABLE food_price (
  id          INTEGER PRIMARY KEY AUTOINCREMENT,
  food_id     TEXT NOT NULL REFERENCES food (id),
  price       REAL NOT NULL CHECK (price > 0 AND price <= 100000),
  per         TEXT NOT NULL CHECK (per IN ('kg', 'l')),
  currency    TEXT NOT NULL CHECK (length(currency) BETWEEN 1 AND 8),
  source_note TEXT CHECK (source_note IS NULL OR length(source_note) <= 120),
  recorded_on TEXT NOT NULL CHECK (recorded_on GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
  created_at  TEXT NOT NULL
);
CREATE INDEX food_price_food ON food_price (food_id, id);
CREATE TRIGGER food_price_no_update BEFORE UPDATE ON food_price
BEGIN SELECT RAISE(ABORT, 'food_price es histórico: no se modifica'); END;
CREATE TRIGGER food_price_no_delete BEFORE DELETE ON food_price
BEGIN SELECT RAISE(ABORT, 'food_price es histórico: no se borra'); END;

-- ── Batch cooking: lotes preparados (inmutables) ──────────────────────────
CREATE TABLE prep_batch (
  id          INTEGER PRIMARY KEY AUTOINCREMENT,
  food_id     TEXT REFERENCES food (id),
  label       TEXT NOT NULL CHECK (length(label) BETWEEN 1 AND 120),
  method      TEXT NOT NULL CHECK (length(method) BETWEEN 1 AND 30),
  prepared_on TEXT NOT NULL CHECK (prepared_on GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
  quantity_g  REAL NOT NULL CHECK (quantity_g > 0 AND quantity_g <= 100000),
  storage     TEXT NOT NULL CHECK (storage IN ('fridge', 'freezer', 'pantry', 'other')),
  expires_on  TEXT CHECK (expires_on IS NULL OR expires_on GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
  guidance_id TEXT CHECK (guidance_id IS NULL OR length(guidance_id) <= 60),
  notes       TEXT CHECK (notes IS NULL OR length(notes) <= 500),
  created_at  TEXT NOT NULL
);
CREATE INDEX prep_batch_date ON prep_batch (prepared_on);

CREATE TABLE prep_batch_meal (
  batch_id      INTEGER NOT NULL REFERENCES prep_batch (id),
  plan_entry_id INTEGER,
  meal_id       INTEGER REFERENCES meal (id),
  label         TEXT NOT NULL CHECK (length(label) BETWEEN 1 AND 160)
);
CREATE INDEX prep_batch_meal_batch ON prep_batch_meal (batch_id);

CREATE TABLE prep_batch_event (
  id         INTEGER PRIMARY KEY AUTOINCREMENT,
  batch_id   INTEGER NOT NULL REFERENCES prep_batch (id),
  kind       TEXT NOT NULL CHECK (kind IN ('consumed', 'discarded', 'note')),
  note       TEXT CHECK (note IS NULL OR length(note) <= 200),
  created_at TEXT NOT NULL
);

CREATE TRIGGER prep_batch_no_update BEFORE UPDATE ON prep_batch
BEGIN SELECT RAISE(ABORT, 'prep_batch es histórico: no se modifica'); END;
CREATE TRIGGER prep_batch_no_delete BEFORE DELETE ON prep_batch
BEGIN SELECT RAISE(ABORT, 'prep_batch es histórico: no se borra'); END;
CREATE TRIGGER prep_batch_meal_no_update BEFORE UPDATE ON prep_batch_meal
BEGIN SELECT RAISE(ABORT, 'prep_batch_meal es histórico: no se modifica'); END;
CREATE TRIGGER prep_batch_meal_no_delete BEFORE DELETE ON prep_batch_meal
BEGIN SELECT RAISE(ABORT, 'prep_batch_meal es histórico: no se borra'); END;
CREATE TRIGGER prep_batch_event_no_update BEFORE UPDATE ON prep_batch_event
BEGIN SELECT RAISE(ABORT, 'prep_batch_event es histórico: no se modifica'); END;
CREATE TRIGGER prep_batch_event_no_delete BEFORE DELETE ON prep_batch_event
BEGIN SELECT RAISE(ABORT, 'prep_batch_event es histórico: no se borra'); END;
