use async_channel::Receiver;
use gpui_kit::{
    ActivationPolicy, AnyWindowHandle, App, AppContext as _, AsyncApp, Entity, actions,
};

use crate::app_index::AppIndex;
use crate::hotkey::LauncherShortcut;
use crate::launcher::Launcher;

actions!(kestrel, [Quit]);

pub enum PanelRequest {
    Show,
    Toggle,
}

impl PanelRequest {
    pub fn reopen() -> Self {
        Self::Show
    }

    pub fn hotkey() -> Self {
        Self::Toggle
    }
}

pub struct Kestrel {
    index: Entity<AppIndex>,
    shortcut: LauncherShortcut,
    panel: Option<AnyWindowHandle>,
}

impl Kestrel {
    pub fn new(shortcut: LauncherShortcut, cx: &mut App) -> Self {
        if shortcut.is_registered() {
            cx.set_activation_policy(ActivationPolicy::Accessory);
        }
        Self { index: cx.new(|_| AppIndex::new()), shortcut, panel: None }
    }

    pub async fn listen(mut self, requests: Receiver<PanelRequest>, cx: &mut AsyncApp) {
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
