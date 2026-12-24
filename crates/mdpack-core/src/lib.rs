//! MDZ Edit core library: MDZip archive, Markdown document model, storage and import/export.

pub mod error;
pub mod i18n;
pub mod markdown;
pub mod mdz;
pub mod storage;
pub mod util;
pub mod zip;

pub use error::{CoreError, Result};
pub use markdown::{Block, BlockKind, Document, Inline};
pub use mdz::{DocKind, ExportReport, LinkKind, MdzArchive, MdzDocument, SaveReceipt};
