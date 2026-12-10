# pantry-inventory Specification

## Purpose

Despensa en la compra: descuenta el stock disponible de lo pendiente de comprar sin tocar el plan, con estados por línea e historial inmutable de movimientos.

## Requirements

### Requirement: Despensa en la lista
La lista SHALL descontar la cantidad disponible en la despensa del alimento y mostrar la cantidad pendiente de comprar = max(0, necesaria − disponible − comprada). La despensa MUST NOT quitar ni cambiar alimentos del plan.

#### Scenario: Parte en despensa
- **GIVEN** 450 g de pollo necesarios y 200 g en despensa
- **THEN** la línea muestra 250 g por comprar y el plan sigue con sus 450 g

#### Scenario: Despensa sin cantidad
- **GIVEN** un alimento en la despensa sin cantidad
- **THEN** la línea se marca «en despensa (cantidad desconocida)» y la cantidad por comprar no se reduce sola

### Requirement: Estados de línea
Cada línea SHALL tener estado por comprar, disponible, comprada o usada. Marcar comprada SHALL poder sumar la cantidad a la despensa y marcar usada restarla; cada cambio de stock MUST quedar en un historial de movimientos que no se modifica ni borra.

#### Scenario: Comprada a despensa
- **WHEN** se marca comprada 250 g con «añadir a despensa»
- **THEN** la despensa sube 250 g y hay un movimiento de compra

#### Scenario: Historial inmutable
- **WHEN** se intenta modificar o borrar un movimiento en la BD
- **THEN** la operación se aborta
