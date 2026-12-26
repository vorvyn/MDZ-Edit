//! GPUI's generic save prompt only offers *.*. Use the same Windows shell
//! dialog with format filters so the shell confirms the final name on overwrite.
use mdpack_core::i18n::tr;
use std::path::PathBuf;
use windows::{
    Win32::{
        Foundation::{ERROR_CANCELLED, HWND},
        System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
            CoUninitialize,
        },
        UI::{
            Input::KeyboardAndMouse::GetActiveWindow,
            Shell::{
                Common::COMDLG_FILTERSPEC, FOS_FORCEFILESYSTEM, FOS_OVERWRITEPROMPT, FOS_PATHMUSTEXIST, FileSaveDialog,
                IFileSaveDialog, IShellItem, SHCreateItemFromParsingName, SIGDN_FILESYSPATH,
            },
        },
    },
    core::{HRESULT, HSTRING, PCWSTR, Result},
};

pub fn prompt(
    directory: PathBuf,
    stem: String,
    native: &'static str,
    export: bool,
) -> impl Future<Output = Result<Option<PathBuf>>> + 'static {
    let owner = unsafe { GetActiveWindow() }.0 as usize;
    let (tx, rx) = async_channel::bounded(1);
    // A dedicated STA pumps the modal loop while GPUI keeps drawing.
    std::thread::spawn(move || {
        let result = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.ok().and_then(|_| {
            let result = choose(HWND(owner as _), directory, stem, native, export);
            unsafe { CoUninitialize() };
            result
        });
        let _ = tx.send_blocking(result);
    });
    async move { rx.recv().await.unwrap_or(Ok(None)) }
}

fn choose(owner: HWND, directory: PathBuf, stem: String, native: &str, export: bool) -> Result<Option<PathBuf>> {
    let mut types = Vec::new();
    if !export {
        if native == "md" {
            types.push((tr("Markdown 文档", "Markdown"), "md"));
        }
        if native == "txt" {
            types.push((tr("纯文本", "Plain text"), "txt"));
        }
        types.push((tr("MDZ 单文件文档", "MDZ document"), "mdz"));
    }
    types.extend([
        (tr("Word 文档", "Word document"), "docx"),
        (tr("Word 97–2003 文档", "Word 97–2003 document"), "doc"),
        (tr("WPS 文字（兼容模式）", "WPS Writer (compatibility mode)"), "wps"),
        (tr("PDF（需要 Word 或 WPS）", "PDF (requires Word or WPS)"), "pdf"),
    ]);
    let labels: Vec<_> = types
        .iter()
        .map(|(name, ext)| (HSTRING::from(format!("{name} (*.{ext})")), HSTRING::from(format!("*.{ext}"))))
        .collect();
    let filters: Vec<_> = labels
        .iter()
        .map(|(name, spec)| COMDLG_FILTERSPEC { pszName: PCWSTR(name.as_ptr()), pszSpec: PCWSTR(spec.as_ptr()) })
        .collect();
    // All COM objects and their backing strings live on this thread through Show.
    unsafe {
        let dialog: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER)?;
        dialog.SetOptions(dialog.GetOptions()? | FOS_FORCEFILESYSTEM | FOS_OVERWRITEPROMPT | FOS_PATHMUSTEXIST)?;
        if let Ok(folder) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(directory.as_os_str()), None)
        {
            let _ = dialog.SetFolder(&folder);
        }
        dialog.SetFileTypes(&filters)?;
        dialog.SetDefaultExtension(&HSTRING::from(types[0].1))?;
        dialog.SetFileName(&HSTRING::from(format!("{stem}.{}", types[0].1)))?;
        if export {
            dialog.SetTitle(&HSTRING::from(tr("另存副本 · Word / WPS / PDF", "Export a copy · Word / WPS / PDF")))?;
        }
        if let Err(e) = dialog.Show(Some(owner)) {
            if e.code() == HRESULT::from_win32(ERROR_CANCELLED.0) {
                return Ok(None);
            }
            return Err(e);
        }
        let ptr = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        let value = ptr.to_string();
        CoTaskMemFree(Some(ptr.0 as _));
        Ok(Some(PathBuf::from(value?)))
    }
}
