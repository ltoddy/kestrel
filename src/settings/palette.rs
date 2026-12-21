use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{Hsla, rgb};

pub fn apply(theme: &mut Theme) {
    let color = |light, dark| -> Hsla {
        rgb(match theme.mode {
            ThemeMode::Light => light,
            ThemeMode::Dark => dark,
        })
        .into()
    };
    let colors = &mut theme.colors;
    colors.background = color(0xf7f8fa, 0x2b2d30);
    colors.popover = color(0xffffff, 0x2b2d30);
    colors.foreground = color(0x27282e, 0xdfe1e5);
    colors.popover_foreground = colors.foreground;
    colors.muted = color(0xebecf0, 0x393b40);
    colors.muted_foreground = color(0x6c707e, 0x9da0a8);
    colors.border = color(0xdfe1e5, 0x43454a);
    colors.input = color(0xa8adbd, 0x6f737a);
    colors.status_bar = color(0xf7f8fa, 0x393b40);
    colors.status_bar_border = colors.border;

    colors.primary = rgb(0x3574f0).into();
    colors.primary_foreground = rgb(0xffffff).into();
    colors.ring = colors.primary;
    colors.caret = colors.foreground;
    colors.switch = color(0xa8adbd, 0x5a5d63);
    colors.switch_thumb = colors.primary_foreground;
    colors.danger = color(0xbc303e, 0xe37774);

    colors.accent = color(0xd4e2ff, 0x2e436e);
    colors.accent_foreground = colors.foreground;
    colors.selection = colors.accent;
    colors.list = colors.popover;
    colors.list_active = colors.accent;
    colors.list_hover = color(0xedf3ff, 0x393b40);
    colors.list_highlight_foreground = color(0x2e55a3, 0x99bbff);
    colors.button = colors.popover;
    colors.button_foreground = colors.foreground;
    colors.button_hover = colors.list_hover;
    colors.button_active = colors.accent;
}
