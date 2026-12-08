use gpui::{App, Window};
use gpui_component::{ActiveTheme, Theme, ThemeMode};

/// Toggles the global `gpui-component` theme between Dark and Light modes.
pub fn toggle_app_theme(window: &mut Window, cx: &mut App) {
    let next = match cx.theme().mode {
        ThemeMode::Dark => ThemeMode::Light,
        ThemeMode::Light => ThemeMode::Dark,
    };
    Theme::change(next, Some(window), cx);
}
