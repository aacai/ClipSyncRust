//! The GPUI clipboard window backed by the running ClipSync desktop app.

mod glass;
mod icons;
mod pictures;
#[path = "../../clipsync-desktop/src/gpui_protocol.rs"]
mod protocol;
#[path = "../../clipsync-desktop/src/window_style.rs"]
mod window_style;

use icons::{Icon, Icons, icon};

use std::collections::BTreeSet;
use std::io::{BufRead, Write};
use std::thread;

use protocol::{
    CardAppearance, CardRequest, CardRow, CardSearch, CardState, CardTool, RowAction,
    SelectionAction,
};

use gpui::{
    App, Application, Bounds, ClickEvent, Context, Corner, Entity, ExternalPaths, ObjectFit,
    TitlebarOptions, Window, WindowBounds, WindowOptions, div, prelude::*, px, rgba, size,
};
use gpui_component::{
    Disableable, Root, Sizable, StyledExt, Theme, ThemeMode,
    button::{Button, ButtonVariants},
    input::{Input, InputEvent, InputState},
    menu::{DropdownMenu, PopupMenuItem},
};

struct ClipCard {
    search: Entity<InputState>,
    draft: Entity<InputState>,
    state: Option<CardState>,
    glass: Option<glass::Glass>,
    selected: BTreeSet<String>,
    selecting: bool,
    active_row: Option<String>,
    preview_id: Option<String>,
    composing: bool,
    confirm_delete: bool,
    regex: bool,
    case_sensitive: bool,
    limit: usize,
}

impl ClipCard {
    fn new(
        states: async_channel::Receiver<CardState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("搜索剪贴板…"));
        let draft = cx.new(|cx| InputState::new(window, cx).placeholder("输入剪贴板文字"));
        cx.subscribe(&search, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.update_search(cx);
            }
        })
        .detach();
        cx.subscribe_in(&draft, window, |this, _, event: &InputEvent, window, cx| {
            if this.composing && matches!(event, InputEvent::PressEnter { secondary: false }) {
                this.save_draft(window, cx);
            }
            cx.notify();
        })
        .detach();
        let glass = glass::Glass::install(window);
        if let Some(glass) = glass {
            window.set_background_appearance(gpui::WindowBackgroundAppearance::Transparent);
            Theme::global_mut(cx).background = rgba(0).into();
            glass.background(None);
        }
        let handle = window.window_handle();
        cx.spawn(async move |this, cx| {
            let mut sized = false;
            let mut dark = None;
            while let Ok(mut state) = states.recv().await {
                let focus = std::mem::take(&mut state.focus);
                if let Some(appearance) = state.appearance.as_ref() {
                    if !sized || dark != Some(appearance.dark) {
                        let [width, height] = appearance.window_size;
                        let mode = if appearance.dark {
                            ThemeMode::Dark
                        } else {
                            ThemeMode::Light
                        };
                        let _ = handle.update(cx, |_, window, app| {
                            if !sized {
                                window.resize(size(
                                    px(width.max(window_style::WINDOW_MIN_SIZE[0])),
                                    px(height.max(window_style::WINDOW_MIN_SIZE[1])),
                                ));
                            }
                            Theme::change(mode, Some(window), app);
                            if glass.is_some() {
                                Theme::global_mut(app).background = rgba(0).into();
                            }
                        });
                        sized = true;
                        dark = Some(appearance.dark);
                    }
                }
                if this
                    .update(cx, |this, cx| {
                        this.selected
                            .retain(|id| state.rows.iter().any(|row| &row.id == id));
                        let previous = this
                            .state
                            .as_ref()
                            .and_then(|state| state.appearance.as_ref());
                        let next = state.appearance.as_ref();
                        if let Some(glass) = this.glass
                            && previous.map(background_settings) != next.map(background_settings)
                        {
                            glass.background(next);
                        }
                        this.update_picture_cache(&state, cx);
                        this.state = Some(state);
                        cx.notify();
                    })
                    .is_err()
                {
                    return;
                }
                if focus {
                    let _ = handle.update(cx, |_, window, app| {
                        app.activate(true);
                        window.activate_window();
                    });
                }
            }
            let _ = cx.update(|app| app.quit());
        })
        .detach();
        Self {
            search,
            draft,
            state: None,
            glass,
            selected: BTreeSet::new(),
            selecting: false,
            active_row: None,
            preview_id: None,
            composing: false,
            confirm_delete: false,
            regex: false,
            case_sensitive: false,
            limit: 200,
        }
    }

    fn update_search(&self, cx: &mut Context<Self>) {
        send(CardRequest::Search(CardSearch {
            query: self.search.read(cx).value().to_string(),
            regex: self.regex,
            case_sensitive: self.case_sensitive,
            limit: self.limit,
        }));
        cx.notify();
    }

    fn begin_draft(&mut self, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.composing = true;
        self.draft.update(cx, |draft, cx| draft.focus(window, cx));
        cx.notify();
    }

    fn add_clip(&mut self, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.save_draft(window, cx);
    }

    fn save_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let value = self.draft.read(cx).value();
        let text = value.trim();
        if text.is_empty() {
            return;
        }
        send(CardRequest::Add(text.to_string()));
        self.composing = false;
        self.draft
            .update(cx, |draft, cx| draft.set_value("", window, cx));
        self.search
            .update(cx, |search, cx| search.set_value("", window, cx));
        cx.notify();
    }

    fn toggle_selection(&mut self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.selecting = !self.selecting;
        self.selected.clear();
        self.confirm_delete = false;
        cx.notify();
    }

    fn delete_selection(&mut self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        let ids = std::mem::take(&mut self.selected).into_iter().collect();
        send(CardRequest::Delete(ids));
        self.confirm_delete = false;
        cx.notify();
    }

    fn selection_action(&self, action: SelectionAction) {
        send(CardRequest::Selection {
            ids: self.selected.iter().cloned().collect(),
            action,
        });
    }

    fn palette(&self) -> Option<&CardAppearance> {
        self.state.as_ref()?.appearance.as_ref()
    }

    fn update_picture_cache(&mut self, state: &CardState, cx: &mut Context<Self>) {
        let Some(previous) = &self.state else { return };
        let new_paths: BTreeSet<&str> = state
            .rows
            .iter()
            .filter_map(|row| row.image_path.as_deref())
            .collect();
        for path in previous
            .rows
            .iter()
            .filter_map(|row| row.image_path.as_deref())
        {
            if !new_paths.contains(path) {
                pictures::forget(path, 256, cx);
            }
        }
        let old_background = previous
            .appearance
            .as_ref()
            .and_then(|appearance| appearance.background_path.as_deref());
        let new_background = state
            .appearance
            .as_ref()
            .and_then(|appearance| appearance.background_path.as_deref());
        if let Some(path) = old_background.filter(|path| Some(*path) != new_background) {
            pictures::forget(path, 1024, cx);
        }
    }

    fn close_preview(&mut self, cx: &mut Context<Self>) {
        let id = self.preview_id.take();
        if let Some(path) = id.as_deref().and_then(|id| {
            self.state
                .as_ref()?
                .rows
                .iter()
                .find(|row| row.id == id)?
                .image_path
                .as_deref()
        }) {
            pictures::forget(path, 2048, cx);
        }
        cx.notify();
    }

    fn preview(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let row = self
            .preview_id
            .as_ref()
            .and_then(|id| self.state.as_ref()?.rows.iter().find(|row| row.id == *id));
        div()
            .id("image-preview")
            .occlude()
            .absolute()
            .inset_0()
            .flex()
            .flex_col()
            .gap_2()
            .p_4()
            .bg(rgba(0x09090deb))
            .text_color(rgba(0xffffffff))
            .when_some(row, |overlay, row| {
                let id = row.id.clone();
                overlay
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .items_center()
                            .child(div().flex_1().truncate().child(row.title.clone()))
                            .child(
                                Button::new("preview-save")
                                    .small()
                                    .icon(icon(Icon::Export))
                                    .tooltip("存到下载目录")
                                    .on_click(move |_, _, _| {
                                        send(CardRequest::Row {
                                            id: id.clone(),
                                            action: RowAction::Save,
                                        })
                                    }),
                            )
                            .child(
                                Button::new("preview-close")
                                    .small()
                                    .icon(icon(Icon::Close))
                                    .tooltip("关闭预览")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.close_preview(cx);
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .overflow_hidden()
                            .when_some(row.image_path.as_deref(), |body, path| {
                                body.child(
                                    pictures::picture(path, 2048)
                                        .size_full()
                                        .object_fit(ObjectFit::Contain)
                                        .with_loading(|| {
                                            div().child("正在读取图片…").into_any_element()
                                        })
                                        .with_fallback(|| {
                                            div().child("图片读取失败").into_any_element()
                                        }),
                                )
                            })
                            .when(row.image_path.is_none(), |body| {
                                body.child(
                                    self.state
                                        .as_ref()
                                        .and_then(|state| state.notice.clone())
                                        .unwrap_or_else(|| "等待图片下载…".into()),
                                )
                            }),
                    )
            })
            .when(row.is_none(), |overlay| {
                overlay.child(
                    Button::new("preview-close-empty")
                        .small()
                        .icon(icon(Icon::Close))
                        .label("关闭预览")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.close_preview(cx);
                        })),
                )
            })
    }

    fn row(&self, clip: &CardRow, cx: &mut Context<Self>) -> gpui::AnyElement {
        let id = clip.id.clone();
        let open_id = id.clone();
        let menu_id = id.clone();
        let picture_id = id.clone();
        let palette = self.palette();
        let selected = self.selected.contains(&id) || self.active_row.as_ref() == Some(&id);
        let actions = clip.more.clone();
        let id_element: gpui::SharedString = id.clone().into();

        div()
            .id(id_element)
            .flex_none()
            .flex()
            .items_start()
            .gap_2()
            .px_3()
            .py_2()
            .rounded_lg()
            .border_1()
            .border_color(rgba(if selected {
                palette.map_or(0x669cffff, |p| p.accent)
            } else {
                palette.map_or(0x303641ff, |p| p.row_border)
            }))
            .bg(rgba(if selected {
                palette.map_or(0x293c5eff, |p| p.row_selected)
            } else {
                palette.map_or(0x1e222aff, |p| p.row)
            }))
            .child(
                div()
                    .id("row-content")
                    .min_w_0()
                    .flex_1()
                    .cursor_pointer()
                    .child(div().text_sm().line_clamp(4).child(clip.title.clone()))
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgba(palette.map_or(0xadb8cbff, |p| p.muted)))
                            .truncate()
                            .child(clip.metadata.clone()),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if this.selecting {
                            if !this.selected.remove(&open_id) {
                                this.selected.insert(open_id.clone());
                            }
                        } else {
                            this.active_row = Some(open_id.clone());
                            send(CardRequest::Row {
                                id: open_id.clone(),
                                action: RowAction::Activate,
                            });
                        }
                        cx.notify();
                    })),
            )
            .when_some(clip.image_path.as_deref(), |row, path| {
                row.child(
                    div()
                        .id("picture-thumbnail")
                        .flex_none()
                        .cursor_pointer()
                        .w(px(window_style::IMAGE_PREVIEW_SIZE[0]))
                        .h(px(window_style::IMAGE_PREVIEW_SIZE[1]))
                        .rounded_md()
                        .overflow_hidden()
                        .child(
                            pictures::picture(path, 256)
                                .size_full()
                                .object_fit(ObjectFit::Contain),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.preview_id = Some(picture_id.clone());
                            cx.notify();
                        })),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_none()
                    .gap_1()
                    .children(clip.primary.iter().enumerate().map(|(index, item)| {
                        let action_id = id.clone();
                        let action = item.action;
                        Button::new(("row-action", index))
                            .small()
                            .ghost()
                            .icon(icon(row_icon(action)))
                            .tooltip(item.label.clone())
                            .disabled(!item.enabled)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if action == RowAction::Preview {
                                    this.preview_id = Some(action_id.clone());
                                    cx.notify();
                                }
                                send(CardRequest::Row {
                                    id: action_id.clone(),
                                    action,
                                });
                            }))
                    }))
                    .child(
                        Button::new("row-more")
                            .small()
                            .ghost()
                            .icon(icon(Icon::More))
                            .tooltip("更多操作")
                            .dropdown_menu_with_anchor(Corner::TopRight, move |menu, _, _| {
                                actions.iter().fold(
                                    menu.scrollable(true).max_h(px(320.0)),
                                    |menu, item| {
                                        let action = item.action;
                                        let id = menu_id.clone();
                                        let menu = if matches!(
                                            action,
                                            RowAction::MoveUp | RowAction::Delete
                                        ) {
                                            menu.separator()
                                        } else {
                                            menu
                                        };
                                        menu.item(
                                            PopupMenuItem::new(item.label.clone())
                                                .icon(icon(row_icon(action)))
                                                .disabled(!item.enabled)
                                                .on_click(move |_, _, _| {
                                                    send(CardRequest::Row {
                                                        id: id.clone(),
                                                        action,
                                                    });
                                                }),
                                        )
                                    },
                                )
                            }),
                    ),
            )
            .into_any_element()
    }
}

fn row_icon(action: RowAction) -> Icon {
    match action {
        RowAction::Activate | RowAction::Copy => Icon::Copy,
        RowAction::Publish | RowAction::Resend => Icon::Send,
        RowAction::Pin => Icon::Pin,
        RowAction::Open | RowAction::ShowInMain => Icon::OpenInNew,
        RowAction::Download => Icon::Download,
        RowAction::Preview => Icon::Search,
        RowAction::Edit | RowAction::Transform => Icon::Edit,
        RowAction::Note => Icon::Note,
        RowAction::Translate => Icon::Translate,
        RowAction::Duplicate => Icon::Duplicate,
        RowAction::Save => Icon::Export,
        RowAction::Detail => Icon::Info,
        RowAction::QrCode => Icon::Crop,
        RowAction::MoveUp => Icon::ArrowUp,
        RowAction::MoveDown => Icon::ArrowDown,
        RowAction::MoveTop => Icon::Top,
        RowAction::MoveBottom => Icon::Bottom,
        RowAction::MoveTo => Icon::Position,
        RowAction::Delete => Icon::Trash,
    }
}

fn tool_icon(tool: CardTool, recording: bool) -> Icon {
    match tool {
        CardTool::MainWindow => Icon::OpenInNew,
        CardTool::Settings => Icon::Settings,
        CardTool::Share => Icon::Key,
        CardTool::LeaveRoom => Icon::Logout,
        CardTool::Devices => Icon::Devices,
        CardTool::Safety => Icon::Shield,
        CardTool::SendFile => Icon::Attach,
        CardTool::Screenshot => Icon::Crop,
        CardTool::Record if recording => Icon::Stop,
        CardTool::Record => Icon::Videocam,
        CardTool::ClearHistory => Icon::Trash,
    }
}

fn send(request: CardRequest) {
    let mut stdout = std::io::stdout().lock();
    if serde_json::to_writer(&mut stdout, &request).is_ok() {
        let _ = stdout.write_all(b"\n").and_then(|_| stdout.flush());
    }
}

impl Render for ClipCard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let results = self
            .state
            .as_ref()
            .map_or(&[][..], |state| state.rows.as_slice());
        let total = self.state.as_ref().map_or(0, |state| state.total);
        let results_label = if results.len() < total {
            format!("显示 {} / {total} 条", results.len())
        } else {
            format!("{total} 条记录")
        };
        let can_undo = self.state.as_ref().is_some_and(|state| state.can_undo);
        let online = self.state.as_ref().is_some_and(|state| state.online);
        let notice = self.state.as_ref().and_then(|state| state.notice.clone());
        let joined = self.state.as_ref().is_some_and(|state| state.joined);
        let has_history = self.state.as_ref().is_some_and(|state| state.has_history);
        let recording = self.state.as_ref().is_some_and(|state| state.recording);
        let recording_busy = self
            .state
            .as_ref()
            .is_some_and(|state| state.recording_busy);
        let recording_label = self
            .state
            .as_ref()
            .and_then(|state| state.recording_label.clone());
        let native_glass = self.glass;
        let palette = self.palette();
        let recording_accent = rgba(palette.map_or(0xff453aff, |p| p.record_accent));
        let composing = self.composing;
        let selecting = self.selecting;
        let draft_empty = self.draft.read(cx).value().trim().is_empty();

        let content = div()
            .id("clipboard-content")
            .size_full()
            .on_drop(|paths: &ExternalPaths, _, _| send(CardRequest::Files(paths.paths().to_vec())))
            .relative()
            .text_color(rgba(palette.map_or(0xe9ebf0ff, |p| p.text)))
            .flex()
            .flex_col()
            .px_6()
            .py_5()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .p_4()
                    .relative()
                    .when(native_glass.is_none(), |panel| {
                        panel
                            .rounded(px(20.0))
                            .border_1()
                            .border_color(rgba(palette.map_or(0xffffff23, |p| p.glass_border)))
                            .bg(rgba(palette.map_or(0x232730ff, |p| p.glass)))
                            .shadow_md()
                    })
                    .when_some(native_glass, |panel, glass| {
                        panel.child(
                            gpui::canvas(move |bounds, _, _| glass.frame(bounds), |_, _, _, _| {})
                                .absolute()
                                .inset_0(),
                        )
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(div().text_base().font_semibold().child("剪贴板"))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgba(
                                                palette.map_or(0xadb8cbff, |p| p.muted),
                                            ))
                                            .child(if self.state.is_none() {
                                                "正在连接 ClipSync…"
                                            } else if online {
                                                "同步可用"
                                            } else {
                                                "本机记录"
                                            }),
                                    )
                                    .child(
                                        Button::new("main-window")
                                            .small()
                                            .icon(icon(Icon::OpenInNew))
                                            .label("完整界面")
                                            .on_click(|_, _, _| {
                                                send(CardRequest::Tool(CardTool::MainWindow))
                                            }),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div().flex_1().child(
                                    Input::new(&self.search)
                                        .prefix(icon(Icon::Search))
                                        .cleanable(true),
                                ),
                            )
                            .child(
                                Button::new("case")
                                    .small()
                                    .label(if self.case_sensitive { "✓ Aa" } else { "Aa" })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.case_sensitive = !this.case_sensitive;
                                        this.limit = 200;
                                        this.update_search(cx);
                                    })),
                            )
                            .child(
                                Button::new("regex")
                                    .small()
                                    .label(if self.regex { "✓ .*" } else { ".*" })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.regex = !this.regex;
                                        this.update_search(cx);
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                Button::new("new")
                                    .small()
                                    .primary()
                                    .icon(icon(Icon::Plus))
                                    .tooltip("新建一条")
                                    .disabled(self.state.is_none())
                                    .on_click(cx.listener(Self::begin_draft)),
                            )
                            .child(
                                Button::new("select")
                                    .small()
                                    .icon(icon(if selecting { Icon::Check } else { Icon::Select }))
                                    .tooltip(if selecting {
                                        "退出多选"
                                    } else {
                                        "多选条目"
                                    })
                                    .on_click(cx.listener(Self::toggle_selection)),
                            )
                            .child(
                                Button::new("undo")
                                    .small()
                                    .icon(icon(Icon::Undo))
                                    .tooltip("撤销删除")
                                    .disabled(!can_undo)
                                    .on_click(|_, _, _| send(CardRequest::Undo)),
                            )
                            .child(
                                Button::new("delete")
                                    .small()
                                    .icon(icon(Icon::Trash))
                                    .tooltip("删除所选")
                                    .disabled(self.selected.is_empty())
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.confirm_delete = true;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("send")
                                    .small()
                                    .icon(icon(Icon::Send))
                                    .tooltip("发送剪贴板")
                                    .disabled(!online)
                                    .on_click(|_, _, _| send(CardRequest::SendClipboard)),
                            )
                            .child(
                                Button::new("screenshot")
                                    .small()
                                    .icon(icon(tool_icon(CardTool::Screenshot, recording)))
                                    .label("截屏")
                                    .disabled(recording_busy || recording)
                                    .on_click(|_, _, app| {
                                        app.hide();
                                        send(CardRequest::Tool(CardTool::Screenshot));
                                    }),
                            )
                            .child(
                                Button::new("record")
                                    .small()
                                    .icon(icon(tool_icon(CardTool::Record, recording)))
                                    .label(if recording { "停止录屏" } else { "录屏" })
                                    .disabled(recording_busy)
                                    .on_click(move |_, _, app| {
                                        if !recording {
                                            app.hide();
                                        }
                                        send(CardRequest::Tool(CardTool::Record));
                                    }),
                            )
                            .child(
                                Button::new("tools")
                                    .small()
                                    .icon(icon(Icon::More))
                                    .tooltip("工具")
                                    .dropdown_menu(move |menu, _, _| {
                                        let tools = [
                                            (CardTool::SendFile, "发送文件", online),
                                            (
                                                CardTool::Share,
                                                if joined {
                                                    "分享房间"
                                                } else {
                                                    "进入房间"
                                                },
                                                true,
                                            ),
                                            (CardTool::Devices, "同屋设备", joined),
                                            (CardTool::Safety, "安全码", joined),
                                            (CardTool::LeaveRoom, "离开房间", joined),
                                            (CardTool::ClearHistory, "清空历史", has_history),
                                            (CardTool::Settings, "设置", true),
                                        ];
                                        tools.into_iter().fold(
                                            menu,
                                            |menu, (tool, label, enabled)| {
                                                menu.item(
                                                    PopupMenuItem::new(label)
                                                        .icon(icon(tool_icon(tool, recording)))
                                                        .disabled(!enabled)
                                                        .on_click(move |_, _, _| {
                                                            send(CardRequest::Tool(tool));
                                                        }),
                                                )
                                            },
                                        )
                                    }),
                            )
                            .child(div().flex_1())
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgba(palette.map_or(0xadb8cbff, |p| p.muted)))
                                    .child(results_label),
                            ),
                    )
                    .when_some(recording_label, |panel, label| {
                        panel.child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .px_3()
                                .py_2()
                                .rounded_lg()
                                .border_1()
                                .border_color(recording_accent)
                                .bg(rgba(0x17171bdc))
                                .text_color(rgba(0xffffffff))
                                .child(div().size(px(9.0)).rounded_full().bg(recording_accent))
                                .child(div().flex_1().text_sm().child(label))
                                .when(recording, |bar| {
                                    bar.child(
                                        Button::new("recording-stop")
                                            .small()
                                            .icon(icon(Icon::Stop))
                                            .label("结束录制")
                                            .on_click(|_, _, _| {
                                                send(CardRequest::Tool(CardTool::Record))
                                            }),
                                    )
                                }),
                        )
                    })
                    .when(selecting, |panel| {
                        panel.child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(format!("已选 {} 条", self.selected.len()))
                                .children(
                                    [
                                        (SelectionAction::Copy, "复制所选", Icon::Copy),
                                        (SelectionAction::Export, "导出所选", Icon::Export),
                                        (SelectionAction::Pin, "置顶／取消置顶", Icon::Pin),
                                    ]
                                    .into_iter()
                                    .map(
                                        |(action, label, glyph)| {
                                            Button::new(label)
                                                .small()
                                                .icon(icon(glyph))
                                                .label(label)
                                                .disabled(self.selected.is_empty())
                                                .on_click(cx.listener(move |this, _, _, _| {
                                                    this.selection_action(action)
                                                }))
                                        },
                                    ),
                                ),
                        )
                    })
                    .when(self.confirm_delete && !self.selected.is_empty(), |panel| {
                        panel.child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(format!("删除 {} 条记录？", self.selected.len()))
                                .child(
                                    Button::new("confirm-delete")
                                        .small()
                                        .label("确认删除")
                                        .on_click(cx.listener(Self::delete_selection)),
                                )
                                .child(
                                    Button::new("cancel-delete")
                                        .small()
                                        .ghost()
                                        .label("取消")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.confirm_delete = false;
                                            cx.notify();
                                        })),
                                ),
                        )
                    })
                    .when_some(notice, |panel, notice| {
                        panel.child(
                            div()
                                .text_xs()
                                .text_color(rgba(palette.map_or(0xadb8cbff, |p| p.muted)))
                                .child(notice),
                        )
                    })
                    .when(composing, |panel| {
                        panel.child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(div().flex_1().child(Input::new(&self.draft)))
                                .child(
                                    Button::new("add")
                                        .small()
                                        .primary()
                                        .label("添加")
                                        .disabled(draft_empty)
                                        .on_click(cx.listener(Self::add_clip)),
                                )
                                .child(
                                    Button::new("cancel")
                                        .small()
                                        .ghost()
                                        .label("取消")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.composing = false;
                                            cx.notify();
                                        })),
                                ),
                        )
                    }),
            )
            .child(
                div()
                    .id("results")
                    .min_h_0()
                    .flex_1()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .when(results.is_empty(), |body| {
                        body.child(
                            div()
                                .py_5()
                                .text_sm()
                                .text_color(rgba(palette.map_or(0xadb8cbff, |p| p.muted)))
                                .child("没有匹配的记录"),
                        )
                    })
                    .children(results.iter().map(|clip| self.row(clip, cx)))
                    .when(results.len() < total, |list| {
                        list.child(Button::new("load-more").small().label("显示更多").on_click(
                            cx.listener(|this, _, _, cx| {
                                this.limit += 200;
                                this.update_search(cx);
                            }),
                        ))
                    }),
            );

        div()
            .id("clipboard-window")
            .relative()
            .size_full()
            .overflow_hidden()
            .when(native_glass.is_none(), |window| {
                window.bg(rgba(palette.map_or(0x15171dff, |p| p.canvas)))
            })
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, _, cx| {
                if this.preview_id.is_some() && event.keystroke.key == "escape" {
                    this.close_preview(cx);
                    cx.stop_propagation();
                }
            }))
            .when_some(
                palette
                    .filter(|_| native_glass.is_none())
                    .and_then(|p| p.background_path.as_deref()),
                |window, path| {
                    let dim = palette.map_or(0.0, |p| p.background_dim).clamp(0.0, 1.0);
                    window.child(
                        div()
                            .absolute()
                            .inset_0()
                            .overflow_hidden()
                            .child(
                                pictures::picture(path, 1024)
                                    .size_full()
                                    .object_fit(ObjectFit::Cover),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .inset_0()
                                    .bg(rgba((dim * 255.0).round() as u32)),
                            ),
                    )
                },
            )
            .child(content)
            .when(self.preview_id.is_some(), |window| {
                window.child(self.preview(cx))
            })
    }
}

fn background_settings(appearance: &CardAppearance) -> (Option<&str>, u32, f32, bool) {
    (
        appearance.background_path.as_deref(),
        appearance.canvas,
        appearance.background_dim,
        appearance.dark,
    )
}

fn main() {
    let (states_tx, states) = async_channel::bounded(1);
    thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            if let Ok(state) = serde_json::from_str(&line) {
                if states_tx.send_blocking(state).is_err() {
                    break;
                }
            }
        }
    });
    Application::new()
        .with_assets(Icons)
        .run(move |cx: &mut App| {
            gpui_component::init(cx);
            cx.on_window_closed(|cx| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            Theme::change(ThemeMode::Dark, None, cx);
            let bounds = Bounds::centered(
                None,
                size(
                    px(window_style::WINDOW_SIZE[0]),
                    px(window_style::WINDOW_SIZE[1]),
                ),
                cx,
            );
            let window = cx
                .open_window(
                    WindowOptions {
                        window_bounds: Some(WindowBounds::Windowed(bounds)),
                        window_min_size: Some(size(
                            px(window_style::WINDOW_MIN_SIZE[0]),
                            px(window_style::WINDOW_MIN_SIZE[1]),
                        )),
                        titlebar: Some(TitlebarOptions {
                            title: Some("ClipSync · 剪贴板".into()),
                            ..Default::default()
                        }),
                        ..Default::default()
                    },
                    move |window, cx| {
                        let view = cx.new(|cx| ClipCard::new(states, window, cx));
                        cx.new(|cx| Root::new(view, window, cx))
                    },
                )
                .expect("open GPUI clipboard");
            cx.activate(true);
            window
                .update(cx, |_, window, _| window.activate_window())
                .expect("activate GPUI clipboard");
        });
}
