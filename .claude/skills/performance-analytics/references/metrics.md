# Definiciones de métricas

| Métrica | Definición | Fuente / estatus |
|---|---|---|
| Tonelaje | Σ (carga_kg × reps) de series de trabajo | Definición estándar |
| Series efectivas por músculo | primario = 1, secundario = 0,5 | Convención FOOD OS |
| e1RM | Epley `w·(1+reps/30)`; Brzycki `w·36/(37−reps)`; reps ≤10 | EPL1985, BRZ1993 |
| sRPE (carga interna) | RPE (CR-10) × minutos | FOS2001 |
| Monotonía | media diaria de carga / DE diaria (semana) | FOS1998 (sin verificar) |
| Media móvil simple 7 d | media de los últimos 7 valores disponibles | Estándar |
| Media móvil exponencial | `T_t = T_{t-1} + α·(x_t − T_{t-1})`, α = 0,1 por defecto | Convención FOOD OS |
| Fitness-fatiga | `rendimiento = p0 + k1·fitness − k2·fatiga`, con decaimientos exponenciales (τ1 ≫ τ2) | BAN1975; constantes orientativas |
| ACWR | carga 7 d / carga 28 d | Descriptor; validez cuestionada (IMP2020) |
| Error típico (TE) | DE de las diferencias entre dos mediciones repetidas / √2 | HOP2000 |
| Cambio mínimo importante (SWC) | 0,2 × DE entre sujetos | HOP2009 |
| Cambio mínimo detectable (MDC95) | 1,96 × √2 × TE | Práctica estándar en fiabilidad |
| Adherencia | sesiones completadas / planificadas | Estándar |

Regla de interpretación: cambio < TE → "sin cambio claro"; cambio > MDC95 → "cambio real probable"; entre ambos → "posible cambio, confirmar".
