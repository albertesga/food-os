# saved-meals Specification

## Purpose

Comidas guardadas con versiones inmutables e instantánea nutricional, y metadatos editables (nombre, notas, preparación, etiquetas, favorito, imagen).

## Requirements

### Requirement: Guardar comida con instantánea
El usuario SHALL poder guardar el plato como comida con nombre, formato, nº de raciones, ingredientes con cantidades originales, bloqueos, roles y objetivos. El backend MUST recalcular con el motor y guardar una instantánea nutricional (total, por ración, por ingrediente) y de composición por grupo en la misma transacción.

#### Scenario: Guardar y abrir
- **WHEN** el usuario guarda «Bowl de pollo» y lo vuelve a abrir
- **THEN** recupera los mismos ingredientes, cantidades, bloqueos y formato, y la instantánea guardada

### Requirement: Histórico inmutable
Guardar cambios de composición en una comida existente SHALL crear una versión nueva. Las versiones, sus ingredientes, cantidades, objetivos e instantáneas MUST NOT modificarse ni borrarse (lo impiden triggers de la BD).

#### Scenario: Segunda versión
- **GIVEN** «Bowl de pollo» versión 1 con 150 g de pollo
- **WHEN** el usuario lo guarda con 200 g
- **THEN** existe la versión 2 con 200 g y la versión 1 sigue con 150 g y su instantánea original

#### Scenario: Intento de modificar una instantánea
- **WHEN** se ejecuta un UPDATE sobre `meal_nutrient_snapshot`
- **THEN** la BD lo rechaza

### Requirement: Duplicar, renombrar y metadatos
El usuario SHALL poder duplicar una comida (nueva comida con la versión actual del original), renombrarla, añadir notas e instrucciones de preparación, etiquetas, una imagen y marcarla como favorita.

#### Scenario: Duplicar
- **WHEN** el usuario duplica «Bowl de pollo»
- **THEN** aparece «Bowl de pollo (copia)» con los mismos ingredientes y el original no cambia

#### Scenario: Imagen no válida
- **WHEN** se envía una imagen que no es JPEG, PNG ni WebP o supera 2 MB
- **THEN** se rechaza con error de validación

### Requirement: Mis comidas
La app SHALL listar las comidas guardadas con nombre, formato, energía por ración, etiquetas y favorito, con filtro por texto, etiqueta y favoritos, y permitir abrir una en el constructor.

#### Scenario: Filtrar favoritas
- **GIVEN** dos comidas, una favorita
- **WHEN** el usuario filtra por favoritas
- **THEN** solo ve la favorita
