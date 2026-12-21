use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use gpui_kit::SharedString;

pub struct LauncherShortcut {
    registration: Option<GlobalHotKeyManager>,
}

impl LauncherShortcut {
    pub fn register(on_press: impl Fn() + Send + Sync + 'static) -> Self {
        let registration = Self::bind(on_press)
            .inspect_err(|error| eprintln!("无法注册 Option + 空格：{error}"))
            .ok();
        Self { registration }
    }

    pub fn is_registered(&self) -> bool {
        self.registration.is_some()
    }

    pub fn hint(&self) -> Option<SharedString> {
        self.registration
            .is_none()
            .then(|| "Option + 空格不可用，可从程序坞重新打开 Kestrel。".into())
    }

    fn bind(
        on_press: impl Fn() + Send + Sync + 'static,
    ) -> global_hotkey::Result<GlobalHotKeyManager> {
        let manager = GlobalHotKeyManager::new()?;
        let shortcut = HotKey::new(Some(Modifiers::ALT), Code::Space);
        manager.register(shortcut)?;
        GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
            if event.id() == shortcut.id() && event.state() == HotKeyState::Pressed {
                on_press();
            }
        }));
        Ok(manager)
    }
}
