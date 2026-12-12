use crate::shortcuts::{shortcut_run_label, shortcut_save_label};
use gpui::*;
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::{ActiveTheme, Disableable, Sizable, StyledExt, h_flex};
use prep_core::model::ProblemBundle;
use std::path::Path;

use super::SqlPaneView;

pub(super) fn open_folder(path: Option<&Path>) {
    let Some(path) = path else {
        return;
    };
    let target_dir = path.parent().unwrap_or(path);
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("explorer")
        .arg(target_dir)
        .spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(target_dir).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open")
        .arg(target_dir)
        .spawn();
}

pub(super) fn render_toolbar(
    bundle: &ProblemBundle,
    is_running: bool,
    cx: &mut Context<SqlPaneView>,
) -> impl IntoElement {
    let (run_sc, save_sc) = (shortcut_run_label(), shortcut_save_label());

    h_flex()
        .justify_between()
        .h(px(40.))
        .px_3()
        .bg(cx.theme().title_bar)
        .border_b_1()
        .border_color(cx.theme().border)
        .child(
            h_flex()
                .gap_2()
                .overflow_hidden()
                .child(
                    div()
                        .text_xs()
                        .font_semibold()
                        .text_color(cx.theme().foreground)
                        .child("SQLite Workspace"),
                )
                .child(
                    div()
                        .text_xs()
                        .font_family(cx.theme().mono_font_family.clone())
                        .text_color(cx.theme().muted_foreground)
                        .truncate()
                        .child(format!("user_workspace/sql/{}/query.sql", bundle.slug)),
                ),
        )
        .child(
            h_flex()
                .gap_1p5()
                .flex_shrink_0()
                .child(
                    Button::new("sql-open-folder-btn")
                        .label("Open Folder")
                        .ghost()
                        .xsmall()
                        .on_click(cx.listener(|this, _, _, _| {
                            open_folder(this.active_query_path());
                        })),
                )
                .child(
                    Button::new("sql-reset-btn")
                        .label("Reset")
                        .ghost()
                        .xsmall()
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.reset_active_query(window, cx);
                        })),
                )
                .child(
                    Button::new("sql-format-btn")
                        .label("Auto Format")
                        .ghost()
                        .xsmall()
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.format_active_query(window, cx);
                        })),
                )
                .child(
                    Button::new("sql-save-btn")
                        .label(format!("Save ({save_sc})"))
                        .outline()
                        .xsmall()
                        .on_click(cx.listener(|this, _, _, cx| this.save_active_query(cx))),
                )
                .child(
                    Button::new("sql-run-btn")
                        .label(if is_running {
                            "Running…".to_string()
                        } else {
                            format!("Run ({run_sc})")
                        })
                        .primary()
                        .xsmall()
                        .disabled(is_running)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.run_active_query(window, cx);
                        })),
                ),
        )
}
