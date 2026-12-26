//! Resolve images for a self-contained export without following remote links.
use image::{ImageFormat, ImageReader};
use mdpack_core::{DocKind, MdzDocument, util::percent_decode};
use resvg::{tiny_skia, usvg};
use std::{
    fs,
    io::{Cursor, Read},
    path::Path,
};

const MAX_BYTES: u64 = 32 << 20;
const MAX_PIXELS: u64 = 32_000_000;

pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
    pub extension: &'static str,
}

fn source(doc: &MdzDocument, url: &str) -> Option<Vec<u8>> {
    if doc.kind == DocKind::Mdz {
        let (key, size) = doc.resource_info(url)?;
        if size > MAX_BYTES {
            return None;
        }
        return doc.read_resource_bytes(&key).ok()?;
    }
    let base = doc.path.as_ref()?.parent()?.canonicalize().ok()?;
    let decoded = percent_decode(url.split(['?', '#']).next()?);
    if decoded.contains(':')
        || decoded.starts_with(['/', '\\'])
        || Path::new(&decoded).components().any(|p| p == std::path::Component::ParentDir)
    {
        return None;
    }
    let path = base.join(decoded).canonicalize().ok()?;
    if !path.starts_with(&base) || !path.is_file() {
        return None;
    }
    let file = fs::File::open(path).ok()?;
    if file.metadata().ok()?.len() > MAX_BYTES {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(MAX_BYTES + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= MAX_BYTES).then_some(bytes)
}

pub fn load(doc: &MdzDocument, url: &str) -> Option<Picture> {
    let data = source(doc, url)?;
    let Ok(format) = image::guess_format(&data) else {
        return rasterize_svg(&data);
    };
    if !matches!(format, ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::Bmp | ImageFormat::Gif | ImageFormat::WebP)
    {
        return None;
    }
    let reader = || ImageReader::with_format(Cursor::new(&data), format);
    let (width, height) = reader().into_dimensions().ok()?;
    if width == 0 || height == 0 || u64::from(width) * u64::from(height) > MAX_PIXELS {
        return None;
    }
    // Decode before giving anything to Office. GIFs use their first frame.
    let image = reader().decode().ok()?;
    if matches!(format, ImageFormat::Jpeg | ImageFormat::Png) {
        let extension = if format == ImageFormat::Jpeg { "jpg" } else { "png" };
        return Some(Picture { width, height, data, extension });
    }
    let mut buffer = Cursor::new(Vec::new());
    image.write_to(&mut buffer, ImageFormat::Png).ok()?;
    Some(Picture { width, height, data: buffer.into_inner(), extension: "png" })
}

fn rasterize_svg(data: &[u8]) -> Option<Picture> {
    let xml = std::str::from_utf8(data).ok()?;
    if !xml.contains("<svg") {
        return None;
    }
    let mut opts = usvg::Options::default();
    opts.image_href_resolver.resolve_string = Box::new(|_, _| None);
    opts.image_href_resolver.resolve_data = Box::new(|_, _, _| None);
    if xml.contains("<text") {
        opts.fontdb_mut().load_system_fonts();
    }
    let tree = usvg::Tree::from_str(xml, &opts).ok()?;
    let (w, h) = (tree.size().width(), tree.size().height());
    let scale = (2048.0 / w.max(h)).min(2.0);
    let mut pixmap = tiny_skia::Pixmap::new((w * scale).ceil() as u32, (h * scale).ceil() as u32)?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    Some(Picture { width: w.ceil() as u32, height: h.ceil() as u32, data: pixmap.encode_png().ok()?, extension: "png" })
}
