use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use icu_normalizer::ComposingNormalizerBorrowed;
use sha2::{Digest, Sha256};

pub fn nfc(text: &str) -> String {
    let normalizer = ComposingNormalizerBorrowed::new_nfc();
    normalizer.normalize(text).into_owned()
}

pub fn lexical_normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(data);
    hasher.finalize().into()
}

pub fn sha256_hex(data: &[u8]) -> String {
    let bytes = sha256(data);
    let mut out = String::with_capacity(64);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(out, "{b:02x}");
    }
    out
}

pub fn short_hash(data: &[u8], chars: usize) -> String {
    sha256_hex(data).chars().take(chars).collect()
}

pub fn sanitize_stem(name: &str, fallback: &str) -> String {
    let mut out = String::new();
    for ch in name.chars() {
        if ch.is_control() || matches!(ch, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
            out.push('_');
        } else if ch.is_whitespace() {
            out.push('-');
        } else {
            out.push(ch);
        }
    }
    let trimmed = out.trim_matches(|c: char| c == '-' || c == '.' || c == '_' || c == ' ');
    let stem: String = trimmed.chars().take(64).collect();
    if stem.is_empty() { fallback.to_string() } else { stem }
}

pub fn extension_lower(name: &str) -> String {
    std::path::Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default()
}

pub fn is_image_ext(ext: &str) -> bool {
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" | "ico" | "avif"
    )
}

pub fn is_compressible_ext(ext: &str) -> bool {
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "md" | "markdown" | "txt" | "json" | "svg" | "css" | "js" | "ts" | "html" | "htm" | "xml" | "csv" | "yaml" | "yml"
    )
}

pub fn encode_markdown_path(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    for ch in path.chars() {
        let encode = ch.is_ascii()
            && (ch.is_ascii_control()
                || ch == ' '
                || matches!(ch, '"' | '#' | '%' | '(' | ')' | '<' | '>' | '?' | '[' | '\\' | ']' | '^' | '`' | '{' | '|' | '}'));
        if encode {
            use std::fmt::Write as _;
            let _ = write!(out, "%{:02X}", ch as u8);
        } else {
            out.push(ch);
        }
    }
    out
}

pub fn percent_decode(input: &str) -> String {
    percent_encoding::percent_decode_str(input)
        .decode_utf8_lossy()
        .into_owned()
}

/// Convert a Windows or Unix-style local path to a forward-slash package path.
pub fn to_slash(path: &str) -> String {
    path.replace('\\', "/")
}

pub fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Current UTC time encoded as DOS date/time words.
pub fn dos_now() -> (u16, u16) {
    let now = time::OffsetDateTime::now_utc();
    let year = (now.year() - 1980).clamp(0, 127) as u16;
    let date = (year << 9) | ((now.month() as u16) << 5) | now.day() as u16;
    let time_word = ((now.hour() as u16) << 11) | ((now.minute() as u16) << 5) | ((now.second() as u16) / 2);
    (time_word, date)
}

pub fn timestamp_slug() -> String {
    let now = time::OffsetDateTime::now_utc();
    format!(
        "{:04}{:02}{:02}-{:02}{:02}{:02}-{:03}",
        now.year(),
        u8::from(now.month()),
        now.day(),
        now.hour(),
        now.minute(),
        now.second(),
        now.millisecond()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_and_hashes() {
        assert_eq!(nfc("e\u{0301}"), "é");
        assert_eq!(sha256_hex(b"abc").len(), 64);
        assert_eq!(short_hash(b"abc", 8).len(), 8);
        assert_eq!(sanitize_stem("我的 文件/v2?.pdf", "file"), "我的-文件_v2_.pdf");
    }

    #[test]
    fn encodes_markdown_paths() {
        assert_eq!(encode_markdown_path("assets/images/系统 架构-abc.png"), "assets/images/系统%20架构-abc.png");
        assert_eq!(percent_decode("assets/images/%E7%B3%BB%E7%BB%9F%20a.png"), "assets/images/系统 a.png");
    }
}
