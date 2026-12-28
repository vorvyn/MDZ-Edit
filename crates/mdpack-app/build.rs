use resvg::{
    tiny_skia::{Pixmap, Transform},
    usvg,
};
use std::{env, fs, path::PathBuf};

// PNG-backed ICO entries are supported by the Windows 10+ shell and LoadImageW.
fn package_icon(source: &[u8], name: &str, out: &std::path::Path) {
    let tree = usvg::Tree::from_data(source, &usvg::Options::default()).unwrap();
    // At 16–24 px the file suffix would be illegible. Use a larger monogram.
    let compact = usvg::Tree::from_data(
        source,
        &usvg::Options {
            style_sheet: Some(
                ".badge{display:none} .mark{transform:translate(13 28) scale(.89)}".into(),
            ),
            ..Default::default()
        },
    )
    .unwrap();
    let sizes = [16u32, 20, 24, 32, 40, 48, 64, 96, 128, 256];
    let mut directory = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut images = Vec::new();
    for size in sizes {
        let tree = if size < 32 { &compact } else { &tree };
        let mut pixmap = Pixmap::new(size, size).unwrap();
        let scale = size as f32 / tree.size().width();
        resvg::render(
            tree,
            Transform::from_scale(scale, scale),
            &mut pixmap.as_mut(),
        );
        let png = pixmap.encode_png().unwrap();
        if matches!(size, 24 | 96 | 256) {
            fs::write(out.join(format!("{name}-{size}.png")), &png).unwrap();
        }
        // ICO uses 0 for 256px. Offset is relative to the beginning of the file.
        directory.extend_from_slice(&[size as u8, size as u8, 0, 0, 1, 0, 32, 0]);
        directory.extend_from_slice(&(png.len() as u32).to_le_bytes());
        let offset = 6 + 16 * sizes.len() + images.len();
        directory.extend_from_slice(&(offset as u32).to_le_bytes());
        images.extend_from_slice(&png);
    }
    directory.extend(images);
    fs::write(out.join(format!("{name}.ico")), directory).unwrap();
}

fn main() {
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    // GPUI's Windows platform loads group 1. IDs 2–4 are used by DefaultIcon.
    let mut rc = String::new();
    for (id, name) in [(1, "mdz-edit"), (2, "mdz"), (3, "md"), (4, "txt")] {
        let source = format!("assets/{name}.svg");
        println!("cargo:rerun-if-changed={source}");
        package_icon(&fs::read(source).unwrap(), name, &out);
        rc.push_str(&format!("{id} ICON \"{name}.ico\"\n"));
    }
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        // Explorer must identify the standalone file even when its name has no version.
        let version = env!("CARGO_PKG_VERSION");
        let numeric = version.split('-').next().unwrap().replace('.', ",");
        rc.push_str(&format!(r#"
1 VERSIONINFO
FILEVERSION {numeric},0
PRODUCTVERSION {numeric},0
FILEOS 0x40004
FILETYPE 1
BEGIN
    BLOCK "StringFileInfo"
    BEGIN
        BLOCK "040904B0"
        BEGIN
            VALUE "FileDescription", "MDZ Edit"
            VALUE "FileVersion", "{version}"
            VALUE "OriginalFilename", "mdzedit.exe"
            VALUE "ProductName", "MDZ Edit"
            VALUE "ProductVersion", "{version}"
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x0409, 1200
    END
END
"#));
        let resource = out.join("icons.rc");
        fs::write(&resource, rc).unwrap();
        embed_resource::compile(resource, embed_resource::NONE)
            .manifest_required()
            .unwrap();
    }
}
