//! Small built-in PDF writer for invoices and report tables.
//!
//! The PDF uses the base-14 Helvetica fonts (no font files are added), A4
//! landscape pages and plain text rows. Non-ASCII marks are replaced with
//! ASCII text (`₹` -> `Rs.`) so the file reads on any viewer.

use serde::Deserialize;

#[derive(Debug, Clone, Deserialize, Default)]
pub struct PdfTable {
    #[serde(default)]
    pub header: Vec<String>,
    #[serde(default)]
    pub rows: Vec<Vec<String>>,
}

const PAGE_W: f32 = 842.0;
const PAGE_H: f32 = 595.0;
const MARGIN: f32 = 36.0;
const BOTTOM: f32 = 40.0;

fn pdf_text(s: &str) -> String {
    let mut out = String::new();
    for ch in s.chars() {
        match ch {
            '₹' => out.push_str("Rs."),
            '—' | '–' | '−' => out.push('-'),
            '·' => out.push('|'),
            '‘' | '’' => out.push('\''),
            '“' | '”' => out.push('"'),
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 128 && !c.is_control() => out.push(c),
            _ => out.push('?'),
        }
    }
    out
}

fn text_op(ops: &mut Vec<String>, font: &str, size: f32, x: f32, y: f32, text: &str) {
    ops.push(format!(
        "BT /{} {} Tf {:.2} {:.2} Td ({}) Tj ET",
        font,
        size,
        x,
        y,
        pdf_text(text)
    ));
}

fn line_op(ops: &mut Vec<String>, x1: f32, x2: f32, y: f32) {
    ops.push(format!("0.5 w {:.2} {:.2} m {:.2} {:.2} l S", x1, y, x2, y));
}

fn char_width(size: f32) -> f32 {
    size * 0.52
}

fn fit(text: &str, width: f32, size: f32) -> String {
    let max = (((width - 4.0) / char_width(size)).floor() as usize).max(1);
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= max {
        return text.to_string();
    }
    if max > 3 {
        let mut s: String = chars[..max - 3].iter().collect();
        s.push_str("...");
        s
    } else {
        chars[..max].iter().collect()
    }
}

fn wrap(text: &str, width: f32, size: f32) -> Vec<String> {
    let max = (((width / char_width(size)).floor() as usize).max(8));
    let mut out = Vec::new();
    let mut cur = String::new();
    for word in text.split_whitespace() {
        if cur.is_empty() {
            cur.push_str(word);
        } else if cur.chars().count() + 1 + word.chars().count() <= max {
            cur.push(' ');
            cur.push_str(word);
        } else {
            out.push(std::mem::take(&mut cur));
            cur.push_str(word);
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    if out.is_empty() {
        out.push(String::new());
    }
    out
}

fn new_page(pages: &mut Vec<Vec<String>>, y: &mut f32) {
    pages.push(Vec::new());
    *y = PAGE_H - MARGIN;
}

fn ensure_room(pages: &mut Vec<Vec<String>>, y: &mut f32, need: f32) {
    if *y - need < BOTTOM {
        new_page(pages, y);
    }
}

/// Build a PDF file from a title, some text lines and one or more tables.
pub fn build_pdf(title: &str, lines: &[String], tables: &[PdfTable]) -> Result<Vec<u8>, String> {
    if title.chars().count() > 200 {
        return Err("The PDF title is too long.".into());
    }
    if lines.len() > 40 {
        return Err("Too many text lines for the PDF.".into());
    }
    let mut total_rows = 0usize;
    for t in tables {
        if t.header.len() > 20 {
            return Err("A PDF table has too many columns.".into());
        }
        total_rows += t.rows.len();
        for r in &t.rows {
            if r.len() > 20 {
                return Err("A PDF table has too many columns.".into());
            }
        }
    }
    if total_rows > 5000 {
        return Err("The PDF has too many rows. Export CSV instead.".into());
    }

    let mut pages: Vec<Vec<String>> = vec![Vec::new()];
    let mut y = PAGE_H - MARGIN;

    text_op(&mut pages[0], "F2", 14.0, MARGIN, y - 14.0, title);
    y -= 26.0;

    for line in lines {
        let clean = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if clean.is_empty() {
            continue;
        }
        for part in wrap(&clean, PAGE_W - 2.0 * MARGIN, 9.0) {
            ensure_room(&mut pages, &mut y, 13.0);
            if y <= PAGE_H - MARGIN {
                let p = pages.last_mut().unwrap();
                text_op(p, "F1", 9.0, MARGIN, y - 9.0, &part);
            } else {
                let p = pages.last_mut().unwrap();
                text_op(p, "F1", 9.0, MARGIN, y - 9.0, &part);
            }
            y -= 13.0;
        }
    }
    if !lines.is_empty() {
        y -= 8.0;
    }

    let content_w = PAGE_W - 2.0 * MARGIN;
    for table in tables {
        let cols = if table.header.len() > 0 {
            table.header.len()
        } else {
            table.rows.iter().map(|r| r.len()).max().unwrap_or(0)
        };
        if cols == 0 {
            continue;
        }
        let col_w = content_w / cols as f32;
        let draw_header = |pages: &mut Vec<Vec<String>>, y: &mut f32| {
            let p = pages.last_mut().unwrap();
            for (i, h) in table.header.iter().enumerate() {
                let cell = fit(&h.split_whitespace().collect::<Vec<_>>().join(" "), col_w, 8.0);
                text_op(p, "F2", 8.0, MARGIN + i as f32 * col_w + 2.0, *y - 9.0, &cell);
            }
            line_op(p, MARGIN, MARGIN + content_w, *y - 12.0);
            *y -= 16.0;
        };

        ensure_room(&mut pages, &mut y, 30.0);
        if !table.header.is_empty() {
            draw_header(&mut pages, &mut y);
        }
        for row in &table.rows {
            if y - 13.0 < BOTTOM {
                new_page(&mut pages, &mut y);
                if !table.header.is_empty() {
                    draw_header(&mut pages, &mut y);
                }
            }
            let p = pages.last_mut().unwrap();
            for i in 0..cols {
                let raw = row.get(i).map(|s| s.as_str()).unwrap_or("");
                let clean = raw.split_whitespace().collect::<Vec<_>>().join(" ");
                let cell = fit(&clean, col_w, 8.0);
                text_op(p, "F1", 8.0, MARGIN + i as f32 * col_w + 2.0, y - 9.0, &cell);
            }
            y -= 13.0;
        }
        y -= 10.0;
    }

    // Page numbers at the bottom of each page.
    let page_count = pages.len();
    for (i, ops) in pages.iter_mut().enumerate() {
        ops.push(format!(
            "BT /F1 8 Tf {:.2} {:.2} Td (Page {} of {}) Tj ET",
            PAGE_W - MARGIN - 48.0,
            20.0,
            i + 1,
            page_count
        ));
    }

    // Objects: 1 catalog, 2 pages, 3 F1, 4 F2, then page/content pairs.
    let mut objects: Vec<Vec<u8>> = Vec::new();
    objects.push(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
    objects.push(Vec::new());
    objects.push(
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
            .to_vec(),
    );
    objects.push(
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>"
            .to_vec(),
    );
    let mut kids = String::new();
    for (i, ops) in pages.iter().enumerate() {
        let page_id = 5 + i * 2;
        let content_id = page_id + 1;
        kids.push_str(&format!("{} 0 R ", page_id));
        let body = ops.join("\n");
        let stream = format!(
            "<< /Length {} >>\nstream\n{}\nendstream",
            body.as_bytes().len(),
            body
        );
        objects.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> /Contents {} 0 R >>",
                PAGE_W as u32, PAGE_H as u32, content_id
            )
            .into_bytes(),
        );
        objects.push(stream.into_bytes());
    }
    objects[1] = format!(
        "<< /Type /Pages /Kids [{}] /Count {} >>",
        kids.trim(),
        page_count
    )
    .into_bytes();

    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");
    let mut offsets: Vec<usize> = Vec::new();
    for (i, obj) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend_from_slice(obj);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref_pos = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
    out.extend_from_slice(b"0000000000 65535 f \n");
    for off in &offsets {
        out.extend_from_slice(format!("{:010} 00000 n \n", off).as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{}\n%%EOF\n",
            objects.len() + 1,
            xref_pos
        )
        .as_bytes(),
    );
    Ok(out)
}
