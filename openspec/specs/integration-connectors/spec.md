# integration-connectors Specification

## Purpose

Arquitectura de conectores opcionales por fichero: catálogo con fuente, autenticación, permisos, campos, procedencia y errores; desactivados por defecto, con consentimiento explícito y revocable.

## Requirements

### Requirement: Definición de conectores
Cada conector SHALL declarar: fuente, autenticación, permisos, campos que importa, campos que nunca importa, destino de los datos, última actualización, último error y etiqueta de procedencia. El usuario SHALL poder ver esta ficha antes de activarlo.

#### Scenario: Ficha del conector
- **WHEN** el usuario abre el conector de Apple Health
- **THEN** ve que lee un fichero que elige él, sin autenticación ni red, y qué campos importa y cuáles no

### Requirement: Desactivados por defecto y consentimiento explícito
Todos los conectores SHALL estar desactivados por defecto. Activar uno SHALL requerir el consentimiento explícito del usuario a los campos y la finalidad mostrados, que se guarda con fecha (solo se añade) y se puede revocar. Un conector desactivado MUST NOT importar.

#### Scenario: Importar sin activar
- **GIVEN** el conector de BODY OS desactivado
- **WHEN** se intenta importar un fichero de BODY OS
- **THEN** se rechaza y no se lee el fichero

#### Scenario: Revocar
- **GIVEN** un conector activado con datos importados
- **WHEN** el usuario revoca el consentimiento y elige anular lo importado
- **THEN** el conector queda desactivado, se añade la revocación al historial y sus datos importados quedan anulados, no borrados

### Requirement: Núcleo independiente de servicios externos
Las funciones de nutrición (alimentos, comidas, plan, registro, panel, informes, exportación) MUST funcionar sin red y sin ningún conector activado. Esta fase MUST NOT incluir llamadas de red; los conectores solo leen ficheros elegidos por el usuario.

#### Scenario: Sin red y sin conectores
- **GIVEN** el equipo sin red y ningún conector activado
- **WHEN** el usuario registra comidas y genera un informe
- **THEN** todo funciona con normalidad

### Requirement: Errores aislados
Un error de un conector (fichero ilegible, formato no reconocido) SHALL registrarse en el estado del conector y en su trabajo de importación sin modificar ningún dato existente ni incluir valores de salud en el mensaje.

#### Scenario: Fichero corrupto
- **WHEN** se importa un ZIP de Apple Health dañado
- **THEN** la importación falla con un mensaje, el último error del conector se actualiza y los datos locales no cambian
