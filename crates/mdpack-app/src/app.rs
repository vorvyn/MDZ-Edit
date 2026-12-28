use std::collections::{HashMap, HashSet};
use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui_kit::component::input::{InputEvent, InputState, TextareaState};
use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::*;
use mdpack_core::i18n::{Language, tr};
use mdpack_core::tr_format;
use mdpack_core::markdown::{Document, normalize_newlines};
use mdpack_core::mdz::{DocKind, MdzDocument};
use mdpack_core::storage::{
    AppPaths, AppSettings, RecentFile, SessionState, remember_recent, save_recent, file_modified_ms, load_recent,
    recovery_snapshot_for, write_recovery_snapshot,
};
use mdpack_core::util::{extension_lower, is_image_ext, percent_decode, short_hash};
use crate::office::{self, Format};

gpui_kit::actions!(
    mdpack,
    [
        NewDocument,
        OpenFile,
        SaveDocument,
        SaveDocumentAs,
        CloseTab,
        QuitApp,
        ToggleFind,
        ToggleOutline,
        ToggleSourceMode,
        QuickOpen,
        ReopenClosed,
        ConvertToMdz,
        ExportFolder,
        ExportOffice,
        InsertAssets,
        PasteClipboardImage,
        UndoDoc,
        RedoDoc,
        ToggleTheme,
        ResetZoom,
        ShowAbout,
        CheckUpdates,
        FileAssociations,
        UseSystemLanguage,
        UseChinese,
        UseEnglish,
        CloseOverlay
    ]
);

#[derive(Clone)]
pub enum SaveState {
    Clean,
    Dirty,
    Saving,
    Failed,
}

pub struct HistoryEntry {
    pub source: String,
}

pub enum AssetPreview {
    Loading { _task: Task<()> },
    Ready { path: PathBuf, width: u32, height: u32 },
    Missing,
}

pub struct DocTab {
    pub id: u64,
    pub doc: MdzDocument,
    pub source_mode: bool,
    pub active_block: Option<usize>,
    pub block_editor: Option<Entity<TextareaState>>,
    pub edit_range: Option<Range<usize>>,
    pub live_text: Option<String>,
    pub source_editor: Option<Entity<TextareaState>>,
    pub history: Vec<HistoryEntry>,
    pub redo: Vec<HistoryEntry>,
    pub save_state: SaveState,
    pub saving: bool,
    pub dirty_gen: u64,
    pub saving_source: Option<String>,
    pub asset_cache: HashMap<String, AssetPreview>,
    pub save_conflict: bool,
    untitled_number: Option<usize>,
    pub pending_saved_assets: Vec<String>,
    pub layout: ListState,
    pub summary: Summary,
}

pub struct ClosedDoc {
    pub doc: MdzDocument,
}

pub enum DialogState {
    CloseUnsaved { tab_id: u64 },
    ExportOverwrite { tab_id: u64, dir: PathBuf },
    ExportError(String),
    About,
    Updates,
    License,
    ThirdPartyNotices,
    Association { selected: [bool; 3] },
}

pub struct MdpApp {
    pub paths: AppPaths,
    pub settings: AppSettings,
    zoom_pixels: f32,
    zoom_save: Option<Task<()>>,
    pub recent: Vec<RecentFile>,
    pub tabs: Vec<DocTab>,
    pub active: Option<usize>,
    pub closed: Vec<ClosedDoc>,
    pub quick_query: Entity<InputState>,
    pub find_query: Entity<InputState>,
    pub replace_query: Entity<InputState>,
    pub quick_open: bool,
    pub quick_matches: Vec<RecentFile>,
    pub find_open: bool,
    pub side_open: bool,
    pub dialog: Option<DialogState>,
    pub updates: Option<crate::update::Report>,
    pub checking_updates: bool,
    pub pending_close_after_save: Option<u64>,
    pub close_window_after: bool,
    pub status_message: String,
    pub next_tab_id: u64,
    pub last_dir: PathBuf,
    pub focus_handle: FocusHandle,
    pub starting: bool,
    pub window_title: String,
    pending_opens: HashSet<String>,
    pub exporting: bool,
    history_writer: std::sync::mpsc::Sender<(SessionState, Vec<RecentFile>)>,
}

fn untitled_title(number: usize) -> String {
    let title = tr("未命名", "Untitled");
    if number == 1 { title.into() } else { format!("{title}-{number}") }
}

fn normalize_path(path: &Path) -> PathBuf {
    let canonical = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let text = canonical.to_string_lossy();
    if let Some(unc) = text.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{unc}"))
    } else if let Some(stripped) = text.strip_prefix(r"\\?\") {
        PathBuf::from(stripped)
    } else {
        canonical
    }
}

fn same_file(a: &Path, b: &Path) -> bool {
    a.to_string_lossy().replace('/', "\\").to_lowercase() == b.to_string_lossy().replace('/', "\\").to_lowercase()
}

pub struct Summary {
    pub stats: mdpack_core::markdown::DocStats,
    pub outline: Vec<mdpack_core::markdown::OutlineItem>,
    pub missing: usize,
    pub external: usize,
    pub packaged: usize,
}

impl Summary {
    fn new(doc: &MdzDocument) -> Self {
        use mdpack_core::LinkKind;
        let mut result = Self {
            stats: doc.stats(), outline: doc.outline(),
            missing: 0, external: 0, packaged: 0,
        };
        for link in doc.link_statuses() {
            match link.kind {
                LinkKind::Missing => result.missing += 1,
                LinkKind::Remote => result.external += 1,
                LinkKind::Package => result.packaged += 1,
                _ => {}
            }
        }
        result
    }
}

// Keep GPUI entities out of background work. Only assembling a tab needs the UI thread.
struct Prepared {
    doc: MdzDocument,
    summary: Summary,
}

impl Prepared {
    fn new(doc: MdzDocument) -> Self {
        let summary = Summary::new(&doc);
        Self { doc, summary }
    }

    fn open(path: &Path, paths: &AppPaths) -> mdpack_core::Result<Self> {
        let path = normalize_path(path);
        if matches!(Format::from_path(&path), Some(Format::Doc | Format::Docx | Format::Wps)) {
            return office::open(&path).map(Self::new);
        }
        let doc = MdzDocument::open(&path).or_else(|error| {
            let Some(snapshot) = recovery_snapshot_for(&paths.recovery, &path) else { return Err(error); };
            let mut recovered = MdzDocument::open(&snapshot).map_err(|_| error)?;
            recovered.path = Some(path.clone());
            recovered.dirty = true;
            recovered.title = path.file_stem().and_then(|s| s.to_str()).unwrap_or(tr("恢复稿", "Recovered Draft")).to_string();
            Ok(recovered)
        })?;
        Ok(Self::new(doc))
    }

    fn open_message(&self) -> String {
        if self.doc.path.is_none() {
            tr("已导入可编辑副本，复杂排版可能变化。请另存为 MDZ。", "Imported an editable copy. Layout may differ. Save as MDZ.").into()
        } else if self.doc.dirty {
            tr_format!("已从恢复稿打开：{}", "Opened recovered draft — {}", self.doc.title)
        } else { String::new() }
    }

    fn into_tab(self, id: u64) -> DocTab {
        let save_state = if self.doc.dirty { SaveState::Dirty } else { SaveState::Clean };
        DocTab {
            id, layout: ListState::new(self.doc.blocks.len() + 1, ListAlignment::Top, px(220.)),
            doc: self.doc, summary: self.summary, asset_cache: HashMap::new(),
            save_state, source_mode: false, active_block: None, block_editor: None,
            edit_range: None, live_text: None, source_editor: None,
            history: Vec::new(), redo: Vec::new(), saving: false, dirty_gen: 0,
            saving_source: None, save_conflict: false, untitled_number: None, pending_saved_assets: Vec::new(),
        }
    }
}

pub struct Startup {
    paths: AppPaths,
    settings: AppSettings,
    restoring: bool,
    count: usize,
    ready: async_channel::Receiver<(usize, mdpack_core::Result<Prepared>)>,
}

impl Startup {
    /// Read the requested document while the native window and GPU are initializing.
    pub fn begin(paths: AppPaths, mut files: Vec<PathBuf>) -> Self {
        let settings = AppSettings::load(&paths);
        // Pick the locale before the first background document can report an error.
        crate::activate_language(settings.language);
        let restoring = files.is_empty();
        let active = if restoring {
            let session = SessionState::load(&paths);
            files = session.tabs.into_iter().map(PathBuf::from).collect();
            session.active.unwrap_or(0)
        } else {
            files.len() - 1
        };
        let count = files.len();
        let (tx, ready) = async_channel::bounded(4);
        if count > 0 {
            let dirs = paths.clone();
            std::thread::spawn(move || {
                let first = active.min(count - 1);
                for pos in std::iter::once(first).chain((0..count).filter(|&i| i != first)) {
                    let path = &files[pos];
                    if restoring && !path.is_file() { continue; }
                    if tx.send_blocking((pos, Prepared::open(path, &dirs))).is_err() { break; }
                }
            });
        }
        Self { paths, settings, restoring, count, ready }
    }
}

impl MdpApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>, startup: Startup) -> Self {
        let Startup { paths, settings, restoring, count, ready } = startup;
        // A single writer preserves ordering when several tabs open in quick succession.
        let (history_writer, rx) = std::sync::mpsc::channel::<(SessionState, Vec<RecentFile>)>();
        let dirs = paths.clone();
        std::thread::spawn(move || {
            while let Ok(mut latest) = rx.recv() {
                for newer in rx.try_iter() { latest = newer; }
                let _ = latest.0.save(&dirs);
                let _ = save_recent(&dirs, &latest.1);
            }
        });
        window.set_window_title("MDZ Edit");
        let recent = load_recent(&paths);
        let quick_query = cx.new(|cx| InputState::new(window, cx).placeholder(tr("输入文件名或路径片段…", "Search by file name or path…")));
        let find_query = cx.new(|cx| InputState::new(window, cx).placeholder(tr("查找…", "Find…")));
        let replace_query = cx.new(|cx| InputState::new(window, cx).placeholder(tr("替换为…", "Replace with…")));
        let mut app = Self {
            paths,
            settings,
            zoom_pixels: 0.,
            zoom_save: None,
            recent,
            tabs: Vec::new(),
            active: None,
            closed: Vec::new(),
            quick_query,
            find_query,
            replace_query,
            quick_open: false,
            quick_matches: Vec::new(),
            find_open: false,
            side_open: true,
            dialog: None,
            updates: None,
            checking_updates: false,
            pending_close_after_save: None,
            close_window_after: false,
            status_message: String::new(),
            next_tab_id: count as u64 + 1,
            history_writer,
            starting: count > 0,
            window_title: "MDZ Edit".into(),
            pending_opens: HashSet::new(),
            exporting: false,
            last_dir: dirs::document_dir().or_else(|| dirs::home_dir()).unwrap_or_else(|| PathBuf::from(".")),
            focus_handle: cx.focus_handle(),
        };
        cx.subscribe_in(&app.quick_query, window, |this: &mut Self, _input, event: &InputEvent, _window, cx| {
            match event {
                InputEvent::Change => this.update_quick_matches(cx),
                InputEvent::PressEnter { .. } => this.open_first_quick_match(cx),
                _ => {}
            }
        })
        .detach();
        cx.subscribe_in(&app.find_query, window, |_this: &mut Self, _input, event: &InputEvent, _window, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        })
        .detach();
        app.apply_theme(Some(window), cx);
        // Keep update traffic and TLS initialization off the startup path.
        if app.settings.auto_check_updates {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(Duration::from_secs(15)).await;
                let _ = this.update(cx, |app, cx| {
                    if app.settings.auto_check_updates && app.updates.is_none()
                        && crate::update::due(app.settings.last_update_check, crate::update::now())
                    {
                        app.check_updates(cx);
                    }
                });
            }).detach();
        }
        if count > 0 {
            // Consume a prepared first tab immediately if it beat window creation.
            if let Ok((index, result)) = ready.try_recv() {
                app.accept_startup(index, result, restoring, cx);
            }
            cx.spawn(async move |this, cx| {
                while let Ok((index, result)) = ready.recv().await {
                    if this.update(cx, |app, cx| app.accept_startup(index, result, restoring, cx)).is_err() {
                        return;
                    }
                }
                let _ = this.update(cx, |app, cx| {
                    app.starting = false;
                    app.save_session();
                    cx.notify();
                });
            }).detach();
        }
        window.focus(&app.focus_handle, cx);
        let weak_for_close = cx.weak_entity();
        window.on_window_should_close(cx, move |_window, cx| {
            weak_for_close.update(cx, |app, cx| app.can_quit(cx)).unwrap_or(true)
        });
        let inbox_paths = app.paths.clone();
        cx.spawn_in(window, async move |this, cx| {
            let dirs = inbox_paths.clone();
            let watcher = cx.background_spawn(async move { crate::instance::watch_inbox(&dirs) }).await.ok();
            loop {
                let dirs = inbox_paths.clone();
                let forwarded = cx.background_spawn(async move { crate::instance::drain_inbox(&dirs) }).await;
                if !forwarded.is_empty() && this.update_in(cx, |app: &mut MdpApp, window, cx| {
                    window.activate_window();
                    for path in forwarded { app.open_path_async(path, cx); }
                }).is_err() { break; }
                if let Some((_, signal)) = &watcher {
                    if signal.recv().await.is_err() { break; }
                } else {
                    // Some filesystems do not support directory notifications.
                    cx.background_executor().timer(Duration::from_millis(120)).await;
                }
            }
        }).detach();
        app
    }

    pub fn show_associations(&mut self, cx: &mut Context<Self>) {
        #[cfg(windows)]
        match crate::association::selection() {
            Ok(selected) => self.dialog = Some(DialogState::Association { selected }),
            Err(err) => self.status_message = tr_format!("读取文件关联失败：{err}", "Could not read file associations. {err}"),
        }
        #[cfg(not(windows))]
        { self.status_message = tr("仅支持在 Windows 中注册文件关联", "File associations are available on Windows only.").into(); }
        cx.notify();
    }

    pub fn apply_associations(&mut self, selected: [bool; 3], cx: &mut Context<Self>) {
        #[cfg(windows)]
        {
            self.status_message = match crate::association::configure(selected.map(Some)) {
                Ok(()) if selected.contains(&true) => {
                    cx.open_url("ms-settings:defaultapps?registeredAppUser=MDZ%20Edit");
                    tr("已更新打开方式，请在 Windows 默认应用中选择 MDZ Edit", "File associations updated. Choose MDZ Edit in Windows Default Apps.").into()
                }
                Ok(()) => tr("已移除此副本注册的打开方式", "Removed this copy from Open with.").into(),
                Err(err) => tr_format!("更新文件关联失败：{err}", "Could not update file associations. {err}"),
            };
        }
        self.dialog = None;
        cx.notify();
    }

    pub fn apply_theme(&self, window: Option<&mut Window>, cx: &mut App) {
        let mode = match self.settings.theme.as_str() {
            "dark" => ThemeMode::Dark,
            _ => ThemeMode::Light,
        };
        Theme::change(mode, window, cx);
    }

    pub fn active_tab(&self) -> Option<&DocTab> {
        self.active.and_then(|i| self.tabs.get(i))
    }

    pub fn tab_index_by_id(&self, id: u64) -> Option<usize> {
        self.tabs.iter().position(|t| t.id == id)
    }

    pub fn new_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let untitled_count = self.tabs.iter().filter(|t| t.doc.path.is_none()).count();
        let title = untitled_title(untitled_count + 1);
        let mut doc = MdzDocument::new_from_markdown_text(&title, "");
        doc.dirty = false;
        let idx = self.add_tab(doc, cx);
        self.tabs[idx].untitled_number = Some(untitled_count + 1);
        self.status_message.clear();
        self.start_new_paragraph(idx, window, cx);
    }

    fn add_tab(&mut self, doc: MdzDocument, cx: &mut Context<Self>) -> usize {
        self.add_prepared(Prepared::new(doc), cx)
    }

    fn add_prepared(&mut self, prepared: Prepared, cx: &mut Context<Self>) -> usize {
        let id = self.next_tab_id;
        self.next_tab_id += 1;
        self.insert_tab(prepared, id, true, true, cx)
    }

    fn accept_startup(&mut self, index: usize, result: mdpack_core::Result<Prepared>, restoring: bool, cx: &mut Context<Self>) {
        match result {
            Ok(prepared) => {
                if prepared.doc.dirty { self.status_message = prepared.open_message(); }
                self.insert_tab(prepared, index as u64 + 1, self.active.is_none(), !restoring, cx);
            }
            Err(err) => {
                self.status_message = tr_format!("打开失败：{err}", "Could not open the file. {err}");
                cx.notify();
            }
        }
    }

    fn index_of_path(&self, path: &Path) -> Option<usize> {
        self.tabs.iter().position(|t| t.doc.path.as_ref().is_some_and(|p| same_file(p, path)))
    }

    fn insert_tab(&mut self, prepared: Prepared, id: u64, activate: bool, recent: bool, cx: &mut Context<Self>) -> usize {
        if let Some(path) = &prepared.doc.path {
            if let Some(index) = self.index_of_path(path) {
                if activate { self.activate_tab(index, cx); }
                return index;
            }
            if recent { remember_recent(&mut self.recent, path, &prepared.doc.title); }
            if activate && let Some(parent) = path.parent() {
                self.last_dir = parent.to_path_buf();
            }
        }
        // Startup tabs reserve IDs in session order. A slow tab must not steal focus.
        let idx = self.tabs.partition_point(|tab| tab.id < id);
        let tab = prepared.into_tab(id);
        tab.layout.set_scroll_handler(cx.listener(|_, _, _, cx| cx.notify()));
        self.tabs.insert(idx, tab);
        if activate {
            self.active = Some(idx);
        } else if let Some(active) = &mut self.active && *active >= idx {
            *active += 1;
        }
        self.save_session();
        cx.notify();
        idx
    }

    pub fn open_path_async(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if let Some(idx) = self.index_of_path(&path) {
            self.activate_tab(idx, cx);
            return;
        }
        let key = path.to_string_lossy().replace('/', "\\").to_lowercase();
        if !self.pending_opens.insert(key.clone()) { return; }
        self.status_message = tr_format!("正在打开 {}…", "Opening {}…", path.file_name().and_then(|s| s.to_str()).unwrap_or(tr("文档", "Document")));
        cx.notify();
        let dirs = self.paths.clone();
        let task = cx.background_spawn(async move { Prepared::open(&path, &dirs) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |app, cx| {
                app.pending_opens.remove(&key);
                match result {
                    Ok(prepared) => {
                        app.status_message = prepared.open_message();
                        app.add_prepared(prepared, cx);
                    }
                    Err(err) => app.status_message = tr_format!("打开失败：{err}", "Could not open the file. {err}"),
                }
                cx.notify();
            });
        }).detach();
    }

    pub fn open_file_dialog(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some(tr("打开或导入", "Open or Import").into()),
        });
        cx.spawn(async move |this, cx| {
            let picked = rx.await;
            let paths: Vec<PathBuf> = match picked {
                Ok(Ok(Some(paths))) => paths,
                _ => return,
            };
            let _ = this.update(cx, |app, cx| {
                for p in paths {
                    app.open_path_async(p, cx);
                }
            });
        })
        .detach();
    }

    pub fn activate_tab(&mut self, index: usize, cx: &mut Context<Self>) {
        if index >= self.tabs.len() || self.active == Some(index) {
            return;
        }
        if let Some(old) = self.active {
            self.commit_active(old, cx);
        }
        self.active = Some(index);
        self.save_session();
        self.status_message.clear();
        cx.notify();
    }

    pub fn save_session(&self) {
        if self.starting { return; }
        let session = SessionState {
            tabs: self
                .tabs
                .iter()
                .filter_map(|t| t.doc.path.as_ref().map(|p| p.to_string_lossy().to_string()))
                .collect(),
            active: self.active.and_then(|ix| {
                let tab = self.tabs.get(ix)?;
                let path = tab.doc.path.as_ref()?;
                self.tabs
                    .iter()
                    .filter(|t| t.doc.path.is_some())
                    .position(|t| t.doc.path.as_ref().map(|p| same_file(p, path)).unwrap_or(false))
            }),
            cursor_positions: HashMap::new(),
        };
        let _ = self.history_writer.send((session, self.recent.clone()));
    }

    fn schedule_autosave(&self, tab_id: u64, cx: &mut Context<Self>) {
        if !self.settings.autosave_enabled {
            return;
        }
        let delay = self.settings.autosave_ms.clamp(300, 30_000);
        let generation = self.tabs.iter().find(|t| t.id == tab_id).map(|t| t.dirty_gen).unwrap_or(0);
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(delay)).await;
            let _ = this.update(cx, |app: &mut MdpApp, cx| app.autosave_if_due(tab_id, generation, cx));
        })
        .detach();
    }

    fn autosave_if_due(&mut self, tab_id: u64, generation: u64, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.iter().find(|t| t.id == tab_id) else { return; };
        if tab.dirty_gen != generation || !tab.doc.dirty || tab.saving || !self.settings.autosave_enabled {
            return;
        }
        let has_path = tab.doc.path.is_some();
        if has_path {
            self.save_tab(tab_id, None, false, cx);
        } else {
            // Untitled documents are persisted as recovery snapshots in app data.
            let snapshot = self.doc_snapshot(tab_id, cx);
            let recovery = self.paths.recovery.clone();
            let key = format!("untitled-{}", tab_id);
            let task = cx.background_spawn(async move {
                let tmp_dir = std::env::temp_dir().join(format!("mdzedit-untitled-{key}-{}", std::process::id()));
                fs::create_dir_all(&tmp_dir)?;
                let tmp_file = tmp_dir.join("draft.mdz");
                let mut snapshot = snapshot;
                snapshot.kind = DocKind::Mdz;
                snapshot.path = None;
                snapshot.save(Some(&tmp_file), None, true)?;
                write_recovery_snapshot(&recovery, Path::new(&format!("{key}.mdz")), &tmp_file)?;
                let _ = fs::remove_dir_all(&tmp_dir);
                Ok::<(), mdpack_core::CoreError>(())
            });
            cx.spawn(async move |this, cx| {
                let result = task.await;
                let _ = this.update(cx, |app: &mut MdpApp, cx| {
                    if let Some(tab) = app.tabs.iter_mut().find(|t| t.id == tab_id) {
                        if result.is_ok() && tab.dirty_gen == generation {
                            tab.save_state = SaveState::Clean;
                        }
                    }
                    if let Err(err) = result {
                        app.status_message = tr_format!("恢复稿写入失败：{err}", "Could not save recovery draft. {err}");
                    }
                    cx.notify();
                });
            })
            .detach();
        }
    }

    fn doc_snapshot(&self, tab_id: u64, cx: &App) -> MdzDocument {
        let Some(tab) = self.tabs.iter().find(|t| t.id == tab_id) else {
            return MdzDocument::new_untitled(tr("未命名", "Untitled"));
        };
        let mut doc = tab.doc.clone();
        doc.source = self.live_source(tab_id, cx);
        doc
    }

    pub fn live_source(&self, tab_id: u64, cx: &App) -> String {
        let Some(tab) = self.tabs.iter().find(|t| t.id == tab_id) else { return String::new(); };
        if let Some(editor) = &tab.source_editor {
            return normalize_newlines(&editor.read(cx).value());
        } else if let (Some(editor), Some(range)) = (&tab.block_editor, &tab.edit_range) {
            let live = editor.read(cx).value().to_string();
            if range.start <= range.end && range.end <= tab.doc.source.len() {
                let mut s = String::with_capacity(tab.doc.source.len() + live.len());
                s.push_str(&tab.doc.source[..range.start]);
                s.push_str(&live);
                s.push_str(&tab.doc.source[range.end..]);
                return normalize_newlines(&s);
            }
        }
        tab.doc.source.clone()
    }

    pub fn commit_active(&mut self, tab_index: usize, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get_mut(tab_index) else { return; };
        let Some(editor) = tab.block_editor.take() else {
            tab.active_block = None;
            tab.edit_range = None;
            tab.live_text = None;
            return;
        };
        let text = editor.read(cx).value().to_string();
        let Some(range) = tab.edit_range.take() else {
            tab.active_block = None;
            tab.live_text = None;
            return;
        };
        tab.active_block = None;
        tab.live_text = None;
        if range.start <= range.end && range.end <= tab.doc.source.len() {
            let mut new_source = String::with_capacity(tab.doc.source.len() + text.len());
            new_source.push_str(&tab.doc.source[..range.start]);
            new_source.push_str(&text);
            new_source.push_str(&tab.doc.source[range.end..]);
            let new_source = normalize_newlines(&new_source);
            if new_source != tab.doc.source {
                tab.history.push(HistoryEntry { source: tab.doc.source.clone() });
                if tab.history.len() > 100 {
                    tab.history.remove(0);
                }
                tab.redo.clear();
                let parsed = Document::new(&new_source);
                tab.doc.source = parsed.source;
                tab.doc.blocks = parsed.blocks;
                tab.doc.dirty = true;
                tab.dirty_gen = tab.dirty_gen.wrapping_add(1);
                tab.save_state = SaveState::Dirty;
                self.refresh_document(tab_index);
                self.schedule_autosave(tab_id_of(&self.tabs[tab_index]), cx);
                // Re-borrow to update after helper calls above.
                if let Some(t) = self.tabs.get_mut(tab_index) {
                    t.doc.dirty = true;
                }
            }
        }
        cx.notify();
    }

    fn commit_tab_by_id(&mut self, tab_id: u64, cx: &mut Context<Self>) {
        if let Some(idx) = self.tab_index_by_id(tab_id) {
            self.commit_active(idx, cx);
        }
    }

    pub fn start_editing_block(&mut self, tab_index: usize, block_index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if tab_index >= self.tabs.len() || self.tabs[tab_index].source_mode {
            return;
        }
        if self.tabs[tab_index].active_block == Some(block_index) && self.tabs[tab_index].block_editor.is_some() {
            return;
        }
        self.commit_active(tab_index, cx);
        let (tab_id, range, text) = {
            let Some(tab) = self.tabs.get(tab_index) else { return; };
            let Some(block) = tab.doc.blocks.get(block_index) else { return; };
            (tab.id, block.start..block.end, block.source.clone())
        };
        let editor = cx.new(|cx| TextareaState::new(window, cx).default_value(text.clone()).auto_grow(1, 80));
        {
            let tab = &mut self.tabs[tab_index];
            tab.active_block = Some(block_index);
            tab.edit_range = Some(range);
            tab.live_text = Some(text);
            tab.block_editor = Some(editor.clone());
        }
        cx.subscribe_in(&editor, window, move |this: &mut MdpApp, editor, event: &InputEvent, _window, cx| {
            match event {
                InputEvent::Change => {
                    if let Some(tab) = this.tabs.iter_mut().find(|t| t.id == tab_id) {
                        if tab.block_editor.as_ref() == Some(editor) {
                            tab.live_text = Some(editor.read(cx).value().to_string());
                            tab.doc.dirty = true;
                            tab.dirty_gen = tab.dirty_gen.wrapping_add(1);
                            tab.save_state = SaveState::Dirty;
                        }
                    }
                    this.schedule_autosave(tab_id, cx);
                    cx.notify();
                }
                InputEvent::Blur => {
                    let is_active = this
                        .tabs
                        .iter()
                        .find(|t| t.id == tab_id)
                        .map(|t| t.block_editor.as_ref() == Some(editor))
                        .unwrap_or(false);
                    if is_active {
                        this.commit_tab_by_id(tab_id, cx);
                    }
                }
                _ => {}
            }
        })
        .detach();
        editor.update(cx, |state, cx| state.focus(window, cx));
        cx.notify();
    }

    pub fn start_new_paragraph(&mut self, tab_index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if tab_index >= self.tabs.len() || self.tabs[tab_index].source_mode {
            return;
        }
        self.commit_active(tab_index, cx);
        let (tab_id, range) = {
            let tab = &mut self.tabs[tab_index];
            let mut source = tab.doc.source.clone();
            if !source.is_empty() && !source.ends_with('\n') {
                source.push('\n');
            }
            if !source.is_empty() && !source.ends_with("\n\n") {
                source.push('\n');
            }
            if source != tab.doc.source {
                tab.history.push(HistoryEntry { source: tab.doc.source.clone() });
                tab.doc.source = source.clone();
                let parsed = Document::new(&source);
                tab.doc.source = parsed.source;
                tab.doc.blocks = parsed.blocks;
            }
            let end = tab.doc.source.len();
            (tab.id, end..end)
        };
        let editor = cx.new(|cx| TextareaState::new(window, cx).default_value("").auto_grow(1, 80));
        {
            let tab = &mut self.tabs[tab_index];
            tab.active_block = Some(tab.doc.blocks.len());
            tab.edit_range = Some(range);
            tab.live_text = Some(String::new());
            tab.block_editor = Some(editor.clone());
        }
        cx.subscribe_in(&editor, window, move |this: &mut MdpApp, editor, event: &InputEvent, _window, cx| {
            match event {
                InputEvent::Change => {
                    if let Some(tab) = this.tabs.iter_mut().find(|t| t.id == tab_id) {
                        if tab.block_editor.as_ref() == Some(editor) {
                            tab.live_text = Some(editor.read(cx).value().to_string());
                            tab.doc.dirty = true;
                            tab.dirty_gen = tab.dirty_gen.wrapping_add(1);
                            tab.save_state = SaveState::Dirty;
                        }
                    }
                    this.schedule_autosave(tab_id, cx);
                    cx.notify();
                }
                InputEvent::Blur => {
                    let is_active = this.tabs.iter().find(|t| t.id == tab_id).map(|t| t.block_editor.as_ref() == Some(editor)).unwrap_or(false);
                    if is_active {
                        this.commit_tab_by_id(tab_id, cx);
                    }
                }
                _ => {}
            }
        })
        .detach();
        editor.update(cx, |state, cx| state.focus(window, cx));
        cx.notify();
    }

    pub fn toggle_task(&mut self, tab_index: usize, block_index: usize, item_index: usize, cx: &mut Context<Self>) {
        self.commit_active(tab_index, cx);
        let Some(tab) = self.tabs.get_mut(tab_index) else { return; };
        let parsed = Document { source: tab.doc.source.clone(), blocks: tab.doc.blocks.clone() };
        if let Some(new_source) = parsed.toggle_task(block_index, item_index) {
            tab.history.push(HistoryEntry { source: tab.doc.source.clone() });
            let parsed = Document::new(&new_source);
            tab.doc.source = parsed.source;
            tab.doc.blocks = parsed.blocks;
            tab.doc.dirty = true;
            tab.dirty_gen = tab.dirty_gen.wrapping_add(1);
            tab.save_state = SaveState::Dirty;
            let id = tab.id;
            self.refresh_document(tab_index);
            self.schedule_autosave(id, cx);
            cx.notify();
        }
    }

    pub fn toggle_source_mode(&mut self, tab_index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if tab_index >= self.tabs.len() {
            return;
        }
        if self.tabs[tab_index].source_mode && self.tabs[tab_index].doc.is_plain_text() {
            return;
        }
        if !self.tabs[tab_index].source_mode {
            self.commit_active(tab_index, cx);
            let (tab_id, source) = (self.tabs[tab_index].id, self.tabs[tab_index].doc.source.clone());
            let editor = cx.new(|cx| TextareaState::new(window, cx).default_value(source).auto_grow(4, 5000));
            cx.subscribe_in(&editor, window, move |this: &mut MdpApp, editor, event: &InputEvent, _window, cx| {
                if matches!(event, InputEvent::Change) {
                    if let Some(tab) = this.tabs.iter_mut().find(|t| t.id == tab_id) {
                        if tab.source_editor.as_ref() == Some(editor) {
                            tab.doc.source = normalize_newlines(&editor.read(cx).value());
                            tab.doc.dirty = true;
                            tab.dirty_gen = tab.dirty_gen.wrapping_add(1);
                            tab.save_state = SaveState::Dirty;
                            tab.summary.stats = tab.doc.stats();
                        }
                    }
                    this.schedule_autosave(tab_id, cx);
                    cx.notify();
                }
            })
            .detach();
            self.tabs[tab_index].source_mode = true;
            self.tabs[tab_index].source_editor = Some(editor.clone());
            self.tabs[tab_index].active_block = None;
            editor.update(cx, |state, cx| state.focus(window, cx));
        } else {
            if let Some(editor) = self.tabs[tab_index].source_editor.take() {
                let text = normalize_newlines(&editor.read(cx).value());
                self.tabs[tab_index].doc.source = text;
            }
            let parsed = Document::new(&self.tabs[tab_index].doc.source);
            self.tabs[tab_index].doc.source = parsed.source;
            self.tabs[tab_index].doc.blocks = parsed.blocks;
            self.tabs[tab_index].source_mode = false;
            self.refresh_document(tab_index);
        }
        cx.notify();
    }

    pub fn undo_doc(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(idx) = self.active else { return; };
        self.commit_active(idx, cx);
        let Some(tab) = self.tabs.get_mut(idx) else { return; };
        let Some(entry) = tab.history.pop() else {
            self.status_message = tr("没有可撤销的操作", "Nothing to undo").into();
            cx.notify();
            return;
        };
        tab.redo.push(HistoryEntry { source: tab.doc.source.clone() });
        let parsed = Document::new(&entry.source);
        tab.doc.source = parsed.source;
        tab.doc.blocks = parsed.blocks;
        tab.doc.dirty = true;
        tab.dirty_gen = tab.dirty_gen.wrapping_add(1);
        tab.save_state = SaveState::Dirty;
        let source = tab.doc.source.clone();
        if let Some(editor) = tab.source_editor.clone() {
            editor.update(cx, |state, cx| state.set_value(source, window, cx));
        }
        let tab_id = tab.id;
        self.refresh_document(idx);
        self.schedule_autosave(tab_id, cx);
        cx.notify();
    }

    pub fn redo_doc(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(idx) = self.active else { return; };
        self.commit_active(idx, cx);
        let Some(tab) = self.tabs.get_mut(idx) else { return; };
        let Some(entry) = tab.redo.pop() else {
            self.status_message = tr("没有可重做的操作", "Nothing to redo").into();
            cx.notify();
            return;
        };
        tab.history.push(HistoryEntry { source: tab.doc.source.clone() });
        let parsed = Document::new(&entry.source);
        tab.doc.source = parsed.source;
        tab.doc.blocks = parsed.blocks;
        tab.doc.dirty = true;
        tab.dirty_gen = tab.dirty_gen.wrapping_add(1);
        tab.save_state = SaveState::Dirty;
        let source = tab.doc.source.clone();
        if let Some(editor) = tab.source_editor.clone() {
            editor.update(cx, |state, cx| state.set_value(source, window, cx));
        }
        let tab_id = tab.id;
        self.refresh_document(idx);
        self.schedule_autosave(tab_id, cx);
        cx.notify();
    }

    // Called only for visible rows (plus a small overdraw). Never decompress on the UI thread.
    pub fn request_preview(&mut self, idx: usize, row: usize, cx: &mut Context<Self>) {
        let tab = &mut self.tabs[idx];
        let Some(mdpack_core::Block { kind: mdpack_core::BlockKind::Image { url, .. }, .. }) = tab.doc.blocks.get(row) else { return; };
        if tab.asset_cache.contains_key(url) { return; }
        let key = url.clone();
        let id = tab.id;
        let Some(input) = PreviewInput::resolve(&tab.doc, url) else {
            tab.asset_cache.insert(key, AssetPreview::Missing);
            return;
        };
        let cache = self.paths.cache.join("assets");
        let task = cx.background_spawn(async move { input.load(&cache).unwrap_or(AssetPreview::Missing) });
        let url = key.clone();
        let update = cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |app, cx| {
                let Some(idx) = app.tab_index_by_id(id) else { return; };
                let tab = &mut app.tabs[idx];
                tab.asset_cache.insert(url, result);
                tab.layout.remeasure();
                cx.notify();
            });
        });
        tab.asset_cache.insert(key, AssetPreview::Loading { _task: update });
    }

    fn refresh_document(&mut self, idx: usize) {
        if let Some(tab) = self.tabs.get_mut(idx) {
            tab.summary = Summary::new(&tab.doc);
            tab.asset_cache.retain(|_, v| matches!(v, AssetPreview::Ready { .. }));
            let top = tab.layout.logical_scroll_top();
            tab.layout.reset(tab.doc.blocks.len() + 1);
            tab.layout.scroll_to(top);
        }
    }

    pub fn close_active_request(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(idx) = self.active else { return; };
        self.commit_active(idx, cx);
        let Some(tab) = self.tabs.get(idx) else { return; };
        if tab.doc.dirty {
            let id = tab.id;
            self.close_window_after = false;
            self.dialog = Some(DialogState::CloseUnsaved { tab_id: id });
            cx.notify();
        } else {
            self.close_tab_force(idx, window, cx);
        }
    }

    pub fn close_tab_force(&mut self, idx: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.commit_active(idx, cx);
        if idx >= self.tabs.len() {
            return;
        }
        let tab = self.tabs.remove(idx);
        self.closed.push(ClosedDoc { doc: tab.doc });
        if self.closed.len() > 20 {
            self.closed.remove(0);
        }
        self.active = if self.tabs.is_empty() {
            None
        } else if idx >= self.tabs.len() {
            Some(self.tabs.len() - 1)
        } else {
            Some(idx)
        };
        if let Some(active) = self.active {
            if let Some(t) = self.tabs.get(active) {
                let _ = t;
            }
        }
        self.dialog = None;
        self.save_session();
        window.focus(&self.focus_handle, cx);
        // Update recent cleanup if needed.
        cx.notify();
    }

    pub fn close_tab_by_id_force(&mut self, tab_id: u64, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(idx) = self.tab_index_by_id(tab_id) {
            self.close_tab_force(idx, window, cx);
        }
    }

    pub fn reopen_closed(&mut self, cx: &mut Context<Self>) {
        let Some(closed) = self.closed.pop() else {
            self.status_message = tr("没有可重新打开的标签", "No closed tabs to reopen").into();
            cx.notify();
            return;
        };
        let doc = closed.doc;
        if let Some(path) = &doc.path {
            if let Some(idx) = self.tabs.iter().position(|t| t.doc.path.as_ref().map(|p| same_file(p, path)).unwrap_or(false)) {
                self.active = Some(idx);
                cx.notify();
                return;
            }
        }
        let idx = self.add_tab(doc, cx);
        self.active = Some(idx);
        self.status_message = tr("已重新打开关闭的标签", "Reopened closed tab").into();
        cx.notify();
    }

    pub fn save_current(&mut self, cx: &mut Context<Self>) {
        let Some(tab) = self.active_tab() else {
            self.status_message = tr("没有打开的文档", "No document open").into();
            cx.notify();
            return;
        };
        let id = tab.id;
        if tab.doc.path.is_none() {
            self.begin_save_as(id, cx);
        } else {
            self.save_tab(id, None, false, cx);
        }
    }

    pub fn save_current_as(&mut self, cx: &mut Context<Self>) {
        let Some(tab) = self.active_tab() else { return; };
        let id = tab.id;
        self.begin_save_as(id, cx);
    }

    pub(crate) fn begin_save_as(&mut self, tab_id: u64, cx: &mut Context<Self>) {
        self.choose_destination(tab_id, false, cx);
    }

    pub fn export_office(&mut self, cx: &mut Context<Self>) {
        if let Some(tab) = self.active_tab() {
            self.choose_destination(tab.id, true, cx);
        }
    }

    fn choose_destination(&mut self, tab_id: u64, export: bool, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.iter().find(|t| t.id == tab_id) else { return; };
        let ext = if tab.doc.kind == DocKind::Mdz { "mdz" } else if tab.doc.is_plain_text() { "txt" } else { "md" };
        let stem = tab.doc.path.as_deref().and_then(Path::file_stem).and_then(|s| s.to_str())
            .unwrap_or(&tab.doc.title).trim().replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "_");
        let stem = if stem.is_empty() { tr("未命名", "Untitled").into() } else { stem };
        let dir = tab.doc.path.as_ref().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_else(|| self.last_dir.clone());
        #[cfg(windows)]
        let rx = office::dialog::prompt(dir, stem, ext, export);
        #[cfg(not(windows))]
        let rx = {
            let suggested = format!("{stem}.{}", if export { "docx" } else { ext });
            let prompt = cx.prompt_for_new_path(&dir, Some(&suggested));
            async move { prompt.await.unwrap_or(Ok(None)) }
        };
        cx.spawn(async move |this, cx| {
            let picked = rx.await;
            let _ = this.update(cx, |app: &mut MdpApp, cx| {
                if let Ok(Some(path)) = &picked && !export && Format::from_path(path).is_none() {
                    app.save_tab(tab_id, Some(path.clone()), true, cx);
                    return;
                }
                // A copy is never a successful "Save and Close" of the original.
                app.pending_close_after_save = None;
                app.close_window_after = false;
                match picked {
                    Ok(Some(path)) => app.save_office_copy(tab_id, path, cx),
                    Err(e) => app.status_message = tr_format!("无法选择保存位置：{e}", "Could not choose a destination. {e}"),
                    Ok(None) => {}
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn save_office_copy(&mut self, tab_id: u64, path: PathBuf, cx: &mut Context<Self>) {
        if self.tab_index_by_id(tab_id).is_none() { return; }
        if self.exporting {
            self.status_message = tr("正在导出，请稍后重试", "An export is already in progress. Try again shortly.").into();
            return;
        }
        if Format::from_path(&path).is_none() {
            self.dialog = Some(DialogState::ExportError(tr("请选择 .docx、.doc、.wps 或 .pdf", "Choose .docx, .doc, .wps or .pdf").into()));
            return;
        }
        self.exporting = true;
        self.status_message = tr("正在另存副本…", "Exporting a copy…").into();
        let snapshot = self.doc_snapshot(tab_id, cx);
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let task = cx.background_spawn(async move { office::save_copy(&snapshot, &path) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |app, cx| {
                app.exporting = false;
                app.status_message = match result {
                    Ok(0) => tr_format!("已另存副本：{name}", "Exported a copy — {name}"),
                    Ok(n) => tr_format!("{n} 张图片使用替代文字，已导出 {name}", "Used alt text for {n} images. Exported {name}"),
                    Err(e) => {
                        if app.dialog.is_none() { app.dialog = Some(DialogState::ExportError(e.to_string())); }
                        tr_format!("导出失败：{e}", "Export failed. {e}")
                    }
                };
                cx.notify();
            });
        }).detach();
    }

    pub fn save_tab(&mut self, tab_id: u64, target_override: Option<PathBuf>, save_as: bool, cx: &mut Context<Self>) {
        let Some(idx) = self.tab_index_by_id(tab_id) else { return; };
        // Capture live edits without closing the active editor.
        let mut snapshot = self.doc_snapshot(tab_id, cx);
        let Some(mut target) = target_override.or_else(|| snapshot.path.clone()) else {
            self.begin_save_as(tab_id, cx);
            return;
        };
        let ext = extension_lower(&target.to_string_lossy());
        if snapshot.kind != DocKind::Mdz && (ext == "mdz" || ext == "zip") {
            // Convert plain Markdown to a single-file document on "Save As .mdz".
            let base = snapshot.path.as_ref().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_else(|| self.last_dir.clone());
            let title = target.file_stem().and_then(|s| s.to_str()).unwrap_or(&snapshot.title).to_string();
            match MdzDocument::from_plain_source(&title, &snapshot.source, &base) {
                Ok(mut converted) => {
                    converted.title = title;
                    converted.path = None;
                    snapshot = converted;
                }
                Err(err) => {
                    self.status_message = tr_format!("转换失败：{err}", "Conversion failed. {err}");
                    cx.notify();
                    return;
                }
            }
        }
        if snapshot.kind == DocKind::Mdz && extension_lower(&target.to_string_lossy()).is_empty() {
            target.set_extension("mdz");
        }
        if snapshot.kind == DocKind::Mdz {
            let te = extension_lower(&target.to_string_lossy());
            if te != "mdz" && te != "zip" {
                self.status_message = tr("单文件文档请使用 .mdz 扩展名（导出普通文件夹请使用“导出 Markdown 文件夹”）", "Use the .mdz extension or choose Export as Markdown to create a folder.").into();
                self.pending_close_after_save = None;
                cx.notify();
                return;
            }
        }
        {
            let Some(tab) = self.tabs.get_mut(idx) else { return; };
            if tab.saving {
                return;
            }
            tab.saving = true;
            tab.save_state = SaveState::Saving;
            tab.saving_source = Some(snapshot.source.clone());
            tab.save_conflict = false;
            tab.pending_saved_assets = tab.doc.added_assets.keys().cloned().collect();
        }
        let backup_root = self.paths.backups.clone();
        let force = save_as;
        let recovery = self.paths.recovery.clone();
        let task = cx.background_spawn(async move {
            let receipt = snapshot.save(Some(&target), Some(&backup_root), force)?;
            let _ = write_recovery_snapshot(&recovery, &receipt.path, &receipt.path);
            Ok((receipt, snapshot))
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |app: &mut MdpApp, cx| app.finish_save(tab_id, result, cx));
        })
        .detach();
        cx.notify();
    }

    fn finish_save(&mut self, tab_id: u64, result: mdpack_core::Result<(mdpack_core::SaveReceipt, MdzDocument)>, cx: &mut Context<Self>) {
        let Some(idx) = self.tab_index_by_id(tab_id) else { return; };
        let (pending_assets, saved_source) = {
            let Some(tab) = self.tabs.get_mut(idx) else { return; };
            tab.saving = false;
            (
                std::mem::take(&mut tab.pending_saved_assets),
                tab.saving_source.take(),
            )
        };
        match result {
            Ok((receipt, saved)) => {
                let path = receipt.path;
                let live = self.live_source(tab_id, cx);
                let title = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or(tr("文档", "Document"))
                    .to_string();
                {
                    let tab = &mut self.tabs[idx];
                    tab.doc.title = title.clone();
                    tab.untitled_number = None;
                    tab.doc.dirty = saved_source.as_deref().map(|s| s != live).unwrap_or(false);
                    tab.save_state = if tab.doc.dirty { SaveState::Dirty } else { SaveState::Clean };
                    tab.save_conflict = false;
                    for key in pending_assets {
                        tab.doc.added_assets.remove(&key);
                    }
                    if tab.doc.kind != saved.kind || tab.doc.path != saved.path {
                        tab.asset_cache.clear();
                    }
                    tab.doc.path = Some(path.clone());
                    tab.doc.kind = saved.kind;
                    tab.doc.original = saved.original;
                    tab.doc.fingerprint = saved.fingerprint;
                    tab.doc.manifest = saved.manifest;
                    tab.doc.entry_point = saved.entry_point;
                    tab.doc.mode = saved.mode;
                }
                remember_recent(&mut self.recent, &path, &title);
                self.last_dir = path.parent().map(Path::to_path_buf).unwrap_or_else(|| self.last_dir.clone());
                self.status_message = tr_format!(
                    "已保存：{}", "Saved {}",
                    path.file_name().and_then(|s| s.to_str()).unwrap_or(tr("文档", "Document"))
                );
                self.refresh_document(idx);
                let should_close = self.pending_close_after_save == Some(tab_id);
                if should_close && self.tabs[idx].doc.dirty {
                    self.pending_close_after_save = None;
                    self.dialog = Some(DialogState::CloseUnsaved { tab_id });
                } else if should_close {
                    self.pending_close_after_save = None;
                    self.remove_tab_without_window(idx, cx);
                    if self.close_window_after {
                        self.close_window_after = false;
                        self.quit_app(cx);
                    }
                } else if self.tabs.get(idx).map(|t| t.doc.dirty).unwrap_or(false) {
                    self.schedule_autosave(tab_id, cx);
                }
                self.save_session();
            }
            Err(err) => {
                let message = err.to_string();
                if let Some(tab) = self.tabs.get_mut(idx) {
                    tab.save_state = SaveState::Failed;
                    tab.save_conflict = matches!(err, mdpack_core::CoreError::Conflict(_));
                }
                self.pending_close_after_save = None;
                self.close_window_after = false;
                self.status_message = tr_format!("保存失败：{message}", "Could not save. {message}");
            }
        }
        cx.notify();
    }

    fn remove_tab_without_window(&mut self, idx: usize, _cx: &mut Context<Self>) {
        if idx >= self.tabs.len() {
            return;
        }
        let tab = self.tabs.remove(idx);
        self.closed.push(ClosedDoc { doc: tab.doc });
        self.active = if self.tabs.is_empty() {
            None
        } else if idx >= self.tabs.len() {
            Some(self.tabs.len() - 1)
        } else {
            Some(idx)
        };
        self.save_session();
    }

    pub fn reload_tab(&mut self, tab_id: u64, cx: &mut Context<Self>) {
        let Some(idx) = self.tab_index_by_id(tab_id) else { return; };
        let Some(path) = self.tabs[idx].doc.path.clone() else { return; };
        match MdzDocument::open(&path) {
            Ok(doc) => {
                let id = self.tabs[idx].id;
                let mut tab = Prepared::new(doc).into_tab(id);
                tab.layout.set_scroll_handler(cx.listener(|_, _, _, cx| cx.notify()));
                tab.dirty_gen = self.tabs[idx].dirty_gen.wrapping_add(1);
                self.tabs[idx] = tab;
                self.status_message = tr("已重新从磁盘加载", "Reloaded from disk").into();
            }
            Err(err) => {
                self.status_message = tr_format!("重新加载失败：{err}", "Could not reload. {err}");
            }
        }
        cx.notify();
    }

    pub fn force_overwrite_tab(&mut self, tab_id: u64, cx: &mut Context<Self>) {
        self.save_tab(tab_id, None, true, cx);
    }

    pub fn toggle_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.find_open = !self.find_open;
        if self.find_open {
            self.find_query.update(cx, |state, cx| state.focus(window, cx));
        } else if let Some(editor) = self.active_tab().and_then(|tab| {
            tab.source_editor.as_ref().or(tab.block_editor.as_ref())
        }) {
            editor.update(cx, |state, cx| state.focus(window, cx));
        } else {
            // A closed search field must not keep keyboard focus away from the document.
            window.focus(&self.focus_handle, cx);
        }
        cx.notify();
    }

    pub fn replace_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let query = self.find_query.read(cx).value().trim().to_string();
        if query.is_empty() {
            self.status_message = tr("请输入要查找的内容", "Enter text to find.").into();
            cx.notify();
            return;
        }
        let replacement = self.replace_query.read(cx).value().to_string();
        let Some(idx) = self.active else { return; };
        self.commit_active(idx, cx);
        let Some(tab) = self.tabs.get_mut(idx) else { return; };
        if tab.source_mode {
            if let Some(editor) = tab.source_editor.clone() {
                tab.doc.source = normalize_newlines(&editor.read(cx).value());
            }
        }
        let parsed = Document::new(&tab.doc.source);
        let (new_source, count) = parsed.replace_all(&query, &replacement, false);
        if count > 0 {
            tab.history.push(HistoryEntry { source: tab.doc.source.clone() });
            let parsed_new = Document::new(&new_source);
            tab.doc.source = parsed_new.source;
            tab.doc.blocks = parsed_new.blocks;
            tab.doc.dirty = true;
            tab.dirty_gen = tab.dirty_gen.wrapping_add(1);
            tab.save_state = SaveState::Dirty;
            let source = tab.doc.source.clone();
            if let Some(editor) = tab.source_editor.clone() {
                editor.update(cx, |state, cx| state.set_value(source, window, cx));
            }
            let id = tab.id;
            self.refresh_document(idx);
            self.schedule_autosave(id, cx);
            self.status_message = tr_format!("已替换 {count} 处", "Replacements made — {count}");
        } else {
            self.status_message = tr("没有匹配内容", "No matches").into();
        }
        cx.notify();
    }

    pub fn open_quick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.quick_open = true;
        self.quick_query.update(cx, |state, cx| state.set_value("", window, cx));
        self.update_quick_matches(cx);
        self.quick_query.update(cx, |state, cx| state.focus(window, cx));
        cx.notify();
    }

    fn quick_candidates(&self) -> Vec<RecentFile> {
        let mut out: Vec<RecentFile> = self.recent.clone();
        let mut seen: HashSet<String> = out.iter().map(|r| r.path.replace('/', "\\").to_lowercase()).collect();
        let dirs: Vec<PathBuf> = self
            .active_tab()
            .and_then(|t| t.doc.path.as_ref())
            .and_then(|p| p.parent().map(Path::to_path_buf))
            .into_iter()
            .collect();
        for dir in dirs {
            if let Ok(rd) = fs::read_dir(&dir) {
                for ent in rd.filter_map(Result::ok) {
                    let p = ent.path();
                    let ext = extension_lower(&p.to_string_lossy());
                    if p.is_file() && matches!(ext.as_str(), "mdz" | "md" | "markdown" | "txt" | "zip" | "docx" | "doc" | "wps") {
                        let key = p.to_string_lossy().replace('/', "\\").to_lowercase();
                        if seen.insert(key) {
                            let title = p.file_stem().and_then(|s| s.to_str()).unwrap_or(tr("文档", "Document")).to_string();
                            out.push(RecentFile { path: p.to_string_lossy().to_string(), title, opened_ms: file_modified_ms(&p) });
                        }
                    }
                }
            }
        }
        out.truncate(80);
        out
    }

    fn update_quick_matches(&mut self, cx: &mut Context<Self>) {
        let query = self.quick_query.read(cx).value().trim().to_lowercase();
        let mut list = self.quick_candidates();
        if !query.is_empty() {
            let tokens: Vec<&str> = query.split_whitespace().collect();
            list.retain(|r| {
                let hay = format!("{} {}", r.title, r.path).to_lowercase();
                tokens.iter().all(|t| hay.contains(t))
            });
        }
        self.quick_matches = list;
        cx.notify();
    }

    fn open_first_quick_match(&mut self, cx: &mut Context<Self>) {
        let Some(first) = self.quick_matches.first().cloned() else { return; };
        self.quick_open = false;
        self.open_path_async(PathBuf::from(first.path), cx);
    }

    pub fn open_quick_match(&mut self, path: &str, cx: &mut Context<Self>) {
        self.quick_open = false;
        self.open_path_async(PathBuf::from(path), cx);
    }

    pub fn change_language(&mut self, language: Language, window: &mut Window, cx: &mut Context<Self>) {
        self.settings.language = language;
        crate::activate_language(language);
        // Keep the current input values, selections and subscriptions.
        for (field, placeholder) in [
            (&self.quick_query, tr("输入文件名或路径片段…", "Search by file name or path…")),
            (&self.find_query, tr("查找…", "Find…")),
            (&self.replace_query, tr("替换为…", "Replace with…")),
        ] {
            field.update(cx, |state, cx| state.set_placeholder(placeholder, window, cx));
        }
        for tab in &mut self.tabs {
            if let Some(number) = tab.untitled_number {
                tab.doc.title = untitled_title(number);
            }
        }
        self.status_message = match self.settings.save(&self.paths) {
            Ok(()) => String::new(),
            Err(err) => tr_format!("语言设置未能保存：{err}", "Could not save the language preference. {err}"),
        };
        cx.notify();
    }

    pub fn show_updates(&mut self, cx: &mut Context<Self>) {
        self.dialog = Some(DialogState::Updates);
        self.check_updates(cx);
        cx.notify();
    }

    pub fn check_updates(&mut self, cx: &mut Context<Self>) {
        if self.checking_updates { return; }
        self.checking_updates = true;
        let (sender, receiver) = async_channel::bounded(1);
        let _ = std::thread::Builder::new().name("update-check".into()).spawn(move || {
            let _ = sender.send_blocking(crate::update::check());
        });
        cx.spawn(async move |this, cx| {
            let report = receiver.recv().await.unwrap_or_default();
            let _ = this.update(cx, |app, cx| {
                app.checking_updates = false;
                if report.versions.iter().any(Option::is_some) {
                    app.settings.last_update_check = crate::update::now();
                    let _ = app.settings.save(&app.paths);
                }
                app.updates = Some(report);
                cx.notify();
            });
        }).detach();
        cx.notify();
    }

    pub fn document_font_size(&self) -> f32 {
        self.settings.font_size.clamp(12., 32.)
    }

    pub fn zoom_document(&mut self, event: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        if !event.modifiers.control || event.delta.pixel_delta(px(1.)).y == px(0.) {
            self.zoom_pixels = 0.;
            return;
        }
        // Consume Ctrl+wheel even at the limits so the document doesn't scroll.
        cx.stop_propagation();
        let steps = match event.delta {
            // Windows reports a user-configurable number of lines per notch.
            ScrollDelta::Lines(delta) => delta.y.signum(),
            ScrollDelta::Pixels(delta) => {
                let dy = f32::from(delta.y);
                if self.zoom_pixels * dy < 0. { self.zoom_pixels = 0.; }
                self.zoom_pixels += dy;
                let steps = (self.zoom_pixels / 40.).trunc();
                self.zoom_pixels %= 40.;
                steps
            }
        };
        self.set_document_font_size(self.document_font_size() + steps, cx);
    }

    pub fn reset_zoom(&mut self, _: &ResetZoom, _: &mut Window, cx: &mut Context<Self>) {
        self.zoom_pixels = 0.;
        self.set_document_font_size(mdpack_core::storage::default_font_size(), cx);
    }

    fn set_document_font_size(&mut self, size: f32, cx: &mut Context<Self>) {
        let size = size.clamp(12., 32.);
        if size == self.settings.font_size || self.active.is_none() { return; }
        self.settings.font_size = size;
        for tab in &self.tabs {
            tab.layout.remeasure();
        }
        // Replacing the task cancels the previous timer. Save the latest settings
        // together after a wheel gesture instead of syncing the disk on every tick.
        self.zoom_save = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(350)).await;
            let _ = this.update(cx, |app, cx| {
                app.zoom_save = None;
                if let Err(err) = app.settings.save(&app.paths) {
                    app.status_message = tr_format!("字号设置未能保存：{err}", "Could not save the font size. {err}");
                    cx.notify();
                }
            });
        }));
        cx.notify();
    }

    pub fn toggle_theme_action(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.settings.theme = if self.settings.theme == "dark" { "light".into() } else { "dark".into() };
        let _ = self.settings.save(&self.paths);
        self.apply_theme(Some(window), cx);
        cx.notify();
    }

    pub fn insert_assets_dialog(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some(tr("插入图片或附件（将存入文档包）", "Insert Image or Attachment into MDZ").into()),
        });
        cx.spawn(async move |this, cx| {
            let picked = rx.await;
            let paths = match picked {
                Ok(Ok(Some(paths))) => paths,
                _ => return,
            };
            let _ = this.update(cx, |app: &mut MdpApp, cx| {
                app.insert_asset_paths(paths, cx);
            });
        })
        .detach();
    }

    pub fn insert_asset_paths(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        if self.tabs.is_empty() {
            self.new_tab_placeholder(cx);
        }
        let Some(idx) = self.active else { return; };
        if self.tabs[idx].doc.kind != DocKind::Mdz {
            self.status_message = tr("普通 Markdown 文档无法内嵌资源，请先使用“转为单文件文档”", "Convert to MDZ before embedding images or attachments.").into();
            cx.notify();
            return;
        }
        self.commit_active(idx, cx);
        let mut additions: Vec<String> = Vec::new();
        for path in paths {
            if !path.is_file() {
                continue;
            }
            let ext = extension_lower(&path.to_string_lossy());
            if matches!(ext.as_str(), "mdz" | "md" | "markdown" | "txt" | "zip") {
                self.open_path_async(path, cx);
                continue;
            }
            let Some(name) = path.file_name().and_then(|s| s.to_str()) else { continue; };
            let Ok(bytes) = fs::read(&path) else { continue; };
            match self.tabs[idx].doc.add_asset_from_bytes(name, bytes) {
                Ok(asset_path) => {
                    let encoded = mdpack_core::util::encode_markdown_path(&asset_path);
                    if is_image_ext(&ext) {
                        let stem = Path::new(name).file_stem().and_then(|s| s.to_str()).unwrap_or(tr("图片", "Image"));
                        additions.push(format!("![{stem}]({encoded})"));
                    } else {
                        additions.push(format!("[{name}]({encoded})"));
                    }
                }
                Err(err) => self.status_message = tr_format!("插入失败：{err}", "Could not insert the file. {err}"),
            }
        }
        if additions.is_empty() {
            cx.notify();
            return;
        }
        self.append_paragraphs(idx, &additions, cx);
    }

    fn new_tab_placeholder(&mut self, cx: &mut Context<Self>) {
        let doc = MdzDocument::new_untitled(tr("未命名", "Untitled"));
        self.add_tab(doc, cx);
    }

    fn append_paragraphs(&mut self, idx: usize, snippets: &[String], cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get_mut(idx) else { return; };
        let old = tab.doc.source.clone();
        let mut new_source = old.clone();
        if !new_source.is_empty() && !new_source.ends_with('\n') {
            new_source.push('\n');
        }
        if !new_source.is_empty() && !new_source.ends_with("\n\n") {
            new_source.push('\n');
        }
        for snippet in snippets {
            new_source.push_str(snippet);
            new_source.push_str("\n\n");
        }
        let parsed = Document::new(&new_source);
        tab.history.push(HistoryEntry { source: old });
        tab.doc.source = parsed.source;
        tab.doc.blocks = parsed.blocks;
        tab.doc.dirty = true;
        tab.dirty_gen = tab.dirty_gen.wrapping_add(1);
        tab.save_state = SaveState::Dirty;
        let id = tab.id;
        self.refresh_document(idx);
        self.schedule_autosave(id, cx);
        self.status_message = tr_format!("已插入 {} 项资源到文档包", "Embedded items added — {}", snippets.len());
        cx.notify();
    }

    pub fn paste_clipboard_image(&mut self, cx: &mut Context<Self>) {
        let Some(item) = cx.read_from_clipboard() else {
            self.status_message = tr("剪贴板为空", "The clipboard is empty.").into();
            cx.notify();
            return;
        };
        let mut file_paths: Vec<PathBuf> = Vec::new();
        let mut image_bytes: Vec<(String, Vec<u8>)> = Vec::new();
        for entry in item.entries {
            match entry {
                ClipboardEntry::Image(image) => {
                    let ext = match image.format {
                        ImageFormat::Png => "png",
                        ImageFormat::Jpeg => "jpg",
                        ImageFormat::Webp => "webp",
                        ImageFormat::Gif => "gif",
                        ImageFormat::Svg => "svg",
                        _ => "png",
                    };
                    image_bytes.push((format!("pasted-{}.{ext}", mdpack_core::util::now_millis()), image.bytes));
                }
                ClipboardEntry::ExternalPaths(paths) => {
                    file_paths.extend(paths.paths().iter().cloned());
                }
                _ => {}
            }
        }
        if !image_bytes.is_empty() {
            if self.tabs.is_empty() {
                self.new_tab_placeholder(cx);
            }
            let Some(idx) = self.active else { return; };
            if self.tabs[idx].doc.kind != DocKind::Mdz {
                self.status_message = tr("普通 Markdown 文档请先转为单文件文档再粘贴图片", "Convert to MDZ before pasting images.").into();
                cx.notify();
                return;
            }
            self.commit_active(idx, cx);
            let mut additions = Vec::new();
            for (name, bytes) in image_bytes {
                match self.tabs[idx].doc.add_asset_from_bytes(&name, bytes) {
                    Ok(asset_path) => {
                        let encoded = mdpack_core::util::encode_markdown_path(&asset_path);
                        additions.push(tr_format!("![粘贴的图片]({encoded})", "![Pasted image]({encoded})"));
                    }
                    Err(err) => self.status_message = tr_format!("粘贴图片失败：{err}", "Could not paste the image. {err}"),
                }
            }
            if !additions.is_empty() {
                self.append_paragraphs(idx, &additions, cx);
            }
        }
        if !file_paths.is_empty() {
            self.insert_asset_paths(file_paths, cx);
        }
    }

    pub fn open_attachment_or_link(&mut self, idx: usize, href: &str, cx: &mut Context<Self>) {
        let raw = href.trim().trim_start_matches('<').trim_end_matches('>');
        let lower = raw.to_ascii_lowercase();
        if lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("mailto:") {
            let _ = cx.open_url(raw);
            return;
        }
        let Some(tab) = self.tabs.get(idx) else { return; };
        match tab.doc.link_resource(raw) {
            Ok(Some((package_path, bytes))) => {
                let ext = extension_lower(&package_path);
                let ext = if ext.is_empty() { "bin".to_string() } else { ext };
                let dir = self.paths.cache.join("files");
                let _ = fs::create_dir_all(&dir);
                let path = dir.join(format!("{}.{}", short_hash(&bytes, 20), ext));
                if !path.exists() {
                    let _ = fs::write(&path, &bytes);
                }
                if matches!(ext.as_str(), "md" | "markdown" | "txt") {
                    self.open_path_async(path, cx);
                } else {
                    cx.open_with_system(&path);
                    self.status_message = tr_format!("已用系统默认程序打开：{}", "Opened {} with the default app.", path.file_name().and_then(|s| s.to_str()).unwrap_or(""));
                }
            }
            Ok(None) => {
                if lower.starts_with('#') {
                    return;
                }
                // Plain Markdown relative link: open file relative to the document.
                if let Some(doc_path) = &tab.doc.path {
                    let cut = raw.find(['#', '?']).unwrap_or(raw.len());
                    let target = doc_path.parent().unwrap_or_else(|| Path::new(".")).join(percent_decode(&raw[..cut]));
                    if target.is_file() {
                        let target_ext = extension_lower(&target.to_string_lossy());
                        if matches!(target_ext.as_str(), "md" | "markdown" | "txt" | "mdz" | "zip") {
                            self.open_path_async(target, cx);
                        } else {
                            cx.open_with_system(&target);
                        }
                    } else {
                        self.status_message = tr_format!("链接目标不存在：{raw}", "Link target not found — {raw}");
                        cx.notify();
                    }
                }
            }
            Err(err) => {
                self.status_message = tr_format!("打开链接失败：{err}", "Could not open link. {err}");
                cx.notify();
            }
        }
    }

    pub fn convert_current_to_mdz(&mut self, cx: &mut Context<Self>) {
        let Some(idx) = self.active else { return; };
        self.commit_active(idx, cx);
        let Some(tab) = self.tabs.get(idx) else { return; };
        if tab.doc.kind == DocKind::Mdz {
            self.status_message = tr("当前文档已经是单文件文档", "This document is already an MDZ file.").into();
            cx.notify();
            return;
        }
        let source = self.doc_snapshot(tab.id, cx).source;
        let title = tab.doc.title.clone();
        let base = tab.doc.path.as_ref().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_else(|| self.last_dir.clone());
        let tab_id = tab.id;
        let task = cx.background_spawn(async move { MdzDocument::from_plain_source(&title, &source, &base) });
        self.status_message = tr("正在扫描本地资源并转换…", "Scanning local files and converting…").into();
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |app: &mut MdpApp, cx| {
                let Some(idx) = app.tab_index_by_id(tab_id) else { return; };
                match result {
                    Ok(doc) => {
                        let warnings = doc.manifest.get("importWarnings").and_then(|v| v.as_array()).map(|a| a.len()).unwrap_or(0);
                        let id = app.tabs[idx].id;
                        let generation = app.tabs[idx].dirty_gen.wrapping_add(1);
                        let mut tab = Prepared::new(doc).into_tab(id);
                        tab.layout.set_scroll_handler(cx.listener(|_, _, _, cx| cx.notify()));
                        tab.doc.dirty = true;
                        tab.save_state = SaveState::Dirty;
                        tab.dirty_gen = generation;
                        app.tabs[idx] = tab;
                        app.status_message = if warnings > 0 {
                            tr_format!("已转换为单文件草稿；有 {warnings} 条导入提示（见 manifest.importWarnings），请另存为 .mdz", "Converted to an MDZ draft. See manifest.importWarnings for {warnings} import warnings. Save as .mdz.")
                        } else {
                            tr("已转换为单文件草稿，请另存为 .mdz", "Converted to an MDZ draft. Save as .mdz.").into()
                        };
                        app.begin_save_as(tab_id, cx);
                    }
                    Err(err) => app.status_message = tr_format!("转换失败：{err}", "Conversion failed. {err}"),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub fn export_folder_dialog(&mut self, cx: &mut Context<Self>) {
        let Some(tab) = self.active_tab() else { return; };
        if tab.doc.kind != DocKind::Mdz {
            self.status_message = tr("普通 Markdown 文档本身已是文本文件", "This document is already a text file.").into();
            cx.notify();
            return;
        }
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(tr("选择导出为普通 Markdown 文档的位置", "Choose a Markdown export folder").into()),
        });
        cx.spawn(async move |this, cx| {
            let picked = rx.await;
            let dirs = match picked {
                Ok(Ok(Some(dirs))) => dirs,
                _ => return,
            };
            let Some(dir) = dirs.into_iter().next() else { return; };
            let _ = this.update(cx, |app: &mut MdpApp, cx| {
                let Some(tab) = app.active_tab() else { return; };
                let tab_id = tab.id;
                let snapshot = app.doc_snapshot(tab_id, cx);
                let dir_for_task = dir.clone();
                app.status_message = tr("正在导出为普通 Markdown 文档…", "Exporting as Markdown…").into();
                let task = cx.background_spawn(async move { snapshot.export_to_folder(&dir_for_task, false) });
                cx.spawn(async move |this, cx| {
                    let result = task.await;
                    let _ = this.update(cx, |app: &mut MdpApp, cx| {
                        match result {
                            Ok(report) => {
                                app.status_message = tr_format!(
                                    "已导出 {} 个文件（{} 字节）到 {}", "Exported {} files ({} bytes) to {}",
                                    report.files_written,
                                    report.bytes_written,
                                    dir.display()
                                );
                            }
                            Err(mdpack_core::CoreError::Conflict(_)) => {
                                app.status_message = tr("目标文件夹非空，等待确认", "The destination folder is not empty. Confirm to continue.").into();
                                app.dialog = Some(DialogState::ExportOverwrite { tab_id, dir });
                            }
                            Err(err) => app.status_message = tr_format!("导出失败：{err}", "Export failed. {err}"),
                        }
                        cx.notify();
                    });
                })
                .detach();
                cx.notify();
            });
        })
        .detach();
    }

    pub fn export_overwrite_confirm(&mut self, tab_id: u64, dir: PathBuf, cx: &mut Context<Self>) {
        let snapshot = self.doc_snapshot(tab_id, cx);
        self.dialog = None;
        self.status_message = tr("正在后台导出（覆盖同名文件）…", "Exporting and replacing files with matching names…").into();
        let dir_for_task = dir.clone();
        let task = cx.background_spawn(async move { snapshot.export_to_folder(&dir_for_task, true) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |app: &mut MdpApp, cx| {
                match result {
                    Ok(report) => app.status_message = tr_format!("已导出 {} 个文件到 {}", "Exported {} files to {}", report.files_written, dir.display()),
                    Err(err) => app.status_message = tr_format!("导出失败：{err}", "Export failed. {err}"),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub fn handle_dropped_paths(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        let mut assets = Vec::new();
        for path in paths {
            let ext = extension_lower(&path.to_string_lossy());
            if matches!(ext.as_str(), "mdz" | "zip" | "md" | "markdown" | "txt" | "docx" | "doc" | "wps") {
                self.open_path_async(path, cx);
            } else {
                assets.push(path);
            }
        }
        if !assets.is_empty() {
            self.insert_asset_paths(assets, cx);
        }
    }

    fn can_quit(&mut self, cx: &mut Context<Self>) -> bool {
        if self.exporting {
            self.status_message = tr("请等待副本导出完成后再退出", "Wait for the export to finish before quitting.").into();
        } else if let Some(tab) = self.tabs.iter().find(|t| t.doc.dirty) {
            self.close_window_after = true;
            self.dialog = Some(DialogState::CloseUnsaved { tab_id: tab.id });
        } else {
            if self.zoom_save.take().is_some() {
                let _ = self.settings.save(&self.paths);
            }
            return true;
        }
        cx.notify();
        false
    }

    pub fn quit_app(&mut self, cx: &mut Context<Self>) {
        if self.can_quit(cx) { cx.quit(); }
    }
}

fn tab_id_of(tab: &DocTab) -> u64 {
    tab.id
}

enum PreviewInput {
    Plain(PathBuf),
    Archive(std::sync::Arc<mdpack_core::MdzArchive>, String),
    Added(String, Vec<u8>),
}

impl PreviewInput {
    fn resolve(doc: &MdzDocument, url: &str) -> Option<Self> {
        if doc.kind == DocKind::PlainMarkdown {
            let raw = url.trim().trim_start_matches('<').trim_end_matches('>');
            let lower = raw.to_ascii_lowercase();
            if lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("data:") {
                return None;
            }
            let decoded = percent_decode(&raw[..raw.find(['#', '?']).unwrap_or(raw.len())]);
            return Some(Self::Plain(doc.path.as_ref()?.parent()?.join(decoded)));
        }
        let (path, _) = doc.resource_info(url)?;
        if let Some(bytes) = doc.added_assets.get(&path) {
            return Some(Self::Added(path, bytes.clone()));
        }
        Some(Self::Archive(doc.original.clone()?, path))
    }

    fn load(self, cache: &Path) -> Option<AssetPreview> {
        let (name, bytes) = match self {
            Self::Plain(path) => {
                if !path.is_file() { return None; }
                let (width, height) = imagesize::size(&path)
                    .map(|s| (s.width as u32, s.height as u32)).unwrap_or((720, 240));
                return Some(AssetPreview::Ready { path, width, height });
            }
            Self::Archive(archive, name) => {
                let bytes = archive.read_entry_by_name(&name).ok()??;
                (name, bytes)
            }
            Self::Added(name, bytes) => (name, bytes),
        };
        let ext = extension_lower(&name);
        let ext = if is_image_ext(&ext) { &ext } else { "png" };
        let path = cache.join(format!("{}.{ext}", short_hash(&bytes, 32)));
        if !path.is_file() {
            fs::create_dir_all(cache).ok()?;
            let tmp = path.with_extension(format!("{}-{:?}.tmp", std::process::id(), std::thread::current().id()));
            fs::write(&tmp, &bytes).ok()?;
            if fs::rename(&tmp, &path).is_err() {
                let _ = fs::remove_file(&tmp);
                if !path.is_file() { return None; }
            }
        }
        let (width, height) = imagesize::blob_size(&bytes)
            .map(|s| (s.width as u32, s.height as u32)).unwrap_or((720, 240));
        Some(AssetPreview::Ready { path, width, height })
    }
}
