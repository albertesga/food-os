-- 0008: seguimiento nutricional (FOOD OS Fase 9).
-- Registro de ingesta con instantánea completa (alimentos, cantidades, nutrientes, fuente) y
-- medidas corporales opcionales. Todo histórico: solo INSERT; corregir = anular + nuevo.

CREATE TABLE intake_entry (
  id                 INTEGER PRIMARY KEY AUTOINCREMENT,
  date               TEXT NOT NULL CHECK (date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
  time_hhmm          TEXT NOT NULL CHECK (time_hhmm GLOB '[0-2][0-9]:[0-5][0-9]'),
  slot_position      INTEGER CHECK (slot_position IS NULL OR slot_position BETWEEN 0 AND 11),
  slot_name          TEXT CHECK (slot_name IS NULL OR length(slot_name) BETWEEN 1 AND 40),
  source             TEXT NOT NULL CHECK (source IN ('plan', 'saved_meal', 'built', 'food')),
  value_kind         TEXT NOT NULL CHECK (value_kind IN ('consumed', 'estimated', 'imported')),
  label              TEXT NOT NULL CHECK (length(label) BETWEEN 1 AND 120),
  meal_id            INTEGER REFERENCES meal (id),
  meal_version_id    INTEGER REFERENCES meal_version (id),
  servings           REAL CHECK (servings IS NULL OR (servings > 0 AND servings <= 20)),
  -- Sin FK: el registro sobrevive aunque la entrada del plan se quite tras anularlo.
  plan_entry_id      INTEGER,
  meal_log_id        INTEGER REFERENCES meal_log (id),
  replaces_id        INTEGER REFERENCES intake_entry (id),
  -- Resultado completo del motor (Fase 3) en el momento de registrar.
  engine_result_json TEXT NOT NULL,
  logged_at          TEXT NOT NULL,
  CHECK ((source = 'plan') = (plan_entry_id IS NOT NULL))
);
CREATE INDEX intake_entry_date ON intake_entry (date);
CREATE INDEX intake_entry_plan ON intake_entry (plan_entry_id) WHERE plan_entry_id IS NOT NULL;
CREATE INDEX intake_entry_log ON intake_entry (meal_log_id) WHERE meal_log_id IS NOT NULL;

CREATE TABLE intake_item (
  entry_id              INTEGER NOT NULL REFERENCES intake_entry (id),
  position              INTEGER NOT NULL CHECK (position >= 0),
  food_id               TEXT NOT NULL,
  food_name             TEXT NOT NULL,
  source_id             TEXT NOT NULL,
  source_food_id        TEXT,
  preparation_state     TEXT NOT NULL,
  role                  TEXT,
  amount                REAL NOT NULL CHECK (amount >= 0),
  unit                  TEXT NOT NULL,
  measured_as           TEXT NOT NULL,
  -- Porción comestible tal como se pesó (g o ml); 0 en filas «removed».
  edible_amount         REAL NOT NULL CHECK (edible_amount >= 0),
  per_100ml             INTEGER NOT NULL DEFAULT 0 CHECK (per_100ml IN (0, 1)),
  -- Marca de cereal integral en el momento de registrar; NULL = sin clasificar.
  whole_grain           INTEGER CHECK (whole_grain IS NULL OR whole_grain IN (0, 1)),
  change                TEXT NOT NULL CHECK (change IN ('as_planned', 'quantity', 'substituted', 'added', 'removed', 'none')),
  planned_position      INTEGER CHECK (planned_position IS NULL OR planned_position >= 0),
  planned_food_id       TEXT,
  planned_food_name     TEXT,
  planned_edible_amount REAL,
  PRIMARY KEY (entry_id, position)
) WITHOUT ROWID;
CREATE INDEX intake_item_food ON intake_item (food_id);

-- Totales del registro: nutrientes definidos + métricas del plan (carbohydrate, vegetables, fruit).
CREATE TABLE intake_nutrient (
  entry_id      INTEGER NOT NULL REFERENCES intake_entry (id),
  code          TEXT NOT NULL,
  unit          TEXT NOT NULL,
  value         REAL,
  status        TEXT NOT NULL,
  -- Alimentos con dato (conocido o traza) / alimentos sumados.
  items_with_data INTEGER NOT NULL CHECK (items_with_data >= 0),
  items           INTEGER NOT NULL CHECK (items >= items_with_data),
  PRIMARY KEY (entry_id, code)
) WITHOUT ROWID;

CREATE TABLE intake_void (
  entry_id  INTEGER PRIMARY KEY REFERENCES intake_entry (id),
  voided_at TEXT NOT NULL,
  reason    TEXT CHECK (reason IS NULL OR length(reason) <= 200)
);

CREATE TABLE intake_note (
  id         INTEGER PRIMARY KEY AUTOINCREMENT,
  entry_id   INTEGER REFERENCES intake_entry (id),
  date       TEXT CHECK (date IS NULL OR date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
  text       TEXT NOT NULL CHECK (length(text) BETWEEN 1 AND 1000),
  created_at TEXT NOT NULL,
  CHECK ((entry_id IS NULL) <> (date IS NULL))
);
CREATE INDEX intake_note_date ON intake_note (date) WHERE date IS NOT NULL;
CREATE INDEX intake_note_entry ON intake_note (entry_id) WHERE entry_id IS NOT NULL;

-- Sellado: un registro no admite ítems ni totales nuevos una vez escritos sus totales.
CREATE TRIGGER intake_item_sealed BEFORE INSERT ON intake_item
WHEN EXISTS (SELECT 1 FROM intake_nutrient WHERE entry_id = NEW.entry_id)
BEGIN SELECT RAISE(ABORT, 'intake entries are immutable'); END;
-- Los totales solo se escriben en la misma transacción que crea el registro (el último creado) y
-- nunca después de anularlo.
CREATE TRIGGER intake_nutrient_sealed BEFORE INSERT ON intake_nutrient
WHEN EXISTS (SELECT 1 FROM intake_entry WHERE id > NEW.entry_id)
  OR EXISTS (SELECT 1 FROM intake_void WHERE entry_id = NEW.entry_id)
BEGIN SELECT RAISE(ABORT, 'intake entries are immutable'); END;

-- Datos de salud (RGPD art. 9): solo en local.
CREATE TABLE body_measurement (
  id         INTEGER PRIMARY KEY AUTOINCREMENT,
  date       TEXT NOT NULL CHECK (date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
  kind       TEXT NOT NULL CHECK (kind IN ('weight', 'waist', 'hip', 'chest', 'arm', 'thigh', 'neck', 'other')),
  label      TEXT CHECK (label IS NULL OR length(label) BETWEEN 1 AND 40),
  value      REAL NOT NULL CHECK (value > 0),
  unit       TEXT NOT NULL CHECK (unit IN ('kg', 'cm')),
  note       TEXT CHECK (note IS NULL OR length(note) <= 500),
  created_at TEXT NOT NULL,
  CHECK ((kind = 'other') = (label IS NOT NULL)),
  CHECK ((kind = 'weight') = (unit = 'kg'))
);
CREATE INDEX body_measurement_kind_date ON body_measurement (kind, date);

CREATE TABLE body_measurement_void (
  measurement_id INTEGER PRIMARY KEY REFERENCES body_measurement (id),
  voided_at      TEXT NOT NULL
);

-- Inmutabilidad.
CREATE TRIGGER intake_entry_no_update BEFORE UPDATE ON intake_entry
BEGIN SELECT RAISE(ABORT, 'intake entries are immutable'); END;
CREATE TRIGGER intake_entry_no_delete BEFORE DELETE ON intake_entry
BEGIN SELECT RAISE(ABORT, 'intake entries are immutable'); END;
CREATE TRIGGER intake_item_no_update BEFORE UPDATE ON intake_item
BEGIN SELECT RAISE(ABORT, 'intake entries are immutable'); END;
CREATE TRIGGER intake_item_no_delete BEFORE DELETE ON intake_item
BEGIN SELECT RAISE(ABORT, 'intake entries are immutable'); END;
CREATE TRIGGER intake_nutrient_no_update BEFORE UPDATE ON intake_nutrient
BEGIN SELECT RAISE(ABORT, 'intake entries are immutable'); END;
CREATE TRIGGER intake_nutrient_no_delete BEFORE DELETE ON intake_nutrient
BEGIN SELECT RAISE(ABORT, 'intake entries are immutable'); END;
CREATE TRIGGER intake_void_no_update BEFORE UPDATE ON intake_void
BEGIN SELECT RAISE(ABORT, 'intake entries are immutable'); END;
CREATE TRIGGER intake_void_no_delete BEFORE DELETE ON intake_void
BEGIN SELECT RAISE(ABORT, 'intake entries are immutable'); END;
CREATE TRIGGER intake_note_no_update BEFORE UPDATE ON intake_note
BEGIN SELECT RAISE(ABORT, 'notes are append-only'); END;
CREATE TRIGGER intake_note_no_delete BEFORE DELETE ON intake_note
BEGIN SELECT RAISE(ABORT, 'notes are append-only'); END;
CREATE TRIGGER body_measurement_no_update BEFORE UPDATE ON body_measurement
BEGIN SELECT RAISE(ABORT, 'measurements are immutable'); END;
CREATE TRIGGER body_measurement_no_delete BEFORE DELETE ON body_measurement
BEGIN SELECT RAISE(ABORT, 'measurements are immutable'); END;
CREATE TRIGGER body_measurement_void_no_update BEFORE UPDATE ON body_measurement_void
BEGIN SELECT RAISE(ABORT, 'measurements are immutable'); END;
CREATE TRIGGER body_measurement_void_no_delete BEFORE DELETE ON body_measurement_void
BEGIN SELECT RAISE(ABORT, 'measurements are immutable'); END;

-- Clasificación de cereal integral (configuración editable; el registro copia la marca).
CREATE TABLE food_whole_grain (
  food_id    TEXT PRIMARY KEY REFERENCES food (id),
  set_by     TEXT NOT NULL CHECK (set_by IN ('catalog', 'user')),
  created_at TEXT NOT NULL
) WITHOUT ROWID;
INSERT INTO food_whole_grain (food_id, set_by, created_at)
SELECT id, 'catalog', '2026-12-10T00:00:00Z' FROM food
WHERE id IN ('brown-rice', 'wholewheat-pasta', 'wholegrain-bread');
