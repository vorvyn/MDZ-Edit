use crate::i18n::tr;
use std::fmt;
use std::io;

#[derive(Debug)]
pub enum CoreError {
    Io(io::Error),
    Zip(String),
    Manifest(String),
    EntryPoint(String),
    EntryPointAmbiguous(Vec<String>),
    UnsafePath(String),
    Limit(String),
    NotFound(String),
    Conflict(String),
    InvalidInput(String),
    Unsupported(String),
}

impl CoreError {
    pub fn code(&self) -> &'static str {
        match self {
            CoreError::Io(_) => "ERR_IO",
            CoreError::Zip(_) => "ERR_ZIP_INVALID",
            CoreError::Manifest(_) => "ERR_MANIFEST_INVALID",
            CoreError::EntryPoint(_) => "ERR_ENTRYPOINT_MISSING",
            CoreError::EntryPointAmbiguous(_) => "ERR_ENTRYPOINT_AMBIGUOUS",
            CoreError::UnsafePath(_) => "ERR_PATH_UNSAFE",
            CoreError::Limit(_) => "ERR_LIMIT",
            CoreError::NotFound(_) => "ERR_NOT_FOUND",
            CoreError::Conflict(_) => "ERR_CONFLICT",
            CoreError::InvalidInput(_) => "ERR_INVALID_INPUT",
            CoreError::Unsupported(_) => "ERR_UNSUPPORTED",
        }
    }
}

impl fmt::Display for CoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CoreError::Io(err) => write!(f, "{}{err}", tr("I/O 错误：", "I/O error — ")),
            CoreError::Zip(msg) => write!(f, "{}{msg}", tr("ZIP 无效：", "Invalid ZIP — ")),
            CoreError::Manifest(msg) => write!(f, "{}{msg}", tr("manifest.json 无效：", "Invalid manifest.json — ")),
            CoreError::EntryPoint(msg) => write!(f, "{}{msg}", tr("入口文件无效：", "Invalid entry point — ")),
            CoreError::EntryPointAmbiguous(list) => {
                write!(f, "{}{}", tr("无法确定入口 Markdown，请选择：", "Choose the main Markdown file from "), list.join(tr("、", ", ")))
            }
            CoreError::UnsafePath(msg) => write!(f, "{}{msg}", tr("不安全的路径：", "Unsafe path — ")),
            CoreError::Limit(msg) => write!(f, "{}{msg}", tr("超过安全限制：", "Safety limit exceeded — ")),
            CoreError::NotFound(msg) => write!(f, "{}{msg}", tr("不存在：", "Not found — ")),
            CoreError::Conflict(msg) => write!(f, "{}{msg}", tr("冲突：", "Conflict — ")),
            CoreError::InvalidInput(msg) => write!(f, "{}{msg}", tr("输入无效：", "Invalid input — ")),
            CoreError::Unsupported(msg) => write!(f, "{}{msg}", tr("暂不支持：", "Unsupported — ")),
        }
    }
}

impl std::error::Error for CoreError {}

impl From<io::Error> for CoreError {
    fn from(err: io::Error) -> Self {
        CoreError::Io(err)
    }
}

impl From<serde_json::Error> for CoreError {
    fn from(err: serde_json::Error) -> Self {
        CoreError::Manifest(err.to_string())
    }
}

pub type Result<T> = std::result::Result<T, CoreError>;
