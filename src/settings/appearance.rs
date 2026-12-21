use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{App, Global, Pixels, SharedString, Window, WindowAppearance, px};
use objc2::AnyThread as _;
use objc2::rc::Retained;
use objc2_foundation::{NSBundle, NSString, NSUserDefaults, ns_string};

use crate::settings::palette;

const THEME_KEY: &str = "KestrelColorScheme";
const FONT_KEY: &str = "KestrelFontFamily";
const SYSTEM_FONT: &str = ".SystemUIFont";
const SIZE_KEY: &str = "KestrelFontSize";

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ColorScheme {
    #[default]
    System = 0,
    Light = 1,
    Dark = 2,
}

impl ColorScheme {
    fn from_stored(value: isize) -> Self {
        match value {
            1 => Self::Light,
            2 => Self::Dark,
            _ => Self::System,
        }
    }

    fn native_override(self) -> Option<WindowAppearance> {
        match self {
            Self::System => None,
            Self::Light => Some(WindowAppearance::Light),
            Self::Dark => Some(WindowAppearance::Dark),
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub enum FontFamily {
    #[default]
    System,
    Named(SharedString),
}

impl FontFamily {
    pub fn available(cx: &App) -> Vec<Self> {
        let names = cx.text_system().all_font_names();
        std::iter::once(Self::default())
            .chain(
                names
                    .into_iter()
                    .filter(|name| name != SYSTEM_FONT)
                    .map(|name| Self::Named(name.into())),
            )
            .collect()
    }

    fn from_defaults(defaults: &NSUserDefaults, cx: &App) -> Self {
        let key = ns_string!(FONT_KEY);
        let Some(value) = defaults.objectForKey(key) else { return Self::default() };
        let name = if let Some(name) = value.downcast_ref::<NSString>() {
            name.to_string().into()
        } else {
            match defaults.integerForKey(key) {
                1 => "PingFang SC".into(),
                2 => "Menlo".into(),
                _ => return Self::default(),
            }
        };
        Self::Named(name).installed_or_system(cx)
    }

    fn installed_or_system(self, cx: &App) -> Self {
        let Self::Named(name) = &self else { return self };
        if name == SYSTEM_FONT {
            return Self::default();
        }
        let installed = cx.text_system().all_font_names();
        match installed.binary_search_by(|family| family.as_str().cmp(name)) {
            Ok(_) => self,
            Err(_) => Self::default(),
        }
    }

    fn family(&self) -> SharedString {
        match self {
            Self::System => SYSTEM_FONT.into(),
            Self::Named(name) => name.clone(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum FontSize {
    Small = 1,
    #[default]
    Standard = 0,
    Large = 2,
}

impl FontSize {
    fn from_stored(value: isize) -> Self {
        match value {
            1 => Self::Small,
            2 => Self::Large,
            _ => Self::Standard,
        }
    }

    fn rem_size(self) -> Pixels {
        match self {
            Self::Small => px(14.),
            Self::Standard => px(16.),
            Self::Large => px(18.),
        }
    }
}

struct Defaults(Retained<NSUserDefaults>);

impl Global for Defaults {}

impl Defaults {
    fn open() -> Option<Self> {
        if cfg!(test) {
            return None;
        }
        let suite = ns_string!("com.github.ltoddy.kestrel");
        if NSBundle::mainBundle().bundleIdentifier().as_deref() == Some(suite) {
            return Some(Self(NSUserDefaults::standardUserDefaults()));
        }
        let defaults = NSUserDefaults::initWithSuiteName(NSUserDefaults::alloc(), Some(suite));
        if defaults.is_none() {
            eprintln!("无法打开 Kestrel 偏好设置，外观更改仅在本次运行期间生效。");
        }
        defaults.map(Self)
    }

    fn write_font(font: &FontFamily, cx: &App) {
        if let Some(defaults) = cx.try_global::<Self>() {
            let name = NSString::from_str(&font.family());
            unsafe { defaults.0.setObject_forKey(Some(&name), ns_string!(FONT_KEY)) };
        }
    }

    fn write(key: &NSString, value: isize, cx: &App) {
        if let Some(defaults) = cx.try_global::<Self>() {
            defaults.0.setInteger_forKey(value, key);
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Appearance {
    theme: ColorScheme,
    font: FontFamily,
    size: FontSize,
}

impl Global for Appearance {}

impl Appearance {
    pub fn init(cx: &mut App) {
        if cx.has_global::<Self>() {
            return;
        }
        let appearance = if let Some(defaults) = Defaults::open() {
            let appearance = Self::from_defaults(&defaults.0, cx);
            cx.set_global(defaults);
            appearance
        } else {
            Self::default()
        };
        cx.set_global(appearance.clone());
        appearance.apply_theme(cx);
    }

    fn from_defaults(defaults: &NSUserDefaults, cx: &App) -> Self {
        Self {
            theme: ColorScheme::from_stored(defaults.integerForKey(ns_string!(THEME_KEY))),
            font: FontFamily::from_defaults(defaults, cx),
            size: FontSize::from_stored(defaults.integerForKey(ns_string!(SIZE_KEY))),
        }
    }

    pub fn current(cx: &App) -> Self {
        cx.global::<Self>().clone()
    }

    pub fn theme(&self) -> ColorScheme {
        self.theme
    }

    pub fn font(&self) -> &FontFamily {
        &self.font
    }

    pub fn size(&self) -> FontSize {
        self.size
    }

    pub fn observe_window(window: &mut Window, cx: &mut App) {
        Self::sync_system(window, cx);
        window.observe_window_appearance(Self::sync_system).detach();
    }

    fn sync_system(window: &mut Window, cx: &mut App) {
        let settings = Self::current(cx);
        if matches!(settings.theme, ColorScheme::System) {
            let mode = ThemeMode::from(window.appearance());
            if Theme::global(cx).mode != mode {
                settings.apply_mode(mode, cx);
            }
        }
    }

    pub fn change_theme(mode: ColorScheme, _: &mut Window, cx: &mut App) {
        if cx.global::<Self>().theme != mode {
            cx.global_mut::<Self>().theme = mode;
            Defaults::write(ns_string!(THEME_KEY), mode as isize, cx);
            Self::current(cx).apply_theme(cx);
        }
    }

    pub fn change_font(font: FontFamily, _: &mut Window, cx: &mut App) {
        let font = font.installed_or_system(cx);
        if cx.global::<Self>().font != font {
            Defaults::write_font(&font, cx);
            cx.global_mut::<Self>().font = font;
            Self::current(cx).apply_typography(cx);
        }
    }

    pub fn change_size(size: FontSize, _: &mut Window, cx: &mut App) {
        if cx.global::<Self>().size != size {
            cx.global_mut::<Self>().size = size;
            Defaults::write(ns_string!(SIZE_KEY), size as isize, cx);
            Self::current(cx).apply_typography(cx);
        }
    }

    fn apply_theme(self, cx: &mut App) {
        let native = self.theme.native_override();
        cx.set_window_appearance(native);
        self.apply_mode(native.unwrap_or_else(|| cx.window_appearance()).into(), cx);
    }

    fn apply_mode(self, mode: ThemeMode, cx: &mut App) {
        if Theme::global(cx).mode != mode {
            Theme::change(mode, None, cx);
        }
        Theme::update(cx, |theme| {
            palette::apply(theme);
            self.set_typography(theme);
        });
    }

    fn apply_typography(self, cx: &mut App) {
        Theme::update(cx, |theme| self.set_typography(theme));
    }

    fn set_typography(&self, theme: &mut Theme) {
        theme.font_family = self.font.family();
        theme.font_size = self.size.rem_size();
    }
}
