//! Escritor PDF mínimo y determinista (Fase 10, ADR 0004): PDF 1.4, A4, fuentes estándar
//! Helvetica y Helvetica-Bold (Core 14, sin incrustar) con `WinAnsiEncoding`, texto con ajuste de
//! línea, títulos, notas y tablas con salto de página y pie «página n de m».
//! Anchos de glifo: métricas AFM Core 14 de Adobe (Helvetica.afm, Helvetica-Bold.afm), códigos
//! 32–255 en WinAnsi. Caracteres fuera de WinAnsi se sustituyen por «?».

const PAGE_W: f32 = 595.28;
const PAGE_H: f32 = 841.89;
const MARGIN: f32 = 50.0;
const CONTENT_W: f32 = PAGE_W - 2.0 * MARGIN;
const BOTTOM: f32 = MARGIN + 24.0;

#[rustfmt::skip]
const HELVETICA: [u16; 224] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278,
    556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556,
    1015, 667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833, 722, 778,
    667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 278, 278, 278, 469, 556,
    333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556,
    556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584, 761,
    556, 0, 222, 556, 333, 1000, 556, 556, 333, 1000, 667, 333, 1000, 0, 611, 0,
    0, 222, 222, 333, 333, 350, 556, 1000, 333, 1000, 500, 333, 944, 0, 500, 667,
    278, 333, 556, 556, 556, 556, 260, 556, 333, 737, 370, 556, 584, 333, 737, 333,
    400, 584, 333, 333, 333, 556, 537, 278, 333, 333, 365, 556, 834, 834, 834, 611,
    667, 667, 667, 667, 667, 667, 1000, 722, 667, 667, 667, 667, 278, 278, 278, 278,
    722, 722, 778, 778, 778, 778, 778, 584, 778, 722, 722, 722, 722, 667, 667, 611,
    556, 556, 556, 556, 556, 556, 889, 500, 556, 556, 556, 556, 278, 278, 278, 278,
    556, 556, 556, 556, 556, 556, 556, 584, 611, 556, 556, 556, 556, 500, 556, 500,
];

#[rustfmt::skip]
const HELVETICA_BOLD: [u16; 224] = [
    278, 333, 474, 556, 556, 889, 722, 238, 333, 333, 389, 584, 278, 333, 278, 278,
    556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 333, 333, 584, 584, 584, 611,
    975, 722, 722, 722, 722, 667, 611, 778, 722, 278, 556, 722, 611, 833, 722, 778,
    667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 333, 278, 333, 584, 556,
    333, 556, 611, 556, 611, 556, 333, 611, 611, 278, 278, 556, 278, 889, 611, 611,
    611, 611, 389, 556, 333, 611, 556, 778, 556, 556, 500, 389, 280, 389, 584, 761,
    556, 0, 278, 556, 500, 1000, 556, 556, 333, 1000, 667, 333, 1000, 0, 611, 0,
    0, 278, 278, 500, 500, 350, 556, 1000, 333, 1000, 556, 333, 944, 0, 500, 667,
    278, 333, 556, 556, 556, 556, 280, 556, 333, 737, 370, 556, 584, 333, 737, 333,
    400, 584, 333, 333, 333, 611, 556, 278, 333, 333, 365, 556, 834, 834, 834, 611,
    722, 722, 722, 722, 722, 722, 1000, 722, 667, 667, 667, 667, 278, 278, 278, 278,
    722, 722, 778, 778, 778, 778, 778, 584, 778, 722, 722, 722, 722, 667, 667, 611,
    556, 556, 556, 556, 556, 556, 889, 556, 556, 556, 556, 556, 278, 278, 278, 278,
    611, 611, 611, 611, 611, 611, 611, 584, 611, 611, 611, 611, 611, 556, 611, 556,
];

/// Bloque de contenido.
#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    Title(String),
    Heading(String),
    Paragraph(String),
    /// Texto pequeño (avisos, notas).
    Note(String),
    Table(Table),
    Spacer,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Table {
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
    /// Fracciones del ancho útil (se normalizan); vacío = columnas iguales.
    pub widths: Vec<f32>,
    /// Columnas alineadas a la derecha (cifras).
    pub right: Vec<bool>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Doc {
    pub title: String,
    pub blocks: Vec<Block>,
}

/// Carácter → byte WinAnsi (cp1252).
fn win_ansi(c: char) -> u8 {
    let u = c as u32;
    match u {
        0x20..=0x7E | 0xA0..=0xFF => u as u8,
        _ => match c {
            '€' => 0x80,
            '‚' => 0x82,
            'ƒ' => 0x83,
            '„' => 0x84,
            '…' => 0x85,
            '†' => 0x86,
            '‡' => 0x87,
            'ˆ' => 0x88,
            '‰' => 0x89,
            'Š' => 0x8A,
            '‹' => 0x8B,
            'Œ' => 0x8C,
            'Ž' => 0x8E,
            '‘' => 0x91,
            '’' => 0x92,
            '“' => 0x93,
            '”' => 0x94,
            '•' => 0x95,
            '–' => 0x96,
            '—' => 0x97,
            '˜' => 0x98,
            '™' => 0x99,
            'š' => 0x9A,
            '›' => 0x9B,
            'œ' => 0x9C,
            'ž' => 0x9E,
            'Ÿ' => 0x9F,
            '≥' => b'>',
            '≤' => b'<',
            '−' => b'-',
            '\t' | '\n' | '\r' => b' ',
            _ => b'?',
        },
    }
}

pub fn encode(s: &str) -> Vec<u8> {
    s.chars().map(win_ansi).collect()
}

/// Ancho en puntos de `s` con la fuente y el tamaño dados.
pub fn text_width(s: &str, bold: bool, size: f32) -> f32 {
    let table = if bold { &HELVETICA_BOLD } else { &HELVETICA };
    let units: u32 = encode(s)
        .into_iter()
        .map(|b| {
            if b >= 32 {
                table[(b - 32) as usize] as u32
            } else {
                0
            }
        })
        .sum();
    units as f32 * size / 1000.0
}

/// Ajusta `s` a `max` puntos por palabras; una palabra más larga que la línea se corta.
pub fn wrap(s: &str, bold: bool, size: f32, max: f32) -> Vec<String> {
    let mut lines = Vec::new();
    for para in s.split('\n') {
        let mut line = String::new();
        for word in para.split_whitespace() {
            let candidate = if line.is_empty() {
                word.to_string()
            } else {
                format!("{line} {word}")
            };
            if text_width(&candidate, bold, size) <= max {
                line = candidate;
                continue;
            }
            if !line.is_empty() {
                lines.push(std::mem::take(&mut line));
            }
            // Palabra sola demasiado larga: se parte por caracteres.
            let mut chunk = String::new();
            for ch in word.chars() {
                chunk.push(ch);
                if text_width(&chunk, bold, size) > max && chunk.chars().count() > 1 {
                    chunk.pop();
                    lines.push(std::mem::take(&mut chunk));
                    chunk.push(ch);
                }
            }
            line = chunk;
        }
        lines.push(line);
    }
    lines
}

fn pdf_string(s: &str) -> Vec<u8> {
    let mut out = vec![b'('];
    for b in encode(s) {
        if matches!(b, b'(' | b')' | b'\\') {
            out.push(b'\\');
        }
        out.push(b);
    }
    out.push(b')');
    out
}

struct Layout {
    pages: Vec<Vec<u8>>,
    y: f32,
}

impl Layout {
    fn new() -> Self {
        Layout {
            pages: vec![Vec::new()],
            y: PAGE_H - MARGIN,
        }
    }
    fn page(&mut self) -> &mut Vec<u8> {
        self.pages.last_mut().expect("al menos una página")
    }
    fn ensure(&mut self, h: f32) -> bool {
        if self.y - h < BOTTOM {
            self.pages.push(Vec::new());
            self.y = PAGE_H - MARGIN;
            return true;
        }
        false
    }
    fn text(&mut self, x: f32, y: f32, s: &str, bold: bool, size: f32) {
        let font = if bold { "F2" } else { "F1" };
        let mut op = format!("BT /{font} {size:.1} Tf {x:.2} {y:.2} Td ").into_bytes();
        op.extend(pdf_string(s));
        op.extend(b" Tj ET\n");
        self.page().extend(op);
    }
    fn line(&mut self, x1: f32, y: f32, x2: f32) {
        let op = format!("{x1:.2} {y:.2} m {x2:.2} {y:.2} l 0.5 w S\n");
        self.page().extend(op.into_bytes());
    }
    fn lines(&mut self, s: &str, bold: bool, size: f32, gap_after: f32) {
        let leading = size * 1.3;
        for l in wrap(s, bold, size, CONTENT_W) {
            self.ensure(leading);
            self.y -= leading;
            self.text(MARGIN, self.y, &l, bold, size);
        }
        self.y -= gap_after;
    }
    fn table(&mut self, t: &Table) {
        let n = t.headers.len().max(1);
        let raw: Vec<f32> = if t.widths.len() == n {
            t.widths.clone()
        } else {
            vec![1.0; n]
        };
        let sum: f32 = raw.iter().sum::<f32>().max(f32::EPSILON);
        let widths: Vec<f32> = raw.iter().map(|w| w / sum * CONTENT_W).collect();
        let size = 8.5;
        let leading = size * 1.3;
        let pad = 3.0;
        let right = |c: usize| t.right.get(c).copied().unwrap_or(false);
        let row_lines = |cells: &[String], bold: bool| -> Vec<Vec<String>> {
            (0..n)
                .map(|c| {
                    let s = cells.get(c).map(String::as_str).unwrap_or("");
                    wrap(s, bold, size, widths[c] - 2.0 * pad)
                })
                .collect()
        };
        let draw = |me: &mut Layout, cells: &[Vec<String>], bold: bool| {
            let h = cells.iter().map(Vec::len).max().unwrap_or(1) as f32 * leading + 2.0;
            let top = me.y;
            let mut x = MARGIN;
            for (c, lines) in cells.iter().enumerate() {
                for (k, l) in lines.iter().enumerate() {
                    let y = top - leading * (k as f32 + 1.0);
                    let tx = if right(c) {
                        x + widths[c] - pad - text_width(l, bold, size)
                    } else {
                        x + pad
                    };
                    me.text(tx, y, l, bold, size);
                }
                x += widths[c];
            }
            me.y -= h;
        };
        let header = row_lines(&t.headers, true);
        let header_h = header.iter().map(Vec::len).max().unwrap_or(1) as f32 * leading + 2.0;
        let draw_header = |me: &mut Layout| {
            draw(me, &header, true);
            me.line(MARGIN, me.y + 1.0, MARGIN + CONTENT_W);
        };
        self.ensure(header_h + leading + 2.0);
        draw_header(self);
        for r in &t.rows {
            let cells = row_lines(r, false);
            let h = cells.iter().map(Vec::len).max().unwrap_or(1) as f32 * leading + 2.0;
            if self.ensure(h) {
                draw_header(self);
            }
            draw(self, &cells, false);
        }
        self.y -= 8.0;
    }
}

/// `created` en ISO 8601 UTC (`AAAA-MM-DDTHH:MM:SS…`) para `/CreationDate`.
pub fn render(doc: &Doc, created: &str) -> Vec<u8> {
    let mut lay = Layout::new();
    for b in &doc.blocks {
        match b {
            Block::Title(s) => lay.lines(s, true, 16.0, 6.0),
            Block::Heading(s) => {
                lay.ensure(40.0);
                lay.y -= 6.0;
                lay.lines(s, true, 11.5, 3.0);
            }
            Block::Paragraph(s) => lay.lines(s, false, 9.5, 3.0),
            Block::Note(s) => lay.lines(s, false, 8.0, 2.0),
            Block::Table(t) => lay.table(t),
            Block::Spacer => lay.y -= 8.0,
        }
    }
    let total = lay.pages.len();
    for (i, p) in lay.pages.iter_mut().enumerate() {
        let footer = format!("{} · página {} de {}", doc.title, i + 1, total);
        let mut op = format!("BT /F1 7.5 Tf {MARGIN:.2} {:.2} Td ", MARGIN - 10.0).into_bytes();
        op.extend(pdf_string(&footer));
        op.extend(b" Tj ET\n");
        p.extend(op);
    }
    assemble(&lay.pages, &doc.title, created)
}

fn pdf_date(iso: &str) -> String {
    let digits: String = iso.chars().filter(char::is_ascii_digit).take(14).collect();
    format!("D:{digits:0<14}Z")
}

fn assemble(pages: &[Vec<u8>], title: &str, created: &str) -> Vec<u8> {
    let n = pages.len();
    // 1 catálogo, 2 páginas, 3 F1, 4 F2, 5 info; luego (página, contenido) por página.
    let page_id = |i: usize| 6 + 2 * i;
    let mut objs: Vec<Vec<u8>> = Vec::new();
    objs.push(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
    let kids: Vec<String> = (0..n).map(|i| format!("{} 0 R", page_id(i))).collect();
    objs.push(format!("<< /Type /Pages /Kids [{}] /Count {n} >>", kids.join(" ")).into_bytes());
    for base in ["Helvetica", "Helvetica-Bold"] {
        objs.push(
            format!(
                "<< /Type /Font /Subtype /Type1 /BaseFont /{base} /Encoding /WinAnsiEncoding >>"
            )
            .into_bytes(),
        );
    }
    let mut info = b"<< /Title ".to_vec();
    info.extend(pdf_string(title));
    info.extend(
        format!(
            " /Producer (FOOD OS) /CreationDate ({}) >>",
            pdf_date(created)
        )
        .into_bytes(),
    );
    objs.push(info);
    for (i, content) in pages.iter().enumerate() {
        objs.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {PAGE_W} {PAGE_H}] /Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> /Contents {} 0 R >>",
                page_id(i) + 1
            )
            .into_bytes(),
        );
        let mut s = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
        s.extend(content);
        s.extend(b"\nendstream");
        objs.push(s);
    }
    let mut out = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets = Vec::with_capacity(objs.len());
    for (i, o) in objs.iter().enumerate() {
        offsets.push(out.len());
        out.extend(format!("{} 0 obj\n", i + 1).into_bytes());
        out.extend(o);
        out.extend(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).into_bytes());
    for off in offsets {
        out.extend(format!("{off:010} 00000 n \n").into_bytes());
    }
    out.extend(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R /Info 5 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objs.len() + 1
        )
        .into_bytes(),
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(rows: usize) -> Doc {
        Doc {
            title: "Informe mensual · marzo".into(),
            blocks: vec![
                Block::Title("Informe mensual de nutrición".into()),
                Block::Paragraph("Energía media: ≥ 2.000 kcal — proteína “120 g” (año ñ)".into()),
                Block::Table(Table {
                    headers: vec!["Métrica".into(), "Valor".into()],
                    rows: (0..rows)
                        .map(|i| vec![format!("fila {i}"), format!("{i}")])
                        .collect(),
                    widths: vec![3.0, 1.0],
                    right: vec![false, true],
                }),
                Block::Note("Este informe no es una valoración médica.".into()),
            ],
        }
    }

    #[test]
    fn codifica_espanol_en_winansi() {
        assert_eq!(encode("ñáé€—"), vec![0xF1, 0xE1, 0xE9, 0x80, 0x97]);
        assert_eq!(encode("≥日"), vec![b'>', b'?']);
        assert_eq!(pdf_string("a(b)\\"), b"(a\\(b\\)\\\\)".to_vec());
    }

    #[test]
    fn anchos_y_ajuste() {
        // «H» en Helvetica = 722/1000.
        assert!((text_width("H", false, 10.0) - 7.22).abs() < 1e-4);
        assert!(text_width("Hola", true, 10.0) > text_width("Hola", false, 10.0));
        let lines = wrap("uno dos tres cuatro cinco seis siete", false, 10.0, 60.0);
        assert!(lines.len() > 1);
        assert!(lines.iter().all(|l| text_width(l, false, 10.0) <= 60.0));
    }

    #[test]
    fn pdf_valido_con_xref_correcta_y_varias_paginas() {
        let out = render(&doc(200), "2027-04-01T08:00:00Z");
        assert!(out.starts_with(b"%PDF-1.4"));
        assert!(out.ends_with(b"%%EOF\n"));
        let text = String::from_utf8_lossy(&out);
        let start: usize = text
            .rsplit("startxref\n")
            .next()
            .unwrap()
            .lines()
            .next()
            .unwrap()
            .parse()
            .unwrap();
        assert!(out[start..].starts_with(b"xref"));
        // Cada entrada de la tabla xref apunta al inicio de su objeto.
        let table = &text[start..];
        for (i, l) in table
            .lines()
            .skip(3)
            .take_while(|l| l.ends_with(" n "))
            .enumerate()
        {
            let off: usize = l[..10].parse().unwrap();
            assert!(out[off..].starts_with(format!("{} 0 obj", i + 1).as_bytes()));
        }
        let pages = text.matches("/Type /Page ").count();
        assert!(
            pages >= 3,
            "200 filas deben ocupar varias páginas, hay {pages}"
        );
        assert!(text.contains(&format!("de {pages})")));
        assert!(text.contains("/CreationDate (D:20270401080000Z)"));
        // Determinista.
        assert_eq!(out, render(&doc(200), "2027-04-01T08:00:00Z"));
    }
}
