## MODIFIED Requirements

### Requirement: Niveles de preferencia
El sistema SHALL permitir valorar cada alimento como Favorito, Preferido, Neutral, No me gusta o Excluido. Sin valoración equivale a Neutral. Excluido MUST registrarse como exclusión estricta de tipo personal, no como preferencia blanda.

#### Scenario: Valorar un alimento
- **WHEN** el usuario marca "Salmón" como Favorito
- **THEN** la valoración persiste tras reiniciar

#### Scenario: Valoraciones de la Fase 1 conservadas
- **GIVEN** una base de la Fase 1 con "Salmón" = encanta y "Hígado" excluido
- **WHEN** se aplica la migración 0005
- **THEN** "Salmón" aparece como Favorito y "Hígado" como exclusión personal estricta

## ADDED Requirements

### Requirement: Preferencias por ámbito
El sistema SHALL permitir preferencias blandas a nivel de alimento, alimento + estilo de preparación, categoría, grupo de la fuente, marca y estilo de preparación. La preferencia efectiva de un alimento MUST ser la del ámbito más específico (alimento+estilo, alimento, concepto vinculado, marca, grupo, categoría, estilo) y el sistema MUST indicar qué regla la decidió.

#### Scenario: Pollo sí, pollo frito no
- **GIVEN** pollo = Preferido y pollo + frito = No me gusta
- **WHEN** se evalúan el registro de pollo asado y el de pollo frito
- **THEN** el asado es Preferido y el frito es No me gusta, cada uno con su regla

#### Scenario: Categoría frente a alimento
- **GIVEN** categoría Pescado y marisco = No me gusta y "Salmón" = Favorito
- **THEN** "Salmón" es Favorito y "Merluza" es No me gusta

### Requirement: Favorito unificado
La estrella de favorito de la base de alimentos SHALL ser la misma preferencia Favorito. La migración MUST convertir los favoritos de la Fase 2 en Favorito solo donde no haya una valoración explícita.

#### Scenario: Favorito con valoración previa
- **GIVEN** un alimento con estrella y valoración No me gusta
- **WHEN** se aplica la migración 0005
- **THEN** la valoración sigue siendo No me gusta
