use async_channel::Receiver;
use gpui_kit::{
    ActivationPolicy, AnyWindowHandle, App, AppContext as _, AsyncApp, Entity, KeyBinding,
    QuitMode, actions,
};

use crate::app_index::AppIndex;
use crate::hotkey::LauncherShortcut;
use crate::launcher::Launcher;
use crate::settings::appearance::Appearance;

actions!(kestrel, [Quit]);

enum PanelRequest {
    Show,
    Toggle,
}

impl PanelRequest {
    fn reopen() -> Self {
        Self::Show
    }

    fn hotkey() -> Self {
        Self::Toggle
    }
}

pub struct Kestrel {
    index: Entity<AppIndex>,
    shortcut: LauncherShortcut,
    panel: Option<AnyWindowHandle>,
}

impl Kestrel {
    pub fn run() {
        let app = gpui_kit::application().with_assets(gpui_kit::assets::Assets);
        let (send, requests) = async_channel::bounded(8);
        let reopen = send.clone();
        app.on_reopen(move |_| {
            let _ = reopen.try_send(PanelRequest::reopen());
        });
        app.run(move |cx| {
            gpui_kit::init(cx);
            Appearance::init(cx);
            Launcher::bind_keys(cx);
            cx.set_quit_mode(QuitMode::Explicit);
            cx.bind_keys([KeyBinding::new("cmd-q", Quit, None)]);
            cx.on_action(|_: &Quit, cx| cx.quit());

            let shortcut = LauncherShortcut::register(move || {
                let _ = send.try_send(PanelRequest::hotkey());
            });
            let kestrel = Self::new(shortcut, cx);
            cx.spawn(async move |cx| kestrel.listen(requests, cx).await).detach();
        });
    }

    fn new(shortcut: LauncherShortcut, cx: &mut App) -> Self {
        if shortcut.is_registered() {
            cx.set_activation_policy(ActivationPolicy::Accessory);
        }
        Self { index: cx.new(|_| AppIndex::new()), shortcut, panel: None }
    }

    async fn listen(mut self, requests: Receiver<PanelRequest>, cx: &mut AsyncApp) {
        if let Err(error) = self.open_panel(cx).await {
            eprintln!("无法打开搜索面板：{error}");
            cx.update(|cx| cx.quit());
            return;
        }
        while let Ok(request) = requests.recv().await {
            if let Err(error) = self.handle(request, cx).await {
                eprintln!("无法打开搜索面板：{error}");
            }
        }
    }

    async fn handle(&mut self, request: PanelRequest, cx: &mut AsyncApp) -> gpui_kit::Result<()> {
        if let Some(panel) = self.panel {
            let updated = cx.update_window(panel, |_, window, cx| match request {
                PanelRequest::Toggle if window.is_window_active() => window.remove_window(),
                _ => {
                    self.index.update(cx, AppIndex::refresh);
                    window.activate_window();
                },
            });
            if updated.is_ok() {
                return Ok(());
            }
        }
        self.open_panel(cx).await
    }

    async fn open_panel(&mut self, cx: &AsyncApp) -> gpui_kit::Result<()> {
        let (panel, _) = cx
            .update(|cx| {
                self.index.update(cx, AppIndex::refresh);
                Launcher::open(&self.index, self.shortcut.hint(), cx)
            })
            .await?;
        self.panel = Some(panel);
        Ok(())
    }
}
