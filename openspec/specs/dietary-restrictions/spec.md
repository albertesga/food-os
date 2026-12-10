# dietary-restrictions Specification

## Purpose

Separa alergias, intolerancias, patrón dietético y preferencias personales, y determina qué alimentos están permitidos para el usuario.

## Requirements

### Requirement: Alergias estrictas
El sistema SHALL permitir declarar alergias a los 14 alérgenos del anexo II del Reglamento (UE) 1169/2011 y a alimentos concretos. Todo alimento que contenga un alérgeno o sea un alimento declarado MUST quedar bloqueado con aviso explícito y no puede valorarse como encanta, gusta o neutral.

#### Scenario: Alergia a frutos de cáscara
- **WHEN** el usuario declara alergia a frutos de cáscara
- **THEN** "Nueces" y "Almendras" aparecen bloqueadas con el aviso "Contiene frutos de cáscara (alergia)"

#### Scenario: Intentar marcar como favorito
- **WHEN** el usuario intenta marcar "Nueces" como "encanta" con esa alergia
- **THEN** el sistema lo impide y muestra el aviso de alergia

### Requirement: Intolerancias con gravedad
El sistema SHALL permitir declarar intolerancias (a un alérgeno, alimento o texto libre) con gravedad leve, moderada o grave. Las intolerancias MUST mostrarse como aviso en los alimentos afectados sin bloquearlos.

#### Scenario: Intolerancia a la lactosa leve
- **WHEN** el usuario declara intolerancia leve a leche/lactosa
- **THEN** "Yogur natural" muestra aviso de intolerancia leve y sigue siendo seleccionable

### Requirement: Patrón dietético
El sistema SHALL permitir un patrón: omnívoro, vegetariano, vegano, pescetariano u otro con descripción libre. Vegetariano MUST marcar como no compatibles carne y pescado/marisco; pescetariano, la carne; vegano, todo origen animal.

#### Scenario: Vegano
- **WHEN** el usuario elige vegano
- **THEN** "Huevo", "Yogur natural" y "Pollo" aparecen como no compatibles con su patrón

### Requirement: Regla de alimentos permitidos
El sistema SHALL exponer para cada alimento si está permitido y, si no, todos los motivos (alergia, intolerancia estricta, restricción médica, religiosa/ética o patrón, exclusión personal, exclusión temporal, sin datos de alérgenos verificados). Constructor, sustituciones y generador MUST usar esta regla.

#### Scenario: Varios motivos
- **WHEN** un usuario vegano y alérgico a la leche consulta "Queso fresco"
- **THEN** el alimento no está permitido y lista los motivos "alergia: leche" y "patrón: vegano"
