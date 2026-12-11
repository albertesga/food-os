# food-name-translation Specification

## Purpose

Mostrar en español los nombres, grupos y raciones de alimentos importados de fuentes en inglés (USDA FDC), conservando el nombre original, el ID de la fuente y los valores sin cambios, y permitiendo buscar en ambos idiomas.

## Requirements

### Requirement: Nombre en español para mostrar
El sistema SHALL mostrar los alimentos importados de fuentes en inglés con su nombre en español cuando exista una traducción curada para ese registro, y SHALL conservar sin cambios el nombre original de la fuente y su ID.

#### Scenario: Registro USDA traducido
- **GIVEN** importado FDC 171477 «Chicken, broilers or fryers, breast, meat only, cooked, roasted»
- **WHEN** el usuario lo ve en búsqueda, constructor o planificador
- **THEN** ve el nombre en español y la ficha conserva el nombre original y el FDC ID

#### Scenario: Sin traducción
- **GIVEN** un registro sin traducción curada o cuya descripción original no coincide con la del recurso
- **WHEN** se muestra
- **THEN** aparece el nombre original

### Requirement: Búsqueda bilingüe
El sistema SHALL encontrar un registro traducido tanto por su nombre en español como por su nombre original.

#### Scenario: Buscar en inglés
- **GIVEN** un registro traducido
- **WHEN** el usuario busca una palabra de su nombre original en inglés
- **THEN** aparece el registro

### Requirement: Traducción sin efectos en los datos
La traducción SHALL NOT modificar valores nutricionales, cantidades, IDs de fuente ni el nombre original, y las exportaciones SHALL incluir el nombre original junto al nombre mostrado.

#### Scenario: Exportación
- **WHEN** el usuario exporta un plato con un ingrediente USDA traducido
- **THEN** la exportación contiene el nombre en español y el nombre original

### Requirement: Grupos y raciones en español
El sistema SHALL mostrar en español los grupos de alimentos y las etiquetas de ración de USDA mediante un diccionario cerrado, y SHALL mostrar el original cuando un término no esté en el diccionario.

#### Scenario: Ración
- **WHEN** una ración USDA se llama «1 cup»
- **THEN** se muestra «1 taza»
