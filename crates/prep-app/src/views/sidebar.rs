use crate::state::AppState;
use gpui::prelude::FluentBuilder;
use gpui::*;
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::scroll::ScrollableElement;
use gpui_component::{ActiveTheme, Sizable, StyledExt};
use prep_core::model::{Category, Difficulty};

struct SidebarRow {
    id: String,
    title: String,
    category: Category,
    difficulty: Difficulty,
    solved: bool,
}

pub struct SidebarView {
    app_state: Entity<AppState>,
    search_input: Entity<InputState>,
    _subscriptions: Vec<Subscription>,
}

impl SidebarView {
    pub fn new(app_state: Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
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
        let (active_cat, active_diff, selected_id, issues_count, total_count, root_display, rows) = {
            let state = self.app_state.read(cx);
            let rows: Vec<SidebarRow> = state
                .filtered_problems()
                .into_iter()
                .map(|b| SidebarRow {
                    id: b.meta.id.clone(),
                    title: b.meta.title.clone(),
                    category: b.meta.category,
                    difficulty: b.meta.difficulty,
                    solved: state.is_solved(&b.meta.id),
                })
                .collect();
            (
                state.filter.category,
                state.filter.difficulty,
                state.selected_problem_id.clone(),
                state.issues.len(),
                state.problems.len(),
                state.root_dir.display().to_string(),
                rows,
            )
        };

        let groups = [
            (Category::Dsa, "DSA"),
            (Category::Sql, "SQL & Indexes"),
            (Category::SystemDesign, "System Design"),
        ];

        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(cx.theme().sidebar)
            .border_r_1()
            .border_color(cx.theme().border)
            .p_3()
            .gap_3()
            .when(issues_count > 0, |this| {
                this.child(
                    div()
                        .px_2()
                        .py_1()
                        .rounded(cx.theme().radius)
                        .bg(cx.theme().danger.opacity(0.15))
                        .text_xs()
                        .text_color(cx.theme().danger)
                        .child(format!("{issues_count} config issue(s)")),
                )
            })
            .child(Input::new(&self.search_input).cleanable(true).small())
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_1()
                    .child(self.render_category_row("All", None, active_cat))
                    .child(self.render_category_row("DSA", Some(Category::Dsa), active_cat))
                    .child(self.render_category_row("SQL", Some(Category::Sql), active_cat))
                    .child(self.render_category_row(
                        "SysDesign",
                        Some(Category::SystemDesign),
                        active_cat,
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_1()
                    .child(self.render_difficulty_row("Any", None, active_diff))
                    .child(self.render_difficulty_row("Easy", Some(Difficulty::Easy), active_diff))
                    .child(self.render_difficulty_row(
                        "Medium",
                        Some(Difficulty::Medium),
                        active_diff,
                    ))
                    .child(self.render_difficulty_row("Hard", Some(Difficulty::Hard), active_diff)),
            )
            .child(
                div()
                    .id("sidebar-problem-list")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .gap_3()
                    .overflow_y_scrollbar()
                    .when(rows.is_empty(), |this| {
                        let msg = if total_count == 0 {
                            format!("No problems found in {root_display}/problems")
                        } else {
                            "No problems match the current filter.".to_string()
                        };
                        this.child(
                            div()
                                .px_2()
                                .py_3()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(msg),
                        )
                    })
                    .children(groups.into_iter().filter_map(|(cat, heading)| {
                        let items: Vec<&SidebarRow> =
                            rows.iter().filter(|r| r.category == cat).collect();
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
                                        .text_color(cx.theme().muted_foreground)
                                        .px_1()
                                        .child(heading),
                                )
                                .children(items.into_iter().map(|row| {
                                    let is_selected = selected_id.as_deref() == Some(&row.id);
                                    let diff_label = match row.difficulty {
                                        Difficulty::Easy => "Easy",
                                        Difficulty::Medium => "Med",
                                        Difficulty::Hard => "Hard",
                                    };
                                    let diff_color = match row.difficulty {
                                        Difficulty::Easy => cx.theme().success,
                                        Difficulty::Medium => cx.theme().warning,
                                        Difficulty::Hard => cx.theme().danger,
                                    };
                                    let state_handle = self.app_state.clone();
                                    let click_id = row.id.clone();

                                    div()
                                        .id(SharedString::from(format!("prob-{}", row.id)))
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .px_2()
                                        .py_1p5()
                                        .rounded(cx.theme().radius)
                                        .border_1()
                                        .border_color(gpui::transparent_black())
                                        .cursor_pointer()
                                        .when(is_selected, |el| {
                                            el.bg(cx.theme().list_active)
                                                .border_color(cx.theme().list_active_border)
                                        })
                                        .hover(|el| el.bg(cx.theme().list_hover))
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
                                                        .text_color(if row.solved {
                                                            cx.theme().success
                                                        } else {
                                                            cx.theme().muted_foreground
                                                        })
                                                        .child(if row.solved {
                                                            "✓"
                                                        } else {
                                                            "○"
                                                        }),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(cx.theme().foreground)
                                                        .truncate()
                                                        .child(row.title.clone()),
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
