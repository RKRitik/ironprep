use gpui::prelude::FluentBuilder;
use gpui::*;
use gpui_component::table::{Column, TableDelegate, TableState};
use gpui_component::{ActiveTheme, h_flex};
use prep_core::runner_sql::{SqlCell, SqlRunReport};

pub fn apply_report_to_table(
    output_table: &Entity<TableState<SqlResultTableDelegate>>,
    report: Option<&SqlRunReport>,
    cx: &mut App,
) {
    output_table.update(cx, |table, cx| {
        match report {
            Some(rep) if rep.error.is_none() => {
                if rep.user_rows.is_empty() && rep.user_columns.is_empty() {
                    *table.delegate_mut() =
                        SqlResultTableDelegate::empty("Query returned 0 columns.");
                } else {
                    let delegate = table.delegate_mut();
                    delegate.set_data(&rep.user_columns, &rep.user_rows);
                    if rep.user_rows.is_empty() {
                        delegate.empty_message =
                            SharedString::from("Query succeeded and returned 0 rows.");
                    }
                }
            }
            Some(rep) => {
                let msg = rep
                    .error
                    .clone()
                    .unwrap_or_else(|| "Query failed.".to_string());
                *table.delegate_mut() = SqlResultTableDelegate::empty(msg);
            }
            None => {
                *table.delegate_mut() =
                    SqlResultTableDelegate::empty("Run query to inspect output rows.");
            }
        }
        table.refresh(cx);
    });
}

pub struct SqlResultTableDelegate {
    columns: Vec<Column>,
    rows: Vec<Vec<SqlCell>>,
    pub empty_message: SharedString,
}

impl SqlResultTableDelegate {
    pub fn empty(message: impl Into<SharedString>) -> Self {
        Self {
            columns: Vec::new(),
            rows: Vec::new(),
            empty_message: message.into(),
        }
    }

    pub fn set_data(&mut self, col_names: &[String], rows: &[Vec<SqlCell>]) {
        self.columns = col_names
            .iter()
            .enumerate()
            .map(|(ix, name)| {
                let align = rows
                    .first()
                    .and_then(|r| r.get(ix))
                    .map(|c| match c {
                        SqlCell::Integer(_) | SqlCell::Real(_) => TextAlign::Right,
                        _ => TextAlign::Left,
                    })
                    .unwrap_or(TextAlign::Left);
                let mut col = Column::new(format!("col-{ix}"), name.clone())
                    .width(px(140.))
                    .min_width(px(72.))
                    .resizable(true)
                    .movable(false);
                col.align = align;
                col
            })
            .collect();
        self.rows = rows.to_vec();
    }
}

impl TableDelegate for SqlResultTableDelegate {
    fn columns_count(&self, _cx: &App) -> usize {
        self.columns.len()
    }

    fn rows_count(&self, _cx: &App) -> usize {
        self.rows.len()
    }

    fn column(&self, col_ix: usize, _cx: &App) -> Column {
        self.columns[col_ix].clone()
    }

    fn render_td(
        &mut self,
        row_ix: usize,
        col_ix: usize,
        _window: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let cell = self.rows.get(row_ix).and_then(|r| r.get(col_ix));
        let (text, is_null, is_num) = match cell {
            Some(SqlCell::Null) => ("NULL".to_string(), true, false),
            Some(c @ (SqlCell::Integer(_) | SqlCell::Real(_))) => (c.display_string(), false, true),
            Some(c) => (c.display_string(), false, false),
            None => (String::new(), false, false),
        };

        h_flex()
            .size_full()
            .when(is_num, |this| this.justify_end())
            .child(
                div()
                    .text_xs()
                    .font_family(cx.theme().mono_font_family.clone())
                    .text_color(if is_null {
                        cx.theme().muted_foreground
                    } else {
                        cx.theme().foreground
                    })
                    .truncate()
                    .child(text),
            )
    }

    fn cell_label(&self, row_ix: usize, col_ix: usize, _cx: &App) -> Option<SharedString> {
        self.rows
            .get(row_ix)
            .and_then(|r| r.get(col_ix))
            .map(|c| SharedString::from(c.display_string()))
    }

    fn render_empty(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        h_flex()
            .size_full()
            .justify_center()
            .p_4()
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child(self.empty_message.clone())
    }
}
