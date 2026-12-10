## MODIFIED Requirements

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
