## ADDED Requirements

### Requirement: Procedencia de medidas importadas
Las medidas importadas desde un conector SHALL guardarse como medidas nuevas, con su procedencia (conector, trabajo de importación, clave externa), convivir con las manuales sin sustituirlas y anularse, nunca borrarse, al revocar el conector si el usuario lo elige. Solo SHALL exportarse por decisión explícita del usuario (exportación de medidas o copia completa).

#### Scenario: Medida importada y manual el mismo día
- **GIVEN** un peso manual el 5 de marzo
- **WHEN** el usuario elige importar también ese día desde Apple Health
- **THEN** existen ambas medidas, la importada con su procedencia, y la serie usa el último valor del día
