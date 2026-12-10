# user-profile Specification

## Purpose

Guarda el perfil personal del usuario (identidad, antropometría, actividad, unidades y objetivos) que alimenta la configuración nutricional de FOOD OS.

## Requirements

### Requirement: Datos del perfil
El sistema SHALL guardar nombre o apodo, edad, sexo opcional, altura, peso actual, peso objetivo opcional, cintura opcional, nivel de actividad física, ocupación o actividad diaria, días de entrenamiento por semana y objetivo de gestión de peso (perder, mantener, ganar).

#### Scenario: Guardar perfil mínimo
- **WHEN** el usuario introduce apodo "Tito", edad 35, altura 178 cm, peso 82 kg, actividad "moderada" y objetivo "mantener"
- **THEN** el perfil se guarda y al volver a abrir la app muestra esos mismos valores

#### Scenario: Campos opcionales vacíos
- **WHEN** el usuario deja vacíos sexo, peso objetivo y cintura
- **THEN** el perfil se guarda sin error y esos campos quedan sin valor

### Requirement: Validación de rangos
El sistema MUST rechazar edad fuera de 18–100 años, altura fuera de 120–230 cm, peso o peso objetivo fuera de 30–300 kg, cintura fuera de 40–200 cm y días de entrenamiento fuera de 0–7, indicando el campo erróneo.

#### Scenario: Edad de menor
- **WHEN** el usuario introduce edad 16
- **THEN** el sistema no guarda el perfil y muestra que FOOD OS está pensado para adultos y que consulte a un profesional sanitario

### Requirement: Unidades
El sistema SHALL permitir introducir y ver masa en kg o lb y longitud en cm o in, y MUST almacenar siempre kg y cm sin redondear.

#### Scenario: Peso en libras
- **WHEN** el usuario con unidad "lb" introduce 180 lb
- **THEN** se almacena 81,646627 kg (180 × 0,45359237) y se muestra de nuevo como 180 lb

### Requirement: Objetivos principal y secundarios
El sistema SHALL permitir elegir exactamente un objetivo principal y cero o más secundarios entre: pérdida de grasa, mantenimiento de peso, ganancia muscular, rendimiento deportivo, salud general, mejor calidad nutricional, más constancia y mejor organización/preparación de comidas. Un objetivo no puede ser principal y secundario a la vez.

#### Scenario: Cambiar el principal
- **WHEN** el usuario tiene "salud general" como secundario y lo marca como principal
- **THEN** deja de ser secundario y el anterior principal pasa a no seleccionado

### Requirement: Perfil separado del historial
Los datos del perfil MUST guardarse separados de cualquier registro histórico de comidas, y editar el perfil MUST NOT modificar registros históricos.

#### Scenario: Editar peso
- **WHEN** el usuario cambia su peso en ajustes
- **THEN** solo cambia el perfil; las versiones anteriores de objetivos diarios siguen intactas
