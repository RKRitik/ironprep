use gpui::prelude::FluentBuilder;
use gpui::*;
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::scroll::ScrollableElement;
use gpui_component::{ActiveTheme, Sizable, StyledExt, h_flex, v_flex};
use prep_core::runner_sql::TableSchema;

use super::SqlPaneView;

pub(super) fn render_schema_inspector(
    schemas: &[TableSchema],
    schema_open: bool,
    schema_error: Option<&str>,
    status_note: Option<&str>,
    cx: &mut Context<SqlPaneView>,
) -> impl IntoElement {
    let table_count = schemas.len();
    let chevron = if schema_open { "▾" } else { "▸" };

    v_flex()
        .border_b_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().background)
        .child(
            h_flex()
                .justify_between()
                .px_3()
                .py_1p5()
                .child(
                    Button::new("sql-schema-toggle")
                        .label(format!("{chevron} Database Schema ({table_count} tables)"))
                        .ghost()
                        .xsmall()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.toggle_schema(cx);
                        })),
                )
                .when_some(status_note.map(str::to_string), |this, note| {
                    this.child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .truncate()
                            .child(note),
                    )
                }),
        )
        .when(schema_open, |this| {
            this.child(
                div()
                    .id("sql-schema-cards")
                    .px_3()
                    .pb_2p5()
                    .max_h(px(150.))
                    .overflow_y_scrollbar()
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .when_some(schema_error.map(str::to_string), |el, err| {
                                el.child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().danger)
                                        .child(format!("Schema inspection error: {err}")),
                                )
                            })
                            .children(schemas.iter().map(|table| render_table_card(table, cx))),
                    ),
            )
        })
}

fn render_table_card(table: &TableSchema, cx: &App) -> impl IntoElement + use<> {
    v_flex()
        .min_w(px(210.))
        .p_2()
        .gap_1()
        .rounded(cx.theme().radius)
        .bg(cx.theme().secondary)
        .border_1()
        .border_color(cx.theme().border)
        .child(
            div()
                .text_xs()
                .font_semibold()
                .font_family(cx.theme().mono_font_family.clone())
                .text_color(cx.theme().foreground)
                .child(table.name.clone()),
        )
        .children(table.columns.iter().map(|col| {
            h_flex()
                .justify_between()
                .gap_3()
                .text_xs()
                .font_family(cx.theme().mono_font_family.clone())
                .child(
                    h_flex()
                        .gap_1()
                        .child(
                            div()
                                .text_color(cx.theme().foreground)
                                .child(col.name.clone()),
                        )
                        .when(col.primary_key, |row| {
                            row.child(
                                div()
                                    .px_1()
                                    .rounded(px(3.))
                                    .bg(cx.theme().primary.opacity(0.18))
                                    .text_color(cx.theme().primary)
                                    .child("PK"),
                            )
                        }),
                )
                .child(
                    div()
                        .text_color(cx.theme().muted_foreground)
                        .child(col.col_type.clone()),
                )
        }))
}
