# Datasets incluidos

Ficheros oficiales **sin modificar**, descargados de <https://fdc.nal.usda.gov/download-datasets> el 2026-12-10. La app los incrusta y permite importarlos sin conexión (Base de alimentos → Importar). Foundation y SR Legacy se importan solos en el primer arranque.

| Fichero | Tipo de datos | Publicación | Registros | SHA-256 |
|---|---|---|---|---|
| `usda/FoodData_Central_foundation_food_json_2026-10-29.zip` | Foundation Foods | 2026-10-29 | 424 | `dd414cc9f1a132626bad354ef6655972c78b44aff14f16114dc899708663c579` |
| `usda/FoodData_Central_sr_legacy_food_json_2018-04.zip` | SR Legacy | 2018-04 | 7 793 | `0fe8ae486a2c8eb42cb96413f058deb51863a46c8fb8eeb4b1fb45006dd338ef` |
| `usda/FoodData_Central_survey_food_json_2024-10-31.zip` | FNDDS 2021-2023 (Survey) | 2024-10-31 | 5 432 | `dfb06ae7ddc397ccd570b91c14b75438ab2ba39f64f22d321f61d4a52a77f3eb` |

**Licencia**: USDA FoodData Central es de dominio público (CC0 1.0): «USDA FoodData Central data are in the public domain and they are not copyrighted» (FDC API Guide). Cita recomendada: U.S. Department of Agriculture, Agricultural Research Service. FoodData Central. fdc.nal.usda.gov.

**No incluidos** y por qué:
- **BEDCA (AESAN)**: sus condiciones no permiten reproducción ni usos no personales/educativos/no comerciales sin autorización expresa de AESAN/BEDCA, y no ofrece descarga masiva. El usuario puede importar datos BEDCA que obtenga para uso personal con la plantilla canónica.
- **USDA Branded Foods**: 187 MB comprimido, supera el límite de 100 MB por fichero de GitHub. Importable como fichero del usuario.
- **Open Food Facts**: volcados de varios GB (ODbL). Importable como fichero del usuario; si se redistribuye, debe ser bajo ODbL con atribución.

## Seguridad alimentaria (`food-safety/guidance.json`)

Fichas de conservación redactadas en español a partir de fuentes oficiales y verificadas a mano el 2026-12-10 (fuente, organismo, URL y fecha de consulta en cada ficha): FoodSafety.gov «Cold Food Storage Chart», USDA-FSIS «Steps to Keep Food Safe» y AESAN «Intoxicación y toxiinfección por Bacillus cereus» (14/01/2026). Solo se incluyen plazos que la fuente da para esa categoría; donde no hay plazo, la ficha no lo tiene. Revisar si las fuentes cambian.
