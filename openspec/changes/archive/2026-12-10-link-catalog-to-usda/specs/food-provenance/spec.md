## MODIFIED Requirements

### Requirement: Sin fusión por nombre
El sistema MUST NOT fusionar ni vincular automáticamente registros por similitud de nombre. Un vínculo a un concepto de catálogo SHALL crearse solo por acción del usuario o por un mapeo curado que cite el ID de fuente. El mapeo curado SHALL aplicarse al terminar cada importación a lo importado en ella, y por acción explícita del usuario, solo a registros sin vínculo: MUST NOT cambiar ni rehacer un vínculo que el usuario haya fijado o quitado.

#### Scenario: Nombres parecidos
- **WHEN** se importa "Rice, white, glutinous, unenriched, uncooked" (FDC 168883), que no está en el mapeo curado, y existe el concepto "Arroz blanco"
- **THEN** el registro se importa sin vínculo y el usuario puede vincularlo manualmente

#### Scenario: Mapeo curado por FDC ID
- **WHEN** se importa el registro FDC 2646170 «Chicken, breast, boneless, skinless, raw» de USDA Foundation
- **THEN** queda vinculado al concepto «Pechuga de pollo» porque el mapeo curado cita ese FDC ID

#### Scenario: Vínculo quitado por el usuario
- **GIVEN** el usuario quitó el vínculo de FDC 2646170
- **WHEN** se vuelve a abrir la app
- **THEN** el registro sigue sin vínculo
