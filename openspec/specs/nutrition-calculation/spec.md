# nutrition-calculation Specification

## Purpose

Motor determinista que convierte cantidades de alimentos en nutrientes a partir de los registros de composición (valores por 100 g o 100 ml de porción comestible), por ingrediente y por comida, con trazabilidad completa y sin IA.

## Requirements

### Requirement: Cálculo por ingrediente
El motor SHALL calcular, para cada nutriente del registro (energía, proteína, HC, azúcares, grasa, saturada, fibra, sodio y micronutrientes disponibles), `cantidad = valor por 100 g × gramos comestibles / 100`, sin redondear, usando solo los valores guardados del registro.

#### Scenario: Arroz blanco crudo
- **GIVEN** el registro USDA SR Legacy FDC 168877 (arroz blanco grano largo crudo: 365 kcal, 7,13 g proteína, 80,0 g HC totales por 100 g)
- **WHEN** se calculan 75 g comestibles
- **THEN** la energía es 273,75 kcal, la proteína 5,3475 g y los HC totales 60,0 g

#### Scenario: Cambio de cantidad
- **WHEN** la cantidad del mismo ingrediente pasa de 75 g a 150 g
- **THEN** todos los nutrientes se duplican exactamente (energía 547,5 kcal)

### Requirement: Valor ausente distinguible
Un nutriente sin dato en el registro SHALL dar una cantidad con estado `missing` y valor nulo, nunca 0. Un valor de traza o bajo el límite de detección SHALL dar estado `trace`. Los totales MUST sumar solo valores conocidos y listar los ingredientes sin dato (estado `partial`).

#### Scenario: Fibra sin dato en un ingrediente
- **WHEN** una comida tiene dos ingredientes, uno con 2,6 g de fibra calculada y otro sin dato de fibra
- **THEN** el total de fibra es 2,6 g con estado `partial` e indica el ingrediente sin dato

### Requirement: Unidades y raciones
El motor SHALL aceptar cantidades en g, kg y mg; en ml solo si el registro es por 100 ml; y en raciones definidas en el propio registro (nº × peso en gramos de la ración). El peso de una ración SHALL ser el gramaje que la fuente da para esa ración completa, aunque la fuente la defina para una cantidad distinta de 1 (p. ej. «100 milliliter»). Cualquier otra combinación MUST rechazarse con error de validación, sin densidades supuestas.

#### Scenario: Cucharadas de aceite
- **GIVEN** el registro FDC 171413 (aceite de oliva, 884 kcal/100 g) con la ración "tablespoon" de 13,5 g
- **WHEN** se calculan 2 raciones "tablespoon"
- **THEN** se resuelven 27 g y 238,68 kcal

#### Scenario: Ración definida para 100 ml
- **GIVEN** el registro FDC 748608 (aceite de oliva virgen extra) con la ración "100 milliliter" de 90,7 g
- **WHEN** se calcula 1 ración "100 milliliter"
- **THEN** se resuelven 90,7 g

#### Scenario: Kilogramos
- **WHEN** se introducen 0,075 kg de arroz crudo
- **THEN** el resultado es idéntico al de 75 g

#### Scenario: Mililitros sobre base por 100 g
- **WHEN** se introducen ml para un registro con base por 100 g
- **THEN** se rechaza con un error que indica que falta una densidad

### Requirement: Porción comestible y peso escurrido
Si la cantidad se pesó en compra (con desperdicio), el motor SHALL multiplicarla por el % comestible del registro; si el registro no lo tiene MUST rechazarla, sin suponer 100 %. Para conservas con registro escurrido pesadas con líquido, SHALL multiplicar por peso escurrido / peso neto declarados en la etiqueta.

#### Scenario: Peso en compra con % comestible
- **GIVEN** el registro FDC 173944 (plátano crudo, 89 kcal/100 g) y un % comestible de 64 % introducido como dato de prueba
- **WHEN** se calculan 150 g en compra
- **THEN** se resuelven 96 g comestibles y 85,44 kcal

#### Scenario: Garbanzos en conserva
- **GIVEN** el registro FDC 173800 (garbanzos en conserva escurridos: 139 kcal y 246 mg de sodio por 100 g) y una etiqueta con 400 g netos y 240 g escurridos
- **WHEN** se calculan 400 g con líquido
- **THEN** se resuelven 240 g escurridos, 333,6 kcal y 590,4 mg de sodio

### Requirement: Crudo, cocinado, rendimiento y retención
El motor SHALL convertir entre el estado en que se pesó el alimento y el del registro solo con un rendimiento de cocción (masa cocinada / masa cruda, %) de la fuente o medido por el usuario. El rendimiento MUST aplicarse como máximo una vez. Los factores de retención SHALL aplicarse solo al calcular un alimento cocinado a partir de un registro crudo. Sin rendimiento disponible, la conversión MUST rechazarse.

#### Scenario: Arroz pesado cocido con registro crudo
- **GIVEN** el registro crudo FDC 168877 y un rendimiento medido por el usuario de 300 %
- **WHEN** se calculan 150 g de arroz cocido
- **THEN** se resuelven 50 g de crudo y 182,5 kcal, y la traza muestra el rendimiento y su origen

#### Scenario: Registro cocinado pesado cocinado
- **GIVEN** el registro cocinado FDC 168878 (130 kcal/100 g) y un rendimiento de 300 % disponible
- **WHEN** se calculan 150 g cocidos
- **THEN** el resultado es 195 kcal y el rendimiento no se aplica

#### Scenario: Retención solo desde crudo
- **GIVEN** el registro crudo de brócoli FDC 170379 (89,2 mg de vitamina C/100 g), un rendimiento de prueba de 100 % y una retención de prueba de vitamina C de 50 % para hervido
- **WHEN** se calculan 100 g de brócoli hervido
- **THEN** la vitamina C es 44,6 mg; con el registro hervido FDC 169967 (64,9 mg/100 g) la retención no se aplica y el resultado es 64,9 mg

#### Scenario: Sin rendimiento
- **WHEN** se pesa cocido un alimento con registro crudo sin rendimiento disponible
- **THEN** se rechaza con un error que propone usar un registro cocinado o indicar un rendimiento

### Requirement: Cálculo de comida y raciones
El motor SHALL calcular cada ingrediente, el total de la comida por nutriente y el valor por ración, dividiendo el total entre el número de raciones (> 0).

#### Scenario: Comida de cuatro ingredientes en dos raciones
- **GIVEN** arroz crudo 75 g (FDC 168877), pollo asado 150 g (FDC 171477), brócoli hervido 200 g (FDC 169967) y aceite de oliva 10 g (FDC 171413)
- **WHEN** se calcula la comida con 2 raciones
- **THEN** la energía total es 679,65 kcal, por ración 339,825 kcal, y la proteína total 56,6075 g

### Requirement: Determinismo y trazabilidad
Para las mismas entradas el motor MUST devolver exactamente el mismo resultado. Cada ingrediente SHALL incluir el registro usado (ID interno, fuente, ID en la fuente, estado, base), la cantidad introducida, los gramos resueltos y cada paso aplicado con su factor y origen. El motor MUST funcionar sin ningún servicio de IA ni red.

#### Scenario: Repetición
- **WHEN** se calcula dos veces la misma comida
- **THEN** ambos resultados son idénticos
