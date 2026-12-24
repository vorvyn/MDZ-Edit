//! One UI language per editor process, shared by views and background document tasks.
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    #[serde(rename = "zh-CN")]
    Chinese,
    #[serde(rename = "en")]
    English,
    #[default]
    #[serde(rename = "system", other)]
    System,
}

impl Language {
    pub fn uses_chinese(self, windows_ui_language: u16) -> bool {
        match self {
            Self::Chinese => true,
            Self::English => false,
            // Windows LANGIDs for neutral zh-Hans, zh-CN and zh-SG.
            Self::System => matches!(windows_ui_language, 0x0004 | 0x0804 | 0x1004),
        }
    }
}

// No dictionary lookup, locking or file access on the render path.
static CHINESE: AtomicBool = AtomicBool::new(false);

pub fn activate(preference: Language, windows_ui_language: u16) {
    CHINESE.store(preference.uses_chinese(windows_ui_language), Ordering::Relaxed);
}

#[inline]
pub fn tr(zh: &'static str, en: &'static str) -> &'static str {
    if is_chinese() { zh } else { en }
}

#[inline]
pub fn is_chinese() -> bool {
    CHINESE.load(Ordering::Relaxed)
}

/// Both translations are checked by Rust's formatter, including named captures.
#[macro_export]
macro_rules! tr_format {
    ($zh:literal, $en:literal $(, $arg:expr)* $(,)?) => {
        if $crate::i18n::is_chinese() {
            format!($zh $(, $arg)*)
        } else {
            format!($en $(, $arg)*)
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn automatic_language_only_uses_simplified_chinese_for_hans() {
        for id in [0x0004, 0x0804, 0x1004] {
            assert!(Language::System.uses_chinese(id));
            assert!(!Language::English.uses_chinese(id));
        }
        // Traditional Chinese (Taiwan, Hong Kong, Macau), English, Japanese, unknown.
        for id in [0x0404, 0x0c04, 0x1404, 0x7c04, 0x0409, 0x0411, 0] {
            assert!(!Language::System.uses_chinese(id));
            assert!(Language::Chinese.uses_chinese(id));
        }
    }
}
