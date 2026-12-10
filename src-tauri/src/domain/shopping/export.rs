//! Exportación determinista de una lista: Markdown (también para copiar) y CSV (RFC 4180, decimal con
//! punto). No incluye objetivos ni datos de salud: solo alimentos, cantidades y estados.
use serde::{Deserialize, Serialize};

use super::ShoppingGroup;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExportFormat {
    Markdown,
    Csv,
}

impl ExportFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Markdown => "md",
            Self::Csv => "csv",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportLine {
    pub group: ShoppingGroup,
    pub label: String,
    /// Cantidad por comprar en `unit` (ya convertida a la unidad preferida).
    pub qty: Option<f64>,
    pub unit: String,
    pub measure: String,
    pub uses: u32,
    pub status: String,
    pub checked: bool,
    pub cost: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportList {
    pub name: String,
    pub subtitle: Option<String>,
    pub currency: Option<String>,
    pub lines: Vec<ExportLine>,
    pub cost_note: Option<String>,
}

fn num(v: f64) -> String {
    let r = (v * 100.0).round() / 100.0;
    let s = format!("{r:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    s.to_string()
}

fn num_es(v: f64) -> String {
    num(v).replace('.', ",")
}

/// Neutraliza fórmulas al abrir el CSV en una hoja de cálculo (OWASP «CSV Injection»).
fn csv_text(s: &str) -> String {
    if s.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{s}")
    } else {
        s.to_string()
    }
}

fn csv_field(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r', ';']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

pub fn to_markdown(l: &ExportList) -> String {
    let mut out = format!("# {}\n", l.name);
    if let Some(s) = &l.subtitle {
        out.push_str(&format!("\n{s}\n"));
    }
    for g in ShoppingGroup::ALL {
        let lines: Vec<&ExportLine> = l.lines.iter().filter(|x| x.group == g).collect();
        if lines.is_empty() {
            continue;
        }
        out.push_str(&format!("\n## {}\n\n", g.label_es()));
        for x in lines {
            let qty = x
                .qty
                .map(|q| format!("{} {}", num_es(q), x.unit).trim().to_string())
                .unwrap_or_else(|| "cantidad sin calcular".into());
            let mut extra = vec![x.measure.clone()];
            if x.uses > 0 {
                extra.push(format!("{} usos", x.uses));
            }
            if let (Some(c), Some(cur)) = (x.cost, &l.currency) {
                extra.push(format!("≈ {} {cur} (estimación)", num_es(c)));
            }
            out.push_str(&format!(
                "- [{}] {} — {} ({})\n",
                if x.checked { "x" } else { " " },
                x.label,
                qty,
                extra.join(", ")
            ));
        }
    }
    if let Some(n) = &l.cost_note {
        out.push_str(&format!("\n_{n}_\n"));
    }
    out
}

pub fn to_csv(l: &ExportList) -> String {
    let mut out = String::from(
        "grupo,alimento,cantidad,unidad,medida,usos,estado,marcado,coste_estimado,moneda\r\n",
    );
    for x in &l.lines {
        let row = [
            x.group.label_es().to_string(),
            csv_text(&x.label),
            x.qty.map(num).unwrap_or_default(),
            csv_text(&x.unit),
            x.measure.clone(),
            x.uses.to_string(),
            x.status.clone(),
            if x.checked { "sí" } else { "no" }.to_string(),
            x.cost.map(num).unwrap_or_default(),
            if x.cost.is_some() {
                csv_text(l.currency.as_deref().unwrap_or_default())
            } else {
                String::new()
            },
        ];
        out.push_str(
            &row.iter()
                .map(|s| csv_field(s))
                .collect::<Vec<_>>()
                .join(","),
        );
        out.push_str("\r\n");
    }
    out
}

pub fn render(l: &ExportList, f: ExportFormat) -> String {
    match f {
        ExportFormat::Markdown => to_markdown(l),
        ExportFormat::Csv => to_csv(l),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list() -> ExportList {
        ExportList {
            name: "Semana 14 dic".into(),
            subtitle: Some("2026-12-14 → 2026-12-20".into()),
            currency: Some("€".into()),
            lines: vec![
                ExportLine {
                    group: ShoppingGroup::MeatPoultry,
                    label: "Pollo, pechuga".into(),
                    qty: Some(0.25),
                    unit: "kg".into(),
                    measure: "parte comestible".into(),
                    uses: 3,
                    status: "por comprar".into(),
                    checked: false,
                    cost: Some(3.6),
                },
                ExportLine {
                    group: ShoppingGroup::Vegetables,
                    label: "Tomate \"pera\"".into(),
                    qty: None,
                    unit: "g".into(),
                    measure: "cocinado".into(),
                    uses: 1,
                    status: "comprada".into(),
                    checked: true,
                    cost: None,
                },
            ],
            cost_note: Some("Costes estimados con tus precios.".into()),
        }
    }

    #[test]
    fn csv_escapa_y_tiene_cabecera() {
        let s = to_csv(&list());
        let rows: Vec<&str> = s.split("\r\n").collect();
        assert!(rows[0].starts_with("grupo,alimento,cantidad"));
        assert_eq!(
            rows[1],
            "Carne y aves,\"Pollo, pechuga\",0.25,kg,parte comestible,3,por comprar,no,3.6,€"
        );
        assert!(rows[2].contains("\"Tomate \"\"pera\"\"\""));
        assert_eq!(rows.len(), 4);
    }

    #[test]
    fn csv_neutraliza_formulas() {
        let mut l = list();
        l.lines[0].label = "=HYPERLINK(\"x\")".into();
        let s = to_csv(&l);
        assert!(s.contains("\"'=HYPERLINK(\"\"x\"\")\""));
    }

    #[test]
    fn markdown_por_grupos_en_orden() {
        let s = to_markdown(&list());
        let v = s.find("## Verduras").unwrap();
        let c = s.find("## Carne y aves").unwrap();
        assert!(v < c);
        assert!(s.contains(
            "- [ ] Pollo, pechuga — 0,25 kg (parte comestible, 3 usos, ≈ 3,6 € (estimación))"
        ));
        assert!(s.contains("- [x] Tomate \"pera\" — cantidad sin calcular"));
        assert!(s.ends_with("_Costes estimados con tus precios._\n"));
    }
}
