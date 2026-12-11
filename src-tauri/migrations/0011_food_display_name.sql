-- Nombre en español para mostrar de registros de fuentes en inglés (USDA FDC).
-- `food.name_es` conserva el nombre original de la fuente y sigue siendo inmutable
-- (trigger food_provenance_immutable); esta columna es solo de presentación y la rellena
-- db/food_names.rs desde resources/i18n/usda-names-es.tsv cuando el original coincide.
ALTER TABLE food ADD COLUMN display_name_es TEXT;

-- Nombre en español de los grupos de alimentos de la fuente (food_group.name queda en el original:
-- domain::shopping lo usa para clasificar).
ALTER TABLE food_group ADD COLUMN name_es TEXT;
