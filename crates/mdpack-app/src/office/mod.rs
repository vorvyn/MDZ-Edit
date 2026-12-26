//! Office formats are snapshots, never editable backing files.
mod export;
mod import;
mod picture;
mod wps;
pub use import::open;
#[cfg(windows)]
pub mod dialog;

use craft_wordmodel::Document;
use mdpack_core::{CoreError, MdzDocument, Result, i18n::tr, util::extension_lower};
use std::{fs, io::Write, path::Path};
use tempfile::NamedTempFile;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Docx,
    Doc,
    Wps,
    Pdf,
}

impl Format {
    pub fn from_path(path: &Path) -> Option<Self> {
        match extension_lower(&path.to_string_lossy()).as_str() {
            "docx" => Some(Self::Docx),
            "doc" => Some(Self::Doc),
            "wps" => Some(Self::Wps),
            "pdf" => Some(Self::Pdf),
            _ => None,
        }
    }
}

fn web_link(url: &str) -> bool {
    craft_wordmodel::link::is_web_or_mail_link(url)
        && !url.contains(['"', '<', '>', '\\'])
        && !url.chars().any(char::is_control)
}

fn encode(doc: &Document, format: Format) -> Result<Vec<u8>> {
    craft_docx::set_application_name("MDZ Edit");
    match format {
        Format::Doc => craft_doc_binary::write(doc).map_err(|e| CoreError::InvalidInput(e.to_string())),
        Format::Docx => craft_docx::write(doc).map_err(|e| CoreError::InvalidInput(e.to_string())),
        Format::Wps => wps::package(&encode(doc, Format::Doc)?).map_err(|e| CoreError::InvalidInput(e.to_string())),
        Format::Pdf => pdf(&encode(doc, Format::Docx)?),
    }
}

#[cfg(not(windows))]
fn pdf(_: &[u8]) -> Result<Vec<u8>> {
    Err(CoreError::Unsupported("Windows".into()))
}

#[cfg(windows)]
fn pdf(docx: &[u8]) -> Result<Vec<u8>> {
    use std::{
        os::windows::process::CommandExt,
        process::{Command, Stdio},
        time::{Duration, Instant},
    };
    let dir = tempfile::tempdir()?;
    let input = dir.path().join("input.docx");
    let output = dir.path().join("output.pdf");
    fs::write(&input, docx)?;
    let root = std::env::var_os("SystemRoot").ok_or_else(|| CoreError::NotFound("Windows".into()))?;
    let mut child = Command::new(Path::new(&root).join(r"System32\WindowsPowerShell\v1.0\powershell.exe"))
        .args(["-NoProfile", "-NonInteractive", "-STA", "-Command", include_str!("convert.ps1")])
        .env("MDZ_INPUT", input)
        .env("MDZ_OUTPUT", &output)
        .current_dir(dir.path())
        .creation_flags(0x08000000) // CREATE_NO_WINDOW
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if start.elapsed() > Duration::from_secs(90) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(CoreError::Unsupported(
                tr("转换超时，请检查办公软件或另存为 .docx", "Conversion timed out. Check Office or save as .docx.")
                    .into(),
            ));
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    if !status.success() {
        let message = if status.code() == Some(2) {
            tr("导出 PDF 需要本机安装 Word 或 WPS 文字。", "PDF export requires Word or WPS Writer.")
        } else {
            tr(
                "请检查办公软件是否可用，或改为导出 .docx。",
                "Check that your office application is available or export as .docx.",
            )
        };
        return Err(CoreError::Unsupported(message.into()));
    }
    let bytes = fs::read(output)?;
    if !bytes.starts_with(b"%PDF-") || !bytes.trim_ascii_end().ends_with(b"%%EOF") {
        return Err(CoreError::Unsupported(
            tr(
                "办公软件未生成所选格式，请另存为 .docx",
                "Office did not produce the selected format. Save as .docx instead.",
            )
            .into(),
        ));
    }
    Ok(bytes)
}

pub fn save_copy(source: &MdzDocument, path: &Path) -> Result<usize> {
    let format = Format::from_path(path).ok_or_else(|| CoreError::InvalidInput(path.display().to_string()))?;
    let before = fs::metadata(path).ok().and_then(|m| m.modified().ok());
    let (doc, skipped) = export::build(source)?;
    let bytes = encode(&doc, format)?;
    let mut tmp = NamedTempFile::new_in(path.parent().unwrap_or(Path::new(".")))?;
    tmp.write_all(&bytes)?;
    tmp.as_file().sync_all()?;
    if let Some(time) = before {
        if fs::metadata(path)?.modified()? != time {
            return Err(CoreError::Conflict(tr("导出期间目标文件已更改", "Destination changed during export").into()));
        }
        tmp.persist(path).map_err(|err| err.error)?;
    } else {
        tmp.persist_noclobber(path).map_err(|err| err.error)?;
    }
    Ok(skipped)
}

#[cfg(test)]
mod tests;
