//! Minimal Excel (.xlsx) reader for imports.
//! Reads the first sheet of the workbook and returns rows of cell text.
//! No formulas, styles, dates conversion or other sheets are handled.

use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;
use std::collections::HashMap;
use std::io::Read;

fn u16le(b: &[u8], i: usize) -> usize {
    u16::from_le_bytes([b[i], b[i + 1]]) as usize
}

fn u32le(b: &[u8], i: usize) -> usize {
    u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]) as usize
}

fn bad() -> String {
    "Not a valid Excel (.xlsx) file.".to_string()
}

/// Read every file in the zip container as raw bytes (stored or deflated).
fn zip_entries(bytes: &[u8]) -> Result<HashMap<String, Vec<u8>>, String> {
    if bytes.len() < 22 {
        return Err(bad());
    }
    let mut eocd = None;
    let min = bytes.len().saturating_sub(22 + 65_535);
    let mut i = bytes.len() - 22;
    loop {
        if &bytes[i..i + 4] == b"PK\x05\x06" {
            eocd = Some(i);
            break;
        }
        if i == min {
            break;
        }
        i -= 1;
    }
    let eocd = eocd.ok_or_else(bad)?;
    if eocd + 22 > bytes.len() {
        return Err(bad());
    }
    let count = u16le(bytes, eocd + 10);
    let mut pos = u32le(bytes, eocd + 16);
    let mut out = HashMap::new();
    for _ in 0..count {
        if pos + 46 > bytes.len() || &bytes[pos..pos + 4] != b"PK\x01\x02" {
            return Err(bad());
        }
        let method = u16le(bytes, pos + 10);
        let comp_size = u32le(bytes, pos + 20);
        let name_len = u16le(bytes, pos + 28);
        let extra_len = u16le(bytes, pos + 30);
        let comment_len = u16le(bytes, pos + 32);
        let local = u32le(bytes, pos + 42);
        if pos + 46 + name_len > bytes.len() {
            return Err(bad());
        }
        let name = String::from_utf8_lossy(&bytes[pos + 46..pos + 46 + name_len]).to_string();
        pos += 46 + name_len + extra_len + comment_len;
        if local + 30 > bytes.len() || &bytes[local..local + 4] != b"PK\x03\x04" {
            return Err(bad());
        }
        let l_name = u16le(bytes, local + 26);
        let l_extra = u16le(bytes, local + 28);
        let start = local + 30 + l_name + l_extra;
        let end = start + comp_size;
        if end > bytes.len() {
            return Err(bad());
        }
        let raw = &bytes[start..end];
        let data = match method {
            0 => raw.to_vec(),
            8 => {
                let mut d = flate2::read::DeflateDecoder::new(raw);
                let mut buf = Vec::new();
                d.read_to_end(&mut buf).map_err(|_| bad())?;
                buf
            }
            _ => return Err(bad()),
        };
        out.insert(name, data);
    }
    Ok(out)
}

fn local_name(name: &str) -> &str {
    match name.rfind(':') {
        Some(i) => &name[i + 1..],
        None => name,
    }
}

fn attr(e: &BytesStart, key: &str) -> Option<String> {
    for a in e.attributes().flatten() {
        if a.key.as_ref() == key {
            return Some(a.unescape_value().map(|v| v.into_owned()).unwrap_or_default());
        }
    }
    None
}

fn ref_text(name: &str) -> String {
    if let Some(hex) = name.strip_prefix("#x").or_else(|| name.strip_prefix("#X")) {
        if let Ok(v) = u32::from_str_radix(hex, 16) {
            if let Some(c) = char::from_u32(v) {
                return c.to_string();
            }
        }
    } else if let Some(dec) = name.strip_prefix('#') {
        if let Ok(v) = dec.parse::<u32>() {
            if let Some(c) = char::from_u32(v) {
                return c.to_string();
            }
        }
    }
    match name {
        "amp" => "&".to_string(),
        "lt" => "<".to_string(),
        "gt" => ">".to_string(),
        "quot" => "\"".to_string(),
        "apos" => "'".to_string(),
        other => format!("&{};", other),
    }
}

fn parse_xml(xml: &str, mut on_event: impl FnMut(&str, Event)) {
    let mut reader = Reader::from_str(xml);
    loop {
        match reader.read_event() {
            Ok(Event::Eof) => break,
            Ok(ev) => {
                let name = match &ev {
                    Event::Start(e) => local_name(e.name().as_ref()).to_string(),
                    Event::Empty(e) => local_name(e.name().as_ref()).to_string(),
                    Event::End(e) => local_name(e.name().as_ref()).to_string(),
                    _ => String::new(),
                };
                on_event(&name, ev);
            }
            Err(_) => break,
        }
    }
}

fn utf8(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).to_string()
}

fn first_sheet_path(files: &HashMap<String, Vec<u8>>) -> Result<String, String> {
    let wb = files.get("xl/workbook.xml").ok_or_else(bad)?;
    let wb = utf8(wb);
    let mut rid = String::new();
    parse_xml(&wb, |name, ev| {
        if rid.is_empty() && name == "sheet" {
            if let Event::Start(e) | Event::Empty(e) = ev {
                if let Some(v) = attr(&e, "r:id").or_else(|| attr(&e, "id")) {
                    rid = v;
                }
            }
        }
    });
    if rid.is_empty() {
        return Err("Excel file has no sheet.".into());
    }
    let rels = files.get("xl/_rels/workbook.xml.rels").ok_or_else(bad)?;
    let rels = utf8(rels);
    let mut target = String::new();
    parse_xml(&rels, |name, ev| {
        if name != "Relationship" {
            return;
        }
        let e = match ev {
            Event::Start(e) | Event::Empty(e) => e,
            _ => return,
        };
        if attr(&e, "Id").as_deref() == Some(rid.as_str()) {
            if let Some(t) = attr(&e, "Target") {
                target = t;
            }
        }
    });
    if target.is_empty() {
        return Err("Excel file has no sheet.".into());
    }
    let target = target.trim_start_matches('/').to_string();
    if files.contains_key(&target) {
        Ok(target)
    } else if files.contains_key(&format!("xl/{}", target)) {
        Ok(format!("xl/{}", target))
    } else {
        Err(bad())
    }
}

fn shared_strings(files: &HashMap<String, Vec<u8>>) -> Vec<String> {
    let Some(data) = files.get("xl/sharedStrings.xml") else {
        return Vec::new();
    };
    let xml = utf8(data);
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut in_si = false;
    parse_xml(&xml, |name, ev| match (name, ev) {
        ("si", Event::Start(_)) => {
            in_si = true;
            cur.clear();
        }
        ("si", Event::End(_)) => {
            if in_si {
                out.push(std::mem::take(&mut cur));
                in_si = false;
            }
        }
        (_, Event::Text(t)) if in_si => cur.push_str(&t.into_inner()),
        (_, Event::CData(c)) if in_si => cur.push_str(&c.into_inner()),
        (_, Event::GeneralRef(r)) if in_si => {
            cur.push_str(&ref_text(&r.into_inner()));
        }
        _ => {}
    });
    out
}

fn col_index(reference: &str) -> Option<usize> {
    let mut idx = 0usize;
    let mut seen = false;
    for c in reference.bytes() {
        if c.is_ascii_alphabetic() {
            idx = idx * 26 + (c.to_ascii_uppercase() - b'A' + 1) as usize;
            seen = true;
        } else {
            break;
        }
    }
    if seen {
        Some(idx - 1)
    } else {
        None
    }
}

fn read_sheet(xml: &str, shared: &[String]) -> Vec<Vec<String>> {
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut in_row = false;
    // Cell state: reference index, type, collected text.
    let mut cell_col: Option<usize> = None;
    let mut cell_type = String::new();
    let mut cell_value = String::new();
    let mut in_value = false;
    let mut next_col = 0usize;

    let finish_cell = |row: &mut Vec<String>,
                       cell_col: &mut Option<usize>,
                       cell_type: &str,
                       cell_value: &mut String,
                       next_col: &mut usize| {
        let text = if cell_type == "s" {
            let idx = cell_value.trim().parse::<usize>().unwrap_or(usize::MAX);
            shared.get(idx).cloned().unwrap_or_default()
        } else {
            let v = std::mem::take(cell_value);
            if cell_type == "inlineStr" || cell_type == "str" {
                v
            } else {
                v.trim().to_string()
            }
        };
        let col = cell_col.take().unwrap_or_else(|| {
            let c = *next_col;
            *next_col += 1;
            c
        });
        if col >= row.len() {
            row.resize(col + 1, String::new());
        }
        row[col] = text;
    };

    parse_xml(xml, |name, ev| match (name, ev) {
        ("row", Event::Start(_)) => {
            in_row = true;
            row.clear();
            next_col = 0;
        }
        ("row", Event::End(_)) => {
            if in_row {
                while row.last().map(|s| s.is_empty()).unwrap_or(false) {
                    row.pop();
                }
                if !row.is_empty() {
                    rows.push(std::mem::take(&mut row));
                }
                in_row = false;
            }
        }
        ("c", Event::Start(e)) => {
            cell_type = attr(&e, "t").unwrap_or_default();
            cell_col = attr(&e, "r").and_then(|r| col_index(&r));
            if let Some(c) = cell_col {
                next_col = c + 1;
            }
            cell_value.clear();
            in_value = false;
        }
        ("c", Event::Empty(e)) => {
            // Empty cell: no value, but it still holds its column position.
            if let Some(c) = attr(&e, "r").and_then(|r| col_index(&r)) {
                next_col = c + 1;
            }
        }
        ("v", Event::Start(_)) | ("t", Event::Start(_)) => in_value = true,
        ("v", Event::End(_)) | ("t", Event::End(_)) => in_value = false,
        (_, Event::Text(t)) if in_value => cell_value.push_str(&t.into_inner()),
        (_, Event::CData(c)) if in_value => cell_value.push_str(&c.into_inner()),
        (_, Event::GeneralRef(r)) if in_value => {
            cell_value.push_str(&ref_text(&r.into_inner()));
        }
        ("c", Event::End(_)) => {
            if in_row {
                finish_cell(
                    &mut row,
                    &mut cell_col,
                    &cell_type,
                    &mut cell_value,
                    &mut next_col,
                );
            }
            in_value = false;
        }
        _ => {}
    });
    rows
}

/// Read the first sheet of an .xlsx file. Returns rows of raw cell text.
pub fn read_first_sheet(bytes: &[u8]) -> Result<Vec<Vec<String>>, String> {
    let files = zip_entries(bytes)?;
    let sheet_path = first_sheet_path(&files)?;
    let shared = shared_strings(&files);
    let sheet = files.get(&sheet_path).ok_or_else(bad)?;
    let xml = utf8(sheet);
    Ok(read_sheet(&xml, &shared))
}
