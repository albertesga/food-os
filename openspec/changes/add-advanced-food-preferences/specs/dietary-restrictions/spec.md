## MODIFIED Requirements

### Requirement: Regla de alimentos permitidos
El sistema SHALL exponer para cada alimento si está permitido y, si no, todos los motivos (alergia, intolerancia estricta, restricción médica, religiosa/ética o patrón, exclusión personal, exclusión temporal, sin datos de alérgenos verificados). Constructor, sustituciones y generador MUST usar esta regla.

#### Scenario: Varios motivos
- **WHEN** un usuario vegano y alérgico a la leche consulta "Queso fresco"
- **THEN** el alimento no está permitido y lista los motivos "alergia: leche" y "patrón: vegano"
