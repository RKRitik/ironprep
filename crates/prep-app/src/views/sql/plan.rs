use gpui::*;
use gpui_component::scroll::ScrollableElement;
use gpui_component::{ActiveTheme, StyledExt, h_flex, v_flex};
use prep_core::runner_sql::{PlanAssertionKind, QueryPlanNode, SqlRunReport};
use std::collections::{HashMap, HashSet};

use super::results::status_chip;

pub(super) fn render_plan_tab(report: Option<&SqlRunReport>, cx: &App) -> impl IntoElement {
    let Some(rep) = report else {
        return h_flex()
            .size_full()
            .justify_center()
            .p_4()
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child("Run query to inspect SQLite's EXPLAIN QUERY PLAN tree and index assertions.")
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

    let depths = compute_plan_depths(&rep.plan_nodes);

    v_flex()
        .id("sql-plan-scroll")
        .size_full()
        .p_3()
        .gap_3()
        .overflow_y_scrollbar()
        .child(
            h_flex()
                .flex_wrap()
                .gap_2()
                .child(status_chip(
                    &format!(
                        "Query time: {:.2} ms{}",
                        rep.execution_us as f64 / 1000.0,
                        rep.max_execution_ms
                            .map(|m| format!(" (limit {m} ms)"))
                            .unwrap_or_default()
                    ),
                    rep.timing_passed,
                    cx,
                ))
                .children(rep.plan_assertions.iter().map(|assertion| {
                    let prefix = match assertion.kind {
                        PlanAssertionKind::RequireSubstring => "Require",
                        PlanAssertionKind::ForbidSubstring => "Forbid",
                    };
                    status_chip(
                        &format!("{prefix}: {}", assertion.pattern),
                        assertion.passed,
                        cx,
                    )
                })),
        )
        .child(
            v_flex()
                .p_3()
                .gap_1p5()
                .rounded(cx.theme().radius)
                .bg(cx.theme().secondary)
                .border_1()
                .border_color(cx.theme().border)
                .child(
                    div()
                        .text_xs()
                        .font_semibold()
                        .text_color(cx.theme().muted_foreground)
                        .child("EXPLAIN QUERY PLAN"),
                )
                .children(rep.plan_nodes.iter().enumerate().map(|(ix, node)| {
                    let depth = depths.get(ix).copied().unwrap_or(0);
                    let indent = px((depth as f32) * 16.0);
                    let is_scan = node.detail.contains("SCAN ");
                    let is_covering = node.detail.contains("USING COVERING INDEX");

                    h_flex()
                        .pl(indent)
                        .gap_2()
                        .text_xs()
                        .font_family(cx.theme().mono_font_family.clone())
                        .child(
                            div()
                                .text_color(cx.theme().muted_foreground)
                                .child(if depth == 0 { "├─" } else { "└─" }),
                        )
                        .child(
                            div()
                                .text_color(if is_covering {
                                    cx.theme().success
                                } else if is_scan {
                                    cx.theme().warning
                                } else {
                                    cx.theme().foreground
                                })
                                .child(node.detail.clone()),
                        )
                })),
        )
        .into_any_element()
}

fn compute_plan_depths(nodes: &[QueryPlanNode]) -> Vec<usize> {
    let mut id_to_parent: HashMap<i64, i64> = HashMap::with_capacity(nodes.len());
    for node in nodes {
        id_to_parent.insert(node.id, node.parent);
    }

    nodes
        .iter()
        .map(|node| {
            let mut depth = 0usize;
            let mut cur = node.parent;
            let mut seen = HashSet::new();
            while cur != 0 && seen.insert(cur) {
                depth += 1;
                match id_to_parent.get(&cur) {
                    Some(&next) => cur = next,
                    None => break,
                }
            }
            depth
        })
        .collect()
}
