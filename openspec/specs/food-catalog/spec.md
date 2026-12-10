# food-catalog Specification

## Purpose

Ofrece un catálogo local de alimentos comunes, organizado por categorías, para elegir preferencias y aplicar restricciones sin conexión.

## Requirements

### Requirement: Categorías iniciales
El catálogo SHALL agrupar alimentos en: cereales y granos, patatas y tubérculos, legumbres, carne y aves, pescado y marisco, huevos, lácteos, proteínas vegetales, verduras, fruta, frutos secos y semillas, aceites y grasas, salsas y condimentos.

#### Scenario: Ver categoría
- **WHEN** el usuario abre la categoría "Legumbres"
- **THEN** ve solo alimentos de esa categoría, cada uno con su imagen y nombre

### Requirement: Datos de cada alimento
Cada alimento SHALL tener identificador estable, nombre en español, categoría, rol culinario primario, alérgenos de la lista del anexo II del Reglamento (UE) 1169/2011 que contiene y su origen (vegetal, lácteo, huevo, pescado/marisco, carne). En esta fase MUST NOT incluir valores nutricionales.

#### Scenario: Alérgenos de un alimento
- **WHEN** se consulta "Pan de trigo"
- **THEN** figura el alérgeno "cereales con gluten"

### Requirement: Búsqueda
El sistema SHALL buscar alimentos por nombre sin distinguir mayúsculas ni tildes.

#### Scenario: Búsqueda sin tilde
- **WHEN** el usuario busca "platano"
- **THEN** aparece "Plátano"
