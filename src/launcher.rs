use gpui_kit::base::actions::Cancel;
use gpui_kit::component::command::{Command, CommandItem, CommandState};
use gpui_kit::component::{ActiveTheme as _, IndexPath, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyWindowHandle, App, Entity, SharedString, Subscription, Task, Window, WindowBounds,
    WindowKind, WindowOptions, div, px, relative, size,
};

use crate::app_index::AppIndex;

enum LaunchState {
    Idle(Option<SharedString>),
    Opening(SharedString),
}

impl LaunchState {
    fn idle(notice: Option<SharedString>) -> Self {
        Self::Idle(notice)
    }

    fn opening(name: &str) -> Self {
        Self::Opening(format!("正在打开「{name}」…").into())
    }
}

pub struct Launcher {
    index: Entity<AppIndex>,
    command: Entity<CommandState>,
    launch: LaunchState,
    _subscriptions: [Subscription; 2],
}

impl Launcher {
    pub fn open(
        index: &Entity<AppIndex>,
        shortcut_hint: Option<SharedString>,
        cx: &mut App,
    ) -> Task<gpui_kit::Result<(AnyWindowHandle, Entity<Self>)>> {
        let index = index.clone();
        gpui_kit::open_window(Self::window_options(cx), cx, move |window, cx| {
            window.set_window_title("Kestrel");
            cx.new(|cx| Self::new(index, shortcut_hint, window, cx))
        })
    }

    fn window_options(cx: &App) -> WindowOptions {
        WindowOptions {
            window_bounds: Some(WindowBounds::centered(None, size(px(620.), px(366.)), cx)),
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
        let activation = cx.observe_window_activation(window, |_, window, _| {
            if !window.is_window_active() {
                window.remove_window();
            }
        });
        Self {
            index,
            command,
            launch: LaunchState::idle(shortcut_hint),
            _subscriptions: [scanned, activation],
        }
    }

    fn confirm(&mut self, selection: &IndexPath, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.launch, LaunchState::Opening(_)) {
            return;
        }
        let Some(app) = self.index.read(cx).apps().get(selection.row).cloned() else { return };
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
        let index = self.index.read(cx);
        let empty = match index {
            AppIndex::Loading => "正在读取应用目录…",
            AppIndex::Failed => "无法读取应用目录。请检查访问权限后重新启动 Kestrel。",
            AppIndex::Ready(apps) if apps.is_empty() => {
                "未找到应用。请将应用放入“应用程序”文件夹后重新启动 Kestrel。"
            },
            AppIndex::Ready(_) => "没有匹配的应用，试试文件名或缩写。",
        };
        let items = index.apps().iter().map(|app| {
            CommandItem::new().label(app.name().to_owned()).keywords(app.keywords().iter().cloned())
        });
        let confirm = cx.listener(Self::confirm);
        let index = self.index.clone();
        let (notice, opening) = match &self.launch {
            LaunchState::Idle(notice) => (notice.clone(), false),
            LaunchState::Opening(notice) => (Some(notice.clone()), true),
        };

        div()
            .size_full()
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
                    .highlight_matches(true)
                    .items(items)
                    .on_confirm(move |selection, window, cx| confirm(&selection, window, cx))
                    .empty(move |_, _, cx| {
                        div().p_3().text_sm().text_color(cx.theme().muted_foreground).child(empty)
                    })
                    .footer(move |state, _, cx| {
                        let selected =
                            state.selected_index().and_then(|i| index.read(cx).apps().get(i.row));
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
                            .border_t_1()
                            .border_color(cx.theme().border)
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .children(notice.clone())
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_3()
                                    .child(div().flex_1().min_w_0().truncate().children(
                                        selected.map(|app| app.path().display().to_string()),
                                    ))
                                    .child(keys),
                            )
                    }),
            )
    }
}
