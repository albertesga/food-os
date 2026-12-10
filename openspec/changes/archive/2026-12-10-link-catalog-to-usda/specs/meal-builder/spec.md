## ADDED Requirements

### Requirement: Catálogo en la biblioteca
La pestaña «Favoritos» de la biblioteca SHALL incluir los registros marcados como favoritos y los vinculados a un concepto del catálogo marcado como favorito. Cada registro vinculado SHALL mostrar el nombre del concepto (en español) y, debajo, el nombre de la fuente.

#### Scenario: Favorito elegido en el onboarding
- **GIVEN** «Pechuga de pollo» marcado como favorito en el onboarding y FDC 2646170 vinculado a él
- **WHEN** el usuario abre «Favoritos» en el constructor
- **THEN** aparece «Pechuga de pollo» con «Chicken, breast, boneless, skinless, raw» debajo
