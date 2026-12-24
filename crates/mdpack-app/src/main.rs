#![cfg_attr(all(windows, not(feature = "driver")), windows_subsystem = "windows")]

mod app;
mod instance;
mod render;

use std::path::PathBuf;

use app::*;
use gpui_kit::*;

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
        KeyBinding::new("f1", ShowAbout, Some("MdpApp")),
        KeyBinding::new("escape", CloseOverlay, Some("MdpApp")),
    ]);
}

fn main() {
    let initial_files: Vec<PathBuf> = std::env::args()
        .skip(1)
        .filter(|a| !a.starts_with("--"))
        .map(PathBuf::from)
        .collect();
    let start_paths = mdpack_core::storage::AppPaths::discover();
    if !instance::acquire_or_forward(&start_paths, &initial_files) {
        return;
    }
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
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
                move |window, cx| cx.new(|cx| MdpApp::new(window, cx, initial_files.clone())),
            )
            .detach_and_log_err(cx);
        });
}
