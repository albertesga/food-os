# ADR 0003 — Solver del generador de comidas: `good_lp` + `microlp` tras una interfaz propia

- Estado: aceptado (Tito eligió la opción recomendada el 2026-12-10, Fase 6)
- Fecha: 2026-12-10

## Contexto

La Fase 6 genera comidas por optimización matemática (MILP: gramos continuos + selección binaria). Requisitos: offline, empaquetable en macOS sin pasos extra, licencia permisiva y solver reemplazable sin tocar la UI.

Opciones revisadas (2026-12-10):
- **Google OR-Tools 9.12** (Apache 2.0): sin soporte oficial para Rust (C++, Python, Java, .NET) — https://developers.google.com/optimization/install. Exigiría FFI a C++ y binarios grandes.
- **HiGHS** vía `good_lp`/`highs-sys` (MIT): muy robusto, pero compila C++ con CMake en cada build — https://docs.rs/crate/highs-sys.
- **`good_lp` 1.16 + `microlp` 0.9** (MIT / Apache 2.0): Rust puro, admite variables enteras/binarias (branch & bound), sin compilador C ni librerías del sistema — https://docs.rs/crate/good_lp, https://docs.rs/crate/microlp.
- **Clarabel**: Rust puro pero sin variables enteras.

## Decisión

`good_lp` (sin features por defecto, feature `microlp`). El modelo vive en `domain/generator/milp.rs` como estructura neutra y se resuelve con `trait MilpSolver`; `microlp_solver.rs` es el único fichero que importa `good_lp`. `microlp` exige Rust ≥ 1.88: `rust-version` pasa de 1.77.2 a 1.88.

## Consecuencias

- (+) Sin red, sin toolchain C/C++ adicional, binario macOS como hasta ahora.
- (+) Cambiar a HiGHS = activar la feature `highs` de `good_lp` y otra implementación del trait (aceptando CMake en el build). Dominio, IPC y UI no cambian.
- (−) `microlp` no garantiza optimalidad ni ausencia de errores en problemas mal condicionados (lo dice su autor). Mitigación: modelos pequeños y escalados, límite de tiempo, **verificación de cada solución con el motor de la Fase 3** y estado `unreliable` ante cualquier error o discrepancia.
- (−) Subir `rust-version` activa lints de clippy nuevos (corregidos en el mismo cambio).
