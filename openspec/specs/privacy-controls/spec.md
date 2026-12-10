# privacy-controls Specification

## Purpose

Controles de privacidad: datos solo en local, sin red ni IA externa, información de dónde están los datos, copia completa y borrado total confirmado.

## Requirements

### Requirement: Centro de datos y privacidad
La app SHALL tener una pantalla que muestre que los datos se guardan solo en este equipo (con la ruta de la base de datos), que no hay conexiones de red ni envío a IA o servicios externos, los conectores con su estado y consentimientos, y accesos a la copia completa, a revocar conectores y a borrar todos los datos.

#### Scenario: Ver estado
- **WHEN** el usuario abre «Datos y privacidad»
- **THEN** ve la ruta local de la base de datos y que ningún conector está activado por defecto

### Requirement: Borrar todos los datos
El usuario SHALL poder borrar todos sus datos escribiendo «BORRAR» como confirmación, tras ofrecerle la copia completa. El sistema SHALL borrar la base de datos local (y sus ficheros auxiliares), crear una nueva vacía y volver al onboarding. Se rechaza si hay una importación en curso.

#### Scenario: Confirmación incorrecta
- **WHEN** el usuario escribe «borrar» en minúsculas
- **THEN** no se borra nada

#### Scenario: Borrado
- **WHEN** el usuario confirma con «BORRAR»
- **THEN** la app vuelve al onboarding y no queda ningún registro, medida, comida ni consentimiento

### Requirement: Credenciales y envío externo
El sistema MUST NOT guardar credenciales en la base de datos ni en ficheros de configuración, ni enviar datos personales a ningún servicio o IA externa sin autorización explícita. Los mensajes de error y logs MUST NOT contener valores de salud.

#### Scenario: Error de fila
- **WHEN** una medida importada está fuera de rango
- **THEN** el error cita la fila y el campo, no el valor
