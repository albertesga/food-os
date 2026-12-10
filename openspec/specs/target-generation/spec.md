# target-generation Specification

## Purpose

Registro trazable de la generación de objetivos a partir del perfil, con ecuación, entradas, supuestos e incertidumbre, y sobrescritura manual.

## Requirements

### Requirement: Registro de la estimación
Si el usuario activa la estimación, el motor SHALL devolver la ecuación usada, las entradas, los supuestos, una explicación de la incertidumbre y los valores resultantes, reutilizando los límites de ajuste de la Fase 1 (déficit por defecto 10 %, máximo 25 % y nunca bajo el BMR). MUST NOT usar el IMC.

#### Scenario: Hombre de referencia
- **WHEN** el perfil es hombre, 30 años, 80 kg, 180 cm, actividad sedentaria/ligera y objetivo de peso mantener
- **THEN** el registro indica Mifflin-St Jeor × PAL 1,55, las entradas, BMR 1780 kcal, energía 2759 kcal y una nota de incertidumbre

### Requirement: Sobrescritura manual
El usuario SHALL poder sobrescribir la energía y los macros; el registro MUST conservar la estimación junto al valor manual y marcar el método como manual.

#### Scenario: Override
- **WHEN** el usuario fija 2400 kcal sobre una estimación de 2759 kcal
- **THEN** el objetivo es 2400 kcal, método manual, y la estimación de 2759 kcal sigue visible
