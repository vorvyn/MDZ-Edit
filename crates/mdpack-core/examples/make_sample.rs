//! Creates a demonstration .mdz package containing text, an embedded SVG image and a PDF attachment.
use mdpack_core::util::encode_markdown_path;
use mdpack_core::MdzDocument;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let samples = root.join("samples");
    std::fs::create_dir_all(&samples)?;

    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="960" height="280" viewBox="0 0 960 280">
<defs><linearGradient id="g" x1="0" x2="1"><stop offset="0" stop-color="#1d4ed8"/><stop offset="1" stop-color="#7c3aed"/></linearGradient></defs>
<rect width="960" height="280" rx="20" fill="url(#g)"/>
<text x="48" y="96" font-family="Microsoft YaHei, Segoe UI, sans-serif" font-size="44" font-weight="700" fill="#ffffff">MDZ Edit · 图文混排 Markdown</text>
<text x="48" y="146" font-family="Microsoft YaHei, Segoe UI, sans-serif" font-size="24" fill="#e0e7ff">干净、专注，让文字与图像在同一页自然流动。</text>
<rect x="48" y="186" width="380" height="44" rx="10" fill="#ffffff" fill-opacity="0.16"/>
<text x="66" y="215" font-family="Microsoft YaHei, Segoe UI, sans-serif" font-size="20" fill="#ffffff">Rust 原生 · 本地优先 · 无需浏览器内核</text>
</svg>"##;
    let pdf = b"%PDF-1.4\n1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj\n2 0 obj<</Type/Pages/Count 0/Kids[]>>endobj\ntrailer<</Root 1 0 R>>\n%%EOF\n";
    let mut doc = MdzDocument::new_untitled("图文混排编辑器方案");
    let (image_name, image_bytes) = match std::fs::read(samples.join("banner.png")) {
        Ok(png) => ("图文混排示意.png", png),
        Err(_) => ("图文混排示意.svg", svg.as_bytes().to_vec()),
    };
    let image_path = doc.add_asset_from_bytes(image_name, image_bytes)?;
    let pdf_path = doc.add_asset_from_bytes("产品需求摘要.pdf", pdf.to_vec())?;
    let source = format!(
        "# 像写作一样自然地写 Markdown\n\n> MDZ Edit 把图文混排带进 Markdown：标题、正文、图片、表格、代码与附件，都留在同一个专注的窗口里。\n\n## 为写作者而设计\n\n- **所见即所得**：点击段落即可编辑，离开后立即恢复排版。\n- **图文同页**：图片与附件自然融入文档，整篇内容可以随身携带。\n- **本地优先**：不需要账户、不上传文档，离线也能专注写作。\n\n## 原生编辑体验\n\n1. Rust + GPUI Kit 原生桌面界面，无浏览器内核、无本地服务。\n2. 中文输入、块级编辑与整篇源码模式自由切换。\n3. 自动保存、旧版备份、恢复稿与外部修改冲突保护。\n\n![图文混排示意]({image})\n\n## 附件\n\n[产品需求摘要.pdf]({pdf})\n\n## 代码与表格\n\n```rust\nfn main() {{\n    println!(\"Markdown 是唯一内容真相源\");\n}}\n```\n\n| 体验 | 状态 | 说明 |\n| :--- | :---: | :--- |\n| 块级图文编辑 | 可用 | 点击段落编辑，离开后恢复排版 |\n| 图片与附件 | 可用 | 文档内预览、点击打开 |\n| 单文件文档 .mdz | 可用 | 标准 Markdown，可解压后继续编辑 |\n| 中文输入 | 可用 | GPUI 原生多行输入引擎 |\n\n- [x] 编辑、排版与图片/附件\n- [x] 中文输入与源码模式\n- [ ] 更多快捷键与富文本粘贴（迭代中）\n\n---\n\n> **提示**：点击任意段落即可编辑；按 `Ctrl+Shift+M` 切换整篇 Markdown 源码模式，按 `Ctrl+S` 保存。\n",
        image = encode_markdown_path(&image_path),
        pdf = encode_markdown_path(&pdf_path)
    );
    doc.source = source;
    doc.blocks = mdpack_core::Document::new(&doc.source).blocks;
    doc.title = "图文混排编辑器方案".into();
    if let Some(obj) = doc.manifest.as_object_mut() {
        obj.insert("title".into(), serde_json::Value::String("图文混排编辑器方案".into()));
    }
    let out = samples.join("项目方案.mdz");
    doc.save(Some(&out), None, true)?;

    // A plain Markdown fixture for conversion tests.
    let legacy_dir = samples.join("legacy-md");
    std::fs::create_dir_all(legacy_dir.join("pics"))?;
    let small_svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="520" height="160"><rect width="520" height="160" rx="16" fill="#0f766e"/><text x="28" y="70" font-family="Microsoft YaHei, Segoe UI, sans-serif" font-size="28" fill="#ffffff">旧文档的本地图片</text><text x="28" y="112" font-family="Segoe UI, sans-serif" font-size="20" fill="#ccfbf1">imported into assets/images</text></svg>"##;
    std::fs::write(legacy_dir.join("pics").join("diagram.svg"), small_svg)?;
    std::fs::write(legacy_dir.join("report.pdf"), b"%PDF-1.4\n%%EOF\n")?;
    let legacy = "# 旧文档迁移示例\n\n![图](pics/diagram.svg)\n\n[附件](report.pdf)\n\n[远程图片](https://example.com/a.png) 与 [缺失图片](missing.png)。\n";
    let legacy_md = legacy_dir.join("legacy.md");
    std::fs::write(&legacy_md, legacy)?;
    std::fs::write(samples.join("legacy.md"), legacy)?;
    let mut imported = MdzDocument::from_plain_import(&legacy_md)?;
    imported.save(Some(&samples.join("legacy-imported.mdz")), None, true)?;
    println!("samples written to {}", samples.display());
    Ok(())
}
