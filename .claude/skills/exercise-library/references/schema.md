# Esquema de ejercicio

| Campo | Tipo | Oblig. | Notas |
|---|---|---|---|
| `id` | string kebab-case (inglés) | Sí | Único, inmutable |
| `name_es`, `name_en` | string | Sí | |
| `movement_pattern` | enum (`taxonomy.md`) | Sí | |
| `mechanics` | `compound` \| `isolation` | Sí | |
| `laterality` | `bilateral` \| `unilateral` \| `alternating` | Sí | |
| `primary_muscles` | enum[] ≥1 | Sí | |
| `secondary_muscles` | enum[] | No | |
| `equipment` | enum[] | Sí | `[]` = sin material → usar `bodyweight` |
| `level` | `beginner` \| `intermediate` \| `advanced` | Sí | Complejidad técnica, no carga |
| `load_type` | `external` \| `bodyweight` \| `assisted` \| `time` \| `distance` | Sí | Determina qué se registra |
| `cues_es` | string[] 3–6 | Sí | |
| `common_errors_es` | string[] | No | |
| `contraindications_es` | string[] | No | Avisos genéricos |
| `variant_of` | id \| null | No | |
| `aliases` | string[] | No | Para búsqueda |
| `media` | {url, license, attribution}[] | No | Solo con licencia compatible |
| `source` | string | Sí | `food-os`, `wger:<id>`, etc. |
| `license` | string | Sí | p. ej. `CC-BY-SA-4.0` |
| `needs_review` | bool | Sí | true si hay datos dudosos |

## SQL orientativo (SQLite)

```sql
CREATE TABLE exercises (
  id TEXT PRIMARY KEY,
  name_es TEXT NOT NULL,
  name_en TEXT NOT NULL,
  movement_pattern TEXT NOT NULL,
  mechanics TEXT NOT NULL CHECK (mechanics IN ('compound','isolation')),
  laterality TEXT NOT NULL CHECK (laterality IN ('bilateral','unilateral','alternating')),
  level TEXT NOT NULL CHECK (level IN ('beginner','intermediate','advanced')),
  load_type TEXT NOT NULL,
  variant_of TEXT REFERENCES exercises(id),
  source TEXT NOT NULL,
  license TEXT NOT NULL,
  needs_review INTEGER NOT NULL DEFAULT 0,
  data_json TEXT NOT NULL            -- cues, errores, aliases, media
);
CREATE TABLE exercise_muscles (
  exercise_id TEXT NOT NULL REFERENCES exercises(id),
  muscle TEXT NOT NULL,
  role TEXT NOT NULL CHECK (role IN ('primary','secondary')),
  PRIMARY KEY (exercise_id, muscle)
);
CREATE TABLE exercise_equipment (
  exercise_id TEXT NOT NULL REFERENCES exercises(id),
  equipment TEXT NOT NULL,
  PRIMARY KEY (exercise_id, equipment)
);
```
