# import-preview Specification

## Purpose

Importación en dos pasos (vista previa sin escribir y confirmación), sin sobrescribir en silencio y con procedencia de cada registro importado.

## Requirements

### Requirement: Vista previa antes de importar
Toda importación SHALL tener dos pasos: analizar el fichero sin escribir nada y mostrar una vista previa (registros leídos, válidos, errores con fila, campo y motivo, avisos, duplicados, conflictos y una muestra de hasta 20 registros normalizados con unidades y estado), y solo después importar si el usuario confirma.

#### Scenario: Cancelar tras la vista previa
- **GIVEN** la vista previa de un fichero
- **WHEN** el usuario cancela
- **THEN** la base de datos no cambia

#### Scenario: Fichero cambiado
- **GIVEN** una vista previa de un fichero
- **WHEN** el fichero cambia de tamaño o fecha de modificación antes de confirmar
- **THEN** la importación se rechaza y se pide repetir la vista previa

### Requirement: Nunca sobrescribir en silencio
Una importación MUST NOT modificar, anular ni borrar registros existentes. Los duplicados se omiten y los conflictos se informan; cualquier acción que añada datos a un día o registro ya existente SHALL elegirse explícitamente en la vista previa.

#### Scenario: Reimportar
- **WHEN** se importa dos veces el mismo fichero
- **THEN** la segunda importación no crea nada y la vista previa cuenta todo como duplicado

### Requirement: Procedencia de lo importado
Cada registro importado SHALL enlazarse a su trabajo de importación (fichero, formato, fuente, fecha, recuentos) y a su clave externa, consultables después.

#### Scenario: Ver procedencia
- **WHEN** el usuario consulta un registro importado
- **THEN** ve el fichero, la fuente y la fecha de la importación
