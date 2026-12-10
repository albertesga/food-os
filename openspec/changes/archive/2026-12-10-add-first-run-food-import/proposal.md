# Proposal

## Why

Tito (2026-12-10) quiere que la app llegue con alimentos en el primer arranque, sin tener que ir a «Base de alimentos → Importar». Hasta ahora los datasets USDA incluidos solo se importaban con una acción del usuario, y el constructor de platos (Fase 4) se abre vacío.

## What Changes

- En el primer arranque (no existe ningún trabajo de importación en la base local), la app importa en segundo plano los datasets incluidos **USDA Foundation** y **USDA SR Legacy** (dominio público, CC0), uno tras otro, con política «omitir duplicados». Cada uno queda registrado como un trabajo de importación normal, con su informe.
- La licencia CC0 no impone condiciones; el trabajo se registra con licencia aceptada por ser dominio público. La fuente, la licencia y la atribución siguen visibles en «Fuentes».
- La biblioteca del constructor muestra «Importando la base de alimentos USDA…» mientras hay una importación en curso y se actualiza al terminar.
- Si una importación automática falla, no se reintenta sola; el usuario puede importarla a mano como antes.
- FNDDS no se importa automáticamente (platos compuestos de encuesta); sigue disponible a mano.

No es sensible: sin migraciones, capabilities, CSP ni dependencias. 4 tareas.

## Fuera de alcance

- Importar BEDCA u Open Food Facts (no incluidos).
- Actualizar datasets ya importados.
