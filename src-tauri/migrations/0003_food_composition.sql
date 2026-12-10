-- 0003: base de datos de composición de alimentos (FOOD OS Fase 2).
-- Amplía `food` sin tocar sus filas: los 137 alimentos de la Fase 1 quedan como conceptos de catálogo.
-- Ningún valor nutricional se siembra aquí: llegan solo de fuentes importadas o del usuario.

-- ── Referencias ────────────────────────────────────────────────────────────
CREATE TABLE food_source (
  id            TEXT PRIMARY KEY,
  name          TEXT NOT NULL,
  source_type   TEXT NOT NULL CHECK (source_type IN (
                  'catalog', 'official_generic_local', 'official_analytical', 'official_compiled',
                  'manufacturer_label', 'crowdsourced', 'user_entered')),
  license       TEXT NOT NULL,
  license_url   TEXT,
  attribution   TEXT NOT NULL,
  redistribution TEXT NOT NULL,
  homepage      TEXT,
  priority      INTEGER NOT NULL
);

INSERT INTO food_source VALUES
 ('foodos-catalog', 'Catálogo FOOD OS', 'catalog', 'Propio del proyecto', NULL,
  'Catálogo de conceptos de FOOD OS (sin valores nutricionales).', 'Sí', NULL, 0),
 ('bedca', 'BEDCA (AESAN)', 'official_generic_local',
  'Uso personal, educativo o no comercial; otros usos requieren autorización expresa de AESAN/BEDCA',
  'https://www.bedca.net/bdpub/UsoBD.pdf',
  'AESAN/BEDCA Base de Datos Española de Composición de Alimentos v1.0 (2010)',
  'No sin autorización expresa de AESAN/BEDCA', 'https://www.bedca.net/', 1),
 ('usda-fdc-foundation', 'USDA FoodData Central · Foundation Foods', 'official_analytical',
  'Dominio público (CC0 1.0)', 'https://creativecommons.org/publicdomain/zero/1.0/',
  'U.S. Department of Agriculture, Agricultural Research Service. FoodData Central. fdc.nal.usda.gov',
  'Sí', 'https://fdc.nal.usda.gov/', 2),
 ('usda-fdc-sr-legacy', 'USDA FoodData Central · SR Legacy', 'official_analytical',
  'Dominio público (CC0 1.0)', 'https://creativecommons.org/publicdomain/zero/1.0/',
  'U.S. Department of Agriculture, Agricultural Research Service. FoodData Central: SR Legacy. fdc.nal.usda.gov',
  'Sí', 'https://fdc.nal.usda.gov/', 2),
 ('usda-fdc-fndds', 'USDA FoodData Central · FNDDS', 'official_compiled',
  'Dominio público (CC0 1.0)', 'https://creativecommons.org/publicdomain/zero/1.0/',
  'U.S. Department of Agriculture, Agricultural Research Service. FoodData Central: FNDDS. fdc.nal.usda.gov',
  'Sí', 'https://fdc.nal.usda.gov/', 3),
 ('usda-fdc-branded', 'USDA FoodData Central · Branded Foods', 'manufacturer_label',
  'Dominio público (CC0 1.0)', 'https://creativecommons.org/publicdomain/zero/1.0/',
  'U.S. Department of Agriculture, Agricultural Research Service. FoodData Central: Branded Foods. fdc.nal.usda.gov',
  'Sí', 'https://fdc.nal.usda.gov/', 4),
 ('off', 'Open Food Facts', 'crowdsourced',
  'Base de datos: ODbL 1.0; contenidos: DbCL 1.0', 'https://opendatacommons.org/licenses/odbl/1-0/',
  'Datos de Open Food Facts (openfoodfacts.org), disponibles bajo la Open Database License (ODbL).',
  'Sí, bajo ODbL con atribución y share-alike', 'https://world.openfoodfacts.org/', 5),
 ('user', 'Introducido por el usuario', 'user_entered', 'Datos del usuario', NULL,
  'Datos introducidos por el usuario.', 'Solo local', NULL, 6);

CREATE TABLE food_preparation_state (
  code       TEXT PRIMARY KEY,
  name_es    TEXT NOT NULL,
  sort_order INTEGER NOT NULL
);
INSERT INTO food_preparation_state VALUES
 ('unspecified', 'Sin especificar', 0), ('raw', 'Crudo', 1), ('cooked', 'Cocinado', 2),
 ('boiled', 'Hervido', 3), ('grilled', 'A la plancha / parrilla', 4), ('roasted', 'Asado', 5),
 ('fried', 'Frito', 6), ('drained', 'Escurrido', 7), ('frozen', 'Congelado', 8),
 ('dried', 'Seco / deshidratado', 9), ('as_sold', 'Tal como se vende', 10);

CREATE TABLE food_category (
  id        TEXT PRIMARY KEY,
  name_es   TEXT NOT NULL,
  parent_id TEXT REFERENCES food_category (id)
);
INSERT INTO food_category (id, name_es) VALUES
 ('cereals_grains', 'Cereales y granos'), ('potatoes_tubers', 'Patatas y tubérculos'),
 ('legumes', 'Legumbres'), ('meat_poultry', 'Carne y aves'), ('fish_seafood', 'Pescado y marisco'),
 ('eggs', 'Huevos'), ('dairy', 'Lácteos'), ('plant_proteins', 'Proteínas vegetales'),
 ('vegetables', 'Verduras'), ('fruit', 'Fruta'), ('nuts_seeds', 'Frutos secos y semillas'),
 ('oils_fats', 'Aceites y grasas'), ('sauces_condiments', 'Salsas y condimentos');

-- Grupos tal como los define cada fuente (no se inventan agrupaciones).
CREATE TABLE food_group (
  id        TEXT PRIMARY KEY,
  name      TEXT NOT NULL,
  source_id TEXT NOT NULL REFERENCES food_source (id)
);

CREATE TABLE nutrient_definition (
  code           TEXT PRIMARY KEY,
  name_es        TEXT NOT NULL,
  unit           TEXT NOT NULL CHECK (unit IN ('kcal', 'kJ', 'g', 'mg', 'µg')),
  nutrient_group TEXT NOT NULL CHECK (nutrient_group IN ('energy', 'macro', 'carbohydrate', 'fat', 'mineral', 'vitamin', 'other')),
  infoods_tag    TEXT,
  sort_order     INTEGER NOT NULL
);
INSERT INTO nutrient_definition VALUES
 ('energy_kcal', 'Energía', 'kcal', 'energy', 'ENERC_KCAL', 1),
 ('energy_kj', 'Energía', 'kJ', 'energy', 'ENERC_KJ', 2),
 ('water', 'Agua', 'g', 'macro', 'WATER', 3),
 ('protein', 'Proteína', 'g', 'macro', 'PROCNT', 4),
 ('carbohydrate_total', 'Carbohidratos totales (por diferencia)', 'g', 'carbohydrate', 'CHOCDF', 5),
 ('carbohydrate_available', 'Carbohidratos disponibles', 'g', 'carbohydrate', 'CHOAVL', 6),
 ('carbohydrate_label', 'Carbohidratos (según etiqueta)', 'g', 'carbohydrate', NULL, 7),
 ('sugars', 'Azúcares', 'g', 'carbohydrate', 'SUGAR', 7),
 ('starch', 'Almidón', 'g', 'carbohydrate', 'STARCH', 8),
 ('fiber', 'Fibra alimentaria', 'g', 'carbohydrate', 'FIBTG', 9),
 ('fat_total', 'Grasa total', 'g', 'fat', 'FAT', 10),
 ('fat_saturated', 'Grasa saturada', 'g', 'fat', 'FASAT', 11),
 ('fat_monounsaturated', 'Grasa monoinsaturada', 'g', 'fat', 'FAMS', 12),
 ('fat_polyunsaturated', 'Grasa poliinsaturada', 'g', 'fat', 'FAPU', 13),
 ('fat_trans', 'Grasas trans', 'g', 'fat', 'FATRN', 14),
 ('cholesterol', 'Colesterol', 'mg', 'fat', 'CHOLE', 15),
 ('alcohol', 'Alcohol', 'g', 'other', 'ALC', 16),
 ('sodium', 'Sodio', 'mg', 'mineral', 'NA', 20),
 ('salt', 'Sal', 'g', 'mineral', NULL, 21),
 ('calcium', 'Calcio', 'mg', 'mineral', 'CA', 22),
 ('iron', 'Hierro', 'mg', 'mineral', 'FE', 23),
 ('magnesium', 'Magnesio', 'mg', 'mineral', 'MG', 24),
 ('potassium', 'Potasio', 'mg', 'mineral', 'K', 25),
 ('phosphorus', 'Fósforo', 'mg', 'mineral', 'P', 26),
 ('zinc', 'Zinc', 'mg', 'mineral', 'ZN', 27),
 ('selenium', 'Selenio', 'µg', 'mineral', 'SE', 28),
 ('iodine', 'Yodo', 'µg', 'mineral', 'ID', 29),
 ('vitamin_a', 'Vitamina A (equivalentes de actividad de retinol)', 'µg', 'vitamin', 'VITA_RAE', 40),
 ('vitamin_c', 'Vitamina C', 'mg', 'vitamin', 'VITC', 41),
 ('vitamin_d', 'Vitamina D (D2 + D3)', 'µg', 'vitamin', 'VITD', 42),
 ('vitamin_e', 'Vitamina E (alfa-tocoferol)', 'mg', 'vitamin', 'TOCPHA', 43),
 ('vitamin_k', 'Vitamina K (filoquinona)', 'µg', 'vitamin', 'VITK1', 44),
 ('thiamin', 'Tiamina (B1)', 'mg', 'vitamin', 'THIA', 45),
 ('riboflavin', 'Riboflavina (B2)', 'mg', 'vitamin', 'RIBF', 46),
 ('niacin', 'Niacina (B3)', 'mg', 'vitamin', 'NIA', 47),
 ('pantothenic_acid', 'Ácido pantoténico (B5)', 'mg', 'vitamin', 'PANTAC', 48),
 ('vitamin_b6', 'Vitamina B6', 'mg', 'vitamin', 'VITB6A', 49),
 ('biotin', 'Biotina (B8)', 'µg', 'vitamin', 'BIOT', 50),
 ('folate', 'Folato total (B9)', 'µg', 'vitamin', 'FOL', 51),
 ('vitamin_b12', 'Vitamina B12', 'µg', 'vitamin', 'VITB12', 52);

-- ── Ampliación de food (filas de la Fase 1 = conceptos de catálogo) ─────────
ALTER TABLE food ADD COLUMN kind TEXT NOT NULL DEFAULT 'concept'
  CHECK (kind IN ('concept', 'generic', 'branded', 'custom'));
-- SQLite no admite REFERENCES con DEFAULT no nulo en ADD COLUMN: se restringe con CHECK.
ALTER TABLE food ADD COLUMN preparation_state TEXT NOT NULL DEFAULT 'unspecified'
  CHECK (preparation_state IN ('unspecified', 'raw', 'cooked', 'boiled', 'grilled', 'roasted', 'fried',
                               'drained', 'frozen', 'dried', 'as_sold'));
ALTER TABLE food ADD COLUMN basis TEXT NOT NULL DEFAULT 'per_100g' CHECK (basis IN ('per_100g', 'per_100ml'));
ALTER TABLE food ADD COLUMN concept_id TEXT REFERENCES food (id);
ALTER TABLE food ADD COLUMN scientific_name TEXT;
ALTER TABLE food ADD COLUMN brand TEXT;
ALTER TABLE food ADD COLUMN subcategory_id TEXT REFERENCES food_category (id);
ALTER TABLE food ADD COLUMN food_group_id TEXT REFERENCES food_group (id);
ALTER TABLE food ADD COLUMN source_id TEXT NOT NULL DEFAULT 'foodos-catalog';  -- validado en db/ contra food_source
ALTER TABLE food ADD COLUMN source_food_id TEXT;
ALTER TABLE food ADD COLUMN source_name TEXT;
ALTER TABLE food ADD COLUMN obtained_at TEXT;
ALTER TABLE food ADD COLUMN source_updated_at TEXT;
ALTER TABLE food ADD COLUMN verification_status TEXT NOT NULL DEFAULT 'not_applicable'
  CHECK (verification_status IN ('not_applicable', 'official', 'unverified', 'user_entered', 'user_verified'));
ALTER TABLE food ADD COLUMN quality TEXT CHECK (quality IN ('A', 'B', 'C', 'D'));
ALTER TABLE food ADD COLUMN confidence TEXT CHECK (confidence IN ('high', 'medium', 'low'));
ALTER TABLE food ADD COLUMN edible_portion_pct REAL CHECK (edible_portion_pct IS NULL OR (edible_portion_pct > 0 AND edible_portion_pct <= 100));
ALTER TABLE food ADD COLUMN derived_from_food_id TEXT REFERENCES food (id);
ALTER TABLE food ADD COLUMN superseded_by_food_id TEXT REFERENCES food (id);
ALTER TABLE food ADD COLUMN import_job_id INTEGER REFERENCES food_import_job (id);
ALTER TABLE food ADD COLUMN name_norm TEXT NOT NULL DEFAULT '';
ALTER TABLE food ADD COLUMN notes TEXT;
ALTER TABLE food ADD COLUMN created_at TEXT;

CREATE INDEX food_kind ON food (kind);
CREATE INDEX food_category_idx ON food (category);
CREATE INDEX food_state ON food (preparation_state);
CREATE INDEX food_brand ON food (brand) WHERE brand IS NOT NULL;
CREATE INDEX food_concept ON food (concept_id) WHERE concept_id IS NOT NULL;
CREATE INDEX food_group_idx ON food (food_group_id) WHERE food_group_id IS NOT NULL;
CREATE INDEX food_name_norm ON food (name_norm);
CREATE INDEX food_source_record ON food (source_id, source_food_id) WHERE source_food_id IS NOT NULL;

-- Procedencia inmutable en registros con datos (no conceptos): solo se puede marcar la sustitución
-- y vincular a un concepto.
CREATE TRIGGER food_provenance_immutable BEFORE UPDATE OF
  name_es, kind, preparation_state, basis, brand, source_id, source_food_id, source_name,
  obtained_at, source_updated_at, verification_status, quality, confidence, edible_portion_pct,
  derived_from_food_id, import_job_id
ON food WHEN OLD.kind <> 'concept'
BEGIN SELECT RAISE(ABORT, 'food provenance is immutable'); END;
CREATE TRIGGER food_no_delete BEFORE DELETE ON food WHEN OLD.kind <> 'concept'
BEGIN SELECT RAISE(ABORT, 'food records are never deleted'); END;

-- ── Valores nutricionales por 100 g / 100 ml de porción comestible ──────────
CREATE TABLE food_nutrient (
  food_id       TEXT NOT NULL REFERENCES food (id),
  nutrient_code TEXT NOT NULL REFERENCES nutrient_definition (code),
  value         REAL CHECK (value IS NULL OR value >= 0),
  status        TEXT NOT NULL CHECK (status IN ('reported', 'calculated', 'label', 'trace', 'below_detection', 'not_available')),
  derivation    TEXT,
  PRIMARY KEY (food_id, nutrient_code),
  CHECK (value IS NOT NULL OR status IN ('trace', 'below_detection', 'not_available'))
) WITHOUT ROWID;
CREATE INDEX food_nutrient_by_value ON food_nutrient (nutrient_code, value);
CREATE TRIGGER food_nutrient_no_update BEFORE UPDATE ON food_nutrient
BEGIN SELECT RAISE(ABORT, 'nutrient values are immutable'); END;
CREATE TRIGGER food_nutrient_no_delete BEFORE DELETE ON food_nutrient
BEGIN SELECT RAISE(ABORT, 'nutrient values are immutable'); END;

CREATE TABLE food_alias (
  food_id    TEXT NOT NULL REFERENCES food (id),
  alias      TEXT NOT NULL,
  alias_norm TEXT NOT NULL,
  lang       TEXT NOT NULL DEFAULT 'es',
  PRIMARY KEY (food_id, alias_norm)
);
CREATE INDEX food_alias_norm ON food_alias (alias_norm);

CREATE TABLE food_barcode (
  barcode TEXT NOT NULL,
  food_id TEXT NOT NULL REFERENCES food (id),
  PRIMARY KEY (barcode, food_id)
) WITHOUT ROWID;

CREATE TABLE food_portion (
  id          INTEGER PRIMARY KEY AUTOINCREMENT,
  food_id     TEXT NOT NULL REFERENCES food (id),
  label       TEXT NOT NULL,
  amount      REAL,
  unit        TEXT,
  gram_weight REAL NOT NULL CHECK (gram_weight > 0),
  source_id   TEXT NOT NULL REFERENCES food_source (id)
);
CREATE INDEX food_portion_food ON food_portion (food_id);

CREATE TABLE cooking_yield (
  id             INTEGER PRIMARY KEY AUTOINCREMENT,
  raw_food_id    TEXT REFERENCES food (id),
  cooked_food_id TEXT REFERENCES food (id),
  method         TEXT REFERENCES food_preparation_state (code),
  yield_pct      REAL NOT NULL CHECK (yield_pct > 0),
  source_id      TEXT NOT NULL REFERENCES food_source (id),
  source_ref     TEXT NOT NULL
);

CREATE TABLE nutrient_retention_factor (
  id                INTEGER PRIMARY KEY AUTOINCREMENT,
  food_group_id     TEXT REFERENCES food_group (id),
  food_description  TEXT,
  preparation_state TEXT NOT NULL REFERENCES food_preparation_state (code),
  nutrient_code     TEXT NOT NULL REFERENCES nutrient_definition (code),
  retention_pct     REAL NOT NULL CHECK (retention_pct >= 0),
  source_id         TEXT NOT NULL REFERENCES food_source (id),
  source_ref        TEXT NOT NULL
);

CREATE TABLE food_favorite (
  food_id    TEXT PRIMARY KEY REFERENCES food (id),
  created_at TEXT NOT NULL
);

-- ── Importación ─────────────────────────────────────────────────────────────
CREATE TABLE food_import_job (
  id               INTEGER PRIMARY KEY AUTOINCREMENT,
  source_id        TEXT NOT NULL REFERENCES food_source (id),
  format           TEXT NOT NULL,
  file_name        TEXT NOT NULL,
  conflict_policy  TEXT NOT NULL CHECK (conflict_policy IN ('skip', 'new_version')),
  license_accepted INTEGER NOT NULL CHECK (license_accepted IN (0, 1)),
  status           TEXT NOT NULL CHECK (status IN ('running', 'completed', 'failed')),
  started_at       TEXT NOT NULL,
  finished_at      TEXT,
  records_read     INTEGER NOT NULL DEFAULT 0,
  imported         INTEGER NOT NULL DEFAULT 0,
  skipped          INTEGER NOT NULL DEFAULT 0,
  errors           INTEGER NOT NULL DEFAULT 0,
  duplicates       INTEGER NOT NULL DEFAULT 0,
  conflicts        INTEGER NOT NULL DEFAULT 0,
  possible_duplicates INTEGER NOT NULL DEFAULT 0,
  warnings         INTEGER NOT NULL DEFAULT 0,
  missing_nutrients TEXT NOT NULL DEFAULT '{}',
  failure          TEXT
);
CREATE TABLE food_import_issue (
  id             INTEGER PRIMARY KEY AUTOINCREMENT,
  job_id         INTEGER NOT NULL REFERENCES food_import_job (id),
  row_ref        TEXT NOT NULL,
  kind           TEXT NOT NULL CHECK (kind IN ('error', 'warning', 'duplicate', 'conflict', 'possible_duplicate')),
  field          TEXT,
  message        TEXT NOT NULL,
  source_food_id TEXT,
  food_id        TEXT
);
CREATE INDEX food_import_issue_job ON food_import_issue (job_id, kind);

-- ── Búsqueda de texto (sin tildes) ──────────────────────────────────────────
CREATE VIRTUAL TABLE food_fts USING fts5 (
  food_id UNINDEXED, name, aliases, brand,
  tokenize = 'unicode61 remove_diacritics 2'
);
INSERT INTO food_fts (food_id, name, aliases, brand) SELECT id, name_es, '', '' FROM food;
