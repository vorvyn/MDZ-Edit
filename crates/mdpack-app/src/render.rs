use std::path::PathBuf;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, Textarea};
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use mdpack_core::DocKind;
use mdpack_core::markdown::{Align, Block, BlockKind, Inline, inlines_plain_text};
use mdpack_core::util::{extension_lower, is_image_ext};

use crate::app::{
    CloseTab, CloseOverlay, ConvertToMdz, DialogState, DocTab, ExportFolder, InsertAssets,
    MdpApp, NewDocument, OpenFile, PasteClipboardImage, QuickOpen, QuitApp, RedoDoc,
    ReopenClosed, SaveDocument, SaveDocumentAs, SaveState, ShowAbout, ToggleFind,
    ToggleOutline, ToggleSourceMode, ToggleTheme, UndoDoc,
};

impl MdpApp {
    fn render_toolbar(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        h_flex()
            .w_full()
            .px_3()
            .py_2()
            .gap_1()
            .items_center()
            .bg(cx.theme().sidebar)
            .border_b_1()
            .border_color(cx.theme().sidebar_border)
            .child(div().text_lg().font_weight(FontWeight::BOLD).child("MDZ Edit"))
            .child(div().text_xs().text_color(cx.theme().muted_foreground).mr_2().child("图文混排 Markdown"))
            .child(Button::new("tb-new").small().ghost().label("新建").on_click(cx.listener(|this, _, window, cx| this.new_tab(window, cx))))
            .child(Button::new("tb-open").small().ghost().label("打开").on_click(cx.listener(|this, _, _window, cx| this.open_file_dialog(cx))))
            .child(Button::new("tb-save").small().ghost().label("保存").on_click(cx.listener(|this, _, _window, cx| this.save_current(cx))))
            .child(Button::new("tb-saveas").small().ghost().label("另存为").on_click(cx.listener(|this, _, _window, cx| this.save_current_as(cx))))
            .child(Button::new("tb-close").small().ghost().label("关闭").on_click(cx.listener(|this, _, window, cx| this.close_active_request(window, cx))))
            .child(div().w(px(1.)).h(px(18.)).bg(cx.theme().border).mx_1())
            .child(Button::new("tb-insert").small().ghost().label("插入图片/附件").on_click(cx.listener(|this, _, _window, cx| this.insert_assets_dialog(cx))))
            .child(Button::new("tb-convert").small().ghost().label("转为单文件").on_click(cx.listener(|this, _, _window, cx| this.convert_current_to_mdz(cx))))
            .child(Button::new("tb-export").small().ghost().label("导出为普通文档").on_click(cx.listener(|this, _, _window, cx| this.export_folder_dialog(cx))))
            .child(div().w(px(1.)).h(px(18.)).bg(cx.theme().border).mx_1())
            .child(Button::new("tb-find").small().ghost().label("查找").on_click(cx.listener(|this, _, window, cx| this.toggle_find(window, cx))))
            .child(Button::new("tb-quick").small().ghost().label("快速打开").on_click(cx.listener(|this, _, window, cx| this.open_quick(window, cx))))
            .child(Button::new("tb-outline").small().ghost().label("大纲").on_click(cx.listener(|this, _, _window, cx| { this.side_open = !this.side_open; cx.notify(); })))
            .child(Button::new("tb-source").small().ghost().label("源码/实时").on_click(cx.listener(|this, _, window, cx| {
                if let Some(idx) = this.active { this.toggle_source_mode(idx, window, cx); }
            })))
            .child(div().flex_1())
            .child(Button::new("tb-theme").small().ghost().label("深浅色").on_click(cx.listener(|this, _, window, cx| this.toggle_theme_action(window, cx))))
            .child(Button::new("tb-about").small().ghost().label("关于").on_click(cx.listener(|this, _, _window, cx| { this.dialog = Some(DialogState::About); cx.notify(); })))
            .into_any_element()
    }

    fn render_tabs(&mut self, cx: &mut Context<Self>) -> AnyElement {
        if self.tabs.is_empty() {
            return div().into_any_element();
        }
        let weak = cx.entity().downgrade();
        let tabs: Vec<Tab> = self
            .tabs
            .iter()
            .map(|tab| {
                let label = format!(
                    "{}{}  {}",
                    if tab.doc.dirty { "● " } else { "" },
                    if tab.doc.kind == DocKind::Mdz { "◈" } else { "¶" },
                    tab.doc.title
                );
                Tab::new().label(label)
            })
            .collect();
        let selected = self.active.unwrap_or(0);
        h_flex()
            .w_full()
            .bg(cx.theme().background)
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                TabBar::new("mdpack-tabs")
                    .underline()
                    .selected_index(selected)
                    .children(tabs)
                    .on_click(move |ix, _window, cx| {
                        let _ = weak.update(cx, |app: &mut MdpApp, cx| app.activate_tab(*ix, cx));
                    }),
            )
            .into_any_element()
    }

    fn render_welcome(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        v_flex()
            .flex_1()
            .min_h_0()
            .w_full()
            .items_center()
            .justify_center()
            .gap_4()
            .bg(cx.theme().background)
            .child(div().text_3xl().font_weight(FontWeight::BOLD).child("MDZ Edit"))
            .child(div().text_lg().text_color(cx.theme().muted_foreground).child("干净、专注的图文混排 Markdown 编辑器"))
            .child(
                h_flex()
                    .gap_3()
                    .child(Button::new("welcome-new").primary().label("新建文档").on_click(cx.listener(|this, _, window, cx| this.new_tab(window, cx))))
                    .child(Button::new("welcome-open").outline().label("打开文件…").on_click(cx.listener(|this, _, _window, cx| this.open_file_dialog(cx))))
                    .child(Button::new("welcome-quick").outline().label("快速打开 Ctrl+P").on_click(cx.listener(|this, _, window, cx| this.open_quick(window, cx)))),
            )
            .child(
                v_flex()
                    .w(px(680.))
                    .gap_2()
                    .mt_6()
                    .when(!self.recent.is_empty(), |el| {
                        el.child(div().text_sm().text_color(cx.theme().muted_foreground).child("最近文档"))
                    })
                    .children(self.recent.iter().take(8).enumerate().map(|(i, r)| {
                        let path = r.path.clone();
                        Button::new(("welcome-recent", i))
                            .ghost()
                            .w_full()
                            .label(format!("{}    {}", r.title, r.path))
                            .on_click(cx.listener(move |this, _, _window, cx| this.open_path_async(PathBuf::from(&path), cx)))
                    }))
                    .when(self.recent.is_empty(), |el| {
                        el.child(
                            div()
                                .text_sm()
                                .text_color(cx.theme().muted_foreground)
                                .child("无需账户、无需联网。直接打开 .mdz 或 .md 文档，图片、表格与附件自然融入文字。"),
                        )
                    }),
            )
            .child(
                div()
                    .mt_8()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child("MDZ Edit 0.1.0 · Rust + GPUI 原生桌面 · 图文混排 · 本地优先 · 无浏览器内核"),
            )
            .into_any_element()
    }

    fn render_sidebar(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(idx) = self.active else { return div().into_any_element(); };
        let Some(tab) = self.tabs.get(idx) else { return div().into_any_element(); };
        let outline = if tab.source_mode {
            Vec::new()
        } else {
            tab.doc.outline()
        };
        let stats = tab.doc.stats();
        let links = tab.doc.link_statuses();
        let missing = links.iter().filter(|l| l.kind == mdpack_core::LinkKind::Missing).count();
        let external = links.iter().filter(|l| l.kind == mdpack_core::LinkKind::Remote).count();
        v_flex()
            .w(px(248.))
            .h_full()
            .flex_none()
            .gap_2()
            .p_3()
            .bg(cx.theme().sidebar)
            .border_r_1()
            .border_color(cx.theme().sidebar_border)
            .child(div().text_sm().font_weight(FontWeight::BOLD).child("大纲"))
            .when(outline.is_empty(), |el| {
                el.child(div().text_sm().text_color(cx.theme().muted_foreground).child("没有标题"))
            })
            .children(outline.iter().enumerate().map(|(i, item)| {
                let block_index = item.block_index;
                let label = format!("{}{}", "  ".repeat(item.level.saturating_sub(1) as usize), item.title);
                Button::new(("outline-item", i))
                    .ghost()
                    .small()
                    .w_full()
                    .label(label)
                    .on_click(cx.listener(move |this, _, window, cx| this.start_editing_block(idx, block_index, window, cx)))
            }))
            .child(div().w_full().h(px(1.)).bg(cx.theme().border).my_2())
            .child(div().text_sm().font_weight(FontWeight::BOLD).child("文档"))
            .child(div().text_xs().text_color(cx.theme().muted_foreground).child(format!(
                "{} · {} 字符 · {} 行 · {} 段",
                if tab.doc.kind == DocKind::Mdz { ".mdz 文档" } else { "普通 Markdown" },
                stats.characters,
                stats.lines,
                stats.paragraphs
            )))
            .child(div().text_xs().text_color(cx.theme().muted_foreground).child(format!(
                "链接：包内 {} · 缺失 {} · 外部 {}",
                links.len().saturating_sub(missing + external),
                missing,
                external
            )))
            .into_any_element()
    }

    fn render_editor_area(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(tab_idx) = self.active else { return div().into_any_element(); };
        if tab_idx >= self.tabs.len() {
            return div().into_any_element();
        }
        let source_mode = self.tabs[tab_idx].source_mode;
        let source_editor = self.tabs[tab_idx].source_editor.clone();
        let block_count = self.tabs[tab_idx].doc.blocks.len();

        let content = if source_mode {
            v_flex()
                .w_full()
                .max_w(px(960.))
                .p_6()
                .gap_2()
                .when_some(source_editor.as_ref(), |el, editor| {
                    el.child(div().text_xs().text_color(cx.theme().muted_foreground).child("Markdown 源码模式 · Ctrl+Shift+M 返回实时视图"))
                        .child(Textarea::new(editor).appearance(false).bordered(false).w_full())
                })
                .into_any_element()
        } else {
            let mut column = v_flex().w_full().max_w(px(860.)).p_8().gap_2();
            for block_idx in 0..block_count {
                let is_active = self.tabs[tab_idx].active_block == Some(block_idx) && self.tabs[tab_idx].block_editor.is_some();
                if is_active {
                    if let Some(editor) = self.tabs[tab_idx].block_editor.clone() {
                        column = column.child(
                            v_flex()
                                .w_full()
                                .pl_2()
                                .border_l_2()
                                .border_color(cx.theme().primary)
                                .child(Textarea::new(&editor).appearance(false).bordered(false).w_full())
                                .child(div().text_xs().text_color(cx.theme().muted_foreground).child("正在编辑此块源码 · 点击其他位置完成")),
                        );
                    }
                } else {
                    let placeholder = self.tabs[tab_idx].doc.blocks[block_idx].clone();
                    let block_view = render_inactive_block(&self.tabs[tab_idx], tab_idx, &placeholder, cx);
                    column = column.child(
                        div()
                            .id(("mdpack-block", block_idx))
                            .w_full()
                            .rounded(cx.theme().radius)
                            .px_2()
                            .py_1()
                            .hover(|style| style.bg(cx.theme().list_hover))
                            .on_click(cx.listener(move |this, _, window, cx| this.start_editing_block(tab_idx, block_idx, window, cx)))
                            .child(block_view),
                    );
                }
            }
            // Virtual trailing paragraph when inserting a new block.
            if self.tabs[tab_idx].active_block == Some(block_count) {
                if let Some(editor) = self.tabs[tab_idx].block_editor.clone() {
                    column = column.child(
                        v_flex()
                            .w_full()
                            .pl_2()
                            .border_l_2()
                            .border_color(cx.theme().primary)
                            .child(Textarea::new(&editor).appearance(false).bordered(false).w_full())
                            .child(div().text_xs().text_color(cx.theme().muted_foreground).child("新段落 · 留空并离开则取消")),
                    );
                }
            } else {
                column = column.child(
                    div()
                        .id("mdpack-new-paragraph")
                        .w_full()
                        .py_4()
                        .px_2()
                        .rounded(cx.theme().radius)
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .hover(|style| style.bg(cx.theme().list_hover))
                        .on_click(cx.listener(move |this, _, window, cx| this.start_new_paragraph(tab_idx, window, cx)))
                        .child("＋ 点击这里新建段落"),
                );
            }
            column.into_any_element()
        };

        v_flex()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .size_full()
            .items_center()
            .bg(cx.theme().background)
            .child(
                div()
                    .id("mdpack-editor-scroll")
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_y_scroll()
                    .flex()
                    .justify_center()
                    .child(div().bg(cx.theme().background).rounded(cx.theme().radius).child(content)),
            )
            .into_any_element()
    }

    fn render_find_bar(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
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
            .child(div().w(px(240.)).child(Input::new(&self.find_query)))
            .child(div().w(px(220.)).child(Input::new(&self.replace_query)))
            .child(Button::new("replace-all").small().label("全部替换").on_click(cx.listener(|this, _, window, cx| this.replace_all(window, cx))))
            .child(div().text_sm().text_color(cx.theme().muted_foreground).child(format!("匹配 {count} 处（不区分大小写）")))
            .child(div().flex_1())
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

    fn render_status_bar(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let (kind, state, stats, links) = if let Some(tab) = self.active_tab() {
            let s = tab.doc.stats();
            let l = tab.doc.link_statuses();
            let missing = l.iter().filter(|x| x.kind == mdpack_core::LinkKind::Missing).count();
            let state = match &tab.save_state {
                SaveState::Clean => "已保存",
                SaveState::Dirty => "未保存",
                SaveState::Saving => "保存中…",
                SaveState::Failed => "保存失败",
            };
            let kind = if tab.doc.kind == DocKind::Mdz { "◈ mdz 文档" } else { "¶ Markdown 文本" };
            (kind.to_string(), state.to_string(), format!("{} 字符 · {} 词 · {} 行", s.characters, s.words, s.lines), format!("缺失资源 {missing}"))
        } else {
            ("MDZ Edit".to_string(), "就绪".to_string(), String::new(), String::new())
        };
        h_flex()
            .w_full()
            .px_4()
            .py_1()
            .gap_4()
            .items_center()
            .bg(cx.theme().sidebar)
            .border_t_1()
            .border_color(cx.theme().sidebar_border)
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child(div().child(kind))
            .child(div().child(state))
            .when(!stats.is_empty(), |el| el.child(div().child(stats)))
            .when(!links.is_empty(), |el| el.child(div().child(links)))
            .child(div().flex_1())
            .when(!self.status_message.is_empty(), |el| {
                el.child(div().max_w(px(620.)).child(self.status_message.clone()))
            })
            .into_any_element()
    }

    fn render_overlays(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut layers: Vec<AnyElement> = Vec::new();
        if self.quick_open {
            let matches = self.quick_matches.clone();
            let panel = v_flex()
                .w(px(640.))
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
            let (title, body, kind): (String, String, u8) = match dialog {
                DialogState::CloseUnsaved { tab_id } => {
                    let title = self.tabs.iter().find(|t| t.id == *tab_id).map(|t| t.doc.title.clone()).unwrap_or_else(|| "文档".into());
                    ("关闭未保存的文档".into(), format!("“{title}”有未保存的修改。保存后关闭，或丢弃本次修改？"), 0)
                }
                DialogState::ExportOverwrite { tab_id, dir } => {
                    let _ = tab_id;
                    ("导出为普通 Markdown 文档".into(), format!("目标文件夹已有内容：{}\n继续会覆盖同名文件，不会删除其他文件。", dir.display()), 1)
                }
                DialogState::About => (
                    "关于 MDZ Edit".into(),
                    "MDZ Edit 0.1.0 · Rust + GPUI Kit 原生图文混排 Markdown 编辑器\n\n写所见、存所写：标题、段落、表格、代码块、图片与附件在同一个窗口里自然编排。每篇文档保存为可携带的 .mdz 单文件，正文始终是标准 Markdown。\n\n无 Node.js、无 HTTP 服务、无 WebView。文档、设置、备份与恢复稿全部保存在本机。".into(),
                    2,
                ),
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
                DialogState::About => {
                    actions = actions.child(Button::new("about-close").primary().label("关闭").on_click(cx.listener(|this, _, _window, cx| { this.dialog = None; cx.notify(); })));
                }
            }
            let _ = kind;
            let panel = v_flex()
                .w(px(460.))
                .p_6()
                .gap_4()
                .bg(cx.theme().popover)
                .text_color(cx.theme().popover_foreground)
                .border_1()
                .border_color(cx.theme().border)
                .rounded(cx.theme().radius)
                .child(div().text_lg().font_weight(FontWeight::BOLD).child(title))
                .child(div().text_sm().text_color(cx.theme().muted_foreground).child(body))
                .child(actions)
                .into_any_element();
            let _ = window;
            layers.push(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(cx.theme().background.opacity(0.82))
                    .child(panel)
                    .into_any_element(),
            );
        }
        layers
    }

}

impl Render for MdpApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = if self.tabs.is_empty() {
            self.render_welcome(window, cx)
        } else {
            let sidebar = if self.side_open { self.render_sidebar(window, cx) } else { div().into_any_element() };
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
        let status = self.render_status_bar(cx);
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

fn render_inactive_block(tab: &DocTab, tab_idx: usize, block: &Block, cx: &mut Context<MdpApp>) -> AnyElement {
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
            v_flex().w_full().text_base().child(render_inlines(inlines, tab, tab_idx, cx)).into_any_element()
        }
        BlockKind::Quote { lines } => v_flex()
            .w_full()
            .pl_3()
            .py_1()
            .gap_1()
            .border_l_2()
            .border_color(cx.theme().primary)
            .text_color(cx.theme().muted_foreground)
            .children(lines.iter().map(|line| div().w_full().child(render_inlines(line, tab, tab_idx, cx))))
            .into_any_element(),
        BlockKind::List { ordered, items } => {
            let _ = ordered;
            let block_index = tab.doc.blocks.iter().position(|b| b.id == block.id).unwrap_or(0);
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
                            .on_click(cx.listener(move |this, _, _window, cx| this.toggle_task(tab_idx, block_index, item_idx, cx)))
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
            .child(div().w_full().px_3().py_2().text_sm().child(if code.is_empty() { "（空代码块）".to_string() } else { code.clone() }))
            .into_any_element(),
        BlockKind::Table { headers, rows, aligns } => {
            let mut table = v_flex().w_full().my_2().border_1().border_color(cx.theme().border).rounded(cx.theme().radius);
            let mut header_cells: Vec<AnyElement> = Vec::new();
            for (ci, cell) in headers.iter().enumerate() {
                let align = aligns.get(ci).copied().unwrap_or(Align::None);
                header_cells.push(h_flex()
                    .flex_1()
                    .min_w_0()
                    .px_2()
                    .py_1()
                    .when(align == Align::Center, |e| e.justify_center())
                    .when(align == Align::Right, |e| e.justify_end())
                    .font_weight(FontWeight::BOLD)
                    .child(render_inlines(cell, tab, tab_idx, cx))
                    .into_any_element());
            }
            table = table.child(h_flex().w_full().bg(cx.theme().muted).children(header_cells));
            for row in rows {
                let mut cells: Vec<AnyElement> = Vec::new();
                for (ci, cell) in row.iter().enumerate() {
                    let align = aligns.get(ci).copied().unwrap_or(Align::None);
                    cells.push(h_flex()
                        .flex_1()
                        .min_w_0()
                        .px_2()
                        .py_1()
                        .when(align == Align::Center, |e| e.justify_center())
                        .when(align == Align::Right, |e| e.justify_end())
                        .child(render_inlines(cell, tab, tab_idx, cx))
                        .into_any_element());
                }
                table = table.child(h_flex().w_full().border_t_1().border_color(cx.theme().border).children(cells));
            }
            table.into_any_element()
        }
        BlockKind::Hr => div().w_full().my_3().h(px(1.)).bg(cx.theme().border).into_any_element(),
        BlockKind::Image { alt, url, .. } => {
            if let Some(preview) = tab.asset_cache.get(url) {
                let scale = (760.0 / preview.width.max(1) as f32).min(1.0);
                let dw = (preview.width as f32 * scale).max(1.0);
                let dh = (preview.height as f32 * scale).max(1.0);
                v_flex()
                    .w_full()
                    .my_2()
                    .items_center()
                    .gap_1()
                    .child(
                        img(preview.path.clone())
                            .w(px(dw))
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

fn render_inlines(inlines: &[Inline], tab: &DocTab, tab_idx: usize, cx: &mut Context<MdpApp>) -> AnyElement {
    h_flex()
        .flex_wrap()
        .items_center()
        .gap_0()
        .children(inlines.iter().map(|inline| render_inline(inline, tab, tab_idx, cx)))
        .into_any_element()
}

fn render_inline(inline: &Inline, tab: &DocTab, tab_idx: usize, cx: &mut Context<MdpApp>) -> AnyElement {
    match inline {
        Inline::Text(text) => div().child(text.clone()).into_any_element(),
        Inline::SoftBreak => div().child(" ").into_any_element(),
        Inline::HardBreak => div().w_full().into_any_element(),
        Inline::Bold(children) | Inline::BoldItalic(children) => {
            div().font_weight(FontWeight::BOLD).when(matches!(inline, Inline::BoldItalic(_)), |e| e.italic()).child(render_inlines(children, tab, tab_idx, cx)).into_any_element()
        }
        Inline::Italic(children) => div().italic().child(render_inlines(children, tab, tab_idx, cx)).into_any_element(),
        Inline::Strike(children) => div().line_through().child(render_inlines(children, tab, tab_idx, cx)).into_any_element(),
        Inline::Code(code) => div()
            .px_1()
            .rounded(cx.theme().radius)
            .bg(cx.theme().muted)
            .text_color(cx.theme().primary)
            .child(code.clone())
            .into_any_element(),
        Inline::Link { children, url, .. } => {
            let is_missing = tab.doc.kind == DocKind::Mdz
                && url.starts_with("assets/")
                && tab.doc.link_resource(url).ok().flatten().is_none();
            let url_clone = url.clone();
            div()
                .id(format!("inline-link-{url}"))
                .cursor_pointer()
                .text_color(if is_missing { cx.theme().warning } else { cx.theme().link })
                .underline()
                .child(if is_missing { format!("⚠ {}", inlines_plain_text(children)) } else { inlines_plain_text(children) })
                .on_click(cx.listener(move |this, _, _window, cx| this.open_attachment_or_link(tab_idx, &url_clone, cx)))
                .into_any_element()
        }
        Inline::Image { alt, url, .. } => div()
            .text_color(cx.theme().muted_foreground)
            .child(format!("[图片：{}]", if alt.is_empty() { url } else { alt }))
            .into_any_element(),
    }
}

fn render_attachment_card(tab: &DocTab, tab_idx: usize, children: &[Inline], url: &str, cx: &mut Context<MdpApp>) -> Option<AnyElement> {
    if tab.doc.kind != DocKind::Mdz {
        return None;
    }
    let lower = url.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") || url.starts_with('#') {
        return None;
    }
    let (package_path, bytes) = tab.doc.link_resource(url).ok().flatten()?;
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
            .child(v_flex().flex_1().min_w_0().child(div().text_sm().font_weight(FontWeight::BOLD).child(label)).child(div().text_xs().text_color(cx.theme().muted_foreground).child(format!("{} · {} 字节 · {}", package_path, bytes.len(), "包内附件"))))
            .child(Button::new(format!("attachment-open-{url}")).small().outline().label("打开").on_click(cx.listener(move |this, _, _window, cx| this.open_attachment_or_link(tab_idx, &url_clone, cx))))
            .into_any_element(),
    )
}
