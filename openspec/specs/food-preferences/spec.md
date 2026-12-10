# food-preferences Specification

## Purpose

Registra cuánto le gusta al usuario cada alimento para personalizar la construcción de platos en fases posteriores.

## Requirements

### Requirement: Niveles de preferencia
El sistema SHALL permitir valorar cada alimento como encanta, gusta, neutral, no gusta o excluir. Sin valoración equivale a neutral.

#### Scenario: Valorar un alimento
- **WHEN** el usuario marca "Salmón" como "encanta"
- **THEN** la valoración persiste tras reiniciar

### Requirement: Selección múltiple
El sistema SHALL permitir seleccionar varios alimentos y aplicarles una misma valoración en una sola acción.

#### Scenario: Excluir varios
- **WHEN** el usuario selecciona "Hígado" y "Morcilla" y aplica "excluir"
- **THEN** ambos quedan excluidos por preferencia personal

### Requirement: Exclusión personal no es alergia
Excluir o marcar "no gusta" MUST registrarse como preferencia personal y MUST NOT crear ni implicar una alergia.

#### Scenario: Excluir no crea alergia
- **WHEN** el usuario excluye "Gambas"
- **THEN** no aparece ninguna alergia a crustáceos en restricciones
