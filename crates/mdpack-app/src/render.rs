use std::path::PathBuf;

use gpui_kit::assets::IconName as Glyph;
use gpui_kit::component::{Disableable as _, Icon, Selectable as _};
use gpui_kit::component::menu::DropdownMenu as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, Textarea};
use gpui_kit::component::scroll::Scrollbar;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use mdpack_core::DocKind;
use mdpack_core::markdown::{Align, Block, BlockKind, Inline, inlines_plain_text};
use mdpack_core::util::{extension_lower, is_image_ext};

use crate::app::{
    AssetPreview, FileAssociations, CloseTab, CloseOverlay, ConvertToMdz, DialogState, DocTab, ExportFolder, InsertAssets,
    MdpApp, NewDocument, OpenFile, PasteClipboardImage, QuickOpen, QuitApp, RedoDoc,
    ReopenClosed, SaveDocument, SaveDocumentAs, SaveState, ShowAbout, ToggleFind,
    ToggleOutline, ToggleSourceMode, ToggleTheme, UndoDoc,
};

// Use the same source as Cargo and the portable distribution, even for a standalone EXE.
const LICENSE_TEXT: &str = include_str!("../../../LICENSE");
const THIRD_PARTY_NOTICES: &str = include_str!("../../../THIRD_PARTY_NOTICES.md");

fn accent(cx: &App) -> Hsla {
    if cx.theme().is_dark() { rgb(0x91b4ff).into() } else { rgb(0x305acb).into() }
}

fn chrome(cx: &App) -> Hsla {
    if cx.theme().is_dark() { rgb(0x1e2229).into() } else { rgb(0xf5f7fa).into() }
}

fn tool(id: &'static str, icon: Glyph, label: &'static str, tip: &'static str) -> Button {
    Button::new(id).small().ghost().icon(Icon::new(icon))
        .accessibility_label(label).tooltip(tip)
}

fn divider(cx: &App) -> impl IntoElement {
    div().flex_none().w(px(1.)).h(px(16.)).bg(cx.theme().border).mx_1()
}

impl MdpApp {
    fn render_toolbar(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let wide = window.viewport_size().width >= px(820.);
        let compact = window.viewport_size().width < px(610.);
        let empty = self.active_tab().is_none();
        let source = self.active_tab().is_some_and(|t| t.source_mode);
        let plain_text = self.active_tab().is_some_and(|t| t.doc.is_plain_text());
        let can_outline = !empty && !source && window.viewport_size().width >= px(700.);
        let dark = cx.theme().is_dark();
        let file = self.focus_handle.clone();
        let edit = file.clone();
        let view = file.clone();
        let theme = if dark { Glyph::Sun } else { Glyph::Moon };
        h_flex()
            .w_full().h(px(42.)).flex_none().px_2().gap_1().items_center()
            .bg(cx.theme().background).border_b_1().border_color(cx.theme().border)
            .when(!compact, |bar| bar.child(div().mx_1().text_color(accent(cx)).child(Icon::new(Glyph::NotebookPen).large())))
            .child(Button::new("file-menu").small().ghost().label("文件").dropdown_menu(move |m, _, _| {
                m.action_context(file.clone())
                    .menu_with_icon("新建", Glyph::FilePlus, Box::new(NewDocument))
                    .menu_with_icon("打开…", Glyph::FolderOpen, Box::new(OpenFile))
                    .menu_with_icon("快速打开…", Glyph::Search, Box::new(QuickOpen))
                    .separator()
                    .menu_with_icon_and_disabled("保存", Glyph::Save, Box::new(SaveDocument), empty)
                    .menu_with_disabled("另存为…", Box::new(SaveDocumentAs), empty)
                    .menu_with_disabled("转为 MDZ 单文件…", Box::new(ConvertToMdz), empty)
                    .menu_with_disabled("导出为 Markdown…", Box::new(ExportFolder), empty)
                    .separator()
                    .menu_with_icon("文件关联…", Glyph::Link2, Box::new(FileAssociations))
                    .menu_with_disabled("关闭文档", Box::new(CloseTab), empty)
                    .menu("重新打开关闭的标签", Box::new(ReopenClosed))
            }))
            .child(Button::new("edit-menu").small().ghost().label("编辑").dropdown_menu(move |m, _, _| {
                m.action_context(edit.clone())
                    .menu_with_disabled("撤销", Box::new(UndoDoc), empty)
                    .menu_with_disabled("重做", Box::new(RedoDoc), empty)
                    .separator()
                    .menu_with_disabled("查找和替换", Box::new(ToggleFind), empty)
                    .menu_with_disabled("插入图片或附件…", Box::new(InsertAssets), empty)
                    .menu_with_disabled("粘贴图片或文件", Box::new(PasteClipboardImage), empty)
            }))
            .child(Button::new("view-menu").small().ghost().label("视图").dropdown_menu(move |m, _, _| {
                m.action_context(view.clone())
                    .menu_with_disabled("切换大纲", Box::new(ToggleOutline), !can_outline)
                    .menu_with_disabled("切换源码模式", Box::new(ToggleSourceMode), empty || plain_text)
                    .menu_with_icon(if dark { "浅色主题" } else { "深色主题" }, theme, Box::new(ToggleTheme))
                    .separator().menu("关于 MDZ Edit", Box::new(ShowAbout))
            }))
            .when(!compact, |bar| bar.child(divider(cx))
                .child(tool("tb-new", Glyph::FilePlus, "新建", "新建  Ctrl+N").on_click(cx.listener(|this, _, window, cx| this.new_tab(window, cx))))
                .child(tool("tb-open", Glyph::FolderOpen, "打开", "打开  Ctrl+O").on_click(cx.listener(|this, _, _, cx| this.open_file_dialog(cx))))
                .child(tool("tb-save", Glyph::Save, "保存", "保存  Ctrl+S").disabled(empty).on_click(cx.listener(|this, _, _, cx| this.save_current(cx)))))
            .when(wide && !empty, |bar| bar.child(divider(cx))
                .child(tool("tb-undo", Glyph::Undo2, "撤销", "撤销  Ctrl+Z").on_click(cx.listener(|this, _, w, cx| this.undo_doc(w, cx))))
                .child(tool("tb-redo", Glyph::Redo2, "重做", "重做  Ctrl+Y").on_click(cx.listener(|this, _, w, cx| this.redo_doc(w, cx))))
                .child(tool("tb-insert", Glyph::Paperclip, "插入图片或附件", "插入图片或附件  Ctrl+Shift+I").on_click(cx.listener(|this, _, _, cx| this.insert_assets_dialog(cx)))))
            .child(div().flex_1())
            .when(!empty, |bar| bar
                .when(!compact, |bar| bar.child(tool("tb-find", Glyph::Search, "查找", "查找和替换  Ctrl+F").on_click(cx.listener(|this, _, w, cx| this.toggle_find(w, cx)))).child(divider(cx)))
                .child(tool("tb-outline", Glyph::PanelLeft, "大纲", "切换大纲  Ctrl+Shift+O").selected(can_outline && self.side_open).disabled(!can_outline)
                    .on_click(cx.listener(|this, _, _, cx| { this.side_open = !this.side_open; cx.notify(); })))
                .child(tool("tb-source", Glyph::CodeXml, "源码", "切换 Markdown 源码  Ctrl+Shift+M")
                    .when(!compact, |b| b.label("源码")).selected(source).disabled(plain_text)
                    .on_click(cx.listener(|this, _, window, cx| {
                        if let Some(idx) = this.active { this.toggle_source_mode(idx, window, cx); }
                    }))))
            .when(!compact, |bar| bar.child(tool("tb-theme", theme, "切换主题", "切换主题  Ctrl+Shift+D")
                .on_click(cx.listener(|this, _, w, cx| this.toggle_theme_action(w, cx)))))
            .into_any_element()
    }

    fn render_tabs(&mut self, cx: &mut Context<Self>) -> AnyElement {
        if self.tabs.is_empty() { return div().into_any_element(); }
        let tabs = self.tabs.iter().enumerate().map(|(i, tab)| {
            let name = tab.doc.path.as_deref().and_then(|p| p.file_name()).and_then(|p| p.to_str())
                .unwrap_or(&tab.doc.title);
            Tab::new().prefix(Icon::new(if tab.doc.kind == DocKind::Mdz { Glyph::FileText } else { Glyph::FileCode }).small().text_color(accent(cx)))
                .label(if tab.doc.dirty { format!("●  {name}") } else { name.to_string() })
                .suffix(Button::new(("close-tab", i)).ghost().xsmall().icon(Icon::new(Glyph::X))
                    .accessibility_label("关闭标签").tooltip("关闭标签")
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.activate_tab(i, cx);
                        this.close_active_request(window, cx);
                    })))
        });
        let plus = tool("tab-new", Glyph::Plus, "新建标签", "新建  Ctrl+N")
            .on_click(cx.listener(|this, _, w, cx| this.new_tab(w, cx)));
        h_flex().w_full().flex_none().bg(chrome(cx)).border_b_1().border_color(cx.theme().border)
            .child(TabBar::new("mdpack-tabs").folder().max_width(px(240.))
                .selected_index(self.active.unwrap_or(0)).children(tabs)
                .suffix(plus)
                .on_click(cx.listener(|this, ix: &usize, _, cx| this.activate_tab(*ix, cx))))
            .into_any_element()
    }

    fn render_welcome(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let narrow = window.viewport_size().width < px(660.);
        let muted = cx.theme().muted_foreground;
        let blue = accent(cx);
        v_flex().flex_1().min_h_0().w_full().items_center().justify_center().px_6()
            .child(v_flex().max_w(px(610.)).w_full().gap_4()
                .child(h_flex().gap_3().items_center()
                    .child(div().text_color(blue).child(Icon::new(Glyph::NotebookPen).size(px(32.))))
                    .child(div().text_3xl().font_weight(FontWeight::SEMIBOLD).child("MDZ Edit")))
                .when(self.starting, |v| v.child(div().text_color(muted).child("正在打开文档…")))
                .when(!self.starting, |v| v
                    .child(h_flex().gap_2().flex_wrap()
                        .child(Button::new("welcome-new").primary().icon(Icon::new(Glyph::FilePlus)).label("新建文档").tooltip("Ctrl+N")
                            .on_click(cx.listener(|this, _, w, cx| this.new_tab(w, cx))))
                        .child(Button::new("welcome-open").outline().icon(Icon::new(Glyph::FolderOpen)).label("打开文件…").tooltip("Ctrl+O")
                            .on_click(cx.listener(|this, _, _, cx| this.open_file_dialog(cx)))))
                    .child(h_flex().w_full().items_center().mt_4().pb_2().border_b_1().border_color(cx.theme().border)
                        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child("最近打开"))
                        .child(div().flex_1())
                        .child(Button::new("welcome-quick").ghost().small().label("快速打开    Ctrl+P")
                            .on_click(cx.listener(|this, _, w, cx| this.open_quick(w, cx)))))
                    .when(self.recent.is_empty(), |v| v.child(div().text_sm().text_color(muted).child("拖入 .mdz、.md 或 .txt 文件即可开始编辑")))
                    .child(v_flex().id("recent-scroll").max_h(window.viewport_size().height * 0.4).overflow_y_scroll()
                        .children(self.recent.iter().take(10).enumerate().map(|(i, r)| {
                            let path = PathBuf::from(&r.path);
                            let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                            let folder = path.parent().map(|p| p.display().to_string()).unwrap_or_default();
                            h_flex().id(("welcome-recent", i)).w_full().py_2().px_2().gap_3().items_center()
                                .cursor_pointer().rounded_md().hover(|s| s.bg(cx.theme().list_hover))
                                .child(Icon::new(Glyph::FileText).small().text_color(blue))
                                .child(div().flex_1().min_w_0().truncate().text_sm().child(name))
                                .when(!narrow, |row| row.child(div().max_w(px(350.)).truncate().text_xs().text_color(muted).child(folder)))
                                .on_click(cx.listener(move |this, _, _, cx| this.open_path_async(path.clone(), cx)))
                        })))))
            .into_any_element()
    }

    fn render_sidebar(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(tab) = self.active_tab() else { return div().into_any_element(); };
        let outline = &tab.summary.outline;
        let muted = cx.theme().muted_foreground;
        let blue = accent(cx);
        let active = tab.active_block.unwrap_or_else(|| tab.layout.logical_scroll_top().item_ix);
        let section = outline.iter().rposition(|o| o.block_index <= active);
        let info = &tab.summary;
        v_flex().w(px(224.)).h_full().flex_none().bg(chrome(cx))
            .border_r_1().border_color(cx.theme().border)
            .child(h_flex().px_4().pt_4().pb_3().gap_2().items_center()
                .child(Icon::new(Glyph::ListTree).small().text_color(muted))
                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child("文档大纲")))
            .child(v_flex().id(("headings", tab.id)).flex_1().min_h_0().px_2().gap_1().overflow_y_scroll()
                .when(outline.is_empty(), |el| el.child(div().px_2().text_sm().text_color(muted).child("暂无标题")))
                .children(outline.iter().enumerate().map(|(i, item)| {
                    let layout = tab.layout.clone();
                    let block = item.block_index;
                    let current = Some(i) == section;
                    h_flex().w_full().flex_none().rounded_md()
                        .when(current, |e| e.bg(blue.opacity(0.10)).text_color(blue))
                        .pl(px(4. + 12. * item.level.saturating_sub(1) as f32))
                        .child(Button::new(("outline-item", i)).ghost().small().w_full()
                            .justify_start().overflow_hidden().accessibility_label(item.title.clone())
                            .child(div().flex_1().min_w_0().truncate().text_sm()
                                .when(current, |e| e.text_color(blue).font_weight(FontWeight::SEMIBOLD)).child(item.title.clone()))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(idx) = this.active { this.commit_active(idx, cx); }
                                layout.scroll_to(ListOffset { item_ix: block.min(layout.item_count().saturating_sub(1)), offset_in_item: px(0.) });
                                cx.notify();
                            })))
                })))
            .child(v_flex().gap_1().p_4().text_xs().text_color(muted)
                .child(format!("{} 个段落  ·  {} 个标题", info.stats.paragraphs, outline.len()))
                .when(tab.doc.kind == DocKind::Mdz, |v| v.child(format!("包内 {}  ·  外部 {}  ·  缺失 {}", info.packaged, info.external, info.missing))))
            .into_any_element()
    }

    fn render_editor_area(&self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(tab) = self.active_tab() else { return div().into_any_element(); };
        if let Some(editor) = &tab.source_editor {
            return div().id(("source-scroll", tab.id)).flex_1().min_w_0().h_full().overflow_y_scroll()
                .px_6().py_4().font_family("Consolas")
                .child(Textarea::new(editor).appearance(false).bordered(false).w_full())
                .into_any_element();
        }
        let layout = tab.layout.clone();
        // Variable-height rows keep initial layout proportional to the viewport.
        div().flex_1().min_w_0().h_full().relative()
            .child(list(layout.clone(), cx.processor(|app, index, _, cx| app.render_row(index, cx))).size_full())
            .child(Scrollbar::vertical(&layout).viewport_from_layout())
            .into_any_element()
    }

    fn render_row(&mut self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some(tab_idx) = self.active else { return div().into_any_element(); };
        self.request_preview(tab_idx, index, cx);
        let tab = &self.tabs[tab_idx];
        let body = if let Some(editor) = tab.block_editor.as_ref().filter(|_| tab.active_block == Some(index)) {
            div().w_full().pl_2().py_1().border_l_2().border_color(accent(cx))
                .child(Textarea::new(editor).appearance(false).bordered(false).w_full()).into_any_element()
        } else if let Some(block) = tab.doc.blocks.get(index) {
            div().id(("mdpack-block", index)).w_full().cursor_text().px_2().py_1()
                .on_click(cx.listener(move |this, _, w, cx| this.start_editing_block(tab_idx, index, w, cx)))
                .child(render_inactive_block(tab, tab_idx, index, block, cx)).into_any_element()
        } else {
            div().id("mdpack-new-paragraph").w_full().h(px(128.)).px_2().py_2()
                .cursor_text().text_sm().text_color(cx.theme().muted_foreground)
                .when(index == 0, |row| row.child("在此输入 Markdown…"))
                .on_click(cx.listener(move |this, _, w, cx| this.start_new_paragraph(tab_idx, w, cx)))
                .into_any_element()
        };
        h_flex().w_full().justify_center().px_4()
            .when(index == 0, |row| row.pt_5())
            .child(div().w_full().min_w_0().max_w(px(820.)).pb_2()
                .text_size(px(self.settings.font_size.clamp(12., 32.))).line_height(relative(1.65))
                .child(body))
            .into_any_element()
    }

    fn render_find_bar(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        if !self.find_open {
            return div().into_any_element();
        }
        let query = self.find_query.read(cx).value().to_string();
        let count = if query.is_empty() {
            0
        } else if let Some(tab) = self.active_tab() {
            let id = tab.id;
            let source = self.live_source(id, cx);
            source.to_lowercase().matches(&query.to_lowercase()).count()
        } else {
            0
        };
        h_flex()
            .w_full()
            .px_4()
            .py_2()
            .gap_2()
            .items_center()
            .bg(cx.theme().muted)
            .border_b_1()
            .border_color(cx.theme().border)
            .child(div().flex_1().min_w_0().max_w(px(260.)).child(Input::new(&self.find_query)))
            .child(div().flex_1().min_w_0().max_w(px(240.)).child(Input::new(&self.replace_query)))
            .child(Button::new("replace-all").small().label("全部替换").on_click(cx.listener(|this, _, window, cx| this.replace_all(window, cx))))
            .when(window.viewport_size().width >= px(510.), |el| el.child(div().flex_none().text_sm().text_color(cx.theme().muted_foreground).child(format!("{count} 处"))))
            .when(window.viewport_size().width >= px(720.), |el| el.child(div().flex_1()))
            .child(Button::new("find-close").small().ghost().label("关闭").on_click(cx.listener(|this, _, _window, cx| { this.find_open = false; cx.notify(); })))
            .into_any_element()
    }

    fn render_conflict_bar(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let Some(idx) = self.active else { return div().into_any_element(); };
        let Some(tab) = self.tabs.get(idx) else { return div().into_any_element(); };
        let Some(message) = tab.last_conflict.clone() else { return div().into_any_element(); };
        let tab_id = tab.id;
        h_flex()
            .w_full()
            .px_4()
            .py_2()
            .gap_2()
            .items_center()
            .bg(cx.theme().muted)
            .border_b_1()
            .border_color(cx.theme().border)
            .child(div().flex_1().text_sm().text_color(cx.theme().warning).child(format!("{message}（已阻止自动覆盖）")))
            .child(Button::new("conflict-reload").small().label("重新加载").on_click(cx.listener(move |this, _, _window, cx| this.reload_tab(tab_id, cx))))
            .child(Button::new("conflict-saveas").small().label("另存为").on_click(cx.listener(move |this, _, _window, cx| {
                if let Some(t) = this.tabs.iter().find(|t| t.id == tab_id) {
                    let _ = t;
                }
                this.pending_close_after_save = None;
                this.begin_save_as(tab_id, cx);
            })))
            .child(Button::new("conflict-force").small().danger().label("确认覆盖").on_click(cx.listener(move |this, _, _window, cx| this.force_overwrite_tab(tab_id, cx))))
            .into_any_element()
    }

    fn render_status_bar(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let wide = window.viewport_size().width >= px(720.);
        let tab = self.active_tab();
        let mut bar = h_flex().w_full().h(px(28.)).flex_none().px_3().gap_3().items_center()
            .bg(chrome(cx)).border_t_1().border_color(cx.theme().border)
            .text_xs().text_color(cx.theme().muted_foreground);
        if let Some(t) = tab {
            let state = match t.save_state {
                SaveState::Clean if t.doc.path.is_none() => "未保存到磁盘",
                SaveState::Clean => "已保存",
                SaveState::Dirty => "未保存",
                SaveState::Saving => "正在保存…",
                SaveState::Failed => "保存失败",
            };
            bar = bar.child(h_flex().flex_none().gap_1().items_center()
                .when(matches!(t.save_state, SaveState::Clean) && t.doc.path.is_some(), |s| s.child(Icon::new(Glyph::Check).small().text_color(accent(cx))))
                .when(matches!(t.save_state, SaveState::Failed), |s| s.text_color(cx.theme().danger))
                .child(state));
        }
        bar = bar.child(div().flex_1().min_w_0().truncate().child(self.status_message.clone()));
        if let Some(t) = tab {
            let stats = &t.summary.stats;
            let mut chars = stats.characters;
            let mut words = stats.words;
            let mut lines = stats.lines;
            if let (Some(text), Some(range)) = (&t.live_text, &t.edit_range)
                && let Some(old) = t.doc.source.get(range.clone())
            {
                chars = chars.saturating_sub(old.chars().count()) + text.chars().count();
                words = words.saturating_sub(old.split_whitespace().count()) + text.split_whitespace().count();
                lines = lines.saturating_sub(old.lines().count()) + text.lines().count();
            }
            bar = bar
                .when(wide, |b| b.child(format!("{lines} 行    {words} 词")))
                .child(format!("{chars} 字符"))
                .when(wide, |b| b.child(divider(cx)).child("UTF-8"))
                .child(div().text_color(accent(cx)).child(if t.doc.kind == DocKind::Mdz { "MDZ" } else if t.doc.is_plain_text() { "纯文本" } else { "Markdown" }));
        }
        bar.into_any_element()
    }

    fn render_overlays(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut layers: Vec<AnyElement> = Vec::new();
        if self.quick_open {
            let matches = self.quick_matches.clone();
            let panel = v_flex()
                .w_full().max_w(px(640.))
                .max_h(px(480.))
                .gap_2()
                .p_3()
                .bg(cx.theme().popover)
                .text_color(cx.theme().popover_foreground)
                .border_1()
                .border_color(cx.theme().border)
                .rounded(cx.theme().radius)
                .child(Input::new(&self.quick_query))
                .child(
                    v_flex()
                        .id("quick-results")
                        .max_h(px(340.))
                        .overflow_y_scroll()
                        .gap_1()
                        .when(matches.is_empty(), |el| {
                            el.child(div().p_3().text_sm().text_color(cx.theme().muted_foreground).child("没有匹配的文档"))
                        })
                        .children(matches.iter().take(12).enumerate().map(|(i, r)| {
                            let path = r.path.clone();
                            Button::new(("quick-match", i))
                                .ghost()
                                .w_full()
                                .label(format!("{}    {}", r.title, r.path))
                                .on_click(cx.listener(move |this, _, _window, cx| this.open_quick_match(&path, cx)))
                        })),
                )
                .child(div().text_xs().text_color(cx.theme().muted_foreground).child("Enter 打开首项 · 点击列表项打开 · 仅搜索最近文档与当前目录"))
                .into_any_element();
            layers.push(
                div()
                    .absolute()
                    .occlude()
                    .top_0()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .flex()
                    .justify_center()
                    .pt(px(72.))
                    .child(panel)
                    .into_any_element(),
            );
        }
        if let Some(dialog) = &self.dialog {
            let (title, body): (String, String) = match dialog {
                DialogState::CloseUnsaved { tab_id } => {
                    let title = self.tabs.iter().find(|t| t.id == *tab_id).map(|t| t.doc.title.clone()).unwrap_or_else(|| "文档".into());
                    ("关闭未保存的文档".into(), format!("“{title}”有未保存的修改。保存后关闭，或丢弃本次修改？"))
                }
                DialogState::ExportOverwrite { tab_id, dir } => {
                    let _ = tab_id;
                    ("导出为普通 Markdown 文档".into(), format!("目标文件夹已有内容：{}\n继续会覆盖同名文件，不会删除其他文件。", dir.display()))
                }
                DialogState::Association { .. } => (
                    "文件关联".into(),
                    "选择要用 MDZ Edit 打开的文件类型。取消勾选会移除此副本注册的打开方式。默认程序由你在 Windows 设置中选择。".into(),
                ),
                DialogState::About => {
                    let notice = LICENSE_TEXT.lines().take(4).collect::<Vec<_>>().join("\n");
                    (
                        "关于 MDZ Edit".into(),
                        format!("版本 {}    ·    本地 Markdown 编辑器\n\n{notice}\n\n第三方组件遵循各自的许可证。", env!("CARGO_PKG_VERSION")),
                    )
                }
                DialogState::License => ("软件许可证".into(), LICENSE_TEXT.replace("\r\n", "\n")),
                DialogState::ThirdPartyNotices => ("第三方声明".into(), THIRD_PARTY_NOTICES.replace("\r\n", "\n")),
            };
            let mut actions = h_flex().gap_2().justify_end().w_full();
            match dialog {
                DialogState::CloseUnsaved { tab_id } => {
                    let id = *tab_id;
                    let id_save = id;
                    actions = actions
                        .child(Button::new("close-cancel").outline().label("取消").on_click(cx.listener(|this, _, _window, cx| { this.dialog = None; this.pending_close_after_save = None; this.close_window_after = false; cx.notify(); })))
                        .child(Button::new("close-discard").danger().outline().label("不保存并关闭").on_click(cx.listener(move |this, _, window, cx| {
                            let quit = this.close_window_after;
                            this.close_window_after = false;
                            this.close_tab_by_id_force(id, window, cx);
                            if quit { cx.quit(); }
                        })))
                        .child(Button::new("close-save").primary().label("保存并关闭").on_click(cx.listener(move |this, _, _window, cx| {
                            this.pending_close_after_save = Some(id_save);
                            this.dialog = None;
                            if let Some(tab) = this.tabs.iter().find(|t| t.id == id_save) {
                                if tab.doc.path.is_none() {
                                    this.begin_save_as(id_save, cx);
                                } else {
                                    this.save_tab(id_save, None, false, cx);
                                }
                            }
                        })));
                }
                DialogState::ExportOverwrite { tab_id, dir } => {
                    let id = *tab_id;
                    let dir = dir.clone();
                    actions = actions
                        .child(Button::new("export-cancel").outline().label("取消").on_click(cx.listener(|this, _, _window, cx| { this.dialog = None; cx.notify(); })))
                        .child(Button::new("export-confirm").primary().label("覆盖导出").on_click(cx.listener(move |this, _, _window, cx| this.export_overwrite_confirm(id, dir.clone(), cx))));
                }
                DialogState::Association { selected } => {
                    let selected = *selected;
                    actions = actions
                        .child(Button::new("assoc-cancel").outline().label("取消").on_click(cx.listener(|this, _, _, cx| {
                            this.dialog = None;
                            cx.notify();
                        })))
                        .child(Button::new("assoc-register").primary()
                            .label(if selected.contains(&true) { "应用并打开默认应用" } else { "移除注册" })
                            .on_click(cx.listener(move |this, _, _, cx| this.apply_associations(selected, cx))));
                }
                DialogState::About | DialogState::License | DialogState::ThirdPartyNotices => {
                    if matches!(dialog, DialogState::About) {
                        actions = actions
                            .child(Button::new("about-license").outline().label("许可证全文")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.dialog = Some(DialogState::License);
                                    cx.notify();
                                })))
                            .child(Button::new("about-notices").outline().label("第三方声明")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.dialog = Some(DialogState::ThirdPartyNotices);
                                    cx.notify();
                                })));
                    } else {
                        actions = actions.child(Button::new("notice-back").outline().label("返回")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.dialog = Some(DialogState::About);
                                cx.notify();
                            })));
                    }
                    actions = actions.child(Button::new("about-close").primary().label("关闭")
                        .on_click(cx.listener(|this, _, _, cx| { this.dialog = None; cx.notify(); })));
                }
            }
            let long_notice = matches!(dialog, DialogState::License | DialogState::ThirdPartyNotices);
            let panel = v_flex()
                .w_full().max_w(px(if long_notice { 720. } else { 460. }))
                .p_6()
                .gap_4()
                .shadow_lg()
                .bg(cx.theme().popover)
                .text_color(cx.theme().popover_foreground)
                .border_1()
                .border_color(cx.theme().border)
                .rounded(cx.theme().radius)
                .child(div().text_lg().font_weight(FontWeight::BOLD).child(title))
                .child(div()
                    .id(if matches!(dialog, DialogState::License) { "license-text" } else { "dialog-text" })
                    .max_h(window.viewport_size().height * 0.58)
                    .min_h_0()
                    .overflow_y_scroll()
                    .text_sm()
                    .when(!long_notice, |el| el.text_color(cx.theme().muted_foreground))
                    .child(div().w_full().child(body)))
                .when_some(match dialog {
                    DialogState::Association { selected } => Some(*selected),
                    _ => None,
                }, |panel, selected| {
                    panel.child(v_flex().gap_3().children([
                        ("assoc-mdz", ".mdz    MDZ 单文件文档"),
                        ("assoc-md", ".md     Markdown 文档"),
                        ("assoc-txt", ".txt      纯文本文件"),
                    ].into_iter().enumerate().map(|(i, (id, label))| {
                        Checkbox::new(id).label(label).checked(selected[i])
                            .on_change(cx.listener(move |this, checked: &bool, _, cx| {
                                if let Some(DialogState::Association { selected }) = &mut this.dialog {
                                    selected[i] = *checked;
                                    cx.notify();
                                }
                            }))
                    })))
                })
                .child(actions.flex_wrap())
                .into_any_element();
            layers.push(
                div()
                    .absolute()
                    .occlude()
                    .top_0()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(black().opacity(0.28))
                    .child(panel)
                    .into_any_element(),
            );
        }
        layers
    }

}

impl Render for MdpApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Restored background TXT tabs only need an editor when they become visible.
        if let Some(idx) = self.active && self.tabs[idx].doc.is_plain_text() && !self.tabs[idx].source_mode {
            self.toggle_source_mode(idx, window, cx);
        }
        let title = self.active_tab().map(|tab| {
            let name = tab.doc.path.as_deref().and_then(|p| p.file_name()).and_then(|n| n.to_str()).unwrap_or(&tab.doc.title);
            format!("{}{} — MDZ Edit", if tab.doc.dirty { "● " } else { "" }, name)
        }).unwrap_or_else(|| "MDZ Edit".to_string());
        if title != self.window_title {
            window.set_window_title(&title);
            self.window_title = title;
        }
        let content = if self.tabs.is_empty() {
            self.render_welcome(window, cx)
        } else {
            let sidebar = if self.side_open && !self.active_tab().is_some_and(|t| t.source_mode) && window.viewport_size().width >= px(700.) { self.render_sidebar(window, cx) } else { div().into_any_element() };
            let editor = self.render_editor_area(window, cx);
            h_flex()
                .flex_1()
                .min_h_0()
                .w_full()
                .items_stretch()
                .child(sidebar)
                .child(editor)
                .into_any_element()
        };
        let overlays = self.render_overlays(window, cx);
        let conflict_bar = self.render_conflict_bar(cx);
        let toolbar = self.render_toolbar(window, cx);
        let tabs = self.render_tabs(cx);
        let find_bar = self.render_find_bar(window, cx);
        let status = self.render_status_bar(window, cx);
        v_flex()
            .id("mdpack-root")
            .relative()
            .key_context("MdpApp")
            .track_focus(&self.focus_handle)
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .on_action(cx.listener(|this, _: &NewDocument, window, cx| this.new_tab(window, cx)))
            .on_action(cx.listener(|this, _: &OpenFile, _window, cx| this.open_file_dialog(cx)))
            .on_action(cx.listener(|this, _: &SaveDocument, _window, cx| this.save_current(cx)))
            .on_action(cx.listener(|this, _: &SaveDocumentAs, _window, cx| this.save_current_as(cx)))
            .on_action(cx.listener(|this, _: &CloseTab, window, cx| this.close_active_request(window, cx)))
            .on_action(cx.listener(|this, _: &QuitApp, _window, cx| this.quit_app(cx)))
            .on_action(cx.listener(|this, _: &ToggleFind, window, cx| this.toggle_find(window, cx)))
            .on_action(cx.listener(|this, _: &ToggleOutline, _window, cx| { this.side_open = !this.side_open; cx.notify(); }))
            .on_action(cx.listener(|this, _: &ToggleSourceMode, window, cx| {
                if let Some(idx) = this.active { this.toggle_source_mode(idx, window, cx); }
            }))
            .on_action(cx.listener(|this, _: &QuickOpen, window, cx| this.open_quick(window, cx)))
            .on_action(cx.listener(|this, _: &ReopenClosed, _window, cx| this.reopen_closed(cx)))
            .on_action(cx.listener(|this, _: &ConvertToMdz, _window, cx| this.convert_current_to_mdz(cx)))
            .on_action(cx.listener(|this, _: &ExportFolder, _window, cx| this.export_folder_dialog(cx)))
            .on_action(cx.listener(|this, _: &InsertAssets, _window, cx| this.insert_assets_dialog(cx)))
            .on_action(cx.listener(|this, _: &PasteClipboardImage, _window, cx| this.paste_clipboard_image(cx)))
            .on_action(cx.listener(|this, _: &UndoDoc, window, cx| this.undo_doc(window, cx)))
            .on_action(cx.listener(|this, _: &RedoDoc, window, cx| this.redo_doc(window, cx)))
            .on_action(cx.listener(|this, _: &ToggleTheme, window, cx| this.toggle_theme_action(window, cx)))
            .on_action(cx.listener(|this, _: &FileAssociations, _, cx| this.show_associations(cx)))
            .on_action(cx.listener(|this, _: &ShowAbout, _window, cx| { this.dialog = Some(DialogState::About); cx.notify(); }))
            .on_action(cx.listener(|this, _: &CloseOverlay, _window, cx| {
                if this.dialog.is_some() {
                    this.dialog = None;
                    this.pending_close_after_save = None;
                    this.close_window_after = false;
                } else if this.quick_open {
                    this.quick_open = false;
                } else if this.find_open {
                    this.find_open = false;
                }
                cx.notify();
            }))
            .on_drop::<ExternalPaths>(cx.listener(|this, paths: &ExternalPaths, _window, cx| this.handle_dropped_paths(paths.paths().to_vec(), cx)))
            .child(toolbar)
            .child(tabs)
            .child(find_bar)
            .child(conflict_bar)
            .child(content)
            .child(status)
            .children(overlays)
    }
}

fn render_inactive_block(tab: &DocTab, tab_idx: usize, block_index: usize, block: &Block, cx: &mut Context<MdpApp>) -> AnyElement {
    match &block.kind {
        BlockKind::Heading { level, inlines } => {
            let mut el = v_flex().w_full().pt_3().pb_1().font_weight(FontWeight::BOLD);
            el = match level {
                1 => el.text_3xl(),
                2 => el.text_2xl(),
                3 => el.text_xl(),
                _ => el.text_lg(),
            };
            el.child(render_inlines(inlines, tab, tab_idx, cx)).into_any_element()
        }
        BlockKind::Paragraph { inlines } => {
            // A single packaged non-image link becomes an attachment card.
            let non_space: Vec<&Inline> = inlines
                .iter()
                .filter(|i| !matches!(i, Inline::Text(t) if t.trim().is_empty()))
                .collect();
            if non_space.len() == 1 {
                if let Inline::Link { children, url, .. } = non_space[0] {
                    if let Some(card) = render_attachment_card(tab, tab_idx, children, url, cx) {
                        return card;
                    }
                }
            }
            v_flex().w_full().child(render_inlines(inlines, tab, tab_idx, cx)).into_any_element()
        }
        BlockKind::Quote { lines } => v_flex()
            .w_full()
            .pl_3()
            .py_1()
            .gap_1()
            .border_l_2()
            .border_color(accent(cx).opacity(0.65))
            .text_color(cx.theme().muted_foreground)
            .children(lines.iter().map(|line| div().w_full().child(render_inlines(line, tab, tab_idx, cx))))
            .into_any_element(),
        BlockKind::List { ordered, items } => {
            let _ = ordered;
            v_flex()
                .w_full()
                .gap_1()
                .children(items.iter().enumerate().map(|(item_idx, item)| {
                    let indent = px((item.indent as f32) * 8.0);
                    let marker = if item.task.is_some() {
                        if item.task == Some(true) { "☑" } else { "☐" }
                    } else if item.ordered {
                        item.marker.as_str()
                    } else {
                        "•"
                    };
                    let marker_el = if item.task.is_some() {
                        Button::new(format!("task-toggle-{}-{item_idx}", block.id))
                            .small()
                            .ghost()
                            .label(marker)
                            .on_click(cx.listener(move |this, _, _window, cx| { cx.stop_propagation(); this.toggle_task(tab_idx, block_index, item_idx, cx); }))
                            .into_any_element()
                    } else {
                        div().w(px(22.)).text_color(cx.theme().muted_foreground).child(marker.to_string()).into_any_element()
                    };
                    h_flex()
                        .w_full()
                        .items_start()
                        .gap_1()
                        .pl(indent)
                        .child(marker_el)
                        .child(div().flex_1().min_w_0().child(render_inlines(&item.inlines, tab, tab_idx, cx)))
                }))
                .into_any_element()
        }
        BlockKind::Code { language, code } => v_flex()
            .w_full()
            .my_1()
            .rounded(cx.theme().radius)
            .bg(cx.theme().muted)
            .border_1()
            .border_color(cx.theme().border)
            .child(
                h_flex()
                    .w_full()
                    .px_3()
                    .py_1()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(if language.is_empty() { "代码".to_string() } else { language.clone() }),
            )
            .child(div().w_full().px_3().py_2().font_family("Consolas").text_sm().child(if code.is_empty() { "（空代码块）".to_string() } else { code.clone() }))
            .into_any_element(),
        BlockKind::Table { headers, rows, aligns } => {
            let mut table = v_flex().w_full().my_2().border_1().border_color(cx.theme().border).rounded(cx.theme().radius);
            let mut header_cells: Vec<AnyElement> = Vec::new();
            for (ci, cell) in headers.iter().enumerate() {
                let align = aligns.get(ci).copied().unwrap_or(Align::None);
                header_cells.push(div()
                    .flex_1()
                    .min_w_0()
                    .px_2()
                    .py_1()
                    .when(align == Align::Center, |e| e.text_center())
                    .when(align == Align::Right, |e| e.text_right())
                    .font_weight(FontWeight::BOLD)
                    .child(render_inlines(cell, tab, tab_idx, cx))
                    .into_any_element());
            }
            table = table.child(h_flex().w_full().bg(cx.theme().muted).children(header_cells));
            for row in rows {
                let mut cells: Vec<AnyElement> = Vec::new();
                for (ci, cell) in row.iter().enumerate() {
                    let align = aligns.get(ci).copied().unwrap_or(Align::None);
                    cells.push(div()
                        .flex_1()
                        .min_w_0()
                        .px_2()
                        .py_1()
                        .when(align == Align::Center, |e| e.text_center())
                        .when(align == Align::Right, |e| e.text_right())
                        .child(render_inlines(cell, tab, tab_idx, cx))
                        .into_any_element());
                }
                table = table.child(h_flex().w_full().border_t_1().border_color(cx.theme().border).children(cells));
            }
            table.into_any_element()
        }
        BlockKind::Hr => div().w_full().my_3().h(px(1.)).bg(cx.theme().border).into_any_element(),
        BlockKind::Image { alt, url, .. } => {
            if let Some(AssetPreview::Loading { .. }) = tab.asset_cache.get(url) {
                return div().w_full().h(px(140.)).rounded_md().bg(cx.theme().muted).into_any_element();
            }
            if let Some(AssetPreview::Ready { path, width, height }) = tab.asset_cache.get(url) {
                let scale = (760.0 / (*width).max(1) as f32).min(1.0);
                let dw = ((*width) as f32 * scale).max(1.0);
                let dh = ((*height) as f32 * scale).max(1.0);
                v_flex()
                    .w_full()
                    .my_2()
                    .items_center()
                    .gap_1()
                    .child(
                        img(path.clone())
                            .w(px(dw)).max_w_full()
                            .h(px(dh))
                            .object_fit(ObjectFit::Contain)
                            .rounded(cx.theme().radius),
                    )
                    .when(!alt.is_empty(), |el| el.child(div().text_xs().text_color(cx.theme().muted_foreground).child(alt.clone())))
                    .into_any_element()
            } else {
                v_flex()
                    .w_full()
                    .my_2()
                    .p_4()
                    .items_center()
                    .rounded(cx.theme().radius)
                    .border_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().muted)
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(format!("图片未入包或无法预览：{}", if alt.is_empty() { url } else { alt }))
                    .child(div().text_xs().child(url.clone()))
                    .into_any_element()
            }
        }
        BlockKind::Html { raw } => v_flex()
            .w_full()
            .my_1()
            .p_3()
            .rounded(cx.theme().radius)
            .bg(cx.theme().muted)
            .border_1()
            .border_color(cx.theme().border)
            .child(div().text_xs().text_color(cx.theme().muted_foreground).child("原始 HTML（已阻止执行，仅显示源码）"))
            .child(div().text_sm().child(raw.clone()))
            .into_any_element(),
    }
}

// Keep styled spans in one text run layout, so lines wrap across emphasis and links.
#[derive(Default)]
struct InlineText {
    text: String,
    styles: Vec<(std::ops::Range<usize>, HighlightStyle)>,
    links: Vec<(std::ops::Range<usize>, String)>,
}

impl InlineText {
    fn push(&mut self, nodes: &[Inline], inherited: HighlightStyle, tab: &DocTab, cx: &App) {
        for node in nodes {
            let mut style = inherited;
            let start = self.text.len();
            match node {
                Inline::Text(t) => self.text.push_str(t),
                Inline::HardBreak => self.text.push('\n'),
                Inline::SoftBreak => self.text.push(' '),
                Inline::Bold(children) | Inline::BoldItalic(children) | Inline::Italic(children) | Inline::Strike(children) => {
                    if matches!(node, Inline::Bold(_) | Inline::BoldItalic(_)) {
                        style.font_weight = Some(FontWeight::BOLD);
                    }
                    if matches!(node, Inline::Italic(_) | Inline::BoldItalic(_)) {
                        style.font_style = Some(FontStyle::Italic);
                    }
                    if matches!(node, Inline::Strike(_)) {
                        style.strikethrough = Some(StrikethroughStyle { thickness: px(1.), color: None });
                    }
                    self.push(children, style, tab, cx);
                    continue;
                }
                Inline::Code(t) => {
                    self.text.push_str(t);
                    style.background_color = Some(cx.theme().muted);
                    style.color = Some(accent(cx));
                }
                Inline::Link { children, url, .. } => {
                    let missing = tab.doc.kind == DocKind::Mdz && url.starts_with("assets/") && tab.doc.resource_info(url).is_none();
                    if missing { self.text.push_str("⚠ "); }
                    self.text.push_str(&inlines_plain_text(children));
                    style.color = Some(if missing { cx.theme().warning } else { accent(cx) });
                    style.underline = Some(UnderlineStyle { thickness: px(1.), ..Default::default() });
                    self.links.push((start..self.text.len(), url.clone()));
                }
                Inline::Image { alt, url, .. } => {
                    self.text.push_str(&format!("[图片：{}]", if alt.is_empty() { url } else { alt }));
                    style.color = Some(cx.theme().muted_foreground);
                }
            }
            if self.text.len() > start && style != HighlightStyle::default() {
                self.styles.push((start..self.text.len(), style));
            }
        }
    }
}

fn render_inlines(inlines: &[Inline], tab: &DocTab, tab_idx: usize, cx: &mut Context<MdpApp>) -> AnyElement {
    let mut line = InlineText::default();
    line.push(inlines, HighlightStyle::default(), tab, cx);
    let text = StyledText::new(line.text).with_highlights(line.styles);
    if line.links.is_empty() {
        return text.into_any_element();
    }
    let (ranges, urls): (Vec<_>, Vec<_>) = line.links.into_iter().unzip();
    InteractiveText::new(("inline-links", inlines.as_ptr() as usize), text)
        .on_click(ranges, cx.processor(move |app, i: usize, _, cx| {
            cx.stop_propagation();
            app.open_attachment_or_link(tab_idx, &urls[i], cx);
        })).into_any_element()
}

fn render_attachment_card(tab: &DocTab, tab_idx: usize, children: &[Inline], url: &str, cx: &mut Context<MdpApp>) -> Option<AnyElement> {
    if tab.doc.kind != DocKind::Mdz {
        return None;
    }
    let lower = url.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") || url.starts_with('#') {
        return None;
    }
    let (package_path, byte_count) = tab.doc.resource_info(url)?;
    let ext = extension_lower(&package_path);
    if ext == "md" || ext == "markdown" || is_image_ext(&ext) {
        return None;
    }
    let label = inlines_plain_text(children);
    let url_clone = url.to_string();
    Some(
        h_flex()
            .w_full()
            .my_2()
            .p_3()
            .gap_3()
            .items_center()
            .rounded(cx.theme().radius)
            .bg(cx.theme().group_box)
            .border_1()
            .border_color(cx.theme().border)
            .child(div().px_2().py_1().rounded(cx.theme().radius).bg(cx.theme().muted).text_xs().text_color(cx.theme().muted_foreground).child(if ext.is_empty() { "附件".to_string() } else { ext.to_uppercase() }))
            .child(v_flex().flex_1().min_w_0().child(div().text_sm().font_weight(FontWeight::BOLD).child(label)).child(div().text_xs().text_color(cx.theme().muted_foreground).child(format!("{} · {} 字节 · {}", package_path, byte_count, "包内附件"))))
            .child(Button::new(format!("attachment-open-{url}")).small().outline().label("打开").on_click(cx.listener(move |this, _, _window, cx| { cx.stop_propagation(); this.open_attachment_or_link(tab_idx, &url_clone, cx); })))
            .into_any_element(),
    )
}
