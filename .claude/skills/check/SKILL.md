---
name: check
description: "Verificación completa de FOOD OS: formato, lint, tipos y tests de Rust y frontend, y validación de OpenSpec. Úsala antes de dar por terminada cualquier implementación, antes de archivar un cambio OpenSpec, antes de un commit/PR, o cuando el usuario pida comprobar que todo está en verde."
---

# Check

Ejecuta:

```bash
bash "${CLAUDE_PROJECT_DIR:-.}/scripts/check.sh"
```

- El script salta las partes que aún no existen (sin `src-tauri/` no corre cargo; sin `package.json` no corre npm) y lo indica.
- Si algo falla: arregla y vuelve a ejecutar solo el paso fallido (los comandos están en el script). Repite el script completo al final.
- Informa el resultado tal cual: qué pasó, qué falló, qué se saltó. No digas "todo en verde" si hubo pasos saltados por no existir; dilo.
