//! Comma-separated values: a sheet from Kashf (or Excel) opens as a table, and a document's
//! tables go back out as rows.

use satr_doc::{Block, Document, Paragraph, Table, para_block};

/// Rows and columns kept when reading: a document isn't the place for a million rows.
const MAX_ROWS: usize = 5000;
const MAX_COLS: usize = 63;

/// `bytes` as a document holding one table, its first row a heading.
pub fn import(bytes: &[u8]) -> Document {
    let text = String::from_utf8_lossy(bytes);
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    let rows = parse(text);
    let mut doc = Document::new();
    let cols = rows.iter().map(Vec::len).max().unwrap_or(0).min(MAX_COLS);
    if cols == 0 {
        doc.ensure_nonempty();
        return doc;
    }
    let rtl = arabic(text);
    let mut table = Table::new(rows.len(), cols, (doc.last_section.page_w - 144.0).max(200.0));
    table.props.bidi_visual = rtl;
    for (row, values) in table.rows.iter_mut().zip(&rows) {
        for (cell, value) in row.cells.iter_mut().zip(values) {
            cell.blocks = value
                .split('\n')
                .map(|line| {
                    let mut p = Paragraph::with_text(line.trim_end_matches('\r'), Default::default());
                    if rtl {
                        p.props.bidi = Some(true);
                    }
                    para_block(p)
                })
                .collect();
        }
    }
    if let Some(first) = table.rows.first_mut() {
        first.props.header = true;
    }
    doc.body = vec![std::sync::Arc::new(Block::Table(table))];
    doc.ensure_nonempty();
    doc
}

/// The document as rows: its tables when it has any, else its paragraphs (tabs start a new column).
pub fn export(doc: &Document) -> Vec<u8> {
    let tables: Vec<&Table> = doc
        .body
        .iter()
        .filter_map(|b| match &**b {
            Block::Table(t) => Some(t),
            Block::Para(_) => None,
        })
        .collect();
    let mut rows: Vec<Vec<String>> = Vec::new();
    for t in &tables {
        if !rows.is_empty() {
            rows.push(Vec::new());
        }
        for r in &t.rows {
            let mut out = Vec::new();
            for c in &r.cells {
                let lines: Vec<String> = c.blocks.iter().filter_map(|b| b.as_para()).map(Paragraph::plain_text).collect();
                out.push(lines.join("\n"));
                out.extend(std::iter::repeat_n(String::new(), c.span().saturating_sub(1)));
            }
            rows.push(out);
        }
    }
    if tables.is_empty() {
        let mut lines: Vec<String> = doc.body.iter().filter_map(|b| b.as_para()).map(Paragraph::plain_text).collect();
        while lines.last().is_some_and(|l| l.trim().is_empty()) {
            lines.pop();
        }
        // Lines someone typed as values already ("Name,Mark" on every line) are columns.
        let typed = lines.len() > 1 && commas(&lines).is_some();
        rows = lines.iter().map(|l| if typed { parse(l).pop().unwrap_or_default() } else { l.split('\t').map(str::to_string).collect() }).collect();
    }
    // The mark tells Excel the text is UTF-8, so Arabic reads right.
    let mut out = String::from("\u{feff}");
    for r in rows {
        out.push_str(&r.iter().map(|v| quoted(v)).collect::<Vec<_>>().join(","));
        out.push_str("\r\n");
    }
    out.into_bytes()
}

/// How many commas every line has, when it's the same number and not none.
fn commas(lines: &[String]) -> Option<usize> {
    let n = lines.first()?.matches(',').count();
    (n > 0 && lines.iter().all(|l| l.matches(',').count() == n)).then_some(n)
}

fn quoted(v: &str) -> String {
    if v.contains([',', '"', '\n', '\r']) { format!("\"{}\"", v.replace('"', "\"\"")) } else { v.to_string() }
}

/// Whether most letters are Arabic.
fn arabic(text: &str) -> bool {
    let (mut ar, mut other) = (0usize, 0usize);
    for c in text.chars().take(20_000).filter(|c| c.is_alphabetic()) {
        if matches!(c as u32, 0x0600..=0x06FF | 0x0750..=0x077F | 0xFB50..=0xFEFC) { ar += 1 } else { other += 1 }
    }
    ar > other
}

/// Quoted values, doubled quotes and line breaks inside quotes; the separator is the comma,
/// semicolon or tab the first line uses most.
fn parse(text: &str) -> Vec<Vec<String>> {
    let first = text.lines().next().unwrap_or("");
    let sep = [',', ';', '\t'].into_iter().rev().max_by_key(|s| first.matches(*s).count()).unwrap_or(',');
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut value = String::new();
    let mut inside = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if inside && chars.peek() == Some(&'"') => {
                chars.next();
                value.push('"');
            }
            '"' if inside => inside = false,
            '"' if value.is_empty() => inside = true,
            '\n' if !inside => {
                row.push(std::mem::take(&mut value));
                rows.push(std::mem::take(&mut row));
                if rows.len() >= MAX_ROWS {
                    return rows;
                }
            }
            '\r' if !inside && chars.peek() == Some(&'\n') => {}
            c if c == sep && !inside => row.push(std::mem::take(&mut value)),
            c => value.push(c),
        }
    }
    if !value.is_empty() || !row.is_empty() {
        row.push(value);
        rows.push(row);
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sheet_opens_as_a_table_and_goes_back_out() {
        let csv = "\u{feff}الاسم,الدرجة\r\nعلي,\"90, ممتاز\"\r\n\"سارة \"\"س\"\"\",85\r\n";
        let doc = import(csv.as_bytes());
        let Block::Table(t) = &*doc.body[0] else { panic!("no table") };
        assert_eq!((t.rows.len(), t.cols()), (3, 2));
        assert!(t.props.bidi_visual && t.rows[0].props.header);
        assert_eq!(String::from_utf8(export(&doc)).unwrap(), csv);
    }

    #[test]
    fn plain_lines_become_rows() {
        let out = |s: &str| String::from_utf8(export(&Document::from_text(s))).unwrap();
        assert_eq!(out("Name,Mark\nAli,90"), "\u{feff}Name,Mark\r\nAli,90\r\n");
        assert_eq!(out("a\tb\nHello, world"), "\u{feff}a,b\r\n\"Hello, world\"\r\n");
        assert_eq!(import(b"").body.len(), 1);
    }
}
