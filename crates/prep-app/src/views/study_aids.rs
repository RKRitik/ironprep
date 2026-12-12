use crate::state::AppState;
use gpui::prelude::FluentBuilder;
use gpui::*;
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::{ActiveTheme, Sizable, StyledExt, h_flex, v_flex};
use prep_core::spaced_repetition::{
    SolvedRecord, fibonacci_interval_days, format_epoch_date, is_due_for_review,
    next_review_epoch_secs, now_epoch_secs,
};
use prep_core::study_aids::StudyAidState;

/// Reusable GPUI view for Hints, Solution Pseudocode, and Fibonacci Spaced-Repetition
/// refresher status. Can be embedded in any section (`PromptPaneView`, `DsaPaneView`,
/// `SqlPaneView`, or System Design views).
pub struct StudyAidView {
    app_state: Entity<AppState>,
    aids: StudyAidState,
}

impl StudyAidView {
    pub fn new(app_state: Entity<AppState>) -> Self {
        Self {
            app_state,
            aids: StudyAidState::default(),
        }
    }
}

pub fn render_refresher_banner(
    problem_id: &str,
    rec: &SolvedRecord,
    app_state: &Entity<AppState>,
    cx: &App,
) -> impl IntoElement {
    let now = now_epoch_secs();
    let solved_date = format_epoch_date(rec.solved_at_epoch_secs);
    let next_ts = next_review_epoch_secs(rec);
    let next_date = format_epoch_date(next_ts);
    let interval_days = fibonacci_interval_days(rec.review_count);
    let due = is_due_for_review(rec, now);
    let state_handle = app_state.clone();
    let review_id = problem_id.to_string();

    h_flex()
        .justify_between()
        .p_2p5()
        .rounded(cx.theme().radius)
        .bg(if due {
            cx.theme().warning.opacity(0.12)
        } else {
            cx.theme().success.opacity(0.10)
        })
        .border_1()
        .border_color(if due {
            cx.theme().warning
        } else {
            cx.theme().border
        })
        .child(
            v_flex()
                .gap_0p5()
                .child(
                    div()
                        .text_xs()
                        .font_semibold()
                        .text_color(if due {
                            cx.theme().warning
                        } else {
                            cx.theme().success
                        })
                        .child(if due {
                            format!("Refresher Due ↻ (Fibonacci {interval_days}d interval)")
                        } else {
                            format!("Next Refresher: {next_date} (Fibonacci {interval_days}d)")
                        }),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(format!(
                            "Solved {solved_date} · Reviews: {}",
                            rec.review_count
                        )),
                ),
        )
        .when(due, |row| {
            row.child(
                Button::new("mark-reviewed-btn")
                    .label("Mark Reviewed ↻")
                    .primary()
                    .xsmall()
                    .on_click(move |_, _, cx| {
                        state_handle.update(cx, |s, cx| {
                            s.mark_reviewed(&review_id);
                            cx.notify();
                        });
                    }),
            )
        })
}

impl Render for StudyAidView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (problem_id, hints, pseudocode, solved_record) = {
            let state = self.app_state.read(cx);
            let Some(bundle) = state.selected_problem() else {
                return div().into_any_element();
            };
            (
                bundle.meta.id.clone(),
                bundle.meta.hints.clone(),
                bundle.pseudocode.clone(),
                state.solved_record(&bundle.meta.id).cloned(),
            )
        };

        let total_hints = hints.len();
        let revealed_count = self.aids.revealed_count(&problem_id, total_hints);
        let pseudocode_open = self.aids.is_pseudocode_visible(&problem_id);

        if solved_record.is_none() && total_hints == 0 && pseudocode.is_none() {
            return div().into_any_element();
        }

        v_flex()
            .gap_3()
            .when_some(solved_record.as_ref(), |col, rec| {
                col.child(render_refresher_banner(
                    &problem_id,
                    rec,
                    &self.app_state,
                    cx,
                ))
            })
            .when(total_hints > 0, |col| {
                let id_for_next = problem_id.clone();
                let id_for_hide = problem_id.clone();
                col.child(
                    v_flex()
                        .gap_2()
                        .p_3()
                        .rounded(cx.theme().radius)
                        .bg(cx.theme().secondary)
                        .border_1()
                        .border_color(cx.theme().border)
                        .child(
                            h_flex()
                                .justify_between()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_semibold()
                                        .text_color(cx.theme().foreground)
                                        .child(format!("Hints ({revealed_count}/{total_hints})")),
                                )
                                .child(
                                    h_flex()
                                        .gap_1()
                                        .when(revealed_count > 0, |row| {
                                            row.child(
                                                Button::new("hide-hints-btn")
                                                    .label("Hide")
                                                    .ghost()
                                                    .xsmall()
                                                    .on_click(cx.listener(
                                                        move |view, _, _, cx| {
                                                            view.aids.hide_hints(&id_for_hide);
                                                            cx.notify();
                                                        },
                                                    )),
                                            )
                                        })
                                        .when(revealed_count < total_hints, |row| {
                                            row.child(
                                                Button::new("reveal-hint-btn")
                                                    .label(format!(
                                                        "Reveal Hint {}",
                                                        revealed_count + 1
                                                    ))
                                                    .outline()
                                                    .xsmall()
                                                    .on_click(cx.listener(
                                                        move |view, _, _, cx| {
                                                            view.aids.reveal_next_hint(
                                                                &id_for_next,
                                                                total_hints,
                                                            );
                                                            cx.notify();
                                                        },
                                                    )),
                                            )
                                        }),
                                ),
                        )
                        .children(hints.iter().take(revealed_count).enumerate().map(
                            |(ix, hint)| {
                                div()
                                    .p_2()
                                    .rounded(px(4.))
                                    .bg(cx.theme().background)
                                    .border_1()
                                    .border_color(cx.theme().border)
                                    .text_xs()
                                    .text_color(cx.theme().foreground)
                                    .child(format!("{}. {hint}", ix + 1))
                            },
                        )),
                )
            })
            .when_some(pseudocode, |col, code| {
                let id_for_toggle = problem_id.clone();
                let code_text = code.trim().to_string();
                col.child(
                    v_flex()
                        .gap_2()
                        .p_3()
                        .rounded(cx.theme().radius)
                        .bg(cx.theme().secondary)
                        .border_1()
                        .border_color(cx.theme().border)
                        .child(
                            h_flex()
                                .justify_between()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_semibold()
                                        .text_color(cx.theme().foreground)
                                        .child("Solution Pseudocode"),
                                )
                                .child(
                                    Button::new("toggle-pseudocode-btn")
                                        .label(if pseudocode_open {
                                            "Hide Pseudocode"
                                        } else {
                                            "Show Pseudocode"
                                        })
                                        .outline()
                                        .xsmall()
                                        .on_click(cx.listener(move |view, _, _, cx| {
                                            view.aids.toggle_pseudocode(&id_for_toggle);
                                            cx.notify();
                                        })),
                                ),
                        )
                        .when(pseudocode_open, |inner| {
                            inner.child(
                                div()
                                    .p_2p5()
                                    .rounded(px(4.))
                                    .bg(cx.theme().background)
                                    .border_1()
                                    .border_color(cx.theme().border)
                                    .font_family(cx.theme().mono_font_family.clone())
                                    .text_xs()
                                    .text_color(cx.theme().foreground)
                                    .child(code_text),
                            )
                        }),
                )
            })
            .into_any_element()
    }
}
