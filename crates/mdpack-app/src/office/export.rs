//! Build a fresh Office document from the live Markdown snapshot. Never carry
//! macros, embedded executables or linked pictures across from an imported file.
use super::picture;
use craft_wordmodel::{
    Align, Block, CharProps, Document, InlineObject, Paragraph, Rgb, Table, TextColor,
    props::{Border, Borders, Underline},
    table::{MAX_COLS, MAX_ROWS},
};
use mdpack_core::{BlockKind, CoreError, Inline, MdzDocument, Result, i18n::tr, markdown};
use std::{collections::HashMap, sync::Arc};

const ACCENT: TextColor = TextColor::Rgb(Rgb(40, 84, 155));

struct Writer<'a> {
    source: &'a MdzDocument,
    doc: Document,
    pictures: HashMap<String, Option<(String, f32, f32)>>,
    skipped: usize,
}

fn code_style() -> CharProps {
    CharProps { font: Some("Consolas".into()), size: Some(10.5), ..Default::default() }
}

impl Writer<'_> {
    fn image(&mut self, p: &mut Paragraph, alt: &str, url: &str, width: f32) {
        let item = self.pictures.entry(url.into()).or_insert_with(|| {
            let image = picture::load(self.source, url)?;
            let key = self.doc.add_media(image.data, image.extension);
            Some((key, image.width as f32, image.height as f32))
        });
        if let Some((media, w, h)) = item {
            let scale = (width / *w).min(640.0 / *h).min(0.75);
            p.push_object(
                InlineObject::Image {
                    media: media.clone(),
                    alt: alt.into(),
                    w: *w * scale,
                    h: *h * scale,
                    crop: [0.; 4],
                    float: Default::default(),
                    fx: Default::default(),
                    ole: None,
                },
                &CharProps::default(),
            );
        } else {
            self.skipped += 1;
            let label = if alt.is_empty() { tr("图片", "Image") } else { alt };
            p.push_text(&format!("[{label}]"), &CharProps::default());
        }
    }

    fn inline(&mut self, p: &mut Paragraph, items: &[Inline], style: &CharProps, width: f32) {
        for item in items {
            match item {
                Inline::Text(t) => {
                    p.push_text(t, style);
                }
                Inline::SoftBreak => {
                    p.push_text(" ", style);
                }
                Inline::HardBreak => {
                    p.push_text("\n", style);
                }
                Inline::Code(t) => {
                    let mut code = style.clone();
                    code.overlay(&code_style());
                    p.push_text(t, &code);
                }
                Inline::Image { alt, url, .. } => self.image(p, alt, url, width),
                Inline::Link { children, url, .. } => {
                    let mut link = style.clone();
                    if super::web_link(url) {
                        link.link = Some(url.clone());
                        link.color = Some(ACCENT);
                        link.underline = Some(Underline::Single);
                    }
                    self.inline(p, children, &link, width);
                }
                Inline::Bold(c) | Inline::BoldItalic(c) | Inline::Italic(c) | Inline::Strike(c) => {
                    let mut nested = style.clone();
                    if matches!(item, Inline::Bold(_) | Inline::BoldItalic(_)) {
                        nested.bold = Some(true);
                    }
                    if matches!(item, Inline::Italic(_) | Inline::BoldItalic(_)) {
                        nested.italic = Some(true);
                    }
                    if matches!(item, Inline::Strike(_)) {
                        nested.strike = Some(true);
                    }
                    self.inline(p, c, &nested, width);
                }
            }
        }
    }

    fn paragraph(&mut self, p: Paragraph) {
        self.doc.body.push(Arc::new(Block::Para(p)));
    }

    fn block(&mut self, block: &BlockKind) -> Result<()> {
        let mut p = Paragraph::new();
        let width = self.doc.last_section.text_width();
        let normal = CharProps::default();
        match block {
            BlockKind::Heading { level, inlines } => {
                p = p.styled(&format!("Heading{level}"));
                self.inline(&mut p, inlines, &normal, width);
            }
            BlockKind::Paragraph { inlines } => self.inline(&mut p, inlines, &normal, width),
            BlockKind::Image { alt, url, .. } => {
                p.props.align = Some(Align::Center);
                self.image(&mut p, alt, url, width);
            }
            BlockKind::Quote { lines } => {
                p = p.styled("Quote");
                p.props.indent_left = Some(18.);
                for (i, line) in lines.iter().enumerate() {
                    if i != 0 {
                        p.push_text("\n", &normal);
                    }
                    self.inline(&mut p, line, &normal, width - 18.);
                }
            }
            BlockKind::List { items, .. } => {
                for item in items {
                    let mut line = Paragraph::new();
                    let indent = 18. + item.indent.min(20) as f32 * 6.;
                    line.props.indent_left = Some(indent);
                    line.props.indent_first = Some(-16.);
                    line.props.space_after = Some(4.);
                    let prefix = match item.task {
                        Some(true) => "☑",
                        Some(false) => "☐",
                        None if item.ordered => item.marker.as_str(),
                        None => "•",
                    };
                    line.push_text(&format!("{prefix}  "), &normal);
                    self.inline(&mut line, &item.inlines, &normal, width - indent);
                    self.paragraph(line);
                }
                return Ok(());
            }
            BlockKind::Html { raw: code } | BlockKind::Code { code, .. } => {
                p = Paragraph::with_text(code.trim_end_matches('\n'), code_style());
                p.props.shading = Some(Rgb(242, 245, 249));
                p.props.indent_left = Some(8.);
            }
            BlockKind::Hr => {
                p.props.align = Some(Align::Center);
                p.push_text("──────────────", &CharProps { color: Some(ACCENT), ..normal });
            }
            BlockKind::Table { headers, rows, aligns } => {
                let n = headers.len();
                if n == 0 || n > MAX_COLS || rows.len() >= MAX_ROWS || n * (rows.len() + 1) > 100_000 {
                    return Err(CoreError::Limit(
                        tr("表格过大，请拆分后导出", "Split the large table before exporting").into(),
                    ));
                }
                let mut table = Table::new(rows.len() + 1, n, width);
                table.props.cell_margins = Some([0., 6., 0., 6.]);
                table.props.borders =
                    Some(Borders::all(Border { color: Some(Rgb(158, 177, 201)), ..Border::single(0.5) }));
                let cell_width = (width / n as f32 - 12.).max(6.);
                for (index, row) in std::iter::once(headers).chain(rows).enumerate() {
                    let target = &mut table.rows[index];
                    target.props.header = index == 0;
                    for (i, (cell, data)) in target.cells.iter_mut().zip(row).enumerate() {
                        let mut text = Paragraph::new();
                        text.props.space_before = Some(3.);
                        text.props.space_after = Some(3.);
                        text.props.align = Some(match aligns.get(i) {
                            Some(markdown::Align::Right) => Align::Right,
                            Some(markdown::Align::Center) => Align::Center,
                            _ => Align::Left,
                        });
                        let mut style = normal.clone();
                        if index == 0 {
                            style.bold = Some(true);
                            cell.props.shading = Some(Rgb(228, 237, 250));
                        }
                        self.inline(&mut text, data, &style, cell_width);
                        cell.blocks = vec![Arc::new(Block::Para(text))];
                    }
                }
                self.doc.body.push(Arc::new(Block::Table(table)));
                return Ok(());
            }
        }
        self.paragraph(p);
        Ok(())
    }
}

pub(super) fn build(source: &MdzDocument) -> Result<(Document, usize)> {
    // A block being edited can be newer than source.blocks.
    let mut writer = Writer { source, doc: Document::new(), pictures: HashMap::new(), skipped: 0 };
    writer.doc.core.title = source.title.clone();
    writer.doc.last_section.page_w = 595.28;
    writer.doc.last_section.page_h = 841.89;
    writer.doc.last_section.margin_top = 46.;
    writer.doc.last_section.margin_bottom = 46.;
    let defaults = &mut Arc::make_mut(&mut writer.doc.styles).default_chr;
    defaults.font = Some("Calibri".into());
    defaults.font_ea = Some("Microsoft YaHei".into());
    writer.doc.body.clear();
    if source.is_plain_text() {
        for line in source.source.split('\n') {
            writer.paragraph(Paragraph::with_text(line, CharProps::default()));
        }
    } else {
        for block in mdpack_core::Document::new(&source.source).blocks {
            writer.block(&block.kind)?;
        }
    }
    writer.doc.ensure_nonempty();
    Ok((writer.doc, writer.skipped))
}
