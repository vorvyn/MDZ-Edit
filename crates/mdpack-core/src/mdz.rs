use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{Map, Value, json};

use crate::error::{CoreError, Result};
use crate::{i18n::tr, tr_format};
use crate::markdown::{Document, normalize_newlines};
use crate::storage::{FileFingerprint, backup_existing};
use crate::util::{
    dos_now, encode_markdown_path, extension_lower, is_compressible_ext, is_image_ext,
    lexical_normalize, nfc, now_millis, percent_decode, sanitize_stem, sha256, short_hash,
};
use crate::zip::{ZipArchive, ZipWriteMeta, ZipWriter, compress_entry};

pub const MDZIP_SPEC_VERSION: &str = "1.2.2";
pub const PRODUCER_NAME: &str = "MDZ Edit";
pub const PRODUCER_VERSION: &str = env!("CARGO_PKG_VERSION");
const SUPPORT_NAMES: &[&str] = &["README", "AGENTS", "LICENSE", "CHANGELOG", "CONTRIBUTING"];

fn validate_archive_path(raw: &str) -> Result<(String, bool)> {
    if raw.is_empty() {
        return Err(CoreError::UnsafePath(tr("空条目名", "Empty entry name").into()));
    }
    if raw.starts_with('/') || raw.starts_with('\\') {
        return Err(CoreError::UnsafePath(tr_format!("条目不能以斜杠开头：{raw}", "Entry starts with a slash — {raw}")));
    }
    if raw.chars().any(|c| c.is_control() || matches!(c, '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')) {
        return Err(CoreError::UnsafePath(tr_format!("条目名包含非法字符：{raw}", "Invalid characters in entry name — {raw}")));
    }
    let is_dir = raw.ends_with('/');
    let trimmed = if is_dir { &raw[..raw.len() - 1] } else { raw };
    if trimmed.is_empty() {
        return Err(CoreError::UnsafePath(tr_format!("无效目录条目：{raw}", "Invalid directory entry — {raw}")));
    }
    for segment in trimmed.split('/') {
        if segment.is_empty() || segment == "." || segment == ".." {
            return Err(CoreError::UnsafePath(tr_format!("条目名包含空段、. 或 ..：{raw}", "Entry contains an empty, dot or parent segment — {raw}")));
        }
    }
    Ok((nfc(trimmed), is_dir))
}

fn validate_entry_point_ref(value: &str) -> Result<String> {
    let value = value.strip_prefix("./").unwrap_or(value);
    if value.ends_with('/') || value.is_empty() {
        return Err(CoreError::Manifest(tr("entryPoint 必须指向文件", "entryPoint must point to a file").into()));
    }
    let (normalized, is_dir) = validate_archive_path(value).map_err(|e| CoreError::Manifest(e.to_string()))?;
    if is_dir {
        return Err(CoreError::Manifest(tr("entryPoint 不能是目录", "entryPoint cannot be a directory").into()));
    }
    let ext = extension_lower(&normalized);
    if ext != "md" && ext != "markdown" {
        return Err(CoreError::Manifest(tr("entryPoint 必须是 .md 或 .markdown 文件", "entryPoint must be an .md or .markdown file").into()));
    }
    Ok(normalized)
}

fn is_markdown_ext(ext: &str) -> bool {
    let lower = ext.to_ascii_lowercase();
    lower == "md" || lower == "markdown"
}

fn is_support_file(normalized: &str) -> bool {
    if normalized.contains('/') {
        return false;
    }
    let Some((stem, ext)) = normalized.rsplit_once('.') else { return false; };
    if !is_markdown_ext(ext) {
        return false;
    }
    SUPPORT_NAMES.iter().any(|s| s.eq_ignore_ascii_case(stem))
}

fn semver_valid(value: &str) -> bool {
    let core = value.split(['-', '+']).next().unwrap_or("");
    let parts: Vec<&str> = core.split('.').collect();
    if parts.len() != 3 {
        return false;
    }
    for part in parts {
        if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
            return false;
        }
        if part.len() > 1 && part.starts_with('0') {
            return false;
        }
    }
    true
}

fn validate_manifest(value: &Value) -> Result<(String, Option<String>)> {
    let Some(obj) = value.as_object() else {
        return Err(CoreError::Manifest(tr("顶层必须是 JSON 对象", "The root must be a JSON object").into()));
    };
    let spec = obj
        .get("spec")
        .and_then(Value::as_object)
        .ok_or_else(|| CoreError::Manifest(tr("缺少 spec 对象", "Missing spec object").into()))?;
    let name = spec.get("name").and_then(Value::as_str).unwrap_or("");
    if name != "mdzip-spec" {
        return Err(CoreError::Manifest(tr_format!("spec.name 必须为 mdzip-spec，实际为 {name:?}", "Expected mdzip-spec for spec.name, got {name:?}")));
    }
    let version = spec.get("version").and_then(Value::as_str).unwrap_or("");
    if !semver_valid(version) {
        return Err(CoreError::Manifest(tr_format!("spec.version 不是合法 SemVer：{version:?}", "Invalid semantic version in spec.version — {version:?}")));
    }
    let major: u32 = version.split('.').next().and_then(|x| x.parse().ok()).unwrap_or(0);
    if major != 1 {
        return Err(CoreError::Manifest(tr_format!("不支持的 MDZip 规范主版本：{version}", "Unsupported MDZip specification version — {version}")));
    }
    let mode = match obj.get("mode") {
        None => "document".to_string(),
        Some(Value::String(s)) if s == "document" || s == "project" => s.clone(),
        Some(other) => return Err(CoreError::Manifest(tr_format!("mode 无效：{other}", "Invalid mode — {other}"))),
    };
    let entry_point = match obj.get("entryPoint") {
        None => None,
        Some(Value::String(s)) => Some(validate_entry_point_ref(s)?),
        Some(other) => return Err(CoreError::Manifest(tr_format!("entryPoint 必须为字符串：{other}", "Expected a string for entryPoint, got {other}"))),
    };
    Ok((mode, entry_point))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkKind {
    Package,
    Missing,
    Remote,
    Unsafe,
    Anchor,
}

#[derive(Clone, Debug)]
pub struct LinkInfo {
    pub dest: String,
    pub kind: LinkKind,
    pub package_path: Option<String>,
}

pub struct MdzArchive {
    pub zip: ZipArchive,
    pub manifest: Option<Value>,
    pub manifest_index: Option<usize>,
    pub entry_point: String,
    pub entry_index: usize,
    pub mode: String,
    pub warnings: Vec<String>,
    entries_by_nfc: HashMap<String, usize>,
    normalized_names: Vec<String>,
}

impl MdzArchive {
    pub fn open_path(path: &Path) -> Result<Self> {
        let data = Arc::new(fs::read(path)?);
        Self::open_bytes(data)
    }

    pub fn open_bytes(data: Arc<Vec<u8>>) -> Result<Self> {
        let zip = ZipArchive::open_bytes(data)?;
        let mut entries_by_nfc: HashMap<String, usize> = HashMap::new();
        let mut normalized_names: Vec<String> = Vec::with_capacity(zip.len());
        let mut all_paths: HashSet<String> = HashSet::new();
        let mut file_paths: HashSet<String> = HashSet::new();
        let mut dir_paths: HashSet<String> = HashSet::new();
        let mut case_map: HashMap<String, String> = HashMap::new();
        let mut warnings = Vec::new();

        for (idx, entry) in zip.entries().iter().enumerate() {
            let (normalized, is_dir) = validate_archive_path(&entry.name)?;
            if is_dir != entry.is_dir {
                return Err(CoreError::Zip(tr_format!("目录条目标记不一致：{}", "Inconsistent directory flag for {}", entry.name)));
            }
            if !all_paths.insert(normalized.clone()) {
                return Err(CoreError::Zip(tr_format!("重复条目路径：{normalized}", "Duplicate entry path — {normalized}")));
            }
            let folded = normalized.to_lowercase();
            if let Some(previous) = case_map.get(&folded) {
                if previous != &normalized {
                    warnings.push(tr_format!("大小写仅不同的路径可能冲突：{previous} / {normalized}", "Paths differ only in case and may conflict — {previous} / {normalized}"));
                }
            } else {
                case_map.insert(folded, normalized.clone());
            }
            if is_dir {
                dir_paths.insert(normalized.clone());
            } else {
                file_paths.insert(normalized.clone());
            }
            let mut prefix = normalized.as_str();
            while let Some(pos) = prefix.rfind('/') {
                prefix = &prefix[..pos];
                dir_paths.insert(prefix.to_string());
            }
            entries_by_nfc.insert(normalized.clone(), idx);
            normalized_names.push(normalized);
        }
        for file in &file_paths {
            if dir_paths.contains(file) {
                return Err(CoreError::Zip(tr_format!("同名路径同时被文件与目录占用：{file}", "A file and a directory share the same path — {file}")));
            }
        }
        if normalized_names.is_empty() {
            return Err(CoreError::EntryPoint(tr("归档为空，没有 Markdown 文件", "The archive is empty and contains no Markdown files").into()));
        }

        let manifest_index = entries_by_nfc.get("manifest.json").copied().filter(|idx| !zip.entries()[*idx].is_dir);
        let mut manifest = None;
        let mut manifest_mode = "document".to_string();
        let mut manifest_entry_point = None;
        if let Some(idx) = manifest_index {
            let bytes = zip.read_entry(idx).map_err(|e| CoreError::Manifest(tr_format!("读取 manifest 失败：{e}", "Could not read the manifest. {e}")))?;
            let text = std::str::from_utf8(&bytes)
                .map_err(|_| CoreError::Manifest(tr("manifest.json 不是有效 UTF-8", "manifest.json is not valid UTF-8").into()))?;
            let value: Value = serde_json::from_str(text)
                .map_err(|e| CoreError::Manifest(tr_format!("JSON 解析失败：{e}", "Could not parse JSON. {e}")))?;
            let (mode, ep) = validate_manifest(&value)?;
            manifest_mode = mode;
            manifest_entry_point = ep;
            manifest = Some(value);
        }

        let root_md_files: Vec<(usize, String)> = normalized_names
            .iter()
            .enumerate()
            .filter(|(_, name)| !name.contains('/') && !zip.entries()[entries_by_nfc[*name]].is_dir)
            .filter(|(_, name)| {
                name.rsplit_once('.').map(|(_, ext)| is_markdown_ext(ext)).unwrap_or(false)
            })
            .map(|(_idx, name)| (entries_by_nfc[name], name.clone()))
            .collect();

        let (entry_index, entry_point) = if let Some(ep) = manifest_entry_point {
            let Some(idx) = entries_by_nfc.get(&ep).copied() else {
                return Err(CoreError::EntryPoint(tr_format!("manifest 声明的入口不存在：{ep}", "The manifest points to a missing file — {ep}")));
            };
            if zip.entries()[idx].is_dir {
                return Err(CoreError::EntryPoint(tr_format!("manifest 声明的入口是目录：{ep}", "The manifest points to a directory — {ep}")));
            }
            (idx, ep)
        } else if let Some(idx) = entries_by_nfc.get("index.md").copied().filter(|i| !zip.entries()[*i].is_dir) {
            (idx, "index.md".to_string())
        } else {
            let content_files: Vec<&(usize, String)> = root_md_files
                .iter()
                .filter(|(_, name)| !is_support_file(name))
                .collect();
            if content_files.len() == 1 {
                let (idx, name) = content_files[0];
                (*idx, name.clone())
            } else if content_files.is_empty() && root_md_files.len() == 1 {
                let (idx, name) = &root_md_files[0];
                (*idx, name.clone())
            } else if root_md_files.is_empty() {
                return Err(CoreError::EntryPoint(tr("归档中没有根目录 Markdown 文件", "No Markdown file in the root of the archive").into()));
            } else {
                let names: Vec<String> = content_files.iter().map(|(_, n)| n.clone()).collect();
                return Err(CoreError::EntryPointAmbiguous(names));
            }
        };

        Ok(Self {
            zip,
            manifest,
            manifest_index,
            entry_point,
            entry_index,
            mode: manifest_mode,
            warnings,
            entries_by_nfc,
            normalized_names,
        })
    }

    pub fn normalized_names(&self) -> &[String] {
        &self.normalized_names
    }

    pub fn read_entry_by_name(&self, name: &str) -> Result<Option<Vec<u8>>> {
        let normalized = nfc(name.trim_end_matches('/'));
        let Some(idx) = self.entries_by_nfc.get(&normalized).copied() else { return Ok(None); };
        if self.zip.entries()[idx].is_dir {
            return Ok(None);
        }
        Ok(Some(self.zip.read_entry(idx)?))
    }

    pub fn classify_href(&self, href: &str) -> LinkInfo {
        Self::classify(href, &self.entry_point, Some(self))
    }

    fn classify(href: &str, entry_point: &str, archive: Option<&Self>) -> LinkInfo {
        let raw = href.trim().trim_start_matches('<').trim_end_matches('>');
        if raw.is_empty() {
            return LinkInfo { dest: href.to_string(), kind: LinkKind::Missing, package_path: None };
        }
        if raw.starts_with('#') {
            return LinkInfo { dest: href.to_string(), kind: LinkKind::Anchor, package_path: None };
        }
        let lower = raw.to_ascii_lowercase();
        if lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("mailto:")
            || lower.starts_with("tel:") || lower.starts_with("data:") || raw.starts_with("//")
        {
            return LinkInfo { dest: href.to_string(), kind: LinkKind::Remote, package_path: None };
        }
        if lower.starts_with("file:") {
            return LinkInfo { dest: href.to_string(), kind: LinkKind::Unsafe, package_path: None };
        }
        let cut = raw.find(['#', '?']).unwrap_or(raw.len());
        let path_part = percent_decode(&raw[..cut]);
        if path_part.starts_with('/') || path_part.starts_with('\\') || path_part.contains('\\') {
            return LinkInfo { dest: href.to_string(), kind: LinkKind::Unsafe, package_path: None };
        }
        let bytes = path_part.as_bytes();
        if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
            return LinkInfo { dest: href.to_string(), kind: LinkKind::Unsafe, package_path: None };
        }
        let mut base: Vec<String> = entry_point
            .rsplit_once('/')
            .map(|(dir, _)| dir.split('/').map(str::to_string).collect())
            .unwrap_or_default();
        for seg in path_part.split('/') {
            match seg {
                "" | "." => {}
                ".." => {
                    if base.pop().is_none() {
                        return LinkInfo { dest: href.to_string(), kind: LinkKind::Unsafe, package_path: None };
                    }
                }
                other => base.push(other.to_string()),
            }
        }
        if base.is_empty() {
            return LinkInfo { dest: href.to_string(), kind: LinkKind::Missing, package_path: None };
        }
        let candidate = nfc(&base.join("/"));
        let kind = match archive.and_then(|a| a.entries_by_nfc.get(&candidate).map(|&i| &a.zip.entries()[i])) {
            Some(entry) if !entry.is_dir => LinkKind::Package,
            _ => LinkKind::Missing,
        };
        LinkInfo {
            dest: href.to_string(),
            kind,
            package_path: Some(candidate),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DocKind {
    Mdz,
    PlainMarkdown,
    PlainText { bom: bool, crlf: bool },
}

#[derive(Clone, Debug)]
pub struct SaveReceipt {
    pub path: PathBuf,
    pub bytes_written: u64,
    pub backup: Option<PathBuf>,
}

#[derive(Clone, Debug)]
pub struct ExportReport {
    pub folder: PathBuf,
    pub files_written: usize,
    pub bytes_written: u64,
}

#[derive(Clone)]
pub struct MdzDocument {
    pub kind: DocKind,
    pub path: Option<PathBuf>,
    pub title: String,
    pub entry_point: String,
    pub mode: String,
    pub manifest: Value,
    pub source: String,
    pub blocks: Vec<crate::markdown::Block>,
    pub original: Option<Arc<MdzArchive>>,
    pub added_assets: BTreeMap<String, Vec<u8>>,
    pub fingerprint: Option<FileFingerprint>,
    pub dirty: bool,
}

fn new_manifest(title: &str) -> Value {
    json!({
        "spec": {"name": "mdzip-spec", "version": MDZIP_SPEC_VERSION},
        "producer": {"application": {"name": PRODUCER_NAME, "version": PRODUCER_VERSION}},
        "mode": "document",
        "entryPoint": "index.md",
        "title": title
    })
}

fn manifest_title(manifest: &Value) -> Option<String> {
    manifest.get("title").and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_string)
}

impl MdzDocument {
    pub fn new_untitled(title: &str) -> Self {
        let title = if title.trim().is_empty() { tr("未命名", "Untitled") } else { title.trim() };
        Self {
            kind: DocKind::Mdz,
            path: None,
            title: title.to_string(),
            entry_point: "index.md".to_string(),
            mode: "document".to_string(),
            manifest: new_manifest(title),
            source: format!("# {title}\n\n"),
            blocks: Document::new(&format!("# {title}\n\n")).blocks,
            original: None,
            added_assets: BTreeMap::new(),
            fingerprint: None,
            dirty: false,
        }
    }

    pub fn open(path: &Path) -> Result<Self> {
        let ext = extension_lower(&path.to_string_lossy());
        if ext == "mdz" || ext == "zip" {
            Self::open_mdz(path)
        } else if is_markdown_ext(&ext) || ext == "txt" {
            Self::open_plain(path, ext == "txt")
        } else {
            Err(CoreError::Unsupported(tr_format!("不支持的文件类型：.{ext}（请打开 .mdz / .zip / .md / .txt）", "Cannot open .{ext} files. Open an .mdz, .zip, .md or .txt file.")))
        }
    }

    pub fn is_plain_text(&self) -> bool {
        matches!(self.kind, DocKind::PlainText { .. })
    }

    fn open_plain(path: &Path, txt: bool) -> Result<Self> {
        let bytes = fs::read(path)?;
        let meta = fs::metadata(path)?;
        let text = std::str::from_utf8(&bytes)
            .map_err(|_| CoreError::Unsupported(tr("请先将文件转换为 UTF-8，避免保存时丢失字符", "Convert the file to UTF-8 first to avoid losing characters when saving.").into()))?;
        let kind = if txt {
            DocKind::PlainText { bom: text.starts_with('\u{feff}'), crlf: text.contains("\r\n") }
        } else {
            DocKind::PlainMarkdown
        };
        let source = normalize_newlines(text.strip_prefix('\u{feff}').unwrap_or(text));
        let title = path.file_stem().and_then(|s| s.to_str()).unwrap_or(tr("未命名", "Untitled")).to_string();
        let blocks = if txt { Vec::new() } else { crate::markdown::parse_blocks(&source) };
        Ok(Self {
            kind,
            path: Some(path.to_path_buf()),
            title,
            entry_point: path.file_name().and_then(|s| s.to_str()).unwrap_or("index.md").to_string(),
            mode: "document".to_string(),
            manifest: Value::Null,
            source,
            blocks,
            original: None,
            added_assets: BTreeMap::new(),
            fingerprint: Some(FileFingerprint { len: bytes.len() as u64, modified: meta.modified().ok(), sha256: sha256(&bytes) }),
            dirty: false,
        })
    }

    fn open_mdz(path: &Path) -> Result<Self> {
        let bytes = fs::read(path)?;
        let meta = fs::metadata(path)?;
        let fingerprint = FileFingerprint { len: bytes.len() as u64, modified: meta.modified().ok(), sha256: sha256(&bytes) };
        let archive = Arc::new(MdzArchive::open_bytes(Arc::new(bytes))?);
        let raw = archive.zip.read_entry(archive.entry_index)?;
        let text = std::str::from_utf8(&raw)
            .map_err(|_| CoreError::Manifest(tr("入口 Markdown 不是有效 UTF-8", "The main Markdown file is not valid UTF-8").into()))?;
        let source = normalize_newlines(text.strip_prefix('\u{feff}').unwrap_or(text));
        let manifest = archive.manifest.clone().unwrap_or_else(|| new_manifest(&path.file_stem().and_then(|s| s.to_str()).unwrap_or(tr("未命名", "Untitled"))));
        let title = manifest_title(&manifest)
            .unwrap_or_else(|| path.file_stem().and_then(|s| s.to_str()).unwrap_or(tr("未命名", "Untitled")).to_string());
        let blocks = crate::markdown::parse_blocks(&source);
        Ok(Self {
            kind: DocKind::Mdz,
            path: Some(path.to_path_buf()),
            title,
            entry_point: archive.entry_point.clone(),
            mode: archive.mode.clone(),
            manifest,
            source,
            blocks,
            original: Some(archive),
            added_assets: BTreeMap::new(),
            fingerprint: Some(fingerprint),
            dirty: false,
        })
    }

    /// Build a new `.mdz` document from an existing plain Markdown file, copying every
    /// valid local linked resource into the package and rewriting only the package copy.
    pub fn from_plain_import(path: &Path) -> Result<Self> {
        let bytes = fs::read(path)?;
        let text = String::from_utf8_lossy(&bytes);
        let source = normalize_newlines(text.strip_prefix('\u{feff}').unwrap_or(&text));
        let title = path.file_stem().and_then(|s| s.to_str()).unwrap_or(tr("未命名", "Untitled")).to_string();
        let base_dir = path.parent().unwrap_or_else(|| Path::new(".")).to_path_buf();
        Self::from_plain_source(&title, &source, &base_dir)
    }

    /// Same as [`Self::from_plain_import`], but works on in-memory Markdown and an explicit
    /// base directory (used when converting a modified plain document without touching its source).
    pub fn from_plain_source(title: &str, source: &str, base_dir: &Path) -> Result<Self> {
        let source = normalize_newlines(source);
        let title = if title.trim().is_empty() { tr("未命名", "Untitled") } else { title.trim() };
        let base_dir = base_dir.to_path_buf();
        let mut doc = Self::new_untitled(&title);
        let parsed = Document::new(&source);
        let links = parsed.link_destinations();
        let mut replacements: Vec<(usize, usize, String)> = Vec::new();
        let mut warnings: Vec<String> = Vec::new();
        let mut warned_remote: HashSet<String> = HashSet::new();
        let canon_base = fs::canonicalize(&base_dir).unwrap_or_else(|_| lexical_normalize(&base_dir));

        for link in links {
            let dest = link.dest.trim().to_string();
            if dest.is_empty() || dest.starts_with('#') {
                continue;
            }
            let lower = dest.to_ascii_lowercase();
            if lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("mailto:")
                || lower.starts_with("tel:") || lower.starts_with("data:") || dest.starts_with("//")
            {
                if link.image && warned_remote.insert(dest.clone()) {
                    warnings.push(tr_format!("远程资源未入包（保持原链接）：{dest}", "Remote resource kept as an external link — {dest}"));
                }
                continue;
            }
            let cut = dest.find(['#', '?']).unwrap_or(dest.len());
            let suffix = &dest[cut..];
            let mut path_part = dest[..cut].to_string();
            if path_part.to_ascii_lowercase().starts_with("file:///") {
                path_part = path_part[8..].to_string();
            }
            let decoded = percent_decode(&path_part);
            let looks_absolute = decoded.starts_with('/')
                || decoded.starts_with('\\')
                || (decoded.len() >= 2 && decoded.as_bytes()[0].is_ascii_alphabetic() && decoded.as_bytes()[1] == b':')
                || Path::new(&decoded).is_absolute();
            let candidate = if looks_absolute {
                PathBuf::from(&decoded)
            } else {
                lexical_normalize(&base_dir.join(&decoded))
            };
            if !candidate.exists() {
                warnings.push(tr_format!("资源缺失，未导入：{dest}", "Missing resource skipped — {dest}"));
                continue;
            }
            if candidate.is_dir() {
                warnings.push(tr_format!("链接指向文件夹，未导入：{dest}", "Folder link skipped — {dest}"));
                continue;
            }
            if !looks_absolute {
                let canon = fs::canonicalize(&candidate).unwrap_or_else(|_| candidate.clone());
                if !canon.starts_with(&canon_base) {
                    warnings.push(tr_format!("越界路径未导入：{dest}", "Path outside the document folder skipped — {dest}"));
                    continue;
                }
            }
            let meta = fs::metadata(&candidate)?;
            if meta.len() > 512 * 1024 * 1024 {
                return Err(CoreError::Limit(tr_format!("资源超过 512 MiB 上限：{dest}", "Resource exceeds the 512 MiB limit — {dest}")));
            }
            let asset_bytes = fs::read(&candidate)?;
            let file_name = candidate.file_name().and_then(|s| s.to_str()).unwrap_or("resource");
            let asset_path = doc.add_asset_from_bytes(file_name, asset_bytes)?;
            replacements.push((link.start, link.end, format!("{}{}", encode_markdown_path(&asset_path), suffix)));
        }

        replacements.sort_by(|a, b| b.0.cmp(&a.0));
        let mut rewritten = source.clone();
        for (start, end, replacement) in replacements {
            if start <= end && end <= rewritten.len() {
                rewritten.replace_range(start..end, &replacement);
            }
        }
        doc.source = normalize_newlines(&rewritten);
        doc.blocks = Document::new(&doc.source).blocks;
        doc.manifest = new_manifest(title);
        if let Some(obj) = doc.manifest.as_object_mut() {
            obj.insert("title".into(), Value::String(title.to_string()));
            if !warnings.is_empty() {
                // Descriptive extension field; consumers that do not know it can ignore it.
                obj.insert("importWarnings".into(), json!(warnings));
            }
        }
        doc.dirty = true;
        Ok(doc)
    }

    pub fn new_from_markdown_text(title: &str, source: &str) -> Self {
        let mut doc = Self::new_untitled(title);
        doc.source = normalize_newlines(source);
        doc.blocks = crate::markdown::parse_blocks(&doc.source);
        doc.dirty = true;
        doc
    }

    pub fn add_asset_from_bytes(&mut self, original_name: &str, bytes: Vec<u8>) -> Result<String> {
        let ext_raw = extension_lower(original_name);
        let ext: String = ext_raw.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
        let ext = if ext.is_empty() { "bin".to_string() } else { ext };
        let stem_raw = Path::new(original_name)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(original_name);
        let stem = sanitize_stem(stem_raw, "resource");
        let dir = if is_image_ext(&ext) { "assets/images" } else { "assets/files" };
        let mut hash_chars = 8usize;
        loop {
            let hash = short_hash(&bytes, hash_chars.min(64));
            let candidate = format!("{dir}/{stem}-{hash}.{ext}");
            let existing = self
                .added_assets
                .get(&candidate)
                .cloned()
                .or_else(|| self.original.as_ref().and_then(|a| a.read_entry_by_name(&candidate).ok().flatten()));
            match existing {
                Some(other) if other == bytes => return Ok(candidate),
                Some(_) => {
                    if hash_chars >= 64 {
                        return Err(CoreError::Conflict(tr_format!("无法为资源生成唯一路径：{original_name}", "Could not create a unique path for {original_name}")));
                    }
                    hash_chars += 4;
                }
                None => {
                    self.added_assets.insert(candidate.clone(), bytes);
                    return Ok(candidate);
                }
            }
        }
    }

    pub fn read_resource_bytes(&self, package_path: &str) -> Result<Option<Vec<u8>>> {
        let key = nfc(package_path.trim_end_matches('/'));
        if let Some(bytes) = self.added_assets.get(&key).or_else(|| self.added_assets.get(package_path)) {
            return Ok(Some(bytes.clone()));
        }
        if let Some(original) = &self.original {
            return original.read_entry_by_name(&key);
        }
        Ok(None)
    }

    fn package_path(&self, href: &str) -> Option<String> {
        MdzArchive::classify(href, &self.entry_point, self.original.as_deref()).package_path
    }

    /// Look up the uncompressed size without reading or inflating an attachment.
    pub fn resource_info(&self, href: &str) -> Option<(String, u64)> {
        let path = self.package_path(href)?;
        if let Some(bytes) = self.added_assets.get(&path) {
            return Some((path, bytes.len() as u64));
        }
        let archive = self.original.as_ref()?;
        let entry = &archive.zip.entries()[*archive.entries_by_nfc.get(&path)?];
        (!entry.is_dir).then_some((path, entry.uncompressed_size))
    }

    pub fn link_resource(&self, href: &str) -> Result<Option<(String, Vec<u8>)>> {
        let Some(path) = self.package_path(href) else { return Ok(None); };
        Ok(self.read_resource_bytes(&path)?.map(|bytes| (path, bytes)))
    }

    pub fn link_statuses(&self) -> Vec<LinkInfo> {
        if self.kind != DocKind::Mdz {
            return Vec::new();
        }
        Document::link_destinations_from(&self.blocks).into_iter().map(|link| {
            let mut info = MdzArchive::classify(&link.dest, &self.entry_point, self.original.as_deref());
            if info.kind == LinkKind::Missing && info.package_path.as_ref().is_some_and(|p| self.added_assets.contains_key(p)) {
                info.kind = LinkKind::Package;
            }
            info
        }).collect()
    }

    fn manifest_for_save(&self) -> Value {
        let mut obj: Map<String, Value> = match &self.manifest {
            Value::Object(m) => m.clone(),
            _ => Map::new(),
        };
        let spec = obj.entry("spec").or_insert_with(|| json!({}));
        if !spec.is_object() {
            *spec = json!({});
        }
        if let Some(s) = spec.as_object_mut() {
            s.insert("name".into(), Value::String("mdzip-spec".into()));
            if !s.get("version").and_then(Value::as_str).map(semver_valid).unwrap_or(false) {
                s.insert("version".into(), Value::String(MDZIP_SPEC_VERSION.into()));
            }
        }
        obj.insert("mode".into(), Value::String(self.mode.clone()));
        obj.insert("entryPoint".into(), Value::String(self.entry_point.clone()));
        let producer = obj.entry("producer").or_insert_with(|| json!({}));
        if !producer.is_object() {
            *producer = json!({});
        }
        if let Some(p) = producer.as_object_mut() {
            let app = p.entry("application").or_insert_with(|| json!({}));
            if !app.is_object() {
                *app = json!({});
            }
            if let Some(a) = app.as_object_mut() {
                a.insert("name".into(), Value::String(PRODUCER_NAME.into()));
                a.insert("version".into(), Value::String(PRODUCER_VERSION.into()));
            }
        }
        let has_title = obj.get("title").and_then(Value::as_str).map(|s| !s.is_empty()).unwrap_or(false);
        if !has_title {
            obj.insert("title".into(), Value::String(self.title.clone()));
        }
        Value::Object(obj)
    }

    pub fn save(&mut self, target: Option<&Path>, backup_root: Option<&Path>, force: bool) -> Result<SaveReceipt> {
        let target_path = target
            .map(Path::to_path_buf)
            .or_else(|| self.path.clone())
            .ok_or_else(|| CoreError::InvalidInput(tr("未指定保存路径", "No save path specified").into()))?;
        let target_ext = extension_lower(&target_path.to_string_lossy());
        if self.kind != DocKind::Mdz && (target_ext == "mdz" || target_ext == "zip") {
            return Err(CoreError::InvalidInput(tr("请先将文本转换为单文件文档再保存为 .mdz", "Convert the text to an MDZ document before saving as .mdz.").into()));
        }
        let same_existing = self
            .path
            .as_ref()
            .map(|p| p.to_string_lossy().replace('/', "\\").to_lowercase() == target_path.to_string_lossy().replace('/', "\\").to_lowercase())
            .unwrap_or(false);
        if same_existing && !force {
            if let Some(fp) = &self.fingerprint {
                if target_path.exists() && fp.has_changed(&target_path) {
                    return Err(CoreError::Conflict(tr("文件已被外部程序修改，已阻止覆盖", "The file changed on disk. Overwrite blocked.").into()));
                }
            }
        }
        if !same_existing && target_path.exists() && !force {
            return Err(CoreError::Conflict(tr_format!("目标文件已存在：{}", "The destination file already exists — {}", target_path.display())));
        }
        let parent = target_path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."));
        if !parent.is_dir() {
            return Err(CoreError::NotFound(tr_format!("保存目录不存在：{}", "The save folder does not exist — {}", parent.display())));
        }
        if self.kind != DocKind::Mdz {
            return self.save_plain(&target_path);
        }

        let manifest = self.manifest_for_save();
        let manifest_bytes = {
            let mut b = serde_json::to_vec_pretty(&manifest)?;
            b.push(b'\n');
            b
        };
        let file_name = target_path.file_name().and_then(|s| s.to_str()).unwrap_or("document.mdz");
        let tmp_path = parent.join(format!(".{file_name}.{}.{}.mdpack.tmp", std::process::id(), now_millis()));
        let write_result = (|| -> Result<()> {
            let file = fs::File::create(&tmp_path)?;
            let mut writer = ZipWriter::new(BufWriter::new(file));
            if let Some(original) = self.original.clone() {
                for (idx, meta) in original.zip.entries().iter().enumerate() {
                    if idx == original.entry_index || Some(idx) == original.manifest_index {
                        continue;
                    }
                    if meta.is_dir {
                        let wm = ZipWriteMeta {
                            name: meta.name.clone(),
                            method: 0,
                            mod_time: meta.mod_time,
                            mod_date: meta.mod_date,
                            internal_attrs: meta.internal_attrs,
                            external_attrs: meta.external_attrs,
                            comment: meta.comment.clone(),
                            crc32: 0,
                            uncompressed_size: 0,
                        };
                        writer.add_entry(wm, &[])?;
                        continue;
                    }
                    let normalized = nfc(meta.name.trim_end_matches('/'));
                    if self.added_assets.keys().any(|k| nfc(k) == normalized) {
                        continue;
                    }
                    let compressed = original.zip.compressed_bytes(idx)?;
                    let wm = ZipWriteMeta {
                        name: meta.name.clone(),
                        method: meta.method,
                        mod_time: meta.mod_time,
                        mod_date: meta.mod_date,
                        internal_attrs: meta.internal_attrs,
                        external_attrs: meta.external_attrs,
                        comment: meta.comment.clone(),
                        crc32: meta.crc32,
                        uncompressed_size: meta.uncompressed_size,
                    };
                    writer.add_entry(wm, compressed)?;
                }
            }
            let (mod_time, mod_date) = dos_now();
            let add_new = |writer: &mut ZipWriter<BufWriter<fs::File>>, name: &str, data: &[u8], compressible: bool| -> Result<()> {
                let (method, crc, compressed) = compress_entry(data, compressible)?;
                let wm = ZipWriteMeta {
                    name: name.to_string(),
                    method,
                    mod_time,
                    mod_date,
                    internal_attrs: 0,
                    external_attrs: 0,
                    comment: Vec::new(),
                    crc32: crc,
                    uncompressed_size: data.len() as u64,
                };
                writer.add_entry(wm, &compressed)?;
                Ok(())
            };
            // Keep a conventional ordering for newly written archives: manifest, entry, assets.
            add_new(&mut writer, "manifest.json", &manifest_bytes, true)?;
            add_new(&mut writer, &self.entry_point, self.source.as_bytes(), true)?;
            for (name, bytes) in &self.added_assets {
                let ext = extension_lower(name);
                add_new(&mut writer, name, bytes, is_compressible_ext(&ext))?;
            }
            let mut buffered = writer.finish()?;
            buffered.flush()?;
            buffered.get_ref().sync_all()?;
            Ok(())
        })();
        if let Err(err) = write_result {
            let _ = fs::remove_file(&tmp_path);
            return Err(err);
        }
        let new_bytes = match fs::read(&tmp_path) {
            Ok(b) => Arc::new(b),
            Err(err) => { let _ = fs::remove_file(&tmp_path); return Err(err.into()); }
        };
        let validated = match MdzArchive::open_bytes(new_bytes.clone()) {
            Ok(a) => a,
            Err(err) => { let _ = fs::remove_file(&tmp_path); return Err(err); }
        };
        match validated.zip.read_entry(validated.entry_index) {
            Ok(content) if content == self.source.as_bytes() => {}
            _ => {
                let _ = fs::remove_file(&tmp_path);
                return Err(CoreError::InvalidInput(tr("保存后自检失败：入口正文不一致", "Save verification failed. The main document content differs.").into()));
            }
        }
        let backup = if target_path.exists() {
            if let Some(root) = backup_root {
                backup_existing(&target_path, root, 5)?
            } else {
                None
            }
        } else {
            None
        };
        if let Err(err) = fs::rename(&tmp_path, &target_path) {
            let _ = fs::remove_file(&tmp_path);
            return Err(err.into());
        }
        let modified = fs::metadata(&target_path).ok().and_then(|m| m.modified().ok());
        let bytes_written = new_bytes.len() as u64;
        let fingerprint = FileFingerprint { len: bytes_written, modified, sha256: sha256(&new_bytes) };
        self.original = Some(Arc::new(validated));
        self.fingerprint = Some(fingerprint);
        self.manifest = manifest;
        self.added_assets.clear();
        self.path = Some(target_path.clone());
        self.title = manifest_title(&self.manifest).unwrap_or_else(|| self.title.clone());
        self.dirty = false;
        Ok(SaveReceipt { path: target_path, bytes_written, backup })
    }

    fn save_plain(&mut self, target: &Path) -> Result<SaveReceipt> {
        let parent = target.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."));
        let file_name = target.file_name().and_then(|s| s.to_str()).unwrap_or("document.md");
        let tmp_path = parent.join(format!(".{file_name}.{}.{}.mdpack.tmp", std::process::id(), now_millis()));
        let mut bytes = Vec::with_capacity(self.source.len());
        if matches!(self.kind, DocKind::PlainText { bom: true, .. }) {
            bytes.extend_from_slice(b"\xef\xbb\xbf");
        }
        if matches!(self.kind, DocKind::PlainText { crlf: true, .. }) {
            bytes.extend_from_slice(self.source.replace('\n', "\r\n").as_bytes());
        } else {
            bytes.extend_from_slice(self.source.as_bytes());
        }
        let write = (|| -> Result<()> {
            let mut file = fs::File::create(&tmp_path)?;
            file.write_all(&bytes)?;
            file.sync_all()?;
            Ok(())
        })();
        if let Err(err) = write {
            let _ = fs::remove_file(&tmp_path);
            return Err(err);
        }
        if let Err(err) = fs::rename(&tmp_path, target) {
            let _ = fs::remove_file(&tmp_path);
            return Err(err.into());
        }
        let modified = fs::metadata(target).ok().and_then(|m| m.modified().ok());
        self.fingerprint = Some(FileFingerprint { len: bytes.len() as u64, modified, sha256: sha256(&bytes) });
        self.path = Some(target.to_path_buf());
        if extension_lower(&target.to_string_lossy()) == "txt" {
            if !self.is_plain_text() {
                self.kind = DocKind::PlainText { bom: false, crlf: false };
            }
        } else {
            self.kind = DocKind::PlainMarkdown;
        }
        self.dirty = false;
        Ok(SaveReceipt { path: target.to_path_buf(), bytes_written: bytes.len() as u64, backup: None })
    }

    pub fn reload_from_disk(&mut self) -> Result<()> {
        let Some(path) = self.path.clone() else { return Err(CoreError::InvalidInput(tr("文档没有磁盘路径", "The document has no file path").into())); };
        let reopened = Self::open(&path)?;
        *self = reopened;
        Ok(())
    }

    pub fn outline(&self) -> Vec<crate::markdown::OutlineItem> {
        Document::outline_from(&self.blocks)
    }

    pub fn stats(&self) -> crate::markdown::DocStats {
        Document::stats_from(&self.source, &self.blocks)
    }

    fn export_entries(&self) -> Result<Vec<(String, bool, Vec<u8>)>> {
        let mut items: Vec<(String, bool, Vec<u8>)> = Vec::new();
        if let Some(original) = &self.original {
            for (idx, meta) in original.zip.entries().iter().enumerate() {
                if meta.is_dir {
                    items.push((meta.name.clone(), true, Vec::new()));
                    continue;
                }
                if idx == original.entry_index || Some(idx) == original.manifest_index {
                    continue;
                }
                let normalized = nfc(meta.name.trim_end_matches('/'));
                if self.added_assets.keys().any(|k| nfc(k) == normalized) {
                    continue;
                }
                items.push((meta.name.clone(), false, original.zip.read_entry(idx)?));
            }
        }
        let manifest_bytes = {
            let mut b = serde_json::to_vec_pretty(&self.manifest_for_save())?;
            b.push(b'\n');
            b
        };
        items.push(("manifest.json".into(), false, manifest_bytes));
        items.push((self.entry_point.clone(), false, self.source.as_bytes().to_vec()));
        for (name, bytes) in &self.added_assets {
            items.push((name.clone(), false, bytes.clone()));
        }
        Ok(items)
    }

    /// 解包为普通 Markdown 文件夹。目标非空时必须显式覆盖。
    pub fn export_to_folder(&self, target_dir: &Path, overwrite: bool) -> Result<ExportReport> {
        if self.kind != DocKind::Mdz {
            return Err(CoreError::Unsupported(tr("普通 Markdown 文档无需解包", "Plain Markdown documents do not need extraction").into()));
        }
        if target_dir.exists() {
            if !target_dir.is_dir() {
                return Err(CoreError::Conflict(tr("导出目标不是文件夹", "The export destination is not a folder").into()));
            }
            let non_empty = fs::read_dir(target_dir)?.next().is_some();
            if non_empty && !overwrite {
                return Err(CoreError::Conflict(tr("导出目标文件夹非空", "The export folder is not empty").into()));
            }
        } else {
            fs::create_dir_all(target_dir)?;
        }
        let mut files_written = 0usize;
        let mut bytes_written = 0u64;
        for (raw_name, is_dir, bytes) in self.export_entries()? {
            let (normalized, _) = validate_archive_path(&raw_name)?;
            let segments: Vec<&str> = normalized.split('/').collect();
            for seg in &segments {
                validate_windows_segment(seg)?;
            }
            let mut dest = target_dir.to_path_buf();
            for seg in &segments {
                dest.push(seg);
            }
            if is_dir {
                fs::create_dir_all(&dest)?;
                continue;
            }
            if let Some(parent) = dest.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(&dest, &bytes)?;
            files_written += 1;
            bytes_written += bytes.len() as u64;
        }
        Ok(ExportReport { folder: target_dir.to_path_buf(), files_written, bytes_written })
    }
}

fn validate_windows_segment(segment: &str) -> Result<()> {
    if segment.ends_with('.') || segment.ends_with(' ') {
        return Err(CoreError::UnsafePath(tr_format!("Windows 无法表示以点或空格结尾的名称：{segment}", "Windows names cannot end in a dot or space — {segment}")));
    }
    let upper = segment.to_ascii_uppercase();
    let stem = upper.split('.').next().unwrap_or("");
    let reserved = matches!(stem, "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.as_bytes()[3].is_ascii_digit());
    if reserved {
        return Err(CoreError::UnsafePath(tr_format!("Windows 保留设备名，不能解包：{segment}", "Cannot extract a reserved Windows device name — {segment}")));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown::Document;
    use std::io::Read;

    fn archive_bytes(entries: &[(&str, &[u8], bool)]) -> Vec<u8> {
        let mut w = ZipWriter::new(Vec::new());
        let (mt, md) = dos_now();
        for (name, data, compressible) in entries {
            let (method, crc, compressed) = compress_entry(data, *compressible).unwrap();
            w.add_entry(
                ZipWriteMeta {
                    name: (*name).to_string(),
                    method,
                    mod_time: mt,
                    mod_date: md,
                    internal_attrs: 0,
                    external_attrs: 0,
                    comment: Vec::new(),
                    crc32: crc,
                    uncompressed_size: data.len() as u64,
                },
                &compressed,
            ).unwrap();
        }
        w.finish().unwrap()
    }

    #[test]
    fn txt_round_trip_preserves_literal_text_bom_and_line_endings() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("笔记 01.TXT");
        for (bom, eol) in [("\u{feff}", "\r\n"), ("", "\n")] {
            let input = format!("{bom}# **原文**{eol}[链接](a){eol}");
            fs::write(&path, &input).unwrap();
            let mut doc = MdzDocument::open(&path).unwrap();
            assert!(doc.is_plain_text() && doc.blocks.is_empty());
            assert_eq!(doc.source, "# **原文**\n[链接](a)\n");
            doc.source.push_str("追加\n");
            doc.save(None, None, false).unwrap();
            assert_eq!(fs::read_to_string(&path).unwrap(), format!("{input}追加{eol}"));
        }
        fs::write(&path, [0xff, 0xfe, 0x1a, 0x4e]).unwrap();
        assert!(MdzDocument::open(&path).is_err());
    }

    #[test]
    fn resource_info_reads_metadata_without_inflating_attachments() {
        let mut bytes = archive_bytes(&[
            ("index.md", b"[PDF](files/sample%20one.pdf)", false),
            ("files/sample one.pdf", b"attachment payload", false),
        ]);
        // Corrupt just the data: listing still works, but actual reads must check CRC.
        let pos = bytes.windows(18).position(|w| w == b"attachment payload").unwrap();
        bytes[pos] ^= 1;
        let mut doc = MdzDocument::new_from_markdown_text("test", "[PDF](files/sample%20one.pdf)");
        doc.original = Some(Arc::new(MdzArchive::open_bytes(Arc::new(bytes)).unwrap()));
        let href = "files/sample%20one.pdf?view=1#page=3";
        assert_eq!(doc.resource_info(href), Some(("files/sample one.pdf".into(), 18)));
        assert!(doc.link_resource(href).is_err());
        assert!(doc.resource_info("../files/sample%20one.pdf").is_none());
        assert!(doc.resource_info("https://example.org/file.pdf").is_none());
        doc.added_assets.insert("files/sample one.pdf".into(), vec![1, 2, 3]);
        assert_eq!(doc.resource_info(href).unwrap().1, 3);
        assert_eq!(doc.link_resource(href).unwrap().unwrap().1, [1, 2, 3]);
    }

    #[test]
    fn new_markdown_indexes_headings_and_added_assets() {
        let mut doc = MdzDocument::new_from_markdown_text("标题", "# 正文\n\n[附件](files/a.pdf)\n");
        assert_eq!(doc.outline()[0].title, "正文");
        assert_eq!(doc.stats().paragraphs, 1);
        assert_eq!(doc.link_statuses()[0].kind, LinkKind::Missing);
        doc.added_assets.insert("files/a.pdf".into(), vec![1]);
        assert_eq!(doc.link_statuses()[0].kind, LinkKind::Package);
    }

    #[test]
    fn discovers_entry_point_with_manifest_and_without_manifest() {
        let manifest = br#"{"spec":{"name":"mdzip-spec","version":"1.2.2"},"entryPoint":"docs/start.md","mode":"document"}"#;
        let data = archive_bytes(&[
            ("index.md", b"# ignored", true),
            ("docs/start.md", b"# Start", true),
            ("manifest.json", manifest, true),
        ]);
        let a = MdzArchive::open_bytes(Arc::new(data)).unwrap();
        assert_eq!(a.entry_point, "docs/start.md");

        let data = archive_bytes(&[
            ("README.md", b"readme", true),
            ("notes.md", b"# Notes", true),
        ]);
        let a = MdzArchive::open_bytes(Arc::new(data)).unwrap();
        assert_eq!(a.entry_point, "notes.md");

        let data = archive_bytes(&[("a.md", b"a", true), ("b.md", b"b", true)]);
        let err = MdzArchive::open_bytes(Arc::new(data)).err().unwrap();
        assert!(matches!(err, CoreError::EntryPointAmbiguous(_)));
    }

    #[test]
    fn rejects_unsafe_paths_and_duplicate_entries() {
        for bad in ["../evil.md", "/abs.md", "a//b.md", "a/./b.md", "a\\b.md", "C:/x.md", "a:b.md", "a/*.md"] {
            let data = archive_bytes(&[(bad, b"x", true)]);
            assert!(MdzArchive::open_bytes(Arc::new(data)).is_err(), "should reject {bad}");
        }
        let data = archive_bytes(&[("a.md", b"a", true), ("a.md", b"b", true)]);
        assert!(MdzArchive::open_bytes(Arc::new(data)).is_err());
    }

    #[test]
    fn rejects_encrypted_methods_and_crc_corruption() {
        // Corrupt CRC in a valid archive's central directory.
        let mut data = archive_bytes(&[("index.md", b"# Hello", true)]);
        let pos = data.windows(4).position(|w| w == b"PK\x01\x02").unwrap();
        data[pos + 16] ^= 0xff;
        let a = MdzArchive::open_bytes(Arc::new(data)).unwrap();
        assert!(a.zip.read_entry(0).is_err());
        // Unsupported method in central directory.
        let mut data = archive_bytes(&[("index.md", b"# Hello", false)]);
        let pos = data.windows(4).position(|w| w == b"PK\x01\x02").unwrap();
        data[pos + 10] = 12;
        assert!(MdzArchive::open_bytes(Arc::new(data)).is_err());
        // Encrypted flag.
        let mut data = archive_bytes(&[("index.md", b"# Hello", false)]);
        let pos = data.windows(4).position(|w| w == b"PK\x01\x02").unwrap();
        data[pos + 8] |= 1;
        assert!(MdzArchive::open_bytes(Arc::new(data)).is_err());
    }

    #[test]
    fn create_save_preserves_unknown_entries_and_manifest_fields() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("doc.mdz");
        let manifest = br#"{"spec":{"name":"mdzip-spec","version":"1.2.2","future":true},"futureManifest":"keep-me","entryPoint":"index.md"}"#;
        let original = archive_bytes(&[
            ("index.md", "# Home\n".as_bytes(), true),
            ("manifest.json", manifest, true),
            ("notes/unknown.txt", b"unknown-bytes", true),
            ("assets/images/keep.png", b"\x89PNG\r\n\x1a\nraw", false),
        ]);
        fs::write(&path, &original).unwrap();
        let mut doc = MdzDocument::open(&path).unwrap();
        assert_eq!(doc.source, "# Home\n");
        doc.source = "# Edited Home\n".to_string();
        doc.dirty = true;
        let receipt = doc.save(None, None, false).unwrap();
        assert!(receipt.path.exists());
        let reopened = MdzDocument::open(&path).unwrap();
        assert_eq!(reopened.source, "# Edited Home\n");
        let archive = reopened.original.unwrap();
        assert_eq!(archive.read_entry_by_name("notes/unknown.txt").unwrap().unwrap(), b"unknown-bytes");
        assert_eq!(archive.read_entry_by_name("assets/images/keep.png").unwrap().unwrap(), b"\x89PNG\r\n\x1a\nraw");
        let m = archive.manifest.as_ref().unwrap();
        assert_eq!(m["futureManifest"], "keep-me");
        assert_eq!(m["spec"]["future"], true);
        assert_eq!(m["producer"]["application"]["name"], "MDZ Edit");
        // Backup created when requested.
        let backups = dir.path().join("backups");
        doc.source = "# Edited Twice\n".into();
        let r2 = doc.save(None, Some(&backups), false).unwrap();
        assert!(r2.backup.is_some());
    }

    #[test]
    fn import_rewrites_links_and_keeps_original() {
        let dir = tempfile::tempdir().unwrap();
        let md = dir.path().join("report.md");
        fs::create_dir_all(dir.path().join("pics")).unwrap();
        fs::write(dir.path().join("pics/系统 图.png"), b"PNGDATA").unwrap();
        fs::write(dir.path().join("spec.pdf"), b"%PDF-1.4 sample").unwrap();
        let original = "# Report\n\n![图](pics/系统%20图.png)\n\n[附件](spec.pdf) and [remote](https://example.com/a.png) and [missing](missing.png)\n";
        fs::write(&md, original).unwrap();
        let mut doc = MdzDocument::from_plain_import(&md).unwrap();
        assert_ne!(doc.source, original);
        assert!(doc.source.contains("assets/images/"));
        assert!(doc.source.contains("assets/files/"));
        assert!(doc.source.contains("https://example.com/a.png"));
        assert!(doc.source.contains("missing.png"));
        assert_eq!(doc.added_assets.len(), 2);
        assert_eq!(fs::read_to_string(&md).unwrap(), original, "source file must stay byte-identical");
        let saved = dir.path().join("report.mdz");
        doc.save(Some(&saved), None, true).unwrap();
        let reopened = MdzDocument::open(&saved).unwrap();
        let parsed = Document::new(&reopened.source);
        let links = parsed.link_destinations();
        assert!(links.iter().any(|l| l.dest.starts_with("assets/images/")));
        assert!(reopened.link_resource(&links[0].dest).unwrap().is_some());

        let out = dir.path().join("exported");
        let report = reopened.export_to_folder(&out, false).unwrap();
        assert!(report.files_written >= 4);
        assert!(out.join("index.md").is_file());
        assert!(out.join("manifest.json").is_file());
        assert!(out.join("assets/images").is_dir());
        assert!(out.join("assets/files").is_dir());
        assert!(reopened.export_to_folder(&out, false).is_err());
    }

    #[test]
    fn detect_external_changes_and_block_overwrite() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("doc.mdz");
        fs::write(&path, archive_bytes(&[("index.md", b"# A", true)])).unwrap();
        let mut doc = MdzDocument::open(&path).unwrap();
        doc.source = "# B".into();
        // External modification.
        let external = archive_bytes(&[("index.md", b"# External", true)]);
        fs::write(&path, &external).unwrap();
        let err = doc.save(None, None, false).unwrap_err();
        assert!(matches!(err, CoreError::Conflict(_)));
        // Original still intact because save refused to replace it.
        assert!(MdzArchive::open_path(&path).is_ok());
        // Force overwrite.
        doc.save(None, None, true).unwrap();
        assert_eq!(MdzDocument::open(&path).unwrap().source, "# B");
    }

    #[test]
    fn symlink_and_zip_bomb_limits_are_rejected() {
        // Symlink entry via Unix external attrs.
        let mut w = ZipWriter::new(Vec::new());
        let (mt, md) = dos_now();
        let (method, crc, comp) = compress_entry(b"target", false).unwrap();
        let meta = ZipWriteMeta { name: "index.md".into(), method, mod_time: mt, mod_date: md, internal_attrs: 0, external_attrs: 0, comment: Vec::new(), crc32: crc, uncompressed_size: 6 };
        // Set Unix symlink mode in central directory after writing.
        w.add_entry(meta.clone(), &comp).unwrap();
        let mut raw = w.finish().unwrap();
        let pos = raw.windows(4).position(|w| w == b"PK\x01\x02").unwrap();
        raw[pos + 5] = 3; // version made by Unix
        raw[pos + 38..pos + 42].copy_from_slice(&((0o120777u32) << 16).to_le_bytes());
        let err = ZipArchive::open_bytes(Arc::new(raw)).err().unwrap();
        assert!(matches!(err, CoreError::Zip(_)));

        // Declared size explosion with tiny data: patch uncompressed size to 500 MiB.
        let mut raw = archive_bytes(&[("index.md", b"# Hello", false)]);
        let pos = raw.windows(4).position(|w| w == b"PK\x01\x02").unwrap();
        raw[pos + 24..pos + 28].copy_from_slice(&(500u32 * 1024 * 1024).to_le_bytes());
        let err = ZipArchive::open_bytes(Arc::new(raw)).err().unwrap();
        assert!(matches!(err, CoreError::Limit(_)));
        let _ = Read::read(&mut &b""[..], &mut []);
    }
}
