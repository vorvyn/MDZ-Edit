//! Lossless-in-spirit block and inline Markdown model.
//!
//! Markdown text is the source of truth. The document keeps the complete source
//! text plus byte ranges for blocks; editing a block replaces exactly its slice
//! and untouched blocks remain byte-for-byte intact.

use std::ops::Range;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq)]
pub enum Inline {
    Text(String),
    Bold(Vec<Inline>),
    Italic(Vec<Inline>),
    BoldItalic(Vec<Inline>),
    Strike(Vec<Inline>),
    Code(String),
    Link { children: Vec<Inline>, url: String, title: Option<String> },
    Image { alt: String, url: String, title: Option<String> },
    SoftBreak,
    HardBreak,
}

impl Inline {
    pub fn plain_text(&self) -> String {
        match self {
            Inline::Text(t) | Inline::Code(t) => t.clone(),
            Inline::Bold(c) | Inline::Italic(c) | Inline::BoldItalic(c) | Inline::Strike(c) => inlines_plain_text(c),
            Inline::Link { children, .. } => inlines_plain_text(children),
            Inline::Image { alt, .. } => alt.clone(),
            Inline::SoftBreak | Inline::HardBreak => " ".to_string(),
        }
    }
}

pub fn inlines_plain_text(items: &[Inline]) -> String {
    items.iter().map(Inline::plain_text).collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Align {
    None,
    Left,
    Center,
    Right,
}

#[derive(Clone, Debug)]
pub struct ListItem {
    pub indent: usize,
    pub ordered: bool,
    pub marker: String,
    pub task: Option<bool>,
    /// Byte offset of the space/x character inside `[ ]` relative to the block source.
    pub task_char_offset: Option<usize>,
    pub inlines: Vec<Inline>,
}

#[derive(Clone, Debug)]
pub enum BlockKind {
    Heading { level: u8, inlines: Vec<Inline> },
    Paragraph { inlines: Vec<Inline> },
    Quote { lines: Vec<Vec<Inline>> },
    List { ordered: bool, items: Vec<ListItem> },
    Code { language: String, code: String },
    Table { headers: Vec<Vec<Inline>>, rows: Vec<Vec<Vec<Inline>>>, aligns: Vec<Align> },
    Hr,
    Image { alt: String, url: String, title: Option<String> },
    Html { raw: String },
}

#[derive(Clone, Debug)]
pub struct Block {
    pub id: u64,
    pub start: usize,
    pub end: usize,
    pub source: String,
    pub kind: BlockKind,
}

#[derive(Clone, Debug)]
pub struct OutlineItem {
    pub level: u8,
    pub title: String,
    pub block_index: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DocStats {
    pub characters: usize,
    pub characters_no_spaces: usize,
    pub words: usize,
    pub lines: usize,
    pub paragraphs: usize,
}

#[derive(Clone, Debug)]
pub struct LinkDest {
    /// Byte range of the destination (without `<...>` brackets) in the document source.
    pub start: usize,
    pub end: usize,
    pub dest: String,
    pub image: bool,
}

#[derive(Clone, Debug)]
pub struct Document {
    pub source: String,
    pub blocks: Vec<Block>,
}

pub fn normalize_newlines(input: &str) -> String {
    input.replace("\r\n", "\n").replace('\r', "\n")
}

fn is_blank(line: &str) -> bool {
    line.trim().is_empty()
}

fn line_spans(source: &str) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    let mut pos = 0usize;
    for seg in source.split_inclusive('\n') {
        let without_nl = seg.strip_suffix('\n').unwrap_or(seg);
        let without_cr = without_nl.strip_suffix('\r').unwrap_or(without_nl);
        spans.push((pos, pos + without_cr.len()));
        pos += seg.len();
    }
    spans
}

fn heading_marker(line: &str) -> Option<(u8, &str)> {
    let trimmed = line.trim_start();
    let hashes = trimmed.chars().take_while(|c| *c == '#').count();
    if !(1..=6).contains(&hashes) {
        return None;
    }
    let rest = &trimmed[hashes..];
    if !rest.is_empty() && !rest.starts_with(' ') && !rest.starts_with('\t') {
        return None;
    }
    let mut text = rest.trim();
    let closing = text.chars().rev().take_while(|c| *c == '#').count();
    if closing > 0 {
        let without = text[..text.len() - closing].trim_end();
        if without.is_empty() || without.ends_with(' ') {
            text = without.trim();
        }
    }
    Some((hashes as u8, text))
}

fn is_setext_underline(line: &str) -> Option<u8> {
    let t = line.trim();
    if t.len() >= 1 && t.chars().all(|c| c == '=') {
        Some(1)
    } else if t.len() >= 1 && t.chars().all(|c| c == '-') {
        Some(2)
    } else {
        None
    }
}

fn is_hr(line: &str) -> bool {
    let t: String = line.chars().filter(|c| !c.is_whitespace()).collect();
    if t.len() < 3 {
        return false;
    }
    let first = t.chars().next().unwrap();
    matches!(first, '*' | '-' | '_') && t.chars().all(|c| c == first)
}

fn fence_marker(line: &str) -> Option<(char, usize)> {
    let t = line.trim_start();
    let first = t.chars().next()?;
    if first != '`' && first != '~' {
        return None;
    }
    let count = t.chars().take_while(|c| *c == first).count();
    if count >= 3 { Some((first, count)) } else { None }
}

struct ListMarker {
    indent: usize,
    ordered: bool,
    marker: String,
    content_offset: usize,
    task: Option<bool>,
    task_char_offset: Option<usize>,
}

fn parse_list_marker(line: &str) -> Option<ListMarker> {
    let mut indent = 0usize;
    let mut offset = 0usize;
    for ch in line.chars() {
        match ch {
            ' ' => { indent += 1; offset += 1; }
            '\t' => { indent += 4; offset += 1; }
            _ => break,
        }
    }
    let rest = &line[offset..];
    let (ordered, marker_len) = {
        let mut chars = rest.chars();
        let first = chars.next()?;
        if matches!(first, '-' | '+' | '*') {
            let after = chars.next()?;
            if after != ' ' && after != '\t' { return None; }
            (false, 1)
        } else if first.is_ascii_digit() {
            let digits = rest.chars().take_while(|c| c.is_ascii_digit()).count();
            if digits > 9 { return None; }
            let delim = rest[digits..].chars().next()?;
            if delim != '.' && delim != ')' { return None; }
            let after = rest[digits + 1..].chars().next()?;
            if after != ' ' && after != '\t' { return None; }
            (true, digits + 1)
        } else {
            return None;
        }
    };
    let marker = rest[..marker_len].to_string();
    let mut content_offset = offset + marker_len;
    // Skip one or more spaces after the marker.
    let after_marker = &line[content_offset..];
    let spaces = after_marker.chars().take_while(|c| *c == ' ' || *c == '\t').count();
    content_offset += spaces;
    let content = &line[content_offset..];
    let mut task = None;
    let mut task_char_offset = None;
    if content.len() >= 3 && content.starts_with('[') && content.as_bytes()[2] == b']' {
        let c = content.as_bytes()[1];
        if c == b' ' || c == b'x' || c == b'X' {
            task = Some(c != b' ');
            task_char_offset = Some(content_offset + 1);
            let after = &line[content_offset + 3..];
            let extra_spaces = after.chars().take_while(|c| *c == ' ' || *c == '\t').count();
            content_offset += 3 + extra_spaces;
        }
    }
    Some(ListMarker { indent, ordered, marker, content_offset, task, task_char_offset })
}

fn split_table_cells(line: &str) -> Vec<&str> {
    let mut s = line.trim();
    if let Some(stripped) = s.strip_prefix('|') {
        s = stripped;
    }
    if s.ends_with('|') && !s.ends_with("\\|") {
        s = &s[..s.len() - 1];
    }
    let mut cells = Vec::new();
    let mut start = 0usize;
    let bytes = s.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'\\' {
            i += 2;
            continue;
        }
        if bytes[i] == b'|' {
            cells.push(s[start..i].trim());
            start = i + 1;
        }
        i += 1;
    }
    cells.push(s[start..].trim());
    cells
}

fn parse_table_delimiter(line: &str) -> Option<Vec<Align>> {
    if !line.contains('|') && !line.contains('-') {
        return None;
    }
    let cells = split_table_cells(line);
    if cells.is_empty() {
        return None;
    }
    let mut aligns = Vec::new();
    for cell in cells {
        let c = cell.trim();
        let left = c.starts_with(':');
        let right = c.ends_with(':');
        let core = c.trim_matches(':');
        if core.is_empty() || !core.chars().all(|ch| ch == '-') {
            return None;
        }
        aligns.push(match (left, right) {
            (true, true) => Align::Center,
            (true, false) => Align::Left,
            (false, true) => Align::Right,
            _ => Align::None,
        });
    }
    Some(aligns)
}

fn is_table_header_line(line: &str) -> bool {
    line.contains('|') && !line.trim().is_empty()
}

fn is_block_start(line: &str) -> bool {
    let t = line.trim_start();
    heading_marker(line).is_some()
        || fence_marker(line).is_some()
        || is_hr(line)
        || t.starts_with('>')
        || parse_list_marker(line).is_some()
        || (t.starts_with('<') && !t.starts_with("<http") && !t.starts_with("<mailto:"))
}


struct ParsedLink {
    image: bool,
    label: String,
    dest: String,
    title: Option<String>,
    consumed: usize,
}

fn parse_link_at(rest: &str) -> Option<ParsedLink> {
    let (image, label_start) = if rest.starts_with("![") { (true, 2) } else if rest.starts_with('[') { (false, 1) } else { return None; };
    let bytes = rest.as_bytes();
    let mut i = label_start;
    let mut depth = 0usize;
    let mut label_end = None;
    while i < bytes.len() {
        if bytes[i] == b'\\' { i += 2; continue; }
        if bytes[i] == b'`' {
            let ticks = rest[i..].bytes().take_while(|b| *b == b'`').count();
            if let Some(close) = find_backtick_close(&rest[i + ticks..], ticks) {
                i += ticks + close + ticks;
                continue;
            }
        }
        match bytes[i] {
            b'[' => depth += 1,
            b']' => {
                if depth == 0 { label_end = Some(i); break; }
                depth -= 1;
            }
            _ => {}
        }
        i += 1;
    }
    let label_end = label_end?;
    let label = rest[label_start..label_end].to_string();
    let after = &rest[label_end + 1..];
    if !after.starts_with('(') { return None; }
    let tail = &after[1..];
    let tb = tail.as_bytes();
    let mut p = 0usize;
    while p < tb.len() && matches!(tb[p], b' ' | b'\t' | b'\n') { p += 1; }
    let dest = if p < tb.len() && tb[p] == b'<' {
        let start = p + 1;
        let mut q = start;
        while q < tb.len() && tb[q] != b'>' && tb[q] != b'\n' { q += 1; }
        if q >= tb.len() || tb[q] != b'>' { return None; }
        let d = tail[start..q].to_string();
        p = q + 1;
        d
    } else {
        let start = p;
        let mut paren_depth = 0usize;
        while p < tb.len() {
            match tb[p] {
                b'\\' => { p += 2; continue; }
                b'(' => paren_depth += 1,
                b')' => {
                    if paren_depth == 0 { break; }
                    paren_depth -= 1;
                }
                b' ' | b'\t' | b'\n' => break,
                _ => {}
            }
            p += 1;
        }
        if p >= tb.len() && parentheses_unclosed(tb, start, p) { return None; }
        tail[start..p].to_string()
    };
    if dest.is_empty() && !tail.starts_with("<>") && !tail.starts_with('<') {
        return None;
    }
    while p < tb.len() && matches!(tb[p], b' ' | b'\t' | b'\n') { p += 1; }
    let mut title = None;
    if p < tb.len() && matches!(tb[p], b'"' | b'\'' | b'(') {
        let close = match tb[p] { b'"' => b'"', b'\'' => b'\'', _ => b')' };
        let start = p + 1;
        let mut q = start;
        while q < tb.len() {
            if tb[q] == b'\\' { q += 2; continue; }
            if tb[q] == close { break; }
            q += 1;
        }
        if q >= tb.len() { return None; }
        title = Some(tail[start..q].to_string());
        p = q + 1;
        while p < tb.len() && matches!(tb[p], b' ' | b'\t' | b'\n') { p += 1; }
    }
    if p >= tb.len() || tb[p] != b')' { return None; }
    let consumed = (label_end + 1) + 1 + p + 1;
    Some(ParsedLink { image, label, dest, title, consumed })
}

fn parentheses_unclosed(bytes: &[u8], start: usize, end: usize) -> bool {
    let mut depth = 0i32;
    for &b in &bytes[start..end.min(bytes.len())] {
        if b == b'(' { depth += 1; }
        if b == b')' { depth -= 1; }
    }
    depth > 0
}

fn find_backtick_close(rest: &str, ticks: usize) -> Option<usize> {
    let bytes = rest.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'`' {
            let run = rest[i..].bytes().take_while(|b| *b == b'`').count();
            if run == ticks {
                return Some(i);
            }
            i += run;
        } else {
            i += 1;
        }
    }
    None
}

fn find_closing_delim<'a>(text: &'a str, delim: &str, allow_space_edges: bool) -> Option<&'a str> {
    let mut search = 0usize;
    while let Some(rel) = text[search..].find(delim) {
        let pos = search + rel;
        if pos == 0 { search = pos + delim.len(); continue; }
        let candidate = &text[..pos];
        if !allow_space_edges && (candidate.starts_with(' ') || candidate.ends_with(' ')) {
            search = pos + delim.len();
            continue;
        }
        return Some(candidate);
    }
    None
}

fn parse_inlines_rec(text: &str, depth: usize) -> Vec<Inline> {
    if depth > 8 {
        return vec![Inline::Text(text.to_string())];
    }
    let mut out: Vec<Inline> = Vec::new();
    let mut buf = String::new();
    let mut i = 0usize;
    let bytes = text.as_bytes();
    let flush = |buf: &mut String, out: &mut Vec<Inline>| {
        if !buf.is_empty() {
            out.push(Inline::Text(std::mem::take(buf)));
        }
    };
    while i < bytes.len() {
        let rest = &text[i..];
        if rest.starts_with('\\') {
            if let Some(ch) = rest[1..].chars().next() {
                buf.push(ch);
                i += 1 + ch.len_utf8();
                continue;
            }
        }
        if rest.starts_with('`') {
            let ticks = rest.bytes().take_while(|b| *b == b'`').count();
            let after = &rest[ticks..];
            if let Some(close) = find_backtick_close(after, ticks) {
                flush(&mut buf, &mut out);
                let mut code = after[..close].replace('\n', " ");
                if code.len() >= 2 && code.starts_with(' ') && code.ends_with(' ') && code.chars().any(|c| c != ' ') {
                    code = code[1..code.len() - 1].to_string();
                }
                out.push(Inline::Code(code));
                i += ticks + close + ticks;
                continue;
            }
        }
        if rest.starts_with("![") || rest.starts_with('[') {
            if let Some(link) = parse_link_at(rest) {
                flush(&mut buf, &mut out);
                if link.image {
                    out.push(Inline::Image { alt: link.label, url: link.dest, title: link.title });
                } else {
                    out.push(Inline::Link {
                        children: parse_inlines_rec(&link.label, depth + 1),
                        url: link.dest,
                        title: link.title,
                    });
                }
                i += link.consumed;
                continue;
            }
        }
        if rest.starts_with("***") || rest.starts_with("___") {
            let delim = &rest[..3];
            if let Some(inner) = find_closing_delim(&rest[3..], delim, true) {
                if !inner.is_empty() {
                    flush(&mut buf, &mut out);
                    out.push(Inline::BoldItalic(parse_inlines_rec(inner, depth + 1)));
                    i += 3 + inner.len() + 3;
                    continue;
                }
            }
        }
        if rest.starts_with("**") || rest.starts_with("__") {
            let delim = &rest[..2];
            if let Some(inner) = find_closing_delim(&rest[2..], delim, false) {
                if !inner.is_empty() {
                    flush(&mut buf, &mut out);
                    out.push(Inline::Bold(parse_inlines_rec(inner, depth + 1)));
                    i += 2 + inner.len() + 2;
                    continue;
                }
            }
        }
        if rest.starts_with("~~") {
            if let Some(inner) = find_closing_delim(&rest[2..], "~~", false) {
                if !inner.is_empty() {
                    flush(&mut buf, &mut out);
                    out.push(Inline::Strike(parse_inlines_rec(inner, depth + 1)));
                    i += 2 + inner.len() + 2;
                    continue;
                }
            }
        }
        if rest.starts_with('*') || rest.starts_with('_') {
            let ch = rest.chars().next().unwrap();
            let prev_alnum = text[..i].chars().next_back().map(|c| c.is_alphanumeric()).unwrap_or(false);
            if !(ch == '_' && prev_alnum) {
                let delim = if ch == '*' { "*" } else { "_" };
                if let Some(inner) = find_closing_delim(&rest[1..], delim, false) {
                    if !inner.is_empty() && !inner.starts_with(delim) {
                        flush(&mut buf, &mut out);
                        out.push(Inline::Italic(parse_inlines_rec(inner, depth + 1)));
                        i += 1 + inner.len() + 1;
                        continue;
                    }
                }
            }
        }
        if rest.starts_with('<') {
            if let Some(end) = rest.find('>') {
                let inner = &rest[1..end];
                if inner.starts_with("http://") || inner.starts_with("https://") || inner.starts_with("mailto:") {
                    flush(&mut buf, &mut out);
                    out.push(Inline::Link {
                        children: vec![Inline::Text(inner.to_string())],
                        url: inner.to_string(),
                        title: None,
                    });
                    i += end + 1;
                    continue;
                }
            }
        }
        if rest.starts_with('\n') {
            let hard = buf.ends_with("  ");
            if hard {
                while buf.ends_with(' ') { buf.pop(); }
            }
            flush(&mut buf, &mut out);
            out.push(if hard { Inline::HardBreak } else { Inline::SoftBreak });
            i += 1;
            continue;
        }
        let ch = rest.chars().next().unwrap();
        buf.push(ch);
        i += ch.len_utf8();
    }
    flush(&mut buf, &mut out);
    out
}

pub fn parse_inlines(text: &str) -> Vec<Inline> {
    parse_inlines_rec(text, 0)
}

pub(crate) fn parse_blocks(source: &str) -> Vec<Block> {
    let lines = line_spans(source);
    let mut blocks = Vec::new();
    let line_text = |i: usize| -> &str { &source[lines[i].0..lines[i].1] };
    let mut i = 0usize;
    while i < lines.len() {
        if is_blank(line_text(i)) {
            i += 1;
            continue;
        }
        let start_byte = lines[i].0;

        // Fenced code block
        if let Some((fence_char, fence_len)) = fence_marker(line_text(i)) {
            let mut lang = line_text(i).trim_start().trim_start_matches(fence_char).trim().to_string();
            // Drop info-string attributes and keep the first word.
            lang = lang.split_whitespace().next().unwrap_or("").to_string();
            let code_start_line = i + 1;
            let mut closing_line = None;
            for j in code_start_line..lines.len() {
                let t = line_text(j).trim();
                if t.chars().filter(|c| *c == fence_char).count() >= fence_len
                    && t.chars().all(|c| c == fence_char || c == ' ')
                {
                    closing_line = Some(j);
                    break;
                }
            }
            let end_line = closing_line.unwrap_or_else(|| lines.len().saturating_sub(1));
            let code_end_line = if closing_line.is_some() { end_line.saturating_sub(1) } else { end_line };
            let code = if code_start_line <= code_end_line && code_end_line > i {
                let s = lines[code_start_line].0;
                let e = lines[code_end_line].1;
                source[s..e].to_string()
            } else {
                String::new()
            };
            let end_byte = lines[end_line.max(i)].1;
            blocks.push(Block {
                id: start_byte as u64,
                start: start_byte,
                end: end_byte,
                source: source[start_byte..end_byte].to_string(),
                kind: BlockKind::Code { language: lang, code },
            });
            i = end_line + 1;
            continue;
        }

        // ATX heading
        if let Some((level, text)) = heading_marker(line_text(i)) {
            let end_byte = lines[i].1;
            blocks.push(Block {
                id: start_byte as u64,
                start: start_byte,
                end: end_byte,
                source: source[start_byte..end_byte].to_string(),
                kind: BlockKind::Heading { level, inlines: parse_inlines(text) },
            });
            i += 1;
            continue;
        }

        // Setext heading
        if i + 1 < lines.len() {
            if let Some(level) = is_setext_underline(line_text(i + 1)) {
                let text = line_text(i).trim();
                let end_byte = lines[i + 1].1;
                blocks.push(Block {
                    id: start_byte as u64,
                    start: start_byte,
                    end: end_byte,
                    source: source[start_byte..end_byte].to_string(),
                    kind: BlockKind::Heading { level, inlines: parse_inlines(text) },
                });
                i += 2;
                continue;
            }
        }

        // Horizontal rule
        if is_hr(line_text(i)) {
            let end_byte = lines[i].1;
            blocks.push(Block {
                id: start_byte as u64,
                start: start_byte,
                end: end_byte,
                source: source[start_byte..end_byte].to_string(),
                kind: BlockKind::Hr,
            });
            i += 1;
            continue;
        }

        // GFM table
        if i + 1 < lines.len() && is_table_header_line(line_text(i)) {
            if let Some(aligns) = parse_table_delimiter(line_text(i + 1)) {
                let header_cells = split_table_cells(line_text(i));
                let col_count = header_cells.len().max(aligns.len());
                let mut headers: Vec<Vec<Inline>> = header_cells.iter().map(|c| parse_inlines(c.trim())).collect();
                while headers.len() < col_count { headers.push(Vec::new()); }
                let mut aligns = aligns;
                while aligns.len() < col_count { aligns.push(Align::None); }
                let mut j = i + 2;
                let mut rows: Vec<Vec<Vec<Inline>>> = Vec::new();
                while j < lines.len() && !is_blank(line_text(j)) && line_text(j).contains('|') {
                    let mut row: Vec<Vec<Inline>> = split_table_cells(line_text(j)).iter().map(|c| parse_inlines(c.trim())).collect();
                    while row.len() < col_count { row.push(Vec::new()); }
                    row.truncate(col_count);
                    rows.push(row);
                    j += 1;
                }
                let end_byte = lines[j - 1].1;
                blocks.push(Block {
                    id: start_byte as u64,
                    start: start_byte,
                    end: end_byte,
                    source: source[start_byte..end_byte].to_string(),
                    kind: BlockKind::Table { headers, rows, aligns },
                });
                i = j;
                continue;
            }
        }

        // Blockquote (optionally multi-line)
        if line_text(i).trim_start().starts_with('>') {
            let mut quote_lines: Vec<Vec<Inline>> = Vec::new();
            let mut j = i;
            while j < lines.len() {
                let t = line_text(j).trim_start();
                if let Some(rest) = t.strip_prefix('>') {
                    let rest = rest.strip_prefix(' ').unwrap_or(rest);
                    quote_lines.push(parse_inlines(rest));
                    j += 1;
                } else if !is_blank(t) && j > i {
                    // Lazy continuation belongs to the quote.
                    quote_lines.push(parse_inlines(t));
                    j += 1;
                } else {
                    break;
                }
            }
            let end_byte = lines[j - 1].1;
            blocks.push(Block {
                id: start_byte as u64,
                start: start_byte,
                end: end_byte,
                source: source[start_byte..end_byte].to_string(),
                kind: BlockKind::Quote { lines: quote_lines },
            });
            i = j;
            continue;
        }

        // Lists
        if let Some(first) = parse_list_marker(line_text(i)) {
            let ordered = first.ordered;
            let mut items: Vec<ListItem> = Vec::new();
            let mut j = i;
            while j < lines.len() {
                let line = line_text(j);
                if is_blank(line) {
                    break;
                }
                if let Some(marker) = parse_list_marker(line) {
                    let text = &line[marker.content_offset..];
                    items.push(ListItem {
                        indent: marker.indent,
                        ordered: marker.ordered,
                        marker: marker.marker,
                        task: marker.task,
                        task_char_offset: marker.task_char_offset.map(|off| (lines[j].0 - start_byte) + off),
                        inlines: parse_inlines(text.trim_end()),
                    });
                    j += 1;
                } else if line.starts_with("  ") || line.starts_with('\t') {
                    // Indented continuation line appended to the current item.
                    if let Some(last) = items.last_mut() {
                        let prev = inlines_plain_text(&last.inlines);
                        last.inlines = parse_inlines(&format!("{} {}", prev, line.trim()));
                        j += 1;
                    } else {
                        break;
                    }
                } else {
                    break;
                }
            }
            let end_byte = lines[j - 1].1;
            blocks.push(Block {
                id: start_byte as u64,
                start: start_byte,
                end: end_byte,
                source: source[start_byte..end_byte].to_string(),
                kind: BlockKind::List { ordered, items },
            });
            i = j;
            continue;
        }

        // HTML block: keep it visible as untrusted raw text, never execute it.
        if line_text(i).trim_start().starts_with('<')
            && !line_text(i).trim_start().starts_with("<http")
            && !line_text(i).trim_start().starts_with("<mailto:")
        {
            let mut j = i;
            while j < lines.len() && !is_blank(line_text(j)) {
                j += 1;
            }
            let end_byte = lines[j - 1].1;
            blocks.push(Block {
                id: start_byte as u64,
                start: start_byte,
                end: end_byte,
                source: source[start_byte..end_byte].to_string(),
                kind: BlockKind::Html { raw: source[start_byte..end_byte].to_string() },
            });
            i = j;
            continue;
        }

        // Paragraph (or a standalone image).
        let mut j = i + 1;
        while j < lines.len() {
            if is_blank(line_text(j)) || is_block_start(line_text(j)) {
                break;
            }
            // A table delimiter following this line starts a table only at block start.
            j += 1;
        }
        let end_byte = lines[j - 1].1;
        let raw = &source[start_byte..end_byte];
        let inlines = parse_inlines(raw);
        // Only classify as an image block when the paragraph contains nothing but that image.
        let non_space: Vec<&Inline> = inlines
            .iter()
            .filter(|x| !matches!(x, Inline::Text(t) if t.trim().is_empty()))
            .collect();
        let kind = if non_space.len() == 1 {
            if let Inline::Image { alt, url, title } = non_space[0] {
                BlockKind::Image { alt: alt.clone(), url: url.clone(), title: title.clone() }
            } else {
                BlockKind::Paragraph { inlines }
            }
        } else {
            BlockKind::Paragraph { inlines }
        };
        blocks.push(Block {
            id: start_byte as u64,
            start: start_byte,
            end: end_byte,
            source: raw.to_string(),
            kind,
        });
        i = j;
    }
    blocks
}

impl Document {
    pub fn new(source: impl Into<String>) -> Self {
        let source = normalize_newlines(&source.into());
        let blocks = parse_blocks(&source);
        Self { source, blocks }
    }

    pub fn replace_block_source(&self, block_index: usize, new_source: &str) -> Option<String> {
        let block = self.blocks.get(block_index)?;
        let mut out = String::with_capacity(self.source.len() + new_source.len());
        out.push_str(&self.source[..block.start]);
        out.push_str(&new_source.replace("\r\n", "\n").replace('\r', "\n"));
        out.push_str(&self.source[block.end..]);
        Some(out)
    }

    pub fn toggle_task(&self, block_index: usize, item_index: usize) -> Option<String> {
        let block = self.blocks.get(block_index)?;
        let BlockKind::List { items, .. } = &block.kind else { return None; };
        let item = items.get(item_index)?;
        let offset = item.task_char_offset?;
        let mut block_source = block.source.clone();
        let mut bytes = block_source.as_bytes().to_vec();
        if offset >= bytes.len() { return None; }
        bytes[offset] = if bytes[offset] == b' ' { b'x' } else { b' ' };
        block_source = String::from_utf8(bytes).ok()?;
        self.replace_block_source(block_index, &block_source)
    }

    pub fn outline(&self) -> Vec<OutlineItem> {
        Self::outline_from(&self.blocks)
    }

    pub(crate) fn outline_from(blocks: &[Block]) -> Vec<OutlineItem> {
        blocks
            .iter()
            .enumerate()
            .filter_map(|(block_index, block)| match &block.kind {
                BlockKind::Heading { level, inlines } => Some(OutlineItem {
                    level: *level,
                    title: inlines_plain_text(inlines),
                    block_index,
                }),
                _ => None,
            })
            .collect()
    }

    pub fn stats(&self) -> DocStats {
        Self::stats_from(&self.source, &self.blocks)
    }

    pub(crate) fn stats_from(source: &str, blocks: &[Block]) -> DocStats {
        let characters = source.chars().count();
        let characters_no_spaces = source.chars().filter(|c| !c.is_whitespace()).count();
        let words = source.split_whitespace().count();
        let lines = if source.is_empty() { 0 } else { source.lines().count() };
        let paragraphs = blocks.iter().filter(|b| matches!(b.kind, BlockKind::Paragraph { .. })).count();
        DocStats { characters, characters_no_spaces, words, lines, paragraphs }
    }

    pub fn find_matches(&self, query: &str, case_sensitive: bool) -> Vec<Range<usize>> {
        if query.is_empty() {
            return Vec::new();
        }
        let (hay, needle) = if case_sensitive {
            (self.source.clone(), query.to_string())
        } else {
            (self.source.to_lowercase(), query.to_lowercase())
        };
        let mut out = Vec::new();
        let mut from = 0usize;
        while let Some(rel) = hay[from..].find(&needle) {
            let start = from + rel;
            let end = start + needle.len();
            out.push(start..end);
            from = end.max(start + 1);
        }
        out
    }

    pub fn replace_all(&self, query: &str, replacement: &str, case_sensitive: bool) -> (String, usize) {
        if query.is_empty() {
            return (self.source.clone(), 0);
        }
        if case_sensitive {
            let count = self.source.matches(query).count();
            (self.source.replace(query, replacement), count)
        } else {
            let mut out = String::with_capacity(self.source.len());
            let mut count = 0usize;
            // Match per Unicode scalar; byte offsets from a lowercased copy are never
            // used to slice the original text (UTF-8 boundaries can differ).
            let chars: Vec<char> = self.source.chars().collect();
            let needle_chars: Vec<char> = query.to_lowercase().chars().collect();
            let mut i = 0usize;
            while i < chars.len() {
                if !needle_chars.is_empty()
                    && i + needle_chars.len() <= chars.len()
                    && chars[i..i + needle_chars.len()]
                        .iter()
                        .flat_map(|c| c.to_lowercase())
                        .eq(needle_chars.iter().copied())
                {
                    out.push_str(replacement);
                    i += needle_chars.len();
                    count += 1;
                } else {
                    out.push(chars[i]);
                    i += 1;
                }
            }
            (out, count)
        }
    }

    /// Find Markdown link/image destinations (outside fenced code blocks) for import rewriting.
    pub fn link_destinations(&self) -> Vec<LinkDest> {
        Self::link_destinations_from(&self.blocks)
    }

    pub(crate) fn link_destinations_from(blocks: &[Block]) -> Vec<LinkDest> {
        let mut out = Vec::new();
        for block in blocks {
            if matches!(block.kind, BlockKind::Code { .. } | BlockKind::Hr | BlockKind::Html { .. }) {
                continue;
            }
            let mut found = scan_link_destinations(&block.source);
            for item in &mut found {
                item.start += block.start;
                item.end += block.start;
            }
            out.extend(found);
        }
        out.sort_by_key(|d| d.start);
        out
    }
}

fn scan_link_destinations(text: &str) -> Vec<LinkDest> {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'\\' { i += 2; continue; }
        if bytes[i] == b'`' {
            let ticks = text[i..].bytes().take_while(|b| *b == b'`').count();
            if let Some(close) = find_backtick_close(&text[i + ticks..], ticks) {
                i += ticks + close + ticks;
                continue;
            }
        }
        if (bytes[i] == b'!' && text[i..].starts_with("![")) || bytes[i] == b'[' {
            let rest = &text[i..];
            if let Some(link) = parse_link_at(rest) {
                // Locate the destination range relative to `rest`.
                if let Some((ds, de)) = link_destination_range(rest, link.image) {
                    out.push(LinkDest {
                        start: i + ds,
                        end: i + de,
                        dest: link.dest.clone(),
                        image: link.image,
                    });
                }
                i += link.consumed;
                continue;
            }
        }
        i += 1;
    }
    out
}

fn link_destination_range(rest: &str, _image: bool) -> Option<(usize, usize)> {
    // Skip label, find "](“.
    let bytes = rest.as_bytes();
    let label_start = if rest.starts_with("![") { 2 } else { 1 };
    let mut i = label_start;
    let mut depth = 0usize;
    let mut close = None;
    while i < bytes.len() {
        if bytes[i] == b'\\' { i += 2; continue; }
        match bytes[i] {
            b'[' => depth += 1,
            b']' => {
                if depth == 0 { close = Some(i); break; }
                depth -= 1;
            }
            _ => {}
        }
        i += 1;
    }
    let close = close?;
    if bytes.get(close + 1) != Some(&b'(') { return None; }
    let mut p = close + 2;
    while p < bytes.len() && matches!(bytes[p], b' ' | b'\t' | b'\n') { p += 1; }
    if p < bytes.len() && bytes[p] == b'<' {
        let start = p + 1;
        let rel = rest[start..].find('>')?;
        return Some((start, start + rel));
    }
    let start = p;
    let mut paren = 0usize;
    while p < bytes.len() {
        match bytes[p] {
            b'\\' => { p += 2; continue; }
            b'(' => paren += 1,
            b')' => {
                if paren == 0 { break; }
                paren -= 1;
            }
            b' ' | b'\t' | b'\n' => break,
            _ => {}
        }
        p += 1;
    }
    Some((start, p))
}

impl BlockKind {
    pub fn name(&self) -> &'static str {
        match self {
            BlockKind::Heading { .. } => "heading",
            BlockKind::Paragraph { .. } => "paragraph",
            BlockKind::Quote { .. } => "quote",
            BlockKind::List { .. } => "list",
            BlockKind::Code { .. } => "code",
            BlockKind::Table { .. } => "table",
            BlockKind::Hr => "rule",
            BlockKind::Image { .. } => "image",
            BlockKind::Html { .. } => "html",
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_basic_blocks_and_inlines() {
        let doc = Document::new(
            "# 标题 **粗体**\n\n段落 with *italic* and `code` and [link](https://example.com \"t\").\n\n- [ ] 任务一\n- [x] 任务二\n\n```rust\nfn main() {}\n```\n\n| A | B |\n| :- | -: |\n| 1 | 2 |\n",
        );
        assert_eq!(doc.blocks.len(), 5);
        assert!(matches!(doc.blocks[0].kind, BlockKind::Heading { level: 1, .. }));
        let BlockKind::Paragraph { inlines } = &doc.blocks[1].kind else { panic!() };
        assert!(inlines.iter().any(|i| matches!(i, Inline::Italic(_))));
        assert!(inlines.iter().any(|i| matches!(i, Inline::Code(c) if c == "code")));
        assert!(inlines.iter().any(|i| matches!(i, Inline::Link { url, .. } if url == "https://example.com")));
        let BlockKind::List { items, .. } = &doc.blocks[2].kind else { panic!() };
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].task, Some(false));
        assert_eq!(items[1].task, Some(true));
        assert!(matches!(doc.blocks[3].kind, BlockKind::Code { ref language, .. } if language == "rust"));
        let BlockKind::Table { headers, rows, aligns } = &doc.blocks[4].kind else { panic!() };
        assert_eq!(headers.len(), 2);
        assert_eq!(rows.len(), 1);
        assert_eq!(aligns, &vec![Align::Left, Align::Right]);
    }

    #[test]
    fn replace_block_preserves_other_bytes_and_toggles_task() {
        let source = "# A\n\nparagraph one\n\n- [ ] todo\n";
        let doc = Document::new(source);
        let replaced = doc.replace_block_source(1, "paragraph **two**").unwrap();
        assert_eq!(replaced, "# A\n\nparagraph **two**\n\n- [ ] todo\n");
        let toggled = doc.toggle_task(2, 0).unwrap();
        assert_eq!(toggled, "# A\n\nparagraph one\n\n- [x] todo\n");
    }

    #[test]
    fn extracts_link_destinations_with_offsets() {
        let source = "![a](assets/a.png) and [b](docs/b.pdf \"title\")\n";
        let doc = Document::new(source);
        let links = doc.link_destinations();
        assert_eq!(links.len(), 2);
        assert_eq!(links[0].dest, "assets/a.png");
        assert_eq!(&source[links[0].start..links[0].end], "assets/a.png");
        assert!(links[0].image);
        assert_eq!(links[1].dest, "docs/b.pdf");
        assert_eq!(&source[links[1].start..links[1].end], "docs/b.pdf");
    }

    #[test]
    fn stats_outline_and_replace() {
        let doc = Document::new("# One\n\ntext text\n\n## Two\n");
        let outline = doc.outline();
        assert_eq!(outline.len(), 2);
        assert_eq!(outline[1].title, "Two");
        assert_eq!(doc.stats().paragraphs, 1);
        let (out, count) = doc.replace_all("text", "word", false);
        assert_eq!(count, 2);
        assert!(out.contains("word word"));
    }

    #[test]
    fn case_insensitive_replace_handles_cjk_and_utf8_boundaries() {
        let doc = Document::new("# 中文 Markdown 标题\n\n这是 markdown 正文，还有 MARKDOWN。\n");
        let (out, count) = doc.replace_all("Markdown", "MDX", false);
        assert_eq!(count, 3);
        assert_eq!(out, "# 中文 MDX 标题\n\n这是 MDX 正文，还有 MDX。\n");
    }
}
