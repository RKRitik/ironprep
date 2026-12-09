use gpui::{App, KeyBinding, Modifiers, actions};

actions!(
    ironprep,
    [
        RunActive,
        SaveActive,
        ZoomIn,
        ZoomOut,
        ZoomReset,
        ToggleTheme,
        ResetLayout,
    ]
);

/// Registers all global IronPrep keybindings once during app startup.
pub fn init(cx: &mut App) {
    #[cfg(target_os = "macos")]
    cx.bind_keys([
        KeyBinding::new("cmd-enter", RunActive, None),
        KeyBinding::new("cmd-s", SaveActive, None),
        KeyBinding::new("cmd-=", ZoomIn, None),
        KeyBinding::new("cmd-+", ZoomIn, None),
        KeyBinding::new("cmd--", ZoomOut, None),
        KeyBinding::new("cmd-_", ZoomOut, None),
        KeyBinding::new("cmd-0", ZoomReset, None),
        KeyBinding::new("cmd-shift-t", ToggleTheme, None),
        KeyBinding::new("cmd-shift-r", ResetLayout, None),
    ]);

    #[cfg(not(target_os = "macos"))]
    cx.bind_keys([
        KeyBinding::new("ctrl-enter", RunActive, None),
        KeyBinding::new("ctrl-s", SaveActive, None),
        KeyBinding::new("ctrl-=", ZoomIn, None),
        KeyBinding::new("ctrl-+", ZoomIn, None),
        KeyBinding::new("ctrl--", ZoomOut, None),
        KeyBinding::new("ctrl-_", ZoomOut, None),
        KeyBinding::new("ctrl-0", ZoomReset, None),
        KeyBinding::new("ctrl-shift-t", ToggleTheme, None),
        KeyBinding::new("ctrl-shift-r", ResetLayout, None),
    ]);
}

/// Returns true when the platform's zoom modifier (`Ctrl` on Windows/Linux, `Cmd`/`Ctrl` on macOS) is held.
pub fn is_zoom_modifier(modifiers: Modifiers) -> bool {
    #[cfg(target_os = "macos")]
    {
        modifiers.platform || modifiers.control
    }
    #[cfg(not(target_os = "macos"))]
    {
        modifiers.control
    }
}

pub fn shortcut_run_label() -> &'static str {
    if cfg!(target_os = "macos") {
        "Cmd+Enter"
    } else {
        "Ctrl+Enter"
    }
}

pub fn shortcut_save_label() -> &'static str {
    if cfg!(target_os = "macos") {
        "Cmd+S"
    } else {
        "Ctrl+S"
    }
}
