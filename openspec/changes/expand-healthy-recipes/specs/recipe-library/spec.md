## MODIFIED Requirements

### Requirement: Biblioteca de recetas incluida
FOOD OS SHALL incluir al menos 550 recetas originales y sencillas (bowls, ensaladas, platos calientes, wraps/sándwiches, platos de cuchara, desayunos y meriendas), de las que al menos 200 son desayunos o meriendas, cada una con nombre, tipo, formato de plato, raciones, tiempo en minutos, ingredientes con cantidad en g de porción comestible por ración y estado, rol culinario de cada ingrediente y al menos un paso de preparación.

#### Scenario: Catálogo válido
- **GIVEN** los ficheros de recetas incluidos en la app
- **WHEN** se cargan
- **THEN** hay ≥550 recetas con IDs y nombres únicos, todas con ≥2 ingredientes de cantidad > 0 g y ≥1 paso, y ≥200 son desayunos o meriendas

## ADDED Requirements

### Requirement: Sin recetas casi iguales
El catálogo MUST NOT contener dos recetas del mismo tipo y formato cuyos alimentos principales (sin condimentos, caldos, aceites, ajo, cebolla ni sésamo) coincidan en un 75 % o más (índice de Jaccard).

#### Scenario: Comprobación del catálogo
- **GIVEN** el catálogo incluido
- **WHEN** se comparan todas las parejas de recetas del mismo tipo y formato
- **THEN** ninguna alcanza el 75 % de coincidencia

### Requirement: Recetas de supermercado chino
La biblioteca SHALL incluir al menos 60 recetas con productos habituales de supermercado chino, marcadas con la etiqueta `súper-chino` y filtrables.

#### Scenario: Filtrar
- **GIVEN** la pantalla de recetas
- **WHEN** el usuario pulsa «Súper chino»
- **THEN** ve solo recetas con esa etiqueta

### Requirement: Recetas retiradas del catálogo
Una comida planificada o registrada con una receta que ya no está en el catálogo SHALL seguir mostrándose y cocinándose con su copia guardada, y su histórico MUST NOT cambiar.

#### Scenario: Semana creada con una versión anterior
- **GIVEN** una comida planificada con una receta retirada
- **WHEN** el usuario la abre
- **THEN** ve sus ingredientes, pasos y valores guardados, sin enlace a la ficha de la biblioteca
