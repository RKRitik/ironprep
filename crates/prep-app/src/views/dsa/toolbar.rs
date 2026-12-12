use crate::shortcuts::{shortcut_run_label, shortcut_save_label};
use gpui::prelude::FluentBuilder;
use gpui::*;
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::{ActiveTheme, Disableable, Sizable, h_flex};
use prep_core::runner_dsa::DsaLanguage;

use super::DsaPaneView;

pub(super) fn render_toolbar(
    language: DsaLanguage,
    is_running: bool,
    status_note: Option<&str>,
    cx: &mut Context<DsaPaneView>,
) -> impl IntoElement {
    let (run_sc, save_sc) = (shortcut_run_label(), shortcut_save_label());
    let is_js = language == DsaLanguage::JavaScript;

    h_flex()
        .justify_between()
        .h(px(40.))
        .px_3()
        .bg(cx.theme().title_bar)
        .border_b_1()
        .border_color(cx.theme().border)
        .child(
            h_flex()
                .gap_1p5()
                .child(
                    Button::new("dsa-lang-js")
                        .label("JavaScript")
                        .xsmall()
                        .map(|b| if is_js { b.primary() } else { b.ghost() })
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.switch_language(DsaLanguage::JavaScript, window, cx);
                        })),
                )
                .child(
                    Button::new("dsa-lang-java")
                        .label("Java")
                        .xsmall()
                        .map(|b| if !is_js { b.primary() } else { b.ghost() })
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.switch_language(DsaLanguage::Java, window, cx);
                        })),
                )
                .when_some(status_note.map(str::to_string), |row, note| {
                    row.child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(note),
                    )
                }),
        )
        .child(
            h_flex()
                .gap_1p5()
                .child(
                    Button::new("dsa-reset-btn")
                        .label("Reset Starter")
                        .ghost()
                        .xsmall()
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.reset_to_starter(window, cx);
                        })),
                )
                .child(
                    Button::new("dsa-ext-btn")
                        .label("Open Folder")
                        .ghost()
                        .xsmall()
                        .on_click(cx.listener(|this, _, _, _| {
                            this.open_external_folder();
                        })),
                )
                .child(
                    Button::new("dsa-format-btn")
                        .label("Auto Format")
                        .ghost()
                        .xsmall()
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.format_active_file(window, cx);
                        })),
                )
                .child(
                    Button::new("dsa-save-btn")
                        .label(format!("Save ({save_sc})"))
                        .outline()
                        .xsmall()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.save_active_file(cx);
                        })),
                )
                .child(
                    Button::new("dsa-run-btn")
                        .label(if is_running {
                            "Running...".to_string()
                        } else {
                            format!("Run ({run_sc})")
                        })
                        .primary()
                        .xsmall()
                        .disabled(is_running)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.run_active_tests(window, cx);
                        })),
                ),
        )
}
