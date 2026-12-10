-- 0009: informes, exportación, importación con procedencia y conectores (FOOD OS Fase 10).
-- Nada de esta migración modifica tablas anteriores. Consentimientos y decisiones: solo INSERT.

-- Trabajos de importación de datos personales (comidas, registros, conectores). Los de alimentos
-- siguen en food_import_job (Fase 2).
CREATE TABLE data_import_job (
  id           INTEGER PRIMARY KEY AUTOINCREMENT,
  kind         TEXT NOT NULL CHECK (kind IN ('meals', 'intake', 'apple_health', 'bodyos')),
  connector_id TEXT,
  format       TEXT NOT NULL,
  file_name    TEXT NOT NULL CHECK (length(file_name) <= 255),
  file_size    INTEGER NOT NULL CHECK (file_size >= 0),
  status       TEXT NOT NULL CHECK (status IN ('completed', 'failed')),
  started_at   TEXT NOT NULL,
  finished_at  TEXT NOT NULL,
  records_read INTEGER NOT NULL DEFAULT 0,
  imported     INTEGER NOT NULL DEFAULT 0,
  skipped      INTEGER NOT NULL DEFAULT 0,
  errors       INTEGER NOT NULL DEFAULT 0,
  duplicates   INTEGER NOT NULL DEFAULT 0,
  warnings     INTEGER NOT NULL DEFAULT 0,
  failure      TEXT
);

CREATE TABLE data_import_issue (
  id      INTEGER PRIMARY KEY AUTOINCREMENT,
  job_id  INTEGER NOT NULL REFERENCES data_import_job (id),
  row_ref TEXT NOT NULL,
  kind    TEXT NOT NULL CHECK (kind IN ('error', 'warning', 'duplicate', 'skipped')),
  field   TEXT,
  message TEXT NOT NULL
);
CREATE INDEX data_import_issue_job ON data_import_issue (job_id);

-- Procedencia de cada registro creado por una importación. La clave externa evita duplicados.
CREATE TABLE imported_record (
  job_id       INTEGER NOT NULL REFERENCES data_import_job (id),
  target_kind  TEXT NOT NULL CHECK (target_kind IN ('meal', 'intake_entry', 'body_measurement', 'training_suggestion')),
  target_id    INTEGER NOT NULL,
  source       TEXT NOT NULL,
  external_key TEXT NOT NULL,
  PRIMARY KEY (target_kind, target_id),
  UNIQUE (source, external_key)
) WITHOUT ROWID;
CREATE INDEX imported_record_job ON imported_record (job_id);
CREATE TRIGGER imported_record_no_update BEFORE UPDATE ON imported_record
BEGIN SELECT RAISE(ABORT, 'provenance is immutable'); END;
CREATE TRIGGER imported_record_no_delete BEFORE DELETE ON imported_record
BEGIN SELECT RAISE(ABORT, 'provenance is immutable'); END;

-- Estado de cada conector. Sin fila = desactivado (por defecto).
CREATE TABLE connector_state (
  connector_id  TEXT PRIMARY KEY,
  enabled       INTEGER NOT NULL CHECK (enabled IN (0, 1)),
  updated_at    TEXT NOT NULL,
  last_import_at TEXT,
  last_error    TEXT CHECK (last_error IS NULL OR length(last_error) <= 300)
);

-- Historial de consentimientos: solo se añade.
CREATE TABLE connector_consent (
  id           INTEGER PRIMARY KEY AUTOINCREMENT,
  connector_id TEXT NOT NULL,
  action       TEXT NOT NULL CHECK (action IN ('grant', 'revoke')),
  fields_json  TEXT NOT NULL,
  purpose      TEXT NOT NULL,
  voided_data  INTEGER NOT NULL DEFAULT 0 CHECK (voided_data IN (0, 1)),
  at           TEXT NOT NULL
);
CREATE INDEX connector_consent_connector ON connector_consent (connector_id, id);
CREATE TRIGGER connector_consent_no_update BEFORE UPDATE ON connector_consent
BEGIN SELECT RAISE(ABORT, 'consent history is append-only'); END;
CREATE TRIGGER connector_consent_no_delete BEFORE DELETE ON connector_consent
BEGIN SELECT RAISE(ABORT, 'consent history is append-only'); END;

-- Días de entrenamiento externos (BODY OS, entrenos de Apple Health): solo sugerencias.
CREATE TABLE training_suggestion (
  id             INTEGER PRIMARY KEY AUTOINCREMENT,
  connector_id   TEXT NOT NULL,
  date           TEXT NOT NULL CHECK (date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
  classification TEXT CHECK (classification IS NULL OR classification IN ('rest', 'low', 'moderate', 'high')),
  -- Etiquetas sugeridas (actividades de plan_day_activity) con texto opcional.
  activities_json TEXT NOT NULL,
  -- Sesiones planificadas y realizadas tal como llegaron (validadas).
  detail_json    TEXT NOT NULL,
  created_at     TEXT NOT NULL
);
CREATE INDEX training_suggestion_date ON training_suggestion (date);
CREATE TRIGGER training_suggestion_no_update BEFORE UPDATE ON training_suggestion
BEGIN SELECT RAISE(ABORT, 'training suggestions are immutable'); END;
CREATE TRIGGER training_suggestion_no_delete BEFORE DELETE ON training_suggestion
BEGIN SELECT RAISE(ABORT, 'training suggestions are immutable'); END;

CREATE TABLE training_suggestion_decision (
  suggestion_id INTEGER PRIMARY KEY REFERENCES training_suggestion (id),
  decision      TEXT NOT NULL CHECK (decision IN ('applied', 'dismissed', 'revoked')),
  at            TEXT NOT NULL
);
CREATE TRIGGER training_suggestion_decision_no_update BEFORE UPDATE ON training_suggestion_decision
BEGIN SELECT RAISE(ABORT, 'decisions are append-only'); END;
CREATE TRIGGER training_suggestion_decision_no_delete BEFORE DELETE ON training_suggestion_decision
BEGIN SELECT RAISE(ABORT, 'decisions are append-only'); END;
