mod state;
mod theme;
mod views;

use gpui::*;
use gpui_component::{Root, Theme, ThemeMode};
use views::shell::{RunActive, SaveActive, ShellView};

fn main() {
    let app = gpui_platform::application();
    app.run(|cx: &mut App| {
        gpui_component::init(cx);
        Theme::change(ThemeMode::Dark, None, cx);

        #[cfg(target_os = "macos")]
        cx.bind_keys([
            KeyBinding::new("cmd-enter", RunActive, None),
            KeyBinding::new("cmd-s", SaveActive, None),
        ]);
        #[cfg(not(target_os = "macos"))]
        cx.bind_keys([
            KeyBinding::new("ctrl-enter", RunActive, None),
            KeyBinding::new("ctrl-s", SaveActive, None),
        ]);

        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds {
                    origin: Point::default(),
                    size: size(px(1280.), px(800.)),
                })),
                ..Default::default()
            },
            |window, cx| {
                let view = cx.new(|cx| ShellView::new(window, cx));
                cx.new(|cx| Root::new(view, window, cx))
            },
        )
        .expect("failed to open IronPrep window");
    });
}
