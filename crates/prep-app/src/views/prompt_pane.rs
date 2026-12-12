use crate::state::AppState;
use crate::views::scratchpad::ScratchpadView;
use crate::views::study_aids::StudyAidView;
use gpui::prelude::FluentBuilder;
use gpui::*;
use gpui_component::button::Button;
use gpui_component::link::Link;
use gpui_component::resizable::{resizable_panel, v_resizable};
use gpui_component::scroll::ScrollableElement;
use gpui_component::tag::Tag;
use gpui_component::text::TextView;
use gpui_component::{ActiveTheme, Sizable, StyledExt, v_flex};
use prep_core::model::{Difficulty, ProblemBundle};

pub struct PromptPaneView {
    app_state: Entity<AppState>,
    scratchpad: Entity<ScratchpadView>,
    study_aids: Entity<StudyAidView>,
}

impl PromptPaneView {
    pub fn new(app_state: Entity<AppState>, cx: &mut Context<Self>) -> Self {
        let scratchpad = cx.new(|cx| ScratchpadView::new(app_state.clone(), cx));
        let study_aids = cx.new(|_| StudyAidView::new(app_state.clone()));
        Self {
            app_state,
            scratchpad,
            study_aids,
        }
    }

    pub fn save_scratchpad(&self, cx: &App) {
        self.scratchpad.read(cx).save_now(cx);
    }

    fn render_prompt_body(&self, bundle: &ProblemBundle, is_solved: bool, cx: &App) -> AnyElement {
        let (diff_label, diff_fg) = match bundle.meta.difficulty {
            Difficulty::Easy => ("Easy", cx.theme().success),
            Difficulty::Medium => ("Medium", cx.theme().warning),
            Difficulty::Hard => ("Hard", cx.theme().danger),
        };

        let state_handle = self.app_state.clone();
        let toggle_id = bundle.meta.id.clone();

        div()
            .id("prompt-pane")
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .bg(cx.theme().background)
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
                                    .text_color(cx.theme().muted_foreground)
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
                                    .text_color(cx.theme().foreground)
                                    .child(bundle.meta.title.clone()),
                            ),
                    )
                    .child(
                        Button::new("toggle-solved-btn")
                            .label(if is_solved {
                                "Solved ✓"
                            } else {
                                "Mark Solved"
                            })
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
                            .bg(diff_fg.opacity(0.15))
                            .text_xs()
                            .text_color(diff_fg)
                            .child(diff_label),
                    )
                    .children(
                        bundle
                            .meta
                            .tags
                            .iter()
                            .map(|tag| Tag::secondary().outline().small().child(tag.clone())),
                    ),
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
                                .text_color(cx.theme().muted_foreground)
                                .child("Reading & References"),
                        )
                        .child(div().flex().flex_wrap().gap_3().children(
                            bundle.meta.links.iter().enumerate().map(|(ix, link)| {
                                Link::new(SharedString::from(format!("ref-link-{ix}")))
                                    .href(link.url.clone())
                                    .text_xs()
                                    .child(format!("↗ {}", link.title))
                            }),
                        )),
                )
            })
            .child(
                div().flex_1().text_color(cx.theme().foreground).child(
                    TextView::markdown(
                        SharedString::from(format!("prompt-md-{}", bundle.meta.id)),
                        bundle.prompt_md.clone(),
                    )
                    .selectable(true),
                ),
            )
            .child(self.study_aids.clone())
            .into_any_element()
    }
}

impl Render for PromptPaneView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.app_state.read(cx);
        let Some(bundle) = state.selected_problem().cloned() else {
            return div()
                .flex()
                .items_center()
                .justify_center()
                .size_full()
                .bg(cx.theme().background)
                .text_color(cx.theme().muted_foreground)
                .child("Select a problem from the sidebar.")
                .into_any_element();
        };

        let is_solved = state.is_solved(&bundle.meta.id);
        let split_sizes = state.layout.prompt_split_sizes;
        let state_for_split = self.app_state.clone();
        let prompt_body = self.render_prompt_body(&bundle, is_solved, cx);
        let collapsed = self.scratchpad.read(cx).is_collapsed();

        if collapsed {
            return v_flex()
                .size_full()
                .min_h_0()
                .bg(cx.theme().background)
                .border_r_1()
                .border_color(cx.theme().border)
                .child(div().flex_1().min_h_0().child(prompt_body))
                .child(div().flex_shrink_0().child(self.scratchpad.clone()))
                .into_any_element();
        }

        v_flex()
            .size_full()
            .min_h_0()
            .bg(cx.theme().background)
            .border_r_1()
            .border_color(cx.theme().border)
            .child(
                v_resizable("prompt-scratchpad-split")
                    .on_resize(move |split_state, _, cx| {
                        let sz = split_state.read(cx).sizes();
                        if sz.len() == 2 {
                            let pair = [f32::from(sz[0]), f32::from(sz[1])];
                            state_for_split.update(cx, |s, _| s.set_prompt_split_sizes(pair));
                        }
                    })
                    .child(
                        resizable_panel()
                            .size(px(split_sizes[0]))
                            .size_range(px(140.)..px(1400.))
                            .child(prompt_body),
                    )
                    .child(
                        resizable_panel()
                            .size(px(split_sizes[1]))
                            .size_range(px(160.)..px(1400.))
                            .child(self.scratchpad.clone()),
                    ),
            )
            .into_any_element()
    }
}
