use gpui::prelude::FluentBuilder;
use gpui::*;
use gpui_component::scroll::ScrollableElement;
use gpui_component::tab::{Tab, TabBar};
use gpui_component::table::{DataTable, TableState};
use gpui_component::{ActiveTheme, Sizable, StyledExt, h_flex, v_flex};
use prep_core::runner_sql::{SqlCell, SqlRunReport};

use super::SqlPaneView;
use super::plan::render_plan_tab;
use super::table::SqlResultTableDelegate;

pub(super) fn render_results_panel(
    active_tab: usize,
    report: Option<&SqlRunReport>,
    output_table: &Entity<TableState<SqlResultTableDelegate>>,
    cx: &mut Context<SqlPaneView>,
) -> impl IntoElement {
    v_flex()
        .size_full()
        .min_h_0()
        .bg(cx.theme().background)
        .child(
            h_flex()
                .justify_between()
                .px_3()
                .border_t_1()
                .border_b_1()
                .border_color(cx.theme().border)
                .bg(cx.theme().title_bar)
                .child(
                    TabBar::new("sql-results-tabs")
                        .underline()
                        .small()
                        .selected_index(active_tab)
                        .on_click(cx.listener(|this, ix: &usize, _, cx| {
                            this.set_active_tab(*ix, cx);
                        }))
                        .child(Tab::new().label("Your Output"))
                        .child(Tab::new().label("Expected Diff"))
                        .child(Tab::new().label("Query Plan")),
                )
                .when_some(report, |bar, rep| bar.child(render_status_badge(rep, cx))),
        )
        .child(div().flex_1().min_h_0().child(match active_tab {
            0 => render_output_tab(report, output_table, cx).into_any_element(),
            1 => render_diff_tab(report, cx).into_any_element(),
            _ => render_plan_tab(report, cx).into_any_element(),
        }))
}

fn render_status_badge(rep: &SqlRunReport, cx: &App) -> impl IntoElement + use<> {
    let (badge_label, badge_color) = if rep.error.is_some() {
        ("Error", cx.theme().danger)
    } else if rep.passed {
        ("Passed", cx.theme().success)
    } else {
        ("Mismatch", cx.theme().warning)
    };
    let time_ms = rep.execution_us as f64 / 1000.0;
    let timing_label = match rep.max_execution_ms {
        Some(limit) => format!("{time_ms:.2} ms / {limit} ms"),
        None => format!("{time_ms:.2} ms"),
    };

    h_flex()
        .gap_2()
        .child(
            div()
                .text_xs()
                .font_family(cx.theme().mono_font_family.clone())
                .text_color(if rep.timing_passed {
                    cx.theme().muted_foreground
                } else {
                    cx.theme().danger
                })
                .child(timing_label),
        )
        .child(
            div()
                .px_2()
                .py_0p5()
                .rounded(px(4.))
                .bg(badge_color.opacity(0.16))
                .text_xs()
                .font_semibold()
                .text_color(badge_color)
                .child(badge_label),
        )
}

fn render_output_tab(
    report: Option<&SqlRunReport>,
    output_table: &Entity<TableState<SqlResultTableDelegate>>,
    cx: &App,
) -> impl IntoElement {
    if let Some(rep) = report
        && let Some(err) = &rep.error
    {
        return v_flex()
            .size_full()
            .p_4()
            .gap_2()
            .child(
                div()
                    .text_xs()
                    .font_semibold()
                    .text_color(cx.theme().danger)
                    .child("SQL Execution Error"),
            )
            .child(
                div()
                    .p_3()
                    .rounded(cx.theme().radius)
                    .bg(cx.theme().danger.opacity(0.10))
                    .border_1()
                    .border_color(cx.theme().danger.opacity(0.35))
                    .text_xs()
                    .font_family(cx.theme().mono_font_family.clone())
                    .text_color(cx.theme().foreground)
                    .child(err.clone()),
            )
            .into_any_element();
    }

    div()
        .size_full()
        .p_2()
        .child(
            DataTable::new(output_table)
                .stripe(true)
                .bordered(true)
                .small(),
        )
        .into_any_element()
}

fn render_diff_tab(report: Option<&SqlRunReport>, cx: &App) -> impl IntoElement {
    let Some(rep) = report else {
        return h_flex()
            .size_full()
            .justify_center()
            .p_4()
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child("Run query to compare your result set against the reference solution.")
            .into_any_element();
    };

    if let Some(err) = &rep.error {
        return div()
            .p_4()
            .text_xs()
            .text_color(cx.theme().danger)
            .child(err.clone())
            .into_any_element();
    }

    let missing_count = rep.diff.missing_rows.len();
    let extra_count = rep.diff.extra_rows.len();
    let exact_match = missing_count == 0
        && extra_count == 0
        && rep.diff.columns_match
        && rep.diff.row_order_matches;

    v_flex()
        .id("sql-diff-scroll")
        .size_full()
        .p_3()
        .gap_3()
        .overflow_y_scrollbar()
        .child(
            h_flex()
                .flex_wrap()
                .gap_2()
                .child(status_chip(
                    if rep.diff.columns_match {
                        "Columns match"
                    } else {
                        "Column mismatch"
                    },
                    rep.diff.columns_match,
                    cx,
                ))
                .child(status_chip(
                    if rep.diff.row_order_matches {
                        "Row order OK"
                    } else {
                        "Row order mismatch"
                    },
                    rep.diff.row_order_matches,
                    cx,
                ))
                .child(
                    div()
                        .px_2()
                        .py_0p5()
                        .rounded(px(4.))
                        .bg(cx.theme().secondary)
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(format!(
                            "Matched: {} · Missing: {} · Extra: {}",
                            rep.diff.matched_row_count, missing_count, extra_count
                        )),
                ),
        )
        .when(!rep.diff.columns_match, |this| {
            this.child(
                v_flex()
                    .p_2()
                    .gap_1()
                    .rounded(cx.theme().radius)
                    .bg(cx.theme().secondary)
                    .border_1()
                    .border_color(cx.theme().border)
                    .text_xs()
                    .font_family(cx.theme().mono_font_family.clone())
                    .child(format!("Expected columns: {:?}", rep.expected_columns))
                    .child(format!("Your columns:     {:?}", rep.user_columns)),
            )
        })
        .when(exact_match, |this| {
            this.child(
                div()
                    .p_3()
                    .rounded(cx.theme().radius)
                    .bg(cx.theme().success.opacity(0.10))
                    .border_1()
                    .border_color(cx.theme().success.opacity(0.3))
                    .text_xs()
                    .text_color(cx.theme().success)
                    .child("Exact result-set match with reference solution."),
            )
        })
        .when(!rep.diff.missing_rows.is_empty(), |this| {
            this.child(render_diff_section(
                "Missing Expected Rows",
                "−",
                &rep.expected_columns,
                &rep.diff.missing_rows,
                cx.theme().danger,
                cx,
            ))
        })
        .when(!rep.diff.extra_rows.is_empty(), |this| {
            this.child(render_diff_section(
                "Unexpected Extra Rows",
                "+",
                &rep.user_columns,
                &rep.diff.extra_rows,
                cx.theme().warning,
                cx,
            ))
        })
        .into_any_element()
}

pub(super) fn status_chip(label: &str, ok: bool, cx: &App) -> impl IntoElement + use<> {
    let color = if ok {
        cx.theme().success
    } else {
        cx.theme().danger
    };
    let glyph = if ok { "✓" } else { "✗" };

    div()
        .px_2()
        .py_0p5()
        .rounded(px(4.))
        .bg(color.opacity(0.14))
        .border_1()
        .border_color(color.opacity(0.3))
        .text_xs()
        .text_color(color)
        .child(format!("{glyph} {label}"))
}

fn render_diff_section(
    title: &str,
    prefix: &str,
    columns: &[String],
    rows: &[Vec<SqlCell>],
    accent: Hsla,
    cx: &App,
) -> impl IntoElement {
    v_flex()
        .gap_1p5()
        .rounded(cx.theme().radius)
        .border_1()
        .border_color(accent.opacity(0.35))
        .bg(accent.opacity(0.06))
        .p_2p5()
        .child(
            div()
                .text_xs()
                .font_semibold()
                .text_color(accent)
                .child(format!("{title} ({})", rows.len())),
        )
        .when(!columns.is_empty(), |this| {
            this.child(
                div()
                    .text_xs()
                    .font_family(cx.theme().mono_font_family.clone())
                    .text_color(cx.theme().muted_foreground)
                    .child(format!("  {}", columns.join(" | "))),
            )
        })
        .children(rows.iter().take(50).map(|row| {
            let formatted: Vec<String> = row.iter().map(SqlCell::display_string).collect();
            div()
                .text_xs()
                .font_family(cx.theme().mono_font_family.clone())
                .text_color(cx.theme().foreground)
                .child(format!("{prefix} {}", formatted.join(" | ")))
        }))
        .when(rows.len() > 50, |this| {
            this.child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(format!("… and {} more row(s)", rows.len() - 50)),
            )
        })
}
