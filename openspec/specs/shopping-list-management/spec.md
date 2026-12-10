# shopping-list-management Specification

## Purpose

Gestión de listas: añadir, cambiar cantidades, marcar, quitar, favoritas, actualizar desde el plan con vista previa, copiar y exportar a Markdown o CSV sin datos de salud.

## Requirements

### Requirement: Edición de la lista
El usuario SHALL poder añadir productos a mano, cambiar la cantidad (conservando la calculada), marcar, quitar (recuperable) y renombrar la lista. Estas acciones MUST NOT modificar el plan.

#### Scenario: Cambiar cantidad
- **GIVEN** una línea calculada de 450 g
- **WHEN** el usuario fija 500 g
- **THEN** se muestra 500 g, se conserva «calculado 450 g» y el plan no cambia

#### Scenario: Quitar y recuperar
- **WHEN** el usuario quita una línea y la recupera
- **THEN** vuelve con su cantidad y estado

### Requirement: Listas favoritas
El usuario SHALL poder marcar una lista como favorita y crear una lista nueva a partir de ella con sus líneas manuales y calculadas como manuales.

#### Scenario: Reutilizar favorita
- **GIVEN** una lista favorita
- **WHEN** se crea una lista desde ella
- **THEN** la nueva lista tiene las mismas líneas y la favorita no cambia

### Requirement: Actualizar desde el plan
El sistema SHALL ofrecer una vista previa de diferencias entre la lista y el plan actual para el mismo alcance, y aplicar solo al confirmar, conservando líneas manuales, cantidades fijadas y estados.

#### Scenario: Plan cambiado
- **GIVEN** una lista generada y una entrada nueva en el plan
- **WHEN** se pide actualizar
- **THEN** la vista previa muestra la línea añadida y nada cambia hasta confirmar

### Requirement: Exportar y copiar
El sistema SHALL copiar la lista como texto y exportarla a Markdown o CSV en un fichero elegido con el diálogo nativo. El export SHALL incluir grupo, alimento, cantidad, unidad, medida, usos, estado y coste estimado etiquetado, y MUST NOT incluir datos de salud ni objetivos.

#### Scenario: CSV
- **WHEN** se exporta a CSV
- **THEN** hay una fila por línea visible con cabecera y los campos con comas o comillas van escapados

#### Scenario: Cancelar diálogo
- **WHEN** el usuario cancela el diálogo de guardado
- **THEN** no se escribe ningún fichero y no hay error
