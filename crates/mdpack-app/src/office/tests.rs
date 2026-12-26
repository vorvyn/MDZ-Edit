use super::*;

fn sample() -> MdzDocument {
    MdzDocument::open(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples/湖畔手记.mdz").as_path()).unwrap()
}

#[test]
fn sample_round_trip() {
    let source = sample();
    let dir = tempfile::tempdir().unwrap();
    for ext in ["doc", "docx", "wps"] {
        let path = dir.path().join(format!("湖畔 手记.{ext}"));
        assert_eq!(save_copy(&source, &path).unwrap(), 0);
        let bytes = fs::read(&path).unwrap();
        let doc = if ext != "docx" {
            let compound = craft_cfb::CompoundFile::open(&bytes).unwrap();
            assert_eq!(compound.has_stream("WpsCustomData"), ext == "wps");
            assert!(bytes.starts_with(b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1"));
            craft_doc_binary::read(&bytes).unwrap()
        } else {
            assert!(bytes.starts_with(b"PK\x03\x04"));
            craft_docx::read(&bytes).unwrap()
        };
        assert!(doc.body.iter().any(|b| b.as_para().is_some_and(|p| p.text.contains("湖上的清晨"))));
        assert!(doc.body.iter().any(|b| b.as_table().is_some()));
        assert!(!doc.media.is_empty());
        let copy = open(&path).unwrap();
        assert_eq!(copy.path, None);
        assert!(copy.dirty);
        assert!(copy.source.contains("# 湖上的清晨"), "{}", copy.source);
        assert!(copy.source.contains("**翠鸟**"));
        assert!(copy.source.contains("两只苍鹭起飞"));
        assert!(copy.blocks.iter().any(|b| matches!(b.kind, mdpack_core::BlockKind::Table { .. })));
        assert_eq!(copy.added_assets.len(), 1);
        assert_eq!(fs::read(&path).unwrap(), bytes);
    }
}

#[test]
fn wps_legacy_text_range_includes_utf16_surrogate_pairs() {
    let title = "湖畔 🌄 sunrise";
    let data = encode(&Document::from_text(title), Format::Wps).unwrap();
    let file = craft_cfb::CompoundFile::open(&data).unwrap();
    let word = file.read_path("WordDocument").unwrap();
    let start = u32::from_le_bytes(word[0x18..0x1c].try_into().unwrap()) as usize;
    let end = u32::from_le_bytes(word[0x1c..0x20].try_into().unwrap()) as usize;
    let expected: Vec<u8> = format!("{title}\r").encode_utf16().flat_map(u16::to_le_bytes).collect();
    assert_eq!(word[start..end], expected);
}

#[test]
fn import_stays_separate_after_save() {
    let dir = tempfile::tempdir().unwrap();
    let original = dir.path().join("笔记.docx");
    let saved = dir.path().join("笔记.mdz");
    let mut source = sample();
    save_copy(&source, &original).unwrap();
    source.source.push_str("\n\nNew paragraph.");
    save_copy(&source, &original).unwrap();
    let before = fs::read(&original).unwrap();
    let mut draft = open(&original).unwrap();
    assert!(draft.path.is_none() && draft.source.contains("New paragraph."));
    draft.save(Some(&saved), None, false).unwrap();
    let restored = MdzDocument::open(&saved).unwrap();
    assert_eq!(restored.source, draft.source);
    assert!(restored.link_statuses().iter().any(|l| l.kind == mdpack_core::LinkKind::Package));
    assert_eq!(fs::read(original).unwrap(), before);
}

#[test]
fn uncommitted_source_and_literal_text() {
    let mut doc = MdzDocument::new_from_markdown_text("Draft", "# stale");
    doc.source = "# 实时编辑\n\n**bold** and [web](https://example.org)\n".into();
    let (word, _) = export::build(&doc).unwrap();
    assert_eq!(word.body[0].as_para().unwrap().text, "实时编辑");
    let p = word.body[1].as_para().unwrap();
    assert_eq!(p.text, "bold and web");
    assert_eq!(p.runs.last().unwrap().props.link.as_deref(), Some("https://example.org"));
    doc.kind = mdpack_core::DocKind::PlainText { bom: true, crlf: true };
    let (txt, _) = export::build(&doc).unwrap();
    assert_eq!(txt.body[0].as_para().unwrap().text, "# 实时编辑");
    assert!(txt.body[2].as_para().unwrap().text.starts_with("**bold**"));
}

#[test]
fn resources_are_local_and_bounded() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("folder");
    fs::create_dir(&folder).unwrap();
    let path = folder.join("test.md");
    let png = include_bytes!("../../../../samples/banner.png");
    fs::write(folder.join("a b.png"), png).unwrap();
    fs::write(dir.path().join("outside.png"), png).unwrap();
    fs::write(
        &path,
        "![a](a%20b.png)\n\n![b](../outside.png)\n\n![c](https://example.org/remote.png)\n\n![d](missing.png)",
    )
    .unwrap();
    let (word, skipped) = export::build(&MdzDocument::open(&path).unwrap()).unwrap();
    assert_eq!(word.media.len(), 1);
    assert_eq!(skipped, 3);
}

#[test]
fn invalid_input_cannot_destroy_previous_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("existing.DOC");
    fs::write(&path, b"existing").unwrap();
    assert!(open(&path).is_err());
    let row = format!("|{}|", vec!["cell"; 64].join("|"));
    let md = format!("{row}\n|{}|\n{row}", vec!["---"; 64].join("|"));
    assert!(save_copy(&MdzDocument::new_from_markdown_text("wide", &md), &path).is_err());
    assert_eq!(fs::read(&path).unwrap(), b"existing");
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn wps_import_checks_content() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("兼容.WPS");
    fs::write(&path, craft_doc_binary::write(&Document::from_text("北岸记录")).unwrap()).unwrap();
    assert!(open(&path).unwrap().source.contains("北岸记录"));
    fs::write(&path, b"not a Kingsoft Writer file").unwrap();
    assert!(open(&path).is_err());
}

#[cfg(windows)]
#[test]
#[ignore = "requires locally installed Word or WPS Writer"]
fn desktop_pdf() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("图文 副本.pdf");
    save_copy(&sample(), &path).unwrap();
    assert!(fs::read(path).unwrap().starts_with(b"%PDF-"));
}
