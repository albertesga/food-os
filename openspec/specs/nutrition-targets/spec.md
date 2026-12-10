# nutrition-targets Specification

## Purpose

Define los objetivos nutricionales diarios del usuario, ofrece una estimación de energía documentada y editable, y conserva el historial de versiones.

## Requirements

### Requirement: Objetivos diarios editables
El sistema SHALL permitir fijar energía (kcal), proteína (g), hidratos de carbono (g), grasa (g), fibra (g), verdura (g), fruta (g) y micronutrientes opcionales (nombre, cantidad, unidad). Todos son editables y pueden quedar vacíos salvo energía.

#### Scenario: Objetivo manual
- **WHEN** el usuario escribe 2200 kcal, 140 g proteína, 250 g HC, 70 g grasa
- **THEN** se guardan exactamente esos valores sin modificarlos

### Requirement: Estimación de energía documentada
El sistema SHALL ofrecer una estimación de gasto energético: BMR por Mifflin-St Jeor y TDEE = BMR × PAL según categoría de actividad FAO/OMS/UNU (1,55 · 1,85 · 2,20). La estimación MUST etiquetarse como estimación, explicar el método y las fuentes, y no presentarse como prescripción médica.

#### Scenario: Estimación con sexo
- **WHEN** el perfil es hombre, 30 años, 80 kg, 180 cm, actividad sedentaria/ligera
- **THEN** BMR = 1780 kcal y TDEE estimado = 2759 kcal (1780 × 1,55), con la etiqueta "Estimación"

#### Scenario: Estimación sin sexo
- **WHEN** el perfil no indica sexo
- **THEN** el sistema muestra un rango entre la ecuación femenina y la masculina y no elige uno en silencio

### Requirement: Ajuste por objetivo no agresivo
Si el objetivo de peso es perder, el déficit propuesto SHALL ser 10 % del TDEE por defecto, editable entre 0 % y 25 %, y la energía propuesta MUST NOT quedar por debajo del BMR estimado. Si el objetivo de peso es ganar, el superávit propuesto SHALL ser 5 % por defecto, editable entre 0 % y 10 %. Estos valores por defecto se etiquetan como criterio FOOD OS.

#### Scenario: Déficit limitado por BMR
- **WHEN** el TDEE es 1900 kcal, el BMR 1700 kcal y el usuario elige 25 % de déficit
- **THEN** la energía propuesta es 1700 kcal y se avisa de que se limitó al BMR

### Requirement: Valores de referencia de macros
Al aplicar la estimación, el sistema SHALL proponer proteína 1,6 g/kg si el usuario entrena fuerza ≥2 días/semana (umbral: criterio FOOD OS) o su objetivo principal es ganancia muscular o rendimiento, y 0,83 g/kg en otro caso; grasa 30 % de la energía; HC = energía restante / 4; fibra 25 g. Cada valor muestra su fuente y es editable.

#### Scenario: Propuesta para quien entrena
- **WHEN** el perfil pesa 80 kg, entrena fuerza 3 días/semana y la energía es 2500 kcal
- **THEN** se propone 128 g proteína, 83,3 g grasa (750 kcal) y 309,5 g HC ((2500 − 512 − 750) / 4)

### Requirement: Distribución de energía sin forzar
El sistema SHALL calcular el % de energía de cada macro con 4/4/9 kcal/g y MUST mostrar la diferencia cuando la energía de los macros no coincide con el objetivo calórico, sin reajustar ningún valor.

#### Scenario: Gramos que no cuadran
- **WHEN** el objetivo es 2000 kcal y los macros suman 2300 kcal
- **THEN** se muestran los % sobre 2300 kcal y un aviso "+300 kcal respecto al objetivo"; ningún valor cambia

### Requirement: Historial de objetivos
Guardar objetivos diarios MUST crear una versión nueva con fecha y MUST NOT sobrescribir ni borrar versiones anteriores. La versión vigente es la más reciente.

#### Scenario: Dos guardados
- **WHEN** el usuario guarda 2200 kcal y después 2000 kcal
- **THEN** existen dos versiones y la vigente es 2000 kcal
