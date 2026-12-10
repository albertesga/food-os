---
name: exercise-library
description: "Catálogo y modelo de datos de ejercicios de FOOD OS. Úsala al crear, importar, validar o consultar ejercicios; al definir su esquema (id, nombres, patrón de movimiento, músculos principales/secundarios, equipamiento, mecánica, lateralidad, nivel, técnica, contraindicaciones); al mapear músculos o sustituir un ejercicio por otro equivalente; o al importar datos de fuentes externas como wger respetando su licencia."
when_to_use: "Ejemplos: 'añade el press banca al catálogo', 'qué ejercicio sustituye a la sentadilla sin barra', 'diseña la tabla exercises', 'importa ejercicios de wger', 'qué músculos trabaja el remo'."
---

# Exercise library

Define y mantiene el catálogo de ejercicios. Esquema completo en `references/schema.md`; taxonomía controlada (patrones, músculos, equipamiento) en `references/taxonomy.md`; fuentes y licencias en `references/sources.md`.

## Flujo de trabajo

1. **Buscar antes de crear**: comprueba si el ejercicio ya existe (por `id` o alias). No dupliques variantes: una variante es otro registro con `variant_of`.
2. **Rellenar el esquema**: todos los campos obligatorios de `schema.md`. Usa solo valores de `taxonomy.md`.
3. **Músculos**: `primary_muscles` = motores principales; `secondary_muscles` = sinergistas relevantes. Ante duda, menos es más; no listes estabilizadores triviales.
4. **Técnica**: 3–6 indicaciones observables y breves; errores comunes; nada de promesas de resultados.
5. **Procedencia**: `source` y `license` siempre informados. Si viene de un dataset externo, conserva la atribución que exija su licencia.
6. **Validar**: id único y en kebab-case inglés, enumeraciones válidas, al menos un músculo primario.

## Sustitución de ejercicios

Equivalente si comparte **familia de patrón** (`taxonomy.md`: p. ej. squat y lunge son `knee_dominant`) y al menos un `primary_muscle`, y el usuario tiene el `equipment` necesario. Ordena candidatos por: mismo patrón > misma familia > mismos músculos primarios > misma mecánica > nivel igual o inferior. Solo propón ejercicios que existan en el catálogo; si el catálogo no tiene ninguno, dilo y propone crear el registro (no lo des por existente). Explica qué cambia (p. ej. menor carga axial).

## Reglas

- IDs estables: nunca renombrar un `id` publicado; si hace falta, añadir alias.
- Nombres visibles en español e inglés (`name_es`, `name_en`).
- No dar consejos médicos ni de rehabilitación en `contraindications`; solo avisos genéricos ("consulta a un profesional si tienes dolor de hombro").
- Imágenes/vídeos: solo con licencia compatible y atribución; nunca enlazar contenido con copyright sin permiso.

## Antialucinaciones

- No inventes ejercicios con nombres de marca ni atribuyas un ejercicio a un autor sin fuente.
- Si no sabes con seguridad qué músculos activa un ejercicio, marca `needs_review: true` en vez de adivinar.
- Las licencias de datasets externos se comprueban en su repositorio en el momento de importar (pueden variar por entrada, como en wger).

## Ejemplo

```json
{
  "id": "barbell-back-squat",
  "name_es": "Sentadilla trasera con barra",
  "name_en": "Barbell back squat",
  "movement_pattern": "squat",
  "mechanics": "compound",
  "laterality": "bilateral",
  "primary_muscles": ["quadriceps", "gluteus_maximus"],
  "secondary_muscles": ["adductors", "erector_spinae"],
  "equipment": ["barbell", "squat_rack"],
  "level": "intermediate",
  "load_type": "external",
  "cues_es": ["Pies a la anchura de hombros", "Rodillas en la línea de los pies", "Tronco firme, respira y bloquea antes de bajar", "Baja hasta donde mantengas la espalda neutra"],
  "common_errors_es": ["Talones que se levantan", "Rodillas que colapsan hacia dentro"],
  "contraindications_es": ["Consulta a un profesional si tienes dolor lumbar o de rodilla"],
  "variant_of": null,
  "aliases": ["back squat", "sentadilla"],
  "source": "food-os",
  "license": "propietaria FOOD OS",
  "needs_review": false
}
```

## Compatibilidad

`training-programming` referencia ejercicios por `id` y usa `movement_pattern`/`primary_muscles` para contar volumen por grupo muscular. `performance-analytics` agrega por `id` y por músculo. Persistencia e IPC: `tauri-desktop-engineering`.
