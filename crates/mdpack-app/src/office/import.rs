//! Import only the main story into an unsaved MDZ. Never execute Office or
//! extract its files to disk. Ignore macros, external image sources and OLE.
use craft_wordmodel::{Block, Document, InlineObject, Paragraph, numbering::Counters, para::OBJ};
use mdpack_core::{CoreError, MdzDocument, Result, i18n::tr, util::encode_markdown_path};
use std::{collections::HashMap, fs::File, io::Read, path::Path};

const MAX_FILE: u64 = 64 << 20;
const MAX_TEXT: usize = 16 << 20;

fn limit() -> CoreError {
    CoreError::Limit(tr("Office 文件过大，无法导入", "Office document too large to import").into())
}

pub fn open(path: &Path) -> Result<MdzDocument> {
    let file = File::open(path)?;
    if file.metadata()?.len() > MAX_FILE {
        return Err(limit());
    }
    let mut bytes = Vec::new();
    file.take(MAX_FILE + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_FILE {
        return Err(limit());
    }
    let unsupported = || {
        CoreError::Unsupported(
            tr(
                "无法读取该文件，请用 Word 或 WPS 另存为未加密的 .docx 后导入",
                "Cannot read this file. Save an unencrypted .docx in Word or WPS and try again.",
            )
            .into(),
        )
    };
    // Kingsoft Writer uses the Word binary container for many .wps files.
    let doc = if bytes.starts_with(b"PK\x03\x04") {
        craft_docx::read(&bytes).map_err(|_| unsupported())?
    } else if bytes.starts_with(b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1") {
        craft_doc_binary::read(&bytes).map_err(|_| unsupported())?
    } else {
        return Err(unsupported());
    };
    let title = path.file_stem().and_then(|s| s.to_str()).unwrap_or(tr("导入文档", "Imported"));
    let mut reader = Reader {
        doc: &doc,
        output: MdzDocument::new_untitled(title),
        images: HashMap::new(),
        counters: Counters::default(),
        media_bytes: 0,
    };
    let mut text = String::new();
    for block in &doc.body {
        match block.as_ref() {
            Block::Para(p) => {
                let props = doc.styles.resolve_para(&p.props);
                let line = reader.paragraph(p)?;
                if line.trim().is_empty() {
                    continue;
                }
                if let Some(level) = props.outline_level.filter(|l| *l < 6) {
                    text.push_str(&"#".repeat(1 + level as usize));
                    text.push(' ');
                } else if let Some(num) = props.numbering.filter(|n| n.num != 0) {
                    text.push_str(&"  ".repeat(usize::from(num.level.min(8))));
                    let label = reader.counters.next_label(&doc.numbering, num.num, num.level);
                    if let Some((label, _)) =
                        label.filter(|(s, _)| s.trim_end_matches(['.', ')']).parse::<u32>().is_ok())
                    {
                        text.push_str(label.trim_end_matches(['.', ')']));
                        text.push_str(". ");
                    } else {
                        text.push_str("- ");
                    }
                } else if p.props.style.as_deref() == Some("Quote") {
                    text.push_str("> ");
                }
                let mut line = line.as_str();
                for (mark, prefix) in [("☑  ", "- [x] "), ("☐  ", "- [ ] "), ("•  ", "- ")] {
                    if let Some(rest) = line.strip_prefix(mark) {
                        text.push_str(prefix);
                        line = rest;
                        break;
                    }
                }
                text.push_str(line);
                text.push('\n');
            }
            Block::Table(table) => {
                let cols = table.cols();
                if cols == 0 || cols > craft_wordmodel::table::MAX_COLS {
                    return Err(limit());
                }
                for (i, row) in table.rows.iter().enumerate() {
                    text.push('|');
                    for cell in &row.cells {
                        text.push(' ');
                        for block in &cell.blocks {
                            if let Some(p) = block.as_para() {
                                text.push_str(&reader.paragraph(p)?.replace('\n', " "));
                                text.push(' ');
                            }
                        }
                        text.push('|');
                    }
                    for _ in row.cells.len()..cols {
                        text.push_str(" |");
                    }
                    text.push('\n');
                    if i == 0 {
                        text.push_str(&"| --- ".repeat(cols));
                        text.push_str("|\n");
                    }
                    if text.len() > MAX_TEXT {
                        return Err(limit());
                    }
                }
            }
        }
        text.push('\n');
        if text.len() > MAX_TEXT {
            return Err(limit());
        }
    }
    if text.trim().is_empty() {
        return Err(unsupported());
    }
    let mut imported = MdzDocument::new_from_markdown_text(title, &text);
    imported.added_assets = reader.output.added_assets;
    Ok(imported)
}

struct Reader<'a> {
    doc: &'a Document,
    output: MdzDocument,
    images: HashMap<String, String>,
    counters: Counters,
    media_bytes: u64,
}

impl Reader<'_> {
    fn object(&mut self, object: &InlineObject) -> Result<String> {
        let InlineObject::Image { media, alt, .. } = object else {
            return Ok(escape(object.plain_text()));
        };
        let Some(bytes) = self.doc.media.get(media) else {
            return Ok(escape(alt));
        };
        let ext = match image::guess_format(bytes) {
            Ok(image::ImageFormat::Png) => "png",
            Ok(image::ImageFormat::Jpeg) => "jpg",
            Ok(image::ImageFormat::Gif) => "gif",
            Ok(image::ImageFormat::WebP) => "webp",
            Ok(image::ImageFormat::Bmp) => "bmp",
            _ => return Ok(escape(alt)),
        };
        if !self.images.contains_key(media) {
            self.media_bytes += bytes.len() as u64;
            if self.media_bytes > MAX_FILE {
                return Err(limit());
            }
            let name = format!("image-{}.{ext}", self.images.len() + 1);
            let key = self.output.add_asset_from_bytes(&name, bytes.as_ref().clone())?;
            self.images.insert(media.clone(), encode_markdown_path(&key));
        }
        let label = escape(alt).replace('\n', " ");
        Ok(format!("![{label}]({})", self.images[media]))
    }

    fn paragraph(&mut self, p: &Paragraph) -> Result<String> {
        let mut out = String::new();
        let mut objects = p.objects.iter();
        for (range, style) in p.run_ranges() {
            let text = p.text.get(range).ok_or_else(limit)?;
            if style.del.is_some() || style.hidden == Some(true) {
                for _ in text.matches(OBJ) {
                    objects.next();
                }
                continue;
            }
            for (i, segment) in text.split(OBJ).enumerate() {
                if i > 0
                    && let Some(obj) = objects.next()
                {
                    out.push_str(&self.object(obj)?);
                }
                if segment.is_empty() {
                    continue;
                }
                let mut content = escape(segment);
                if !content.trim().is_empty() {
                    if style.bold == Some(true) {
                        content = format!("**{content}**");
                    }
                    if style.italic == Some(true) {
                        content = format!("*{content}*");
                    }
                    if style.strike == Some(true) {
                        content = format!("~~{content}~~");
                    }
                    if let Some(link) = &style.link
                        && super::web_link(link)
                        && !link.contains(['(', ')', '|', ' '])
                    {
                        content = format!("[{content}]({link})");
                    }
                }
                out.push_str(&content);
            }
            if out.len() > MAX_TEXT {
                return Err(limit());
            }
        }
        Ok(out)
    }
}

fn escape(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        match c {
            '\n' | '\r' | '\x0b' | '\x0c' => out.push_str("  \n"),
            '\\' | '[' | ']' | '|' | '*' | '_' | '~' | '`' | '<' | '>' | '#' => {
                out.push('\\');
                out.push(c);
            }
            '\t' => out.push(c),
            _ if !c.is_control() => out.push(c),
            _ => {}
        }
    }
    out
}
