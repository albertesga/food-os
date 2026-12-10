# food-import Specification

## Purpose

Importar datos de composición de alimentos desde ficheros reconocidos, de forma segura, trazable y sin sobrescribir datos, con un informe que el usuario puede revisar.

## Requirements

### Requirement: Formatos de importación
El sistema SHALL importar: CSV y JSON en la plantilla canónica de FOOD OS, ficheros JSON descargados de USDA FoodData Central (Foundation, SR Legacy, FNDDS, Branded) y ficheros CSV/JSONL de Open Food Facts. El fichero lo elige el usuario en un diálogo nativo.

#### Scenario: Plantilla canónica CSV
- **WHEN** el usuario importa un CSV con cabeceras de la plantilla (nombre, estado de preparación, códigos de nutriente con unidad)
- **THEN** cada fila válida crea un alimento con sus nutrientes y la fuente elegida

### Requirement: Importación masiva
Las importaciones SHALL procesar el fichero en streaming, por lotes transaccionales, sin cargar el fichero entero en memoria, y SHALL poder importar ficheros de varios GB.

#### Scenario: Fichero grande
- **WHEN** se importa un fichero de USDA Branded de más de 1 GB
- **THEN** la memoria usada no crece con el tamaño del fichero y el progreso se puede consultar

### Requirement: Normalización y validación
Cada registro SHALL normalizarse (unidades canónicas, nombre, estado de preparación) y validarse: nombre obligatorio, valores finitos, unidades conocidas, código de barras GS1 válido y ningún componente en gramos por encima de 100 g/100 g. Un registro inválido SHALL omitirse con su error, sin detener el resto.

#### Scenario: Unidad desconocida
- **WHEN** una fila trae vitamina D en "ng"
- **THEN** la fila se omite y el informe muestra fila, campo y motivo

### Requirement: Valores negativos y coherencia
Un valor negativo de la fuente SHALL descartarse solo para ese nutriente (queda sin dato, nunca 0) con un aviso; las incoherencias (azúcares > carbohidratos, saturada > grasa total) SHALL informarse como aviso sin descartar el registro.

#### Scenario: Carbohidratos por diferencia negativos
- **WHEN** un registro oficial trae carbohidratos por diferencia de -0,4 g
- **THEN** el alimento se importa sin dato de carbohidratos totales y el informe muestra el aviso

### Requirement: Duplicados y conflictos
Un registro con la misma fuente e ID de fuente que uno existente SHALL tratarse como duplicado si sus valores coinciden (se omite) o como conflicto si difieren. Ante un conflicto, por defecto se omite y se informa; solo si el usuario elige "crear nueva versión" se crea un registro nuevo que sustituye al anterior sin borrarlo. Coincidencias de código de barras o de nombre normalizado + estado + marca con otra fuente SHALL marcarse como posible duplicado sin fusionar.

#### Scenario: Reimportar el mismo fichero
- **WHEN** el usuario importa dos veces el mismo fichero
- **THEN** la segunda vez no se crea ningún alimento y el informe cuenta todos los registros como duplicados

#### Scenario: Valor distinto para el mismo ID
- **WHEN** se importa un registro con el mismo ID de fuente y proteína distinta
- **THEN** no se modifica el existente y el informe lo lista como conflicto

### Requirement: Informe de importación
Cada importación SHALL registrar un trabajo con fuente, formato, fichero, fechas, estado y recuentos de: leídos, importados, omitidos, errores de validación, duplicados, conflictos y nutrientes que faltan (por nutriente). El usuario SHALL poder consultar el informe y la lista de incidencias de trabajos anteriores.

#### Scenario: Ver el informe
- **WHEN** termina una importación
- **THEN** el usuario ve cuántos alimentos se importaron, cuántos se omitieron, los errores de validación, los duplicados y qué nutrientes faltan

### Requirement: Licencia y atribución en la importación
Antes de importar desde una fuente de terceros, el sistema SHALL mostrar su licencia y condiciones y registrar en el trabajo que el usuario las aceptó. Los datos importados quedan solo en la base local.

#### Scenario: BEDCA uso personal
- **WHEN** el usuario elige la fuente BEDCA
- **THEN** ve que el uso permitido es personal, educativo o no comercial y que debe citarse "AESAN/BEDCA Base de Datos Española de Composición de Alimentos v1.0 (2010)"

### Requirement: Funcionamiento offline
Tras importar, todas las búsquedas y fichas SHALL funcionar sin conexión.

#### Scenario: Sin red
- **WHEN** el equipo no tiene red
- **THEN** la búsqueda y las fichas de los alimentos importados funcionan igual

### Requirement: Datasets oficiales incluidos
La app SHALL incluir, sin modificar, los ficheros oficiales de USDA FoodData Central Foundation, SR Legacy y FNDDS (dominio público) y permitir importarlos sin conexión con una acción del usuario, registrando el trabajo de importación como cualquier otro.

#### Scenario: Importar Foundation incluido
- **WHEN** el usuario pulsa "Importar USDA Foundation" sin red
- **THEN** se importan sus alimentos con fuente "USDA FDC Foundation", FDC ID y licencia CC0, y el informe muestra los recuentos

### Requirement: Importación de primer arranque
Si la base local no tiene ningún trabajo de importación al abrir la app, la app SHALL importar en segundo plano los datasets incluidos USDA Foundation y SR Legacy (CC0, sin condiciones de licencia que aceptar), uno tras otro y omitiendo duplicados, registrando cada uno como un trabajo normal. Una importación automática fallida MUST NOT reintentarse sola.

#### Scenario: Primer arranque
- **GIVEN** una base local sin ningún trabajo de importación
- **WHEN** se abre la app
- **THEN** se crean y completan dos trabajos de importación, Foundation y SR Legacy, y la búsqueda devuelve sus alimentos

#### Scenario: Arranques posteriores
- **GIVEN** una base con los datasets incluidos completados, o con un trabajo fallido por un error que no es el cierre de la app
- **WHEN** se abre la app
- **THEN** no se inicia ninguna importación automática

### Requirement: Vista previa de importación de alimentos
Las importaciones de alimentos (plantilla canónica, FoodData Central, Open Food Facts y datasets incluidos elegidos por el usuario) SHALL pasar por la vista previa sin escribir antes de crear el trabajo de importación. La importación automática de primer arranque queda exenta. En ficheros de más de 50 MB la muestra SHALL tomarse de los primeros registros y, si el análisis supera 2 minutos, la vista previa SHALL indicarse como parcial.

#### Scenario: Errores de validación visibles antes
- **GIVEN** un CSV con una fila con unidad desconocida
- **WHEN** el usuario pide la vista previa
- **THEN** ve la fila, el campo y el motivo, y no se ha creado ningún trabajo de importación

### Requirement: Reanudar el primer arranque interrumpido
Si un trabajo automático de primer arranque quedó interrumpido porque la app se cerró, la app SHALL reanudar en el siguiente arranque los datasets incluidos sin completar, con un trabajo nuevo y omitiendo duplicados. Un fallo por otra causa MUST NOT reintentarse solo.

#### Scenario: Cierre durante la importación
- **GIVEN** Foundation completado y SR Legacy marcado como fallido porque la app se cerró durante la importación
- **WHEN** se abre la app
- **THEN** se crea un trabajo nuevo de SR Legacy que se completa omitiendo los registros ya importados, y Foundation no se repite
