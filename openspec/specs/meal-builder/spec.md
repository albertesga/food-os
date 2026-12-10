# meal-builder Specification

## Purpose

Constructor interactivo de platos: biblioteca de alimentos, plato con ingredientes y cantidades bloqueables, formatos de presentación y panel nutricional en tiempo real calculado por el motor.

## Requirements

### Requirement: Constructor de platos en tres zonas
La app SHALL ofrecer una pantalla de constructor con biblioteca de alimentos (izquierda), plato (centro) y panel nutricional (derecha). La biblioteca MUST permitir buscar, filtrar por categoría, estado de preparación y fuente, y mostrar favoritos y alimentos recientes.

#### Scenario: Buscar y añadir un alimento
- **GIVEN** la base contiene el registro USDA 168878 (arroz blanco cocido)
- **WHEN** el usuario busca «arroz» y pulsa «+» en ese registro
- **THEN** el arroz aparece en el plato con su ración por defecto y el panel muestra su energía calculada por el motor

#### Scenario: Recientes
- **GIVEN** una comida guardada que contiene pollo y brócoli
- **WHEN** el usuario abre la pestaña «Recientes»
- **THEN** ve pollo y brócoli, el más reciente primero, sin duplicados

### Requirement: Añadir por arrastre y añadido rápido
El usuario SHALL poder añadir ingredientes por búsqueda, categoría, favoritos, recientes, arrastrando un alimento al plato y con un botón de añadido rápido. La ración por defecto MUST ser la primera ración del registro o, si no tiene, 100 g.

#### Scenario: Arrastrar al plato
- **WHEN** el usuario arrastra un alimento de la biblioteca y lo suelta sobre el plato
- **THEN** se añade como ingrediente con la ración por defecto

### Requirement: Datos de cada ingrediente
Cada ingrediente SHALL mostrar cantidad en g (peso comestible tal como se pesó), unidad o ración usada, estado de preparación del registro y en que se pesó, rol culinario editable y detalle nutricional del motor (energía, proteína, HC, grasa, fibra y procedencia del registro).

#### Scenario: Ingrediente sin rol
- **GIVEN** un registro importado sin rol culinario ni concepto vinculado
- **WHEN** se añade al plato
- **THEN** aparece como «sin clasificar» y el usuario puede asignarle un rol

### Requirement: Controles de cantidad y recálculo inmediato
Cada ingrediente SHALL tener campo numérico, slider, botones de ración rápida y selector de unidad (g o raciones del registro). Todo cambio MUST recalcular vía el motor (sin cálculo nutricional en la UI) los totales, % de macros, composición por grupo, ilustración y desviaciones.

#### Scenario: Cambiar gramos
- **GIVEN** un plato con pollo asado (USDA 171477) a 150 g
- **WHEN** el usuario cambia la cantidad a 200 g
- **THEN** la proteína del plato aumenta en la cantidad que devuelve el motor para 50 g adicionales y el % de macros y la composición se actualizan

#### Scenario: Cantidad no calculable
- **WHEN** un ingrediente con registro crudo se marca como pesado cocinado y no hay rendimiento
- **THEN** ese ingrediente muestra el error del motor y el panel conserva el último resultado válido

### Requirement: Ingredientes bloqueados
El usuario SHALL poder bloquear un ingrediente y su cantidad. Un ingrediente bloqueado MUST NOT poder cambiar de cantidad ni quitarse hasta desbloquearlo, y el estado bloqueado MUST guardarse con la comida. El dominio MUST exponer la lista de ingredientes ajustables excluyendo los bloqueados.

#### Scenario: Bloquear pollo
- **GIVEN** pollo 150 g, tomate 100 g y arroz cocido 160 g
- **WHEN** el usuario bloquea el pollo
- **THEN** sus controles de cantidad quedan deshabilitados y los ingredientes ajustables son tomate y arroz

### Requirement: Formatos de plato
El constructor SHALL admitir los formatos ensalada, bowl, plato convencional, bowl caliente, plato frío, wrap, sándwich, batido y composición libre. Cambiar de formato MUST cambiar solo la presentación, no los ingredientes ni el cálculo.

#### Scenario: Cambiar de bowl a wrap
- **WHEN** el usuario cambia el formato de bowl a wrap
- **THEN** la ilustración cambia y los totales nutricionales son idénticos

### Requirement: Dos visualizaciones separadas
El panel SHALL mostrar por separado (A) la distribución de macros como % de la energía de proteína + HC + grasa, con g y kcal, y (B) la composición por grupo (base de HC, verduras, proteicos, fruta, grasas añadidas, legumbres y mixtos, condimentos/otros, sin clasificar) en g y % de peso comestible. Cada visualización MUST explicar su medida y denominador; la composición MUST usar un único rol primario por ingrediente (o reparto que suma 100 %) para no contar dos veces el mismo peso.

#### Scenario: Comida de referencia
- **GIVEN** arroz crudo 75 g, pollo 150 g, brócoli hervido 200 g y aceite 10 g
- **THEN** la composición muestra un denominador de 435 g de peso comestible y verdura 200 g, y la distribución de macros muestra 673,9 kcal de energía de los macros

### Requirement: Funciona sin IA ni red
El constructor SHALL funcionar sin ninguna API de IA ni conexión de red, con valores de la base de composición local.

#### Scenario: Sin conexión
- **WHEN** el equipo no tiene red
- **THEN** buscar, añadir, calcular y guardar funcionan igual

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

### Requirement: Recibir soluciones del generador
El constructor SHALL poder cargar cualquier solución del generador como borrador editable (ingredientes, cantidades en g, roles, bloqueos, formato y objetivos) para editarla y guardarla como comida con el flujo normal de versiones.

#### Scenario: Enviar al constructor
- **GIVEN** una solución generada con 4 ingredientes
- **WHEN** el usuario pulsa «Enviar al constructor»
- **THEN** el constructor muestra esos 4 ingredientes con sus cantidades y objetivos y el motor recalcula el plato

### Requirement: Catálogo en la biblioteca
La pestaña «Favoritos» de la biblioteca SHALL incluir los registros marcados como favoritos y los vinculados a un concepto del catálogo marcado como favorito. Cada registro vinculado SHALL mostrar el nombre del concepto (en español) y, debajo, el nombre de la fuente.

#### Scenario: Favorito elegido en el onboarding
- **GIVEN** «Pechuga de pollo» marcado como favorito en el onboarding y FDC 2646170 vinculado a él
- **WHEN** el usuario abre «Favoritos» en el constructor
- **THEN** aparece «Pechuga de pollo» con «Chicken, breast, boneless, skinless, raw» debajo
