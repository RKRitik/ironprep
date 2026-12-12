mod shortcuts;
mod state;
mod theme;
mod views;

use gpui::*;
use gpui_component::{Root, Theme, ThemeMode};
use prep_core::layout::load_layout;
use prep_core::storage::resolve_paths;
use views::shell::ShellView;

fn main() {
    let paths = resolve_paths().ok();
    let user_ws_dir = paths
        .as_ref()
        .map(|p| p.user_workspace_dir.clone())
        .unwrap_or_else(|| {
            std::env::current_dir()
                .unwrap_or_else(|_| std::path::PathBuf::from("."))
                .join("user_workspace")
        });
    let initial_layout = load_layout(&user_ws_dir);
    let initial_bounds = match initial_layout.window {
        Some(win) => {
            let bounds = Bounds {
                origin: point(px(win.x), px(win.y)),
                size: size(px(win.width), px(win.height)),
            };
            if win.maximized {
                WindowBounds::Maximized(bounds)
            } else {
                WindowBounds::Windowed(bounds)
            }
        }
        None => WindowBounds::Windowed(Bounds {
            origin: Point::default(),
            size: size(px(1280.), px(800.)),
        }),
    };

    let app = gpui_platform::application();
    app.run(move |cx: &mut App| {
        gpui_component::init(cx);
        Theme::change(ThemeMode::Dark, None, cx);
        shortcuts::init(cx);

        cx.open_window(
            WindowOptions {
                window_bounds: Some(initial_bounds),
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
