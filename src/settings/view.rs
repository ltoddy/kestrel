use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::radio::{Radio, RadioGroup};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::select::{SearchableVec, Select, SelectEvent, SelectItem, SelectState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, IconName, IndexPath, Sizable as _, h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, ElementId, Entity, FocusHandle, FontWeight, Role, SharedString, Subscription, Window,
    actions, div, rems,
};

use crate::kestrel::Quit;
use crate::settings::appearance::{Appearance, ColorScheme, FontFamily, FontSize};
use crate::settings::login_item::{LoginItem, LoginStatus};

actions!(kestrel, [BackToSearch]);

impl SelectItem for FontFamily {
    type Value = Self;

    fn title(&self) -> SharedString {
        match self {
            Self::System => "系统字体".into(),
            Self::Named(name) => name.clone(),
        }
    }

    fn value(&self) -> &Self {
        self
    }
}

struct FontPicker {
    state: Entity<SelectState<SearchableVec<FontFamily>>>,
    _confirmed: Subscription,
}

impl FontPicker {
    fn new(window: &mut Window, cx: &mut Context<SettingsView>) -> Self {
        let fonts = FontFamily::available(cx);
        let appearance = Appearance::current(cx);
        let selected = fonts.iter().position(|font| font == appearance.font()).map(IndexPath::new);
        let state = cx.new(|cx| {
            SelectState::new(SearchableVec::new(fonts), selected, window, cx).searchable(true)
        });
        let confirmed = cx.subscribe_in(&state, window, |_, _, event, window, cx| {
            if let SelectEvent::Confirm(Some(font)) = event {
                Appearance::change_font(font.clone(), window, cx);
            }
        });
        Self { state, _confirmed: confirmed }
    }

    fn field(&self) -> impl IntoElement {
        h_flex().gap_4().child(div().w_20().flex_none().text_sm().child("字体")).child(
            div().flex_1().min_w_0().child(
                Select::new(&self.state)
                    .id("font-family")
                    .accessibility_label("字体")
                    .placeholder("选择字体")
                    .search_placeholder("搜索字体")
                    .highlight_matches(true)
                    .menu_max_h(rems(8.))
                    .empty(|_, cx| {
                        div()
                            .p_3()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child("没有匹配的字体，试试其他名称。")
                    }),
            ),
        )
    }
}

pub struct SettingsView {
    back: FocusHandle,
    font_picker: Option<FontPicker>,
    login_status: LoginStatus,
    updating_login: bool,
    login_error: Option<SharedString>,
}

impl SettingsView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            back: cx.focus_handle().tab_stop(true),
            font_picker: None,
            login_status: LoginStatus::default(),
            updating_login: false,
            login_error: None,
        }
    }

    pub fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.font_picker.get_or_insert_with(|| FontPicker::new(window, cx));
        self.back.focus(window, cx);
        self.refresh_login(cx);
    }

    pub fn refresh_login(&mut self, cx: &mut Context<Self>) {
        if !self.updating_login {
            self.login_status = LoginItem::status();
            cx.notify();
        }
    }

    fn change_login(&mut self, enabled: &bool, _: &mut Window, cx: &mut Context<Self>) {
        if self.updating_login || self.login_status == LoginStatus::Unavailable {
            return;
        }
        self.updating_login = true;
        self.login_error = None;
        cx.notify();

        let enabled = *enabled;
        let update = cx.background_spawn(async move {
            match LoginItem::set_enabled(enabled) {
                Ok(status) => (status, None),
                Err(error) => (LoginItem::status(), Some(error)),
            }
        });
        cx.spawn(async move |view, cx| {
            let (status, error) = update.await;
            let _ = view.update(cx, |view, cx| {
                view.login_status = status;
                view.login_error = error.map(SharedString::from);
                view.updating_login = false;
                cx.notify();
            });
        })
        .detach();
    }

    fn render_login(&self, cx: &Context<Self>) -> impl IntoElement {
        let help = if self.updating_login {
            Some("正在更新登录项…")
        } else {
            match self.login_status {
                LoginStatus::RequiresApproval => Some(
                    "等待 macOS 批准。请在“系统设置 → 通用 → 登录项”中允许 Kestrel，或关闭此开关以移除登录项。",
                ),
                LoginStatus::Unavailable => {
                    Some("登录项不可用。请在 macOS 13 或更高版本中打开已安装的 Kestrel.app。")
                },
                LoginStatus::Enabled | LoginStatus::Disabled => None,
            }
        };
        v_flex()
            .gap_2()
            .border_t_1()
            .border_color(cx.theme().border)
            .pt_4()
            .child(
                Switch::new("launch-at-login")
                    .label("登录时启动 Kestrel")
                    .checked(matches!(
                        self.login_status,
                        LoginStatus::Enabled | LoginStatus::RequiresApproval
                    ))
                    .disabled(self.updating_login || self.login_status == LoginStatus::Unavailable)
                    .on_change(cx.listener(Self::change_login)),
            )
            .when_some(help, |row, help| {
                row.child(
                    div()
                        .id("login-status")
                        .role(Role::Status)
                        .aria_label(help)
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(help),
                )
            })
            .when_some(self.login_error.clone(), |row, error| {
                row.child(
                    div()
                        .id("login-error")
                        .role(Role::Alert)
                        .aria_label(error.clone())
                        .text_sm()
                        .text_color(cx.theme().danger)
                        .child(error),
                )
            })
    }

    fn render_appearance(&self, appearance: Appearance) -> impl IntoElement {
        v_flex()
            .gap_2()
            .child(Self::choice_row(
                "color-scheme",
                "主题",
                appearance.theme(),
                [
                    (ColorScheme::System, "theme-system", "跟随系统"),
                    (ColorScheme::Light, "theme-light", "浅色"),
                    (ColorScheme::Dark, "theme-dark", "深色"),
                ],
                Appearance::change_theme,
            ))
            .children(self.font_picker.as_ref().map(FontPicker::field))
            .child(Self::choice_row(
                "font-size",
                "字号",
                appearance.size(),
                [
                    (FontSize::Small, "size-small", "小"),
                    (FontSize::Standard, "size-standard", "标准"),
                    (FontSize::Large, "size-large", "大"),
                ],
                Appearance::change_size,
            ))
    }

    fn choice_row<T: Copy + Eq + 'static>(
        id: &'static str,
        label: &'static str,
        current: T,
        choices: [(T, &'static str, &'static str); 3],
        change: fn(T, &mut Window, &mut App),
    ) -> impl IntoElement {
        let selected = choices.iter().position(|(value, _, _)| *value == current);
        h_flex()
            .id((ElementId::from(id), "field"))
            .role(Role::Group)
            .aria_label(label)
            .gap_4()
            .child(div().w_20().flex_none().text_sm().child(label))
            .child(
                RadioGroup::horizontal(id)
                    .selected_index(selected)
                    .children(
                        choices.map(|(_, id, name)| Radio::new(id).label(name).flex_1().py_1()),
                    )
                    .on_change(move |ix, window, cx| {
                        if let Some(&(value, _, _)) = choices.get(*ix) {
                            change(value, window, cx);
                        }
                    }),
            )
    }
}

impl Render for SettingsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .id("settings")
            .tab_group()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(
                h_flex()
                    .flex_none()
                    .gap_2()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .px_4()
                    .py_2()
                    .child(
                        div()
                            .id("settings-title")
                            .flex_1()
                            .role(Role::Heading)
                            .text_lg()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("设置"),
                    )
                    .child(
                        Button::new("quit-kestrel")
                            .small()
                            .ghost()
                            .label("退出 Kestrel")
                            .tooltip_with_action("退出 Kestrel", &Quit, None)
                            .on_click(|_, window, cx| window.dispatch_action(Box::new(Quit), cx)),
                    )
                    .child(
                        Button::new("back-to-search")
                            .small()
                            .ghost()
                            .icon(IconName::ChevronLeft)
                            .label("返回搜索")
                            .tooltip("返回搜索（Esc）")
                            .track_focus(&self.back)
                            .on_click(|_, window, cx| {
                                window.dispatch_action(Box::new(BackToSearch), cx)
                            }),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .child(
                        v_flex()
                            .p_4()
                            .gap_4()
                            .child(self.render_appearance(Appearance::current(cx)))
                            .child(self.render_login(cx)),
                    )
                    .overflow_y_scrollbar(),
            )
    }
}
