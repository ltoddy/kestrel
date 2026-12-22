mod app_row;

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::base::actions::{Cancel, Confirm};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::command::{Command, CommandState};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyWindowHandle, App, Bounds, Entity, KeyBinding, SharedString, Subscription, Task, Window,
    WindowBounds, WindowKind, WindowOptions, actions, div, px, relative, size,
};

use crate::app_index::{AppIndex, IndexState};
use crate::catalog::InstalledApp;
use crate::settings::appearance::Appearance;
use crate::settings::view::{BackToSearch, SettingsView};

actions!(kestrel, [OpenSettings]);

const SEARCH_CONTEXT: &str = "KestrelSearch";
const SETTINGS_CONTEXT: &str = "KestrelSettings";

enum LaunchState {
    Idle(Option<SharedString>),
    Opening(SharedString),
}

impl LaunchState {
    fn idle(notice: Option<SharedString>) -> Self {
        Self::Idle(notice)
    }

    fn opening(name: impl AsRef<str>) -> Self {
        Self::Opening(format!("正在打开「{}」…", name.as_ref()).into())
    }
}

pub struct Launcher {
    index: Entity<AppIndex>,
    command: Entity<CommandState>,
    highlight_query: Rc<RefCell<String>>,
    settings: Entity<SettingsView>,
    showing_settings: bool,
    launch: LaunchState,
    _subscriptions: [Subscription; 2],
}

impl Launcher {
    pub fn bind_keys(cx: &mut App) {
        cx.bind_keys([
            KeyBinding::new("cmd-,", OpenSettings, Some(SEARCH_CONTEXT)),
            KeyBinding::new("escape", BackToSearch, Some(SETTINGS_CONTEXT)),
        ]);
    }

    pub fn open(
        index: &Entity<AppIndex>,
        shortcut_hint: Option<SharedString>,
        cx: &mut App,
    ) -> Task<gpui_kit::Result<(AnyWindowHandle, Entity<Self>)>> {
        let index = index.clone();
        gpui_kit::open_window(Self::window_options(cx), cx, move |window, cx| {
            window.set_window_title("Kestrel");
            Appearance::observe_window(window, cx);
            cx.new(|cx| Self::new(index, shortcut_hint, window, cx))
        })
    }

    fn window_options(cx: &App) -> WindowOptions {
        let mut bounds = Bounds::centered(None, size(px(620.), px(366.)), cx);
        if let Some(display) = cx.primary_display() {
            let visible = display.visible_bounds();
            let center_y = visible.origin.y + visible.size.height * 0.25;
            bounds.origin.y = (center_y - bounds.size.height * 0.5).max(visible.origin.y);
        }
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: None,
            kind: WindowKind::PopUp,
            is_resizable: false,
            is_minimizable: false,
            ..WindowOptions::default()
        }
    }

    fn new(
        index: Entity<AppIndex>,
        shortcut_hint: Option<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let command = cx.new(|cx| {
            let command = CommandState::new(window, cx);
            command.focus(window, cx);
            command
        });
        let scanned = cx.observe(&index, |_, _, cx| cx.notify());
        let activation = cx.observe_window_activation(window, |launcher, window, cx| {
            if launcher.showing_settings {
                if window.is_window_active() {
                    launcher.settings.update(cx, SettingsView::refresh_login);
                }
            } else if !window.is_window_active() {
                window.remove_window();
            }
        });
        Self {
            index,
            command,
            highlight_query: Rc::default(),
            settings: cx.new(SettingsView::new),
            showing_settings: false,
            launch: LaunchState::idle(shortcut_hint),
            _subscriptions: [scanned, activation],
        }
    }

    fn open_settings(&mut self, _: &OpenSettings, window: &mut Window, cx: &mut Context<Self>) {
        if self.showing_settings || matches!(self.launch, LaunchState::Opening(_)) {
            return;
        }
        self.showing_settings = true;
        self.settings.update(cx, |settings, cx| settings.open(window, cx));
        cx.notify();
    }

    fn back_to_search(&mut self, _: &BackToSearch, window: &mut Window, cx: &mut Context<Self>) {
        self.showing_settings = false;
        self.command.update(cx, |command, cx| command.focus(window, cx));
        cx.notify();
    }

    fn confirm(&mut self, app: &InstalledApp, window: &mut Window, cx: &mut Context<Self>) {
        if self.showing_settings || matches!(self.launch, LaunchState::Opening(_)) {
            return;
        }
        let app = app.clone();
        self.launch = LaunchState::opening(app.name());
        cx.notify();

        let name = app.name().to_owned();
        let launch = cx.background_spawn(async move { app.open() });
        cx.spawn_in(window, async move |launcher, cx| {
            let result = launch.await;
            let _ = launcher.update_in(cx, |launcher, window, cx| match result {
                Ok(()) => window.remove_window(),
                Err(error) => {
                    eprintln!("无法打开「{name}」：{error}");
                    launcher.launch = LaunchState::idle(Some(
                        format!("无法打开「{name}」。请确认应用仍在原处后重试。").into(),
                    ));
                    cx.notify();
                },
            });
        })
        .detach();
    }
}

impl Render for Launcher {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.showing_settings {
            return div()
                .size_full()
                .key_context(SETTINGS_CONTEXT)
                .on_action(cx.listener(Self::back_to_search))
                .child(self.settings.clone());
        }

        let (apps, empty) = match self.index.read(cx).state() {
            IndexState::Loading => (None, "正在读取应用目录…"),
            IndexState::Failed => (None, "无法读取应用目录。请检查访问权限后重新打开搜索面板。"),
            IndexState::Ready(apps) if apps.is_empty() => {
                (None, "未找到应用。请将应用放入“应用程序”文件夹后重新打开搜索面板。")
            },
            IndexState::Ready(apps) => (Some(apps.clone()), "没有匹配的应用，试试文件名或缩写。"),
        };
        let items = apps
            .as_deref()
            .unwrap_or_default()
            .iter()
            .map(|app| app_row::item(app, self.highlight_query.clone()));
        let highlight_query = self.highlight_query.clone();
        let confirm = cx.listener(Self::confirm);
        let confirmed_apps = apps.clone();
        let (notice, opening) = match &self.launch {
            LaunchState::Idle(notice) => (notice.clone(), false),
            LaunchState::Opening(notice) => (Some(notice.clone()), true),
        };

        div()
            .size_full()
            .key_context(SEARCH_CONTEXT)
            .on_action(cx.listener(Self::open_settings))
            .capture_action(|_: &Cancel, window, cx| {
                window.remove_window();
                cx.stop_propagation();
            })
            .child(
                Command::new(&self.command)
                    .large()
                    .size_full()
                    .max_h(relative(1.))
                    .bordered(false)
                    .placeholder("搜索应用名称或缩写")
                    .items(items)
                    .on_query(move |query, _, _| {
                        query.trim().clone_into(&mut highlight_query.borrow_mut())
                    })
                    .on_confirm(move |selection, window, cx| {
                        if let Some(app) =
                            confirmed_apps.as_deref().and_then(|apps| apps.get(selection.row))
                        {
                            confirm(app, window, cx);
                        }
                    })
                    .empty(move |_, _, cx| {
                        div().p_3().text_sm().text_color(cx.theme().muted_foreground).child(empty)
                    })
                    .footer(move |state, _, cx| {
                        let selected =
                            state.selected_index().and_then(|i| apps.as_deref()?.get(i.row));
                        let keys = if selected.is_some() && !opening {
                            "↑↓ 选择   ↩ 打开   Esc 关闭"
                        } else {
                            "Esc 关闭"
                        };
                        div()
                            .flex()
                            .flex_col()
                            .flex_none()
                            .gap_1()
                            .px_3()
                            .py_2()
                            .bg(cx.theme().status_bar)
                            .border_t_1()
                            .border_color(cx.theme().status_bar_border)
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .on_action(|_: &Confirm, window, cx| {
                                window.dispatch_action(Box::new(OpenSettings), cx);
                            })
                            .children(notice.clone())
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_3()
                                    .child(div().flex_1().min_w_0().truncate().children(
                                        selected.map(|app| app.path().display().to_string()),
                                    ))
                                    .child(keys)
                                    .child(
                                        Button::new("open-settings")
                                            .small()
                                            .ghost()
                                            .label("设置…")
                                            .tooltip_with_action(
                                                "打开设置",
                                                &OpenSettings,
                                                Some(SEARCH_CONTEXT),
                                            )
                                            .disabled(opening)
                                            .on_click(|_, window, cx| {
                                                window.dispatch_action(Box::new(OpenSettings), cx)
                                            }),
                                    ),
                            )
                    }),
            )
    }
}
