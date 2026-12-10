# custom-foods Specification

## Purpose

Permitir al usuario crear y corregir sus propios alimentos, con datos de etiqueta y raciones, sin perder nunca el registro de origen.

## Requirements

### Requirement: Crear alimento personalizado
El usuario SHALL poder crear un alimento con nombre, estado de preparación, base (100 g o 100 ml), marca y código de barras opcionales, categoría, rol culinario y los nutrientes que conozca; los que no introduzca quedan sin dato.

#### Scenario: Datos de etiqueta parciales
- **WHEN** el usuario crea un alimento con energía, proteína, grasa y carbohidratos
- **THEN** se guarda con fuente "usuario", verificación "introducido por el usuario" y el resto de nutrientes sin dato

### Requirement: Datos de etiqueta por ración
El usuario SHALL poder introducir la etiqueta por ración (p. ej., por 30 g) y el sistema SHALL convertirla a 100 g/100 ml de forma determinista, guardando la ración como porción.

#### Scenario: Etiqueta por 30 g
- **WHEN** el usuario introduce 6 g de proteína por ración de 30 g
- **THEN** se guardan 20 g de proteína por 100 g y la porción "1 ración = 30 g"

### Requirement: Sal y sodio
Si el usuario introduce solo sodio o solo sal, el otro valor SHALL calcularse con sal = sodio × 2,5 (Reglamento (UE) 1169/2011, anexo I) y marcarse como calculado.

#### Scenario: Solo sal
- **WHEN** el usuario introduce 1 g de sal
- **THEN** se guarda sodio 0,4 g marcado como calculado

### Requirement: Duplicar y corregir
El usuario SHALL poder duplicar cualquier alimento como punto de partida de uno personalizado, y corregir un registro creando una versión nueva que referencia al original; el original MUST conservarse sin cambios.

#### Scenario: Corregir un registro importado
- **WHEN** el usuario corrige la proteína de un alimento de USDA
- **THEN** se crea un alimento personalizado con la corrección, vinculado al original, y el original de USDA no cambia

### Requirement: Favoritos
El usuario SHALL poder marcar y desmarcar alimentos como favoritos y filtrar por favoritos.

#### Scenario: Marcar favorito
- **WHEN** el usuario marca un alimento como favorito
- **THEN** aparece al filtrar por favoritos, también tras reiniciar la app
