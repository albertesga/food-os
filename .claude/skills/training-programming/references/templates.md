# Esquema de plan y plantillas

## JSON de plan

```json
{
  "plan_id": "uuid",
  "goal": "hypertrophy | strength | general_health | endurance",
  "experience": "beginner | intermediate | advanced",
  "weeks": 6,
  "days_per_week": 3,
  "progression_rule": { "type": "double_progression", "load_increment_pct": [2, 5] },
  "deload_rule": { "trigger": "performance_drop_2_sessions | every_n_weeks", "n_weeks": 6, "sets_factor": 0.5, "load_factor": 1.0 },
  "sessions": [
    {
      "day": "A",
      "exercises": [
        { "exercise_id": "barbell-back-squat", "sets": 3, "reps_min": 8, "reps_max": 10, "rir_target": 2, "rest_s": 150 }
      ]
    }
  ]
}
```

Validaciones: `exercise_id` existe en el catálogo; `reps_min ≤ reps_max`; `rir_target` 0–5; series semanales por grupo ≤ 20 salvo override justificado.

## Divisiones por días

| Días | División sugerida |
|---|---|
| 2 | Full body A/B |
| 3 | Full body A/B/A alternando |
| 4 | Torso / Pierna ×2 |
| 5 | Torso / Pierna / Push / Pull / Pierna |
| 6 | Push / Pull / Legs ×2 |

## Doble progresión (pseudocódigo)

```
si todas las series alcanzaron reps_max con RIR ≥ rir_target:
    carga += max(incremento_mínimo_disponible, carga × 0.02)
    reps objetivo = reps_min
si no:
    mantener carga; intentar +1 rep la próxima sesión
si rendimiento cae 2 sesiones consecutivas:
    aplicar deload_rule
```
