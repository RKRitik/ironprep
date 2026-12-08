use crate::state::AppState;
use gpui::prelude::FluentBuilder;
use gpui::*;
use gpui_component::button::Button;
use gpui_component::scroll::ScrollableElement;
use gpui_component::text::TextView;
use gpui_component::{Sizable, StyledExt};
use prep_core::model::Difficulty;

pub struct PromptPaneView {
    app_state: Entity<AppState>,
}

impl PromptPaneView {
    pub fn new(app_state: Entity<AppState>) -> Self {
        Self { app_state }
    }
}

impl Render for PromptPaneView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.app_state.read(cx);
        let theme = state.theme();
        let Some(bundle) = state.selected_problem().cloned() else {
            return div()
                .flex()
                .items_center()
                .justify_center()
                .size_full()
                .bg(theme.background)
                .text_color(theme.on_surface_variant)
                .child("Select a problem from the sidebar.")
                .into_any_element();
        };

        let is_solved = state.is_solved(&bundle.meta.id);
        let (diff_label, diff_fg, diff_bg) = match bundle.meta.difficulty {
            Difficulty::Easy => ("Easy", theme.success, theme.success_container),
            Difficulty::Medium => ("Medium", theme.warning, theme.warning_container),
            Difficulty::Hard => ("Hard", theme.error, theme.error_container),
        };

        let state_handle = self.app_state.clone();
        let toggle_id = bundle.meta.id.clone();

        div()
            .id("prompt-pane")
            .flex()
            .flex_col()
            .size_full()
            .bg(theme.background)
            .border_r_1()
            .border_color(theme.border)
            .p_4()
            .gap_4()
            .overflow_y_scrollbar()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.on_surface_variant)
                                    .child(format!(
                                        "{} · {}",
                                        bundle.meta.id,
                                        bundle.meta.category.as_str()
                                    )),
                            )
                            .child(
                                div()
                                    .text_lg()
                                    .font_semibold()
                                    .text_color(theme.on_surface)
                                    .child(bundle.meta.title.clone()),
                            ),
                    )
                    .child(
                        Button::new("toggle-solved-btn")
                            .label(if is_solved { "Solved ✓" } else { "Mark Solved" })
                            .small()
                            .on_click(move |_, _, cx| {
                                state_handle.update(cx, |s, cx| {
                                    s.toggle_solved(&toggle_id);
                                    cx.notify();
                                });
                            }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_1p5()
                    .child(
                        div()
                            .px_2()
                            .py_0p5()
                            .rounded(px(4.))
                            .bg(diff_bg)
                            .text_xs()
                            .text_color(diff_fg)
                            .child(diff_label),
                    )
                    .children(bundle.meta.tags.iter().map(|tag| {
                        div()
                            .px_2()
                            .py_0p5()
                            .rounded(px(4.))
                            .bg(theme.surface)
                            .border_1()
                            .border_color(theme.border)
                            .text_xs()
                            .text_color(theme.on_surface_variant)
                            .child(tag.clone())
                    })),
            )
            .when(!bundle.meta.links.is_empty(), |this| {
                this.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1p5()
                        .child(
                            div()
                                .text_xs()
                                .font_semibold()
                                .text_color(theme.on_surface_variant)
                                .child("Reading & References"),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap_1p5()
                                .children(bundle.meta.links.iter().enumerate().map(|(ix, link)| {
                                    let url = link.url.clone();
                                    Button::new(SharedString::from(format!("ref-link-{ix}")))
                                        .label(format!("↗ {}", link.title))
                                        .outline()
                                        .xsmall()
                                        .on_click(move |_, _, cx| {
                                            cx.open_url(&url);
                                        })
                                })),
                        ),
                )
            })
            .child(
                div()
                    .flex_1()
                    .text_color(theme.on_surface)
                    .child(
                        TextView::markdown(
                            SharedString::from(format!("prompt-md-{}", bundle.meta.id)),
                            bundle.prompt_md.clone(),
                        )
                        .selectable(true),
                    ),
            )
            .into_any_element()
    }
}
