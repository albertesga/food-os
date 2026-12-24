# food-search Specification

## Purpose

Encontrar alimentos rápido por texto, clasificación, código de barras, marca o características nutricionales, sin etiquetar alimentos como sanos o no sanos.

## Requirements

### Requirement: Búsqueda por texto
El sistema SHALL buscar por nombre, nombre original de la fuente, alias, marca y nombre del concepto del catálogo vinculado, sin distinguir mayúsculas ni tildes, con coincidencia por prefijo de palabra, y ordenar los resultados por relevancia y prioridad de fuente.

#### Scenario: Alias sin tilde
- **WHEN** el usuario busca "platano" y "banana" es alias de "Plátano"
- **THEN** aparece "Plátano" en ambos casos

#### Scenario: Nombre del catálogo en español
- **GIVEN** FDC 2646170 vinculado al concepto «Pechuga de pollo»
- **WHEN** el usuario busca "pechuga pollo"
- **THEN** aparece el registro FDC 2646170, mostrado con su nombre en español

#### Scenario: Nombre original en inglés
- **GIVEN** FDC 2646170 con nombre original «Chicken, breast, boneless, skinless, raw»
- **WHEN** el usuario busca "chicken breast"
- **THEN** aparece el registro FDC 2646170

### Requirement: Búsqueda por clasificación, código de barras y marca
El sistema SHALL filtrar por categoría, subcategoría, grupo de alimentos, estado de preparación, tipo de registro, fuente y marca, y SHALL encontrar un alimento por código de barras exacto.

#### Scenario: Código de barras
- **WHEN** el usuario introduce un código de barras existente
- **THEN** obtiene el producto o productos con ese código

### Requirement: Filtros de umbral del Reglamento (CE) 1924/2006
El sistema SHALL ofrecer los filtros alto contenido en proteínas (≥ 20 % de la energía de proteínas), alto contenido en fibra (≥ 6 g/100 g o ≥ 3 g/100 kcal), bajo contenido en grasas saturadas (≤ 1,5 g/100 g sólidos o ≤ 0,75 g/100 ml líquidos, y ≤ 10 % de la energía) y bajo contenido en azúcares (≤ 5 g/100 g sólidos o ≤ 2,5 g/100 ml líquidos).

#### Scenario: Alto en proteínas
- **WHEN** el usuario activa "alto contenido en proteínas"
- **THEN** solo aparecen alimentos con proteína × 4 kcal/g ≥ 20 % de su energía declarada

### Requirement: Filtros de rango
El sistema SHALL filtrar por rango de energía en kcal/100 g y por un mínimo de carbohidratos en g/100 g elegido por el usuario.

#### Scenario: Rango de energía
- **WHEN** el usuario filtra entre 50 y 150 kcal/100 g
- **THEN** solo aparecen alimentos con energía declarada en ese rango

### Requirement: Dato ausente en filtros
Un alimento sin el dato necesario para un filtro MUST NOT cumplir ese filtro.

#### Scenario: Sin dato de azúcares
- **WHEN** el usuario activa "bajo contenido en azúcares" y un alimento no tiene dato de azúcares
- **THEN** ese alimento no aparece

### Requirement: Sin juicios de salud
Los filtros SHALL describirse como el umbral que aplican y MUST NOT etiquetar un alimento como "sano", "no sano" o equivalente.

#### Scenario: Etiqueta del filtro
- **WHEN** el usuario ve el filtro de azúcares
- **THEN** se describe como "≤ 5 g azúcares/100 g (sólidos)" y no como "saludable"

### Requirement: Rendimiento
Una búsqueda de texto sobre 500 000 alimentos SHALL responder en menos de 200 ms en un portátil actual, y los resultados SHALL paginarse.

#### Scenario: Base grande
- **WHEN** la base tiene 500 000 alimentos y se busca "yogur"
- **THEN** la primera página llega en menos de 200 ms
