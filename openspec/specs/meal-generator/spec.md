# meal-generator Specification

## Purpose

Generador automático de comidas por optimización matemática (MILP): cantidades calculadas por el solver a partir de objetivos y alimentos permitidos, valores del motor de cálculo, exclusiones estrictas nunca relajables, alternativas distintas y explicación de los casos imposibles.

## Requirements

### Requirement: Generación por optimización matemática
El sistema SHALL generar composiciones de comida resolviendo un modelo de optimización lineal entera mixta en el que las cantidades de ingrediente (g) son variables, y MUST NOT usar un LLM ni valores nutricionales generados por IA. Todos los valores nutricionales mostrados SHALL proceder del motor de cálculo de la Fase 3 aplicado a la solución.

#### Scenario: Objetivo factible
- **GIVEN** objetivos por ración de 600 kcal, 40 g de proteína, 70 g de HC y 18 g de grasa y candidatos de arroz, pollo, brócoli y aceite de oliva
- **WHEN** se genera en modo equilibrado
- **THEN** el estado es `optimal` o `feasible` y cada solución trae cantidades en g, nutrientes calculados por el motor y desviación de cada objetivo en g, kcal y %

#### Scenario: Valores del motor
- **GIVEN** una solución devuelta por el solver
- **WHEN** se recalcula con `calculate_meal` y la diferencia con el modelo supera la tolerancia numérica
- **THEN** el estado es `unreliable` y la solución no se presenta como válida

### Requirement: Niveles de cada restricción
Cada objetivo y restricción de la petición SHALL tener nivel `hard` (obligatorio), `preferred` o `optional`. Los obligatorios MUST cumplirse dentro del margen (±5 % por defecto, editable 0–50 %); los preferidos y opcionales SHALL penalizarse en el objetivo con su peso (los opcionales con peso reducido).

#### Scenario: Obligatorio dentro de margen
- **GIVEN** proteína obligatoria de 40 g con margen ±5 %
- **WHEN** hay solución
- **THEN** la proteína calculada por el motor está entre 38 g y 42 g

### Requirement: Exclusiones estrictas nunca relajables
Los alimentos no permitidos por las exclusiones estrictas y alergias de la Fase 5 SHALL quedar fuera del modelo antes de resolverlo, y el sistema MUST NOT relajarlos para encontrar solución. Un ingrediente bloqueado que viole una exclusión SHALL producir estado `infeasible` con el motivo.

#### Scenario: Alergia
- **GIVEN** alergia al cacahuete y un candidato con cacahuete que haría el objetivo alcanzable
- **WHEN** se genera
- **THEN** ninguna solución contiene ese alimento, y si no hay otra forma el estado es `infeasible` sin usarlo

#### Scenario: Bloqueado excluido
- **GIVEN** un ingrediente bloqueado que el usuario ha excluido
- **WHEN** se genera
- **THEN** el estado es `infeasible` con un conflicto que nombra el ingrediente y la exclusión

### Requirement: Entradas del generador
La petición SHALL admitir: objetivos de energía, proteína, HC, grasa, fibra, verdura y fruta; candidatos disponibles; preferidos; excluidos para esta generación; bloqueados con cantidad; mínimo y máximo por ingrediente (g); máximo de ingredientes; tiempo de preparación máximo (min); preferencia de presupuesto; formato del plato; estructura por roles culinarios; modo y pesos.

#### Scenario: Límites de porción
- **GIVEN** máximo de 150 g de arroz y mínimo de 50 g de brócoli
- **WHEN** una solución usa arroz y brócoli
- **THEN** el arroz es ≤ 150 g y el brócoli ≥ 50 g

#### Scenario: Bloqueado
- **GIVEN** 120 g de pollo bloqueados
- **WHEN** se genera
- **THEN** todas las soluciones contienen exactamente 120 g de pollo

### Requirement: Estados de resultado y explicación
El resultado SHALL tener estado `optimal`, `feasible` (factible sin optimalidad probada), `infeasible` o `unreliable`. Con `infeasible` SHALL listar las restricciones en conflicto y la magnitud de la holgura necesaria. Nunca se devuelve una comida incorrecta sin indicarlo.

#### Scenario: Demasiada proteína para la energía
- **GIVEN** 300 kcal obligatorias, 60 g de proteína obligatorios y mínimos de porción que aportan grasa
- **WHEN** se genera
- **THEN** el estado es `infeasible` y el conflicto nombra energía y proteína con la cantidad que falta o sobra

#### Scenario: Mínimo mayor que máximo
- **GIVEN** un ingrediente con mínimo 200 g y máximo 100 g
- **WHEN** se genera
- **THEN** el estado es `infeasible` sin llamar al solver y el conflicto nombra ese ingrediente

#### Scenario: Sin candidatos suficientes
- **GIVEN** una estructura que exige verdura y ningún candidato permitido de verdura
- **WHEN** se genera
- **THEN** el estado es `infeasible` con el motivo «sin candidatos para verdura»

#### Scenario: Nutriente ausente
- **GIVEN** fibra obligatoria y un candidato sin dato de fibra
- **WHEN** se genera
- **THEN** ese candidato no se usa y aparece en la lista de descartados con el motivo; si es un bloqueado, el estado es `unreliable`

### Requirement: Varias alternativas distintas
Cuando sea factible, el sistema SHALL devolver hasta 5 soluciones cuyas combinaciones de ingredientes difieran en al menos `d` ingredientes no bloqueados (1 por defecto). Si hay menos, SHALL indicar cuántas encontró. Cada solución SHALL mostrar nutrientes, desviaciones, esfuerzo de preparación y coste si hay datos.

#### Scenario: Cinco alternativas
- **GIVEN** 12 candidatos permitidos repartidos en 4 roles y objetivos alcanzables
- **WHEN** se generan alternativas
- **THEN** se devuelven 5 soluciones y no hay dos con el mismo conjunto de ingredientes

#### Scenario: Coste sin dato
- **GIVEN** candidatos sin precio introducido
- **WHEN** se genera
- **THEN** el coste de la solución figura como «sin dato» y no como 0

### Requirement: Modos de generación con pesos configurables
El sistema SHALL ofrecer los modos equilibrado, alta proteína, alta fibra, presupuesto, mínimo de ingredientes, usar despensa y personalizado. Cada modo SHALL definir pesos distintos (criterio de FOOD OS, no recomendación científica) y el modo personalizado SHALL permitir al usuario fijar cada peso. Los pesos por defecto MUST NOT ser todos iguales.

#### Scenario: Usar despensa
- **GIVEN** dos fuentes de HC equivalentes, una en la despensa
- **WHEN** se genera en modo usar despensa
- **THEN** la primera solución usa la de la despensa

#### Scenario: Cambio de preferencias
- **GIVEN** un alimento que pasa de Neutral a No me gusta
- **WHEN** se vuelve a generar con los mismos objetivos
- **THEN** su puntuación de preferencia empeora y deja de aparecer en la primera solución si hay alternativa equivalente

### Requirement: Estructuras modulares
El generador SHALL construir combinaciones modulares por rol culinario (p. ej., HC + proteína + verdura + grasa añadida; legumbre + verdura + huevo) y MUST NOT generar recetas elaboradas ni pasos de cocinado.

#### Scenario: Estructura pedida
- **GIVEN** la estructura HC + proteína + verdura + grasa añadida
- **WHEN** hay solución
- **THEN** contiene al menos un ingrediente de cada uno de esos roles

### Requirement: Objetivos desde el plan
El generador SHALL permitir cargar los objetivos por comida del reparto diario (redondeados a unidades enteras de kcal y g) y editarlos después. El constructor SHALL redondear igual al cargar del plan.

#### Scenario: Cargar la comida principal
- **GIVEN** un día de 2901 kcal repartido a partes iguales entre 3 comidas
- **WHEN** el usuario elige «Comida principal» en «Cargar de tu plan»
- **THEN** el objetivo de energía es 967 kcal, editable

### Requirement: Conjunto propuesto desde el catálogo
Si el usuario no elige ingredientes, el conjunto que propone FOOD OS SHALL incluir los registros con datos cuyo concepto del catálogo vinculado es preferido, está en la despensa o se suele tener, además de los registros marcados directamente.

#### Scenario: Usuario recién configurado
- **GIVEN** «Arroz blanco», «Pechuga de pollo» y «Brócoli» marcados como favoritos en el onboarding y vinculados a registros USDA por el mapeo curado
- **WHEN** se genera sin elegir ingredientes con objetivos de energía, proteína, HC y grasa
- **THEN** hay soluciones con esos registros y el estado no es «Imposible»
