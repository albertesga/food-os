# Taxonomía controlada

Vocabulario de FOOD OS (criterio del proyecto, inspirado en la clasificación por patrones de movimiento habitual en textos de fuerza como NSCA *Essentials of Strength Training and Conditioning*). Añadir valores solo editando este fichero.

## movement_pattern
`squat`, `hinge`, `lunge`, `horizontal_push`, `vertical_push`, `horizontal_pull`, `vertical_pull`, `carry`, `rotation`, `anti_rotation`, `trunk_flexion`, `isolation_upper`, `isolation_lower`, `locomotion`, `cardio_cyclic`, `jump`, `mobility`

## Músculos (clave → nombre)
| Clave | Español |
|---|---|
| `pectoralis_major` | Pectoral mayor |
| `anterior_deltoid` | Deltoides anterior |
| `lateral_deltoid` | Deltoides lateral |
| `posterior_deltoid` | Deltoides posterior |
| `triceps_brachii` | Tríceps braquial |
| `biceps_brachii` | Bíceps braquial |
| `brachialis` | Braquial |
| `forearm_flexors` | Flexores del antebrazo |
| `latissimus_dorsi` | Dorsal ancho |
| `trapezius` | Trapecio |
| `rhomboids` | Romboides |
| `erector_spinae` | Erectores espinales |
| `rectus_abdominis` | Recto abdominal |
| `obliques` | Oblicuos |
| `gluteus_maximus` | Glúteo mayor |
| `gluteus_medius` | Glúteo medio |
| `quadriceps` | Cuádriceps |
| `hamstrings` | Isquiosurales |
| `adductors` | Aductores |
| `gastrocnemius` | Gastrocnemio |
| `soleus` | Sóleo |
| `hip_flexors` | Flexores de cadera |

## Grupos para contar volumen
| Grupo | Claves |
|---|---|
| `chest` | pectoralis_major |
| `shoulders` | anterior_deltoid, lateral_deltoid, posterior_deltoid |
| `back` | latissimus_dorsi, trapezius, rhomboids |
| `arms` | biceps_brachii, brachialis, triceps_brachii, forearm_flexors |
| `core` | rectus_abdominis, obliques, erector_spinae |
| `glutes` | gluteus_maximus, gluteus_medius |
| `quads` | quadriceps |
| `hamstrings` | hamstrings |
| `adductors_hip` | adductors, hip_flexors |
| `calves` | gastrocnemius, soleus |

Cada clave de músculo pertenece exactamente a un grupo.

## Familias de patrón (para sustituciones)
| Familia | Patrones |
|---|---|
| `knee_dominant` | squat, lunge |
| `hip_dominant` | hinge |
| `push` | horizontal_push, vertical_push |
| `pull` | horizontal_pull, vertical_pull |

## equipment
`bodyweight`, `barbell`, `dumbbell`, `kettlebell`, `cable`, `machine`, `smith_machine`, `squat_rack`, `bench`, `pull_up_bar`, `resistance_band`, `trx`, `medicine_ball`, `cardio_machine` (sin material = `bodyweight`)
