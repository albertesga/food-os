## 1. Datos

- [x] 1.1 Generar `resources/i18n/usda-names-es.tsv` (13.649 nombres) y `food-groups-es.tsv` (197 grupos)
- [x] 1.2 Migración 0011 `food.display_name_es` y `food_group.name_es`, registrada en `db/mod.rs`

## 2. Backend

- [x] 2.1 `db/food_names.rs`: aplicar traducciones al arrancar y tras importar; FTS bilingüe; tests
- [x] 2.2 Lecturas con `COALESCE(display_name_es, name_es)` en repos; exportación con nombre original; importación por nombre en ambos idiomas

## 3. Frontend

- [x] 3.1 `portionLabelEs` (raciones en español) en ficha, constructor y registro; nombre original en la ficha; tests Vitest

## 4. Verificación

- [x] 4.1 Verificar con scripts/check.sh en verde
