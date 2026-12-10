# macro-energy-distribution Specification

## Purpose

Porcentaje de energía de HC, proteína y grasa con una convención de factores declarada, conservando la energía de la fuente y explicando las diferencias.

## Requirements

### Requirement: Convención declarada
El motor SHALL calcular la energía de cada macro con la convención `eu1169_annex14` (HC 4, proteína 4, grasa 9 kcal/g; fibra 2 y alcohol 7 kcal/g para explicar diferencias) e incluir el identificador de la convención en el resultado.

#### Scenario: Convención en el resultado
- **WHEN** se calcula la distribución de una comida
- **THEN** el resultado indica `eu1169_annex14` y sus factores

### Requirement: Denominador explícito
El % de cada macro SHALL calcularse sobre la suma de la energía de los tres macros y el denominador MUST etiquetarse como energía de proteína + HC + grasa.

#### Scenario: Comida de referencia
- **GIVEN** la comida de referencia (56,6075 g proteína, 74,36 g HC totales, 16,67 g grasa)
- **WHEN** se calcula la distribución
- **THEN** las kcal son 226,43, 297,44 y 150,03, el denominador 673,9 kcal y la proteína el 33,6 % aprox.

### Requirement: Base de los hidratos
El motor SHALL usar por ingrediente HC disponibles, si no los de etiqueta, y si no los totales, informar de la base usada y avisar cuando haya HC totales (incluyen fibra). MUST NOT restar fibra para obtener HC disponibles.

#### Scenario: Registros USDA con HC por diferencia
- **WHEN** todos los ingredientes solo tienen HC totales
- **THEN** la base es `total` y aparece un aviso de que incluye fibra

### Requirement: Energía declarada conservada
El motor SHALL informar la energía declarada (suma de la energía de los registros, con su completitud) y la diferencia con la energía de los macros, y MUST NOT reescalar los % para que coincidan.

#### Scenario: Plátano
- **GIVEN** el registro FDC 173944 (89 kcal, 1,09 g proteína, 22,8 g HC totales, 0,33 g grasa por 100 g)
- **WHEN** se calcula la distribución de 100 g
- **THEN** la energía de los macros es 98,53 kcal, la declarada 89 kcal y la diferencia −9,53 kcal se muestra con la explicación de factores específicos de la fuente y HC totales

### Requirement: Macros incompletos
Si falta el dato de proteína, HC o grasa en algún ingrediente, o la energía declarada está incompleta, el motor MUST NOT calcular los % ni la diferencia con la energía declarada, y SHALL indicarlo; un macro ausente MUST NOT contar como 0.

#### Scenario: Grasa sin dato
- **WHEN** el registro del plátano no tiene dato de grasa
- **THEN** los % de macros y la diferencia de energía quedan sin calcular y se avisa de que faltan datos
