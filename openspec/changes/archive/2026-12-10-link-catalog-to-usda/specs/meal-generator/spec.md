## ADDED Requirements

### Requirement: Conjunto propuesto desde el catálogo
Si el usuario no elige ingredientes, el conjunto que propone FOOD OS SHALL incluir los registros con datos cuyo concepto del catálogo vinculado es preferido, está en la despensa o se suele tener, además de los registros marcados directamente.

#### Scenario: Usuario recién configurado
- **GIVEN** «Arroz blanco», «Pechuga de pollo» y «Brócoli» marcados como favoritos en el onboarding y vinculados a registros USDA por el mapeo curado
- **WHEN** se genera sin elegir ingredientes con objetivos de energía, proteína, HC y grasa
- **THEN** hay soluciones con esos registros y el estado no es «Imposible»
