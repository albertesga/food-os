## ADDED Requirements

### Requirement: El constructor respeta las preferencias
La biblioteca SHALL ocultar por defecto los alimentos con exclusión estricta (opción para verlos deshabilitados con su motivo), ordenar por preferencia y disponibilidad y mostrar insignias de Favorito, en casa, no disponible y No me gusta. Cada ingrediente SHALL ofrecer "Sustituir". Al abrir una comida guardada con un ingrediente hoy excluido, MUST avisar sin modificar la versión guardada.

#### Scenario: Alimento con alergia en la biblioteca
- **GIVEN** alergia a huevo
- **WHEN** el usuario busca "egg"
- **THEN** no aparecen registros con huevo salvo que active "mostrar bloqueados", y entonces aparecen deshabilitados con el motivo

#### Scenario: Comida antigua con exclusión nueva
- **GIVEN** una comida guardada con cacahuetes y una alergia a cacahuetes declarada después
- **WHEN** el usuario la abre
- **THEN** ve el aviso en ese ingrediente y la versión guardada no cambia
