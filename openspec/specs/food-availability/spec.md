# food-availability Specification

## Purpose

Registra qué alimentos tiene el usuario en casa y cuáles no están disponibles, para priorizar lo que hay en la despensa sin tratarlo como exclusión.

## Requirements

### Requirement: Disponibilidad
El usuario SHALL poder marcar cada alimento como siempre en casa, normalmente disponible, comprar cuando haga falta o temporalmente no disponible. No disponible MUST NOT ser una exclusión estricta: el alimento se puede añadir a mano con aviso y se ofrecen sustitutos.

#### Scenario: No disponible en el plato
- **WHEN** el usuario añade un alimento temporalmente no disponible
- **THEN** se añade con el aviso "no disponible" y un acceso a sustitutos

### Requirement: Despensa
El sistema SHALL mantener una lista de despensa con cantidad (g) y nota opcionales. El ranking de candidatos MUST priorizar los alimentos de la despensa y los marcados "siempre en casa" a igualdad del resto de criterios.

#### Scenario: Prioridad de despensa
- **GIVEN** dos candidatos con la misma similitud y preferencia, uno en la despensa
- **THEN** el de la despensa queda primero
