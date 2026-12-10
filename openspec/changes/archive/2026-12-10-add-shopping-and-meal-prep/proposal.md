# Proposal

## Why

La Fase 8 (prompt 8 de Tito, 2026-12-10) pide reducir la fricción entre planificar y preparar: lista de la compra automática desde el plan, despensa, gestión de listas, planificador de batch cooking, información de seguridad alimentaria con procedencia y costes estimados cuando haya precios. Hoy el plan (Fase 7) fija versiones inmutables de comidas con su resultado del motor (Fase 3), y la Fase 5 ya guarda despensa (`pantry_item`) y precio/kg introducido por el usuario (`food_user_attribute.price_per_kg`), pero nada los convierte en compra ni en preparación.

## What Changes

- **Generar lista de la compra** desde un día, una semana, entradas seleccionadas del plan o el plan entero (desde hoy, máx. 12 semanas). Solo entradas planificadas: no omitidas ni completadas. La lista es una **instantánea** guardada con las entradas y versiones de origen; generarla o editarla nunca modifica el plan.
- **Agregación por alimento** respetando los estados de la Fase 3: cada uso se lleva a «peso de compra» con los pasos del motor guardados en la versión (rendimiento de cocción → crudo; % comestible del registro → peso en compra). Si falta un factor, la línea queda en la medida que sí se conoce (p. ej. «cocinado, sin rendimiento») y se avisa: nunca se suman medidas distintas ni se inventan factores.
- **Agrupación** en verduras, fruta, carne y aves, pescado y marisco, lácteos, cereales, legumbres, aceites y grasas, otros (categoría del catálogo → grupo USDA → otros; el usuario puede cambiarla por alimento). Cada línea: alimento, cantidad necesaria, unidad preferida (g/kg o ml/l, o ración del registro si existe), nº de usos planificados y coste estimado si hay precio.
- **Despensa**: la lista descuenta lo disponible en la despensa (cantidad de la Fase 5) y muestra «pendiente de comprar». Estados por línea: disponible, comprada, usada, por comprar. Comprar puede sumar a la despensa y «usar» restar, con historial de movimientos (solo INSERT). La despensa nunca quita alimentos del plan.
- **Gestión**: añadir a mano, cambiar cantidad (se conserva la calculada), marcar, quitar (oculta, recuperable), guardar como favorita y crear lista nueva desde una favorita, actualizar desde el plan (vista previa de diferencias), copiar al portapapeles y exportar a Markdown o CSV con el diálogo de guardado nativo (plugin `dialog` ya instalado).
- **Batch cooking**: a partir de las mismas entradas, agrupa ingredientes que se cocinan (arroz, patata, legumbres, pollo, verduras, salsas…) por alimento y método de cocción, con la cantidad total cocinada y su equivalente en crudo cuando hay rendimiento; tareas agrupadas por método y duración (minutos de preparación del usuario de la Fase 5, «sin dato» si faltan). Registro de preparaciones: fecha, cantidad cocinada, lugar (nevera, congelador, despensa, otro), comidas destino y caducidad si el usuario la conoce. Las preparaciones son histórico: solo se añaden eventos (consumida, descartada).
- **Seguridad alimentaria con procedencia**: tabla incluida en la app con fichas oficiales verificadas (FoodSafety.gov/USDA-FSIS Cold Food Storage Chart, USDA-FSIS «Steps to Keep Food Safe», AESAN *Bacillus cereus* 14/01/2026): fuente, URL, fecha de consulta, condiciones (nevera ≤ 4 °C / 40 °F, congelador ≤ −18 °C / 0 °F), plazos **solo** donde la fuente los da para esa categoría, y notas de manipulación. Si la fuente no da plazo para ese alimento (p. ej. arroz o legumbres cocidas), no se muestra ningún valor universal: solo las reglas generales y la fuente.
- **Costes** con precios del usuario (precio por kg o por litro, con fecha y origen; historial): coste por comida, día y semana del plan y comparación de comidas alternativas (por ración, por 100 kcal y por 10 g de proteína). Siempre etiquetados «estimación» con su origen; parcial si falta algún precio.
- Comandos IPC y pantallas «Compra» y «Preparación».

**Sensible** según la política: añade la migración `0007_shopping_meal_prep` y exportación de datos (la lista no incluye datos de salud: solo alimentos y cantidades). Más de 8 tareas. No añade dependencias, capabilities, permisos ni cambios de CSP (el export usa el plugin `dialog` desde Rust, como la importación de la Fase 2).

## Fuera de alcance

- Fase 9 y siguientes (adherencia, analítica).
- Compra online, precios de supermercados o cualquier acceso a red: la app sigue 100 % offline.
- Formatos de envase / redondeo a paquetes del comercio.
- Conversión volumen↔masa sin densidad publicada.
- Plazos de conservación inventados o genéricos; temporizadores o notificaciones de caducidad.
- Builds o pruebas en Windows/Linux: solo macOS.
