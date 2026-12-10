-- 0006: planificador diario/semanal (FOOD OS Fase 7).
-- Plan (futuro, editable) y registro consumido (histórico, inmutable) son tablas distintas.
-- El plan no referencia ids de `meal_schedule` (se reemplaza entero al guardar el horario):
-- guarda la posición de la franja y copia su nombre y hora.

CREATE TABLE plan_entry (
  id              INTEGER PRIMARY KEY AUTOINCREMENT,
  date            TEXT NOT NULL CHECK (date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
  slot_position   INTEGER NOT NULL CHECK (slot_position BETWEEN 0 AND 11),
  sort_order      INTEGER NOT NULL DEFAULT 0,
  slot_name       TEXT NOT NULL CHECK (length(slot_name) BETWEEN 1 AND 40),
  time_hhmm       TEXT NOT NULL CHECK (time_hhmm GLOB '[0-2][0-9]:[0-5][0-9]'),
  meal_id         INTEGER NOT NULL REFERENCES meal (id),
  meal_version_id INTEGER NOT NULL REFERENCES meal_version (id),
  servings        REAL NOT NULL CHECK (servings > 0 AND servings <= 20),
  status          TEXT NOT NULL DEFAULT 'planned' CHECK (status IN ('planned', 'skipped')),
  origin          TEXT NOT NULL CHECK (origin IN ('manual', 'template', 'generated', 'copy')),
  created_at      TEXT NOT NULL,
  updated_at      TEXT NOT NULL
);
CREATE INDEX plan_entry_date ON plan_entry (date, slot_position, sort_order);

CREATE TRIGGER plan_entry_version_matches_insert BEFORE INSERT ON plan_entry
WHEN NOT EXISTS (SELECT 1 FROM meal_version v WHERE v.id = NEW.meal_version_id AND v.meal_id = NEW.meal_id)
BEGIN SELECT RAISE(ABORT, 'plan entry version does not belong to meal'); END;
CREATE TRIGGER plan_entry_version_matches_update BEFORE UPDATE OF meal_id, meal_version_id ON plan_entry
WHEN NOT EXISTS (SELECT 1 FROM meal_version v WHERE v.id = NEW.meal_version_id AND v.meal_id = NEW.meal_id)
BEGIN SELECT RAISE(ABORT, 'plan entry version does not belong to meal'); END;

-- Histórico de lo consumido: solo INSERT.
CREATE TABLE meal_log (
  id              INTEGER PRIMARY KEY AUTOINCREMENT,
  date            TEXT NOT NULL CHECK (date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
  slot_position   INTEGER NOT NULL,
  slot_name       TEXT NOT NULL,
  time_hhmm       TEXT NOT NULL,
  meal_id         INTEGER NOT NULL REFERENCES meal (id),
  meal_version_id INTEGER NOT NULL REFERENCES meal_version (id),
  servings        REAL NOT NULL CHECK (servings > 0 AND servings <= 20),
  -- Sin FK: el registro sobrevive aunque la entrada del plan se quite tras anularlo.
  plan_entry_id   INTEGER,
  logged_at       TEXT NOT NULL
);
CREATE INDEX meal_log_date ON meal_log (date);
CREATE INDEX meal_log_entry ON meal_log (plan_entry_id);

CREATE TABLE meal_log_void (
  log_id    INTEGER PRIMARY KEY REFERENCES meal_log (id),
  voided_at TEXT NOT NULL,
  reason    TEXT CHECK (reason IS NULL OR length(reason) <= 200)
);

CREATE TRIGGER meal_log_no_update BEFORE UPDATE ON meal_log
BEGIN SELECT RAISE(ABORT, 'meal_log es histórico: no se modifica'); END;
CREATE TRIGGER meal_log_no_delete BEFORE DELETE ON meal_log
BEGIN SELECT RAISE(ABORT, 'meal_log es histórico: no se borra'); END;
CREATE TRIGGER meal_log_void_no_update BEFORE UPDATE ON meal_log_void
BEGIN SELECT RAISE(ABORT, 'meal_log_void es histórico: no se modifica'); END;
CREATE TRIGGER meal_log_void_no_delete BEFORE DELETE ON meal_log_void
BEGIN SELECT RAISE(ABORT, 'meal_log_void es histórico: no se borra'); END;

-- Una entrada completada (registro vigente) queda bloqueada.
CREATE TRIGGER plan_entry_completed_no_update BEFORE UPDATE ON plan_entry
WHEN EXISTS (SELECT 1 FROM meal_log l WHERE l.plan_entry_id = OLD.id
             AND NOT EXISTS (SELECT 1 FROM meal_log_void x WHERE x.log_id = l.id))
BEGIN SELECT RAISE(ABORT, 'completed plan entries are locked'); END;
CREATE TRIGGER plan_entry_completed_no_delete BEFORE DELETE ON plan_entry
WHEN EXISTS (SELECT 1 FROM meal_log l WHERE l.plan_entry_id = OLD.id
             AND NOT EXISTS (SELECT 1 FROM meal_log_void x WHERE x.log_id = l.id))
BEGIN SELECT RAISE(ABORT, 'completed plan entries are locked'); END;

-- Etiquetas de actividad por día (configuración del plan, editable).
CREATE TABLE plan_day_activity (
  date     TEXT NOT NULL CHECK (date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
  activity TEXT NOT NULL CHECK (activity IN ('strength', 'padel', 'running', 'rest', 'other_sport')),
  label    TEXT CHECK (label IS NULL OR length(label) BETWEEN 1 AND 40),
  PRIMARY KEY (date, activity)
) WITHOUT ROWID;

-- Plantillas: configuración editable. Apuntan a la comida; al aplicarlas se fija la última versión.
CREATE TABLE plan_template (
  id         INTEGER PRIMARY KEY AUTOINCREMENT,
  name       TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 80),
  kind       TEXT NOT NULL CHECK (kind IN ('day', 'week')),
  category   TEXT CHECK (category IS NULL OR category IN ('general', 'workday', 'training', 'rest')),
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  CHECK ((kind = 'day') = (category IS NOT NULL))
);

CREATE TABLE plan_template_entry (
  template_id   INTEGER NOT NULL REFERENCES plan_template (id) ON DELETE CASCADE,
  position      INTEGER NOT NULL CHECK (position >= 0),
  day_offset    INTEGER NOT NULL CHECK (day_offset BETWEEN 0 AND 6),
  slot_position INTEGER NOT NULL CHECK (slot_position BETWEEN 0 AND 11),
  sort_order    INTEGER NOT NULL DEFAULT 0,
  time_hhmm     TEXT CHECK (time_hhmm IS NULL OR time_hhmm GLOB '[0-2][0-9]:[0-5][0-9]'),
  meal_id       INTEGER NOT NULL REFERENCES meal (id),
  servings      REAL NOT NULL CHECK (servings > 0 AND servings <= 20),
  PRIMARY KEY (template_id, position)
);

-- Ajustes del planificador (variedad, reglas de entrenamiento, tolerancia, ración de fruta).
CREATE TABLE planner_settings (
  id            INTEGER PRIMARY KEY CHECK (id = 1),
  settings_json TEXT NOT NULL,
  updated_at    TEXT NOT NULL
);
