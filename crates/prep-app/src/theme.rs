use gpui::{App, Window, px};
use gpui_component::{ActiveTheme, Theme, ThemeMode};
use prep_core::layout::{MAX_ZOOM, MIN_ZOOM};

const BASE_FONT_SIZE: f32 = 16.0;
const BASE_MONO_SIZE: f32 = 13.0;

/// Applies the zoom multiplier to `Theme` typography and the active window's `rem_size`.
pub fn apply_zoom(zoom: f32, window: &mut Window, cx: &mut App) -> f32 {
    let clamped = (zoom.clamp(MIN_ZOOM, MAX_ZOOM) * 100.0).round() / 100.0;
    {
        let theme = Theme::global_mut(cx);
        theme.font_size = px(BASE_FONT_SIZE * clamped);
        theme.mono_font_size = px(BASE_MONO_SIZE * clamped);
    }
    window.set_rem_size(cx.theme().font_size);
    window.refresh();
    clamped
}

/// Toggles Dark/Light mode while preserving the active zoom scale.
pub fn toggle_app_theme(zoom: f32, window: &mut Window, cx: &mut App) {
    let next = match cx.theme().mode {
        ThemeMode::Dark => ThemeMode::Light,
        ThemeMode::Light => ThemeMode::Dark,
    };
    Theme::change(next, Some(window), cx);
    apply_zoom(zoom, window, cx);
}
