use gpui::prelude::FluentBuilder;
use gpui::*;
use gpui_component::scroll::ScrollableElement;
use gpui_component::tab::{Tab, TabBar};
use gpui_component::{ActiveTheme, Sizable, StyledExt, h_flex, v_flex};
use prep_core::runner_dsa::{DsaCaseResult, DsaRunReport};

use super::DsaPaneView;

pub(super) fn render_results_panel(
    active_case: usize,
    report: Option<&DsaRunReport>,
    cx: &mut Context<DsaPaneView>,
) -> impl IntoElement {
    let cases = report.map(|r| r.cases.as_slice()).unwrap_or(&[]);
    let selected_case = cases.get(active_case).or_else(|| cases.first());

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
                .child(if cases.is_empty() {
                    div()
                        .py_1p5()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child("Test Results")
                        .into_any_element()
                } else {
                    TabBar::new("dsa-case-tabs")
                        .underline()
                        .small()
                        .selected_index(active_case.min(cases.len().saturating_sub(1)))
                        .on_click(cx.listener(|this, ix: &usize, _, cx| {
                            this.set_active_case(*ix, cx);
                        }))
                        .children(cases.iter().enumerate().map(|(ix, c)| {
                            let mark = if c.passed { "✓" } else { "✗" };
                            Tab::new().label(format!("{mark} Case {}", ix + 1))
                        }))
                        .into_any_element()
                })
                .when_some(report, |bar, rep| bar.child(render_status_badge(rep, cx))),
        )
        .child(
            div()
                .id("dsa-results-body")
                .flex_1()
                .min_h_0()
                .overflow_y_scrollbar()
                .p_3()
                .child(render_case_body(report, selected_case, cx)),
        )
}

fn render_status_badge(rep: &DsaRunReport, cx: &App) -> impl IntoElement + use<> {
    let (label, color) = if rep.compile_error.is_some() {
        ("Compile / Load Error".to_string(), cx.theme().danger)
    } else if rep.all_passed {
        (
            format!("Passed {}/{}", rep.passed_count, rep.total_count),
            cx.theme().success,
        )
    } else {
        (
            format!("Failed {}/{}", rep.passed_count, rep.total_count),
            cx.theme().warning,
        )
    };

    h_flex()
        .gap_2()
        .child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(rep.backend_label.clone()),
        )
        .child(
            div()
                .text_xs()
                .font_family(cx.theme().mono_font_family.clone())
                .text_color(cx.theme().muted_foreground)
                .child(format!("{}ms", rep.total_elapsed_ms)),
        )
        .child(
            div()
                .px_2()
                .py_0p5()
                .rounded(px(4.))
                .bg(color.opacity(0.15))
                .text_xs()
                .font_semibold()
                .text_color(color)
                .child(label),
        )
}

fn render_case_body(
    report: Option<&DsaRunReport>,
    case: Option<&DsaCaseResult>,
    cx: &App,
) -> AnyElement {
    let Some(rep) = report else {
        return div()
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child("Run tests (Cmd+Enter / Ctrl+Enter) or save in your external editor.")
            .into_any_element();
    };

    if let Some(err) = &rep.compile_error {
        return div()
            .p_3()
            .rounded(cx.theme().radius)
            .bg(cx.theme().danger.opacity(0.12))
            .border_1()
            .border_color(cx.theme().danger)
            .font_family(cx.theme().mono_font_family.clone())
            .text_xs()
            .text_color(cx.theme().danger)
            .child(err.clone())
            .into_any_element();
    }

    let Some(c) = case else {
        return div()
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child("No test cases executed.")
            .into_any_element();
    };

    v_flex()
        .gap_2p5()
        .child(
            h_flex()
                .justify_between()
                .child(
                    div()
                        .text_xs()
                        .font_semibold()
                        .text_color(cx.theme().foreground)
                        .child(c.name.clone()),
                )
                .child(
                    div()
                        .text_xs()
                        .font_family(cx.theme().mono_font_family.clone())
                        .text_color(cx.theme().muted_foreground)
                        .child(format!("{}ms", c.elapsed_ms)),
                ),
        )
        .when_some(c.error.as_ref(), |col, err| {
            col.child(render_kv_block("Runtime Error", err, cx.theme().danger, cx))
        })
        .child(render_kv_block(
            "Input",
            &c.input_json,
            cx.theme().foreground,
            cx,
        ))
        .child(render_kv_block(
            "Expected",
            &c.expected_json,
            cx.theme().success,
            cx,
        ))
        .when_some(c.actual_json.as_ref(), |col, actual| {
            let color = if c.passed {
                cx.theme().success
            } else {
                cx.theme().warning
            };
            col.child(render_kv_block("Actual", actual, color, cx))
        })
        .when(!c.stdout.is_empty(), |col| {
            col.child(render_kv_block(
                "Stdout",
                &c.stdout,
                cx.theme().muted_foreground,
                cx,
            ))
        })
        .into_any_element()
}

fn render_kv_block(label: &str, value: &str, accent: Hsla, cx: &App) -> impl IntoElement + use<> {
    v_flex()
        .gap_1()
        .child(
            div()
                .text_xs()
                .font_semibold()
                .text_color(cx.theme().muted_foreground)
                .child(label.to_string()),
        )
        .child(
            div()
                .p_2()
                .rounded(cx.theme().radius)
                .bg(cx.theme().secondary)
                .border_1()
                .border_color(cx.theme().border)
                .font_family(cx.theme().mono_font_family.clone())
                .text_xs()
                .text_color(accent)
                .child(value.to_string()),
        )
}
