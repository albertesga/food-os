# body-measurements Specification

## Purpose

Medidas corporales opcionales (peso, perímetros) guardadas solo en local, separadas de la nutrición, inmutables con anulación, con tendencia por media móvil de 7 valores y sin atribuir fluctuaciones a la ingesta de un día.

## Requirements

### Requirement: Medidas opcionales separadas
El usuario SHALL poder registrar, de forma opcional, peso (kg, 30–300), cintura (cm, 40–200), cadera, pecho, brazo, muslo, cuello y otra medida con etiqueta (cm, 10–300), con fecha y nota. Las medidas SHALL guardarse solo en local, separadas de los registros de nutrición, ser inmutables y anularse en lugar de borrarse.

#### Scenario: Peso fuera de rango
- **WHEN** se registra un peso de 900 kg
- **THEN** se rechaza con un error de validación

### Requirement: Tendencia de peso sin atribución causal
La gráfica de peso SHALL mostrar los valores medidos y la media móvil simple de 7 valores, y el aviso de que la ingesta de un día no explica directamente una fluctuación concreta de peso. MUST NOT atribuir un cambio de peso a la ingesta de un día concreto.

#### Scenario: Serie con media móvil
- **GIVEN** 7 pesos de 80,0; 80,4; 79,8; 80,2; 80,6; 80,0; 80,4 kg
- **WHEN** se muestra la tendencia
- **THEN** la media móvil del 7.º día es 80,2 kg y aparece el aviso
