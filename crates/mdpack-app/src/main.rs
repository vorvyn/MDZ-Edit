#![cfg_attr(all(windows, not(feature = "driver")), windows_subsystem = "windows")]

mod app;
#[cfg(windows)]
mod association;
mod instance;
mod office;
mod render;
mod update;

use std::path::PathBuf;

use app::*;
use gpui_kit::*;
use mdpack_core::i18n::{self, Language, tr};
#[cfg(windows)]
use mdpack_core::tr_format;

fn activate_language(preference: Language) {
    // Use the Windows display language, independent of region and keyboard layout.
    #[cfg(windows)]
    let ui_language = unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() };
    #[cfg(not(windows))]
    let ui_language = 0;
    i18n::activate(preference, ui_language);
    gpui_kit::component::set_locale(tr("zh-CN", "en"));
}

fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-n", NewDocument, Some("MdpApp")),
        KeyBinding::new("ctrl-o", OpenFile, Some("MdpApp")),
        KeyBinding::new("ctrl-s", SaveDocument, Some("MdpApp")),
        KeyBinding::new("ctrl-shift-s", SaveDocumentAs, Some("MdpApp")),
        KeyBinding::new("ctrl-w", CloseTab, Some("MdpApp")),
        KeyBinding::new("ctrl-q", QuitApp, Some("MdpApp")),
        KeyBinding::new("ctrl-f", ToggleFind, Some("MdpApp")),
        KeyBinding::new("ctrl-p", QuickOpen, Some("MdpApp")),
        KeyBinding::new("ctrl-shift-o", ToggleOutline, Some("MdpApp")),
        KeyBinding::new("ctrl-shift-m", ToggleSourceMode, Some("MdpApp")),
        KeyBinding::new("ctrl-shift-t", ReopenClosed, Some("MdpApp")),
        KeyBinding::new("ctrl-shift-i", InsertAssets, Some("MdpApp")),
        KeyBinding::new("ctrl-shift-v", PasteClipboardImage, Some("MdpApp")),
        KeyBinding::new("ctrl-z", UndoDoc, Some("MdpApp")),
        KeyBinding::new("ctrl-y", RedoDoc, Some("MdpApp")),
        KeyBinding::new("ctrl-shift-d", ToggleTheme, Some("MdpApp")),
        KeyBinding::new("ctrl-0", ResetZoom, Some("MdpApp")),
        KeyBinding::new("f1", ShowAbout, Some("MdpApp")),
        KeyBinding::new("escape", CloseOverlay, Some("MdpApp")),
    ]);
}

fn main() {
    #[cfg(windows)]
    match association::command(std::env::args_os().skip(1)) {
        Ok(true) => return,
        Ok(false) => {}
        Err(e) => {
            eprintln!("{}", tr_format!("文件关联设置失败：{e}", "Could not update file associations. {e}"));
            std::process::exit(1);
        }
    }
    let initial_files: Vec<PathBuf> = std::env::args_os()
        .skip(1)
        .filter(|a| !a.to_string_lossy().starts_with("--"))
        .map(PathBuf::from)
        .map(|p| std::path::absolute(&p).unwrap_or(p))
        .collect();
    let start_paths = mdpack_core::storage::AppPaths::discover();
    let _owner = match instance::acquire_or_forward(&start_paths, &initial_files) {
        Ok(None) => return,
        Ok(guard) => guard,
        // An unwritable settings directory should not prevent opening a document.
        Err(_) => None,
    };
    let startup = Startup::begin(start_paths, initial_files);
    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            bind_keys(cx);
            let bounds = Bounds::centered(None, size(px(1320.), px(860.)), cx);
            gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..Default::default()
                },
                cx,
                move |window, cx| cx.new(|cx| MdpApp::new(window, cx, startup)),
            )
            .detach_and_log_err(cx);
        });
}
