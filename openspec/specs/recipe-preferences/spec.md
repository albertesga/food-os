# recipe-preferences Specification

## Purpose

Define cómo el usuario marca una receta como preferida o descartada y qué efecto tiene esa marca en Recetas y en la semana propuesta.

## Requirements

### Requirement: Decidir si una receta es preferida
El usuario SHALL poder marcar una receta como preferida o como «no me gusta», y quitar la marca, desde su ficha; y marcarla o desmarcarla como preferida desde su tarjeta. La marca SHALL guardarse en local y MUST NOT cambiar las preferencias por alimento.

#### Scenario: Marcar y desmarcar
- **GIVEN** una receta sin marcar
- **WHEN** el usuario pulsa el corazón y vuelve a pulsarlo
- **THEN** primero queda como preferida y después sin marca

#### Scenario: Estados excluyentes
- **GIVEN** una receta preferida
- **WHEN** el usuario pulsa «No me gusta»
- **THEN** deja de ser preferida y queda como descartada

### Requirement: Ver las preferidas
La pantalla de recetas SHALL tener un filtro «Preferidas» y, si hay alguna, una fila con ellas en la portada. Las descartadas MUST NOT aparecer en la portada ni en los resultados, salvo que el usuario pida ver las descartadas.

#### Scenario: Descartada
- **GIVEN** una receta marcada «No me gusta»
- **WHEN** el usuario mira la portada o busca por su nombre
- **THEN** no aparece y hay un filtro «Descartadas» para recuperarla

### Requirement: Las restricciones mandan
Marcar una receta como preferida MUST NOT hacer apta una receta bloqueada por alergia, intolerancia, patrón o exclusión.

#### Scenario: Preferida no apta
- **GIVEN** una receta preferida con un ingrediente al que el usuario tiene alergia
- **WHEN** se crea la semana
- **THEN** la receta no se propone
