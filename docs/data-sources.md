# Fuentes de datos de composición de alimentos

FOOD OS no inventa valores nutricionales: todos proceden de una fuente importada o del usuario, y cada registro guarda fuente, ID original, fechas, licencia, verificación, calidad y confianza.

## Fuentes y licencias

| Fuente | Tipo | Licencia / condiciones | Atribución |
|---|---|---|---|
| BEDCA (AESAN) | Genérica local oficial | Uso personal, educativo o no comercial; otros usos requieren autorización expresa de AESAN/BEDCA ([UsoBD.pdf](https://www.bedca.net/bdpub/UsoBD.pdf)). No modificar el significado de los datos. | «AESAN/BEDCA Base de Datos Española de Composición de Alimentos v1.0 (2010)» |
| USDA FDC Foundation / SR Legacy | Oficial analítica | Dominio público (CC0 1.0) | U.S. Department of Agriculture, Agricultural Research Service. FoodData Central |
| USDA FDC FNDDS | Oficial compilada | Dominio público (CC0 1.0) | ídem |
| USDA FDC Branded | Etiqueta del fabricante | Dominio público (CC0 1.0) | ídem |
| Open Food Facts | Colaborativa (no verificada) | Base de datos ODbL 1.0, contenidos DbCL 1.0, imágenes CC BY-SA (no se importan) | «Datos de Open Food Facts (openfoodfacts.org), disponibles bajo la Open Database License (ODbL)» |

## Prioridad entre fuentes

Para el mismo alimento y estado de preparación: (1) genéricos locales verificados, (2) oficiales analíticos, (3) oficiales compilados, (4) etiqueta del fabricante, (5) colaborativos. Para un código de barras: etiqueta del fabricante primero. La elección explícita del usuario prevalece. Nunca se fusionan registros por nombre parecido.

## Importar

- **Datasets incluidos** (USDA Foundation, SR Legacy, FNDDS): botón en Base de alimentos → Importar.
- **USDA (fichero JSON descargado)**: formato «USDA FoodData Central JSON».
- **Open Food Facts**: exportación CSV (tabuladores) o JSONL, o el JSON de un producto (API v2) guardado en un fichero.
- **Etiquetas propias (CSV)**: `name, brand, barcode, preparation_state, serving_g | serving_ml, serving_label` y una columna por nutriente (`protein[g]`) con el valor **por ración**; se convierte a 100 g/100 ml y la ración se guarda como porción.
- Todas las importaciones muestran antes una vista previa sin escribir (errores por fila y campo, duplicados, conflictos y muestra).
- **Plantilla canónica** (CSV con `,` `;` o tabulador, o JSON/JSONL):
  - Columnas: `source_food_id, name, preparation_state, basis, brand, barcode, category, food_group, scientific_name, aliases, edible_portion_pct, portion_label, portion_grams, notes` y una por nutriente con su código (`protein`, `sodium[g]`…).
  - Estados: `raw, cooked, boiled, grilled, roasted, fried, drained, frozen, dried, as_sold, unspecified` (o en español: crudo, hervido, asado…).
  - Celdas: vacío = sin dato; `tr` = trazas; `<…` = bajo el límite de detección. Decimales con `.` o `,`.
  - Códigos de nutriente: ver `nutrient_definition` en la migración 0003.

Reimportar el mismo fichero no duplica nada. Si un registro ya existe con valores distintos, se omite (conflicto) salvo que elijas «crear nueva versión»; el original se conserva siempre.

## Registros de ingesta (CSV simple)

`date, time, slot, food, amount, unit, state` (una fila = un registro). `food` = ID, `fuente:ID de origen` o nombre exacto único; `slot` = nombre de la franja (opcional); `state` = estado en que se pesó (opcional). También se admiten el JSON y el CSV que exporta FOOD OS.

## Pendiente de verificar

- Lector de Open Food Facts y de USDA Branded: escritos según la documentación oficial; sin fichero real probado (no hubo acceso de red a openfoodfacts.org ni se descargó Branded).
- Adaptador de exportación BEDCA: sin fichero real disponible.
