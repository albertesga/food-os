# Composición de alimentos — reglas y umbrales (FOOD OS Fase 2)

Comprobado el 2026-12-10 contra las fuentes enlazadas. Código: `src-tauri/src/domain/composition/`.

| ID | Regla | Fuente |
|---|---|---|
| EU1169-I | Anexo I, punto 11: «sal» = contenido equivalente de sal calculado con la fórmula **sal = sodio × 2,5**. Punto 7: «carbohidrato» = carbohidrato metabolizado por el ser humano, incluidos polialcoholes (es decir, disponibles). Punto 8: «azúcares» = monosacáridos y disacáridos, excluidos polialcoholes. | [legislation.gov.uk/eur/2011/1169/annex/I](https://legislation.gov.uk/eur/2011/1169/annex/I/data.htm) |
| EU1169-XIV | Anexo XIV: carbohidratos (excepto polialcoholes) 17 kJ/g – 4 kcal/g; proteínas 17 kJ/g – 4 kcal/g; grasas 37 kJ/g – 9 kcal/g; fibra 8 kJ/g – 2 kcal/g; alcohol 29 kJ/g – 7 kcal/g. | [legislation.gov.uk/eur/2011/1169/annexes](https://legislation.gov.uk/eur/2011/1169/annexes/2020-12-31/data.pdf) |
| EU1924 | Anexo del Reglamento (CE) 1924/2006 (declaraciones nutricionales): **alto contenido de proteínas** ≥ 20 % del valor energético aportado por proteínas; **alto contenido de fibra** ≥ 6 g/100 g o ≥ 3 g/100 kcal; **bajo contenido de grasas saturadas** saturadas + trans ≤ 1,5 g/100 g (sólidos) o ≤ 0,75 g/100 ml (líquidos) y ≤ 10 % de la energía; **bajo contenido de azúcares** ≤ 5 g/100 g (sólidos) o ≤ 2,5 g/100 ml (líquidos). | [food.ec.europa.eu — Nutrition claims](https://food.ec.europa.eu/food-safety/labelling-and-nutrition/nutrition-and-health-claims/nutrition-claims_en) |
| GS1 | Dígito de control GTIN-8/12/13/14: pesos alternos 3 y 1 desde el dígito anterior al de control hacia la izquierda; control = (10 − suma mod 10) mod 10. | GS1 General Specifications (algoritmo estándar módulo 10) |
| USDA-FDC | Datos de dominio público (CC0 1.0). «Carbohydrate, by difference» (ID 1005) incluye fibra: se guarda como carbohidratos **totales**, distinto de disponibles. Energía 1008; si falta, Atwater específicos (2048) o generales (2047). | [FDC API Guide](https://fdc.nal.usda.gov/api-guide.html), ficheros descargados el 2026-12-10 |

Notas de uso:
- Los umbrales EU1924 se usan como **filtros**, no como declaraciones ni como juicio de salud.
- En «bajo en grasas saturadas» se suman las trans solo cuando hay dato; la UI lo indica.
- No hay umbral oficial de «alto en carbohidratos»: el usuario fija el mínimo en g/100 g.
- Nunca se convierte kJ↔kcal ni carbohidratos totales↔disponibles: se guarda lo que da la fuente.
