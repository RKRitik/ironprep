use crate::state::AppState;
use gpui::prelude::FluentBuilder;
use gpui::*;
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::scroll::ScrollableElement;
use gpui_component::{Sizable, StyledExt};
use prep_core::model::{Category, Difficulty, ProblemBundle};

pub struct SidebarView {
    app_state: Entity<AppState>,
    search_input: Entity<InputState>,
    _subscriptions: Vec<Subscription>,
}

impl SidebarView {
    pub fn new(
        app_state: Entity<AppState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let search_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Search problems..."));
        let sub = cx.subscribe(&search_input, |this, input, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                let query = input.read(cx).value().to_string();
                this.app_state.update(cx, |state, cx| {
                    state.set_search_query(query);
                    cx.notify();
                });
            }
        });

        Self {
            app_state,
            search_input,
            _subscriptions: vec![sub],
        }
    }

    fn render_category_row(
        &self,
        label: &str,
        target: Option<Category>,
        active: Option<Category>,
        _cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let is_selected = target == active;
        let state_handle = self.app_state.clone();
        let id = SharedString::from(format!("cat-{label}"));
        let btn = Button::new(id)
            .label(label.to_string())
            .xsmall()
            .on_click(move |_, _, cx| {
                state_handle.update(cx, |state, cx| {
                    state.set_category_filter(target);
                    cx.notify();
                });
            });

        if is_selected {
            btn.primary()
        } else {
            btn.ghost()
        }
    }

    fn render_difficulty_row(
        &self,
        label: &str,
        target: Option<Difficulty>,
        active: Option<Difficulty>,
        _cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let is_selected = target == active;
        let state_handle = self.app_state.clone();
        let id = SharedString::from(format!("diff-{label}"));
        let btn = Button::new(id)
            .label(label.to_string())
            .xsmall()
            .on_click(move |_, _, cx| {
                state_handle.update(cx, |state, cx| {
                    state.set_difficulty_filter(target);
                    cx.notify();
                });
            });

        if is_selected {
            btn.primary()
        } else {
            btn.ghost()
        }
    }
}

impl Render for SidebarView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.app_state.read(cx);
        let theme = state.theme();
        let active_cat = state.filter.category;
        let active_diff = state.filter.difficulty;
        let selected_id = state.selected_problem_id.clone();
        let filtered: Vec<ProblemBundle> = state.filtered_problems().into_iter().cloned().collect();
        let solved_map = state.progress.solved.clone();
        let issues_count = state.issues.len();

        let groups = [
            (Category::Dsa, "DSA"),
            (Category::Sql, "SQL & Indexes"),
            (Category::SystemDesign, "System Design"),
        ];

        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(theme.surface_low)
            .border_r_1()
            .border_color(theme.border)
            .p_3()
            .gap_3()
            .when(issues_count > 0, |this| {
                this.child(
                    div()
                        .px_2()
                        .py_1()
                        .rounded(px(6.))
                        .bg(theme.error_container)
                        .text_xs()
                        .text_color(theme.error)
                        .child(format!("{issues_count} config issue(s)")),
                )
            })
            .child(Input::new(&self.search_input).cleanable(true).small())
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_1()
                    .child(self.render_category_row("All", None, active_cat, cx))
                    .child(self.render_category_row("DSA", Some(Category::Dsa), active_cat, cx))
                    .child(self.render_category_row("SQL", Some(Category::Sql), active_cat, cx))
                    .child(self.render_category_row(
                        "SysDesign",
                        Some(Category::SystemDesign),
                        active_cat,
                        cx,
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_1()
                    .child(self.render_difficulty_row("Any", None, active_diff, cx))
                    .child(self.render_difficulty_row(
                        "Easy",
                        Some(Difficulty::Easy),
                        active_diff,
                        cx,
                    ))
                    .child(self.render_difficulty_row(
                        "Medium",
                        Some(Difficulty::Medium),
                        active_diff,
                        cx,
                    ))
                    .child(self.render_difficulty_row(
                        "Hard",
                        Some(Difficulty::Hard),
                        active_diff,
                        cx,
                    )),
            )
            .child(
                div()
                    .id("sidebar-problem-list")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .gap_3()
                    .overflow_y_scrollbar()
                    .children(groups.into_iter().filter_map(|(cat, heading)| {
                        let items: Vec<_> =
                            filtered.iter().filter(|p| p.meta.category == cat).collect();
                        if items.is_empty() {
                            return None;
                        }
                        Some(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_semibold()
                                        .text_color(theme.on_surface_variant)
                                        .px_1()
                                        .child(heading),
                                )
                                .children(items.into_iter().map(|bundle| {
                                    let id = bundle.meta.id.clone();
                                    let is_selected = selected_id.as_deref() == Some(&id);
                                    let is_solved = solved_map.get(&id).copied().unwrap_or(false);
                                    let diff_label = match bundle.meta.difficulty {
                                        Difficulty::Easy => "Easy",
                                        Difficulty::Medium => "Med",
                                        Difficulty::Hard => "Hard",
                                    };
                                    let diff_color = match bundle.meta.difficulty {
                                        Difficulty::Easy => theme.success,
                                        Difficulty::Medium => theme.warning,
                                        Difficulty::Hard => theme.error,
                                    };
                                    let state_handle = self.app_state.clone();
                                    let click_id = id.clone();

                                    div()
                                        .id(SharedString::from(format!("prob-{id}")))
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .px_2()
                                        .py_1p5()
                                        .rounded(px(6.))
                                        .cursor_pointer()
                                        .when(is_selected, |el| {
                                            el.bg(theme.surface_high)
                                                .border_1()
                                                .border_color(theme.primary)
                                        })
                                        .hover(|el| el.bg(theme.surface))
                                        .on_click(move |_, _, cx| {
                                            state_handle.update(cx, |state, cx| {
                                                state.select_problem(&click_id);
                                                cx.notify();
                                            });
                                        })
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_2()
                                                .overflow_hidden()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(if is_solved {
                                                            theme.success
                                                        } else {
                                                            theme.on_surface_variant
                                                        })
                                                        .child(if is_solved { "✓" } else { "○" }),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(theme.on_surface)
                                                        .truncate()
                                                        .child(bundle.meta.title.clone()),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(diff_color)
                                                .child(diff_label),
                                        )
                                })),
                        )
                    })),
            )
    }
}
