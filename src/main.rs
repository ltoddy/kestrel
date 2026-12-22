mod app_index;
mod catalog;
mod hotkey;
mod kestrel;
mod launcher;
mod settings;

use gpui_kit::{KeyBinding, QuitMode};

use crate::hotkey::LauncherShortcut;
use crate::kestrel::{Kestrel, PanelRequest, Quit};
use crate::launcher::Launcher;
use crate::settings::appearance::Appearance;

fn main() {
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
        let kestrel = Kestrel::new(shortcut, cx);
        cx.spawn(async move |cx| kestrel.listen(requests, cx).await).detach();
    });
}
