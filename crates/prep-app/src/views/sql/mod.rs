mod plan;
mod results;
mod schema;
mod table;
mod toolbar;

use crate::state::AppState;
use gpui::*;
use gpui_component::input::{Editor, EditorState, InputEvent};
use gpui_component::resizable::{resizable_panel, v_resizable};
use gpui_component::table::TableState;
use gpui_component::{ActiveTheme, v_flex};
use prep_core::model::{Category, ProblemBundle, ProblemContent};
use prep_core::runner_sql::{
    SqlRunReport, TableSchema, inspect_schema, run_sql_problem, starter_sql_for,
};
use prep_core::workspace::WorkspaceWatcher;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use results::render_results_panel;
use schema::render_schema_inspector;
use table::SqlResultTableDelegate;
use toolbar::render_toolbar;

pub struct SqlPaneView {
    app_state: Entity<AppState>,
    editor_state: Entity<EditorState>,
    output_table: Entity<TableState<SqlResultTableDelegate>>,
    loaded_problem_id: Option<String>,
    active_query_path: Option<PathBuf>,
    last_disk_content: String,
    schema_open: bool,
    schemas: Vec<TableSchema>,
    schema_error: Option<String>,
    active_tab: usize,
    is_running: bool,
    results_by_id: HashMap<String, SqlRunReport>,
    status_note: Option<String>,
    _subscriptions: Vec<Subscription>,
    _watcher: Option<WorkspaceWatcher>,
    _watcher_task: Option<Task<()>>,
}

impl SqlPaneView {
    pub fn new(app_state: Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let editor_state = cx.new(|cx| EditorState::new(window, cx).language("sql"));
        let output_table = cx.new(|cx| {
            TableState::new(
                SqlResultTableDelegate::empty("Run query to inspect output rows."),
                window,
                cx,
            )
            .row_selectable(true)
        });

        let sub = cx.subscribe_in(
            &editor_state,
            window,
            |this, _editor, event: &InputEvent, window, cx| {
                if let InputEvent::PressEnter {
                    secondary: true, ..
                } = event
                {
                    this.run_active_query(window, cx);
                }
            },
        );

        let watcher = app_state
            .read(cx)
            .workspace
            .as_ref()
            .and_then(|ws| WorkspaceWatcher::watch(ws.root()).ok());

        let watcher_task = watcher.as_ref().map(|_| {
            cx.spawn_in(window, async move |this, cx| {
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(250))
                        .await;
                    let stopped = this
                        .update_in(cx, |view, window, cx| {
                            view.poll_external_changes(window, cx);
                        })
                        .is_err();
                    if stopped {
                        break;
                    }
                }
            })
        });

        let mut view = Self {
            app_state,
            editor_state,
            output_table,
            loaded_problem_id: None,
            active_query_path: None,
            last_disk_content: String::new(),
            schema_open: true,
            schemas: Vec::new(),
            schema_error: None,
            active_tab: 0,
            is_running: false,
            results_by_id: HashMap::new(),
            status_note: None,
            _subscriptions: vec![sub],
            _watcher: watcher,
            _watcher_task: watcher_task,
        };
        view.sync_with_active_problem(window, cx);
        view
    }

    pub(super) fn toggle_schema(&mut self, cx: &mut Context<Self>) {
        self.schema_open = !self.schema_open;
        cx.notify();
    }

    pub(super) fn set_active_tab(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.active_tab = ix;
        cx.notify();
    }

    fn active_sql_bundle(&self, cx: &App) -> Option<ProblemBundle> {
        let bundle = self.app_state.read(cx).selected_problem()?.clone();
        (bundle.meta.category == Category::Sql).then_some(bundle)
    }

    fn sync_with_active_problem(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(bundle) = self.active_sql_bundle(cx) else {
            return;
        };
        if self.loaded_problem_id.as_deref() == Some(&bundle.meta.id) {
            return;
        }

        let query_path = self.app_state.read(cx).workspace.as_ref().map(|ws| {
            let _ = ws.ensure_starter_files(&bundle);
            ws.sql_query_path(&bundle.slug)
        });

        let disk_sql = query_path
            .as_ref()
            .and_then(|p| fs::read_to_string(p).ok())
            .unwrap_or_else(|| starter_sql_for(&bundle));

        self.editor_state.update(cx, |editor, cx| {
            editor.set_value(disk_sql.clone(), window, cx);
        });

        self.loaded_problem_id = Some(bundle.meta.id.clone());
        self.active_query_path = query_path;
        self.last_disk_content = disk_sql;
        self.status_note = None;

        if let ProblemContent::Sql { setup_sql, .. } = &bundle.content {
            match inspect_schema(setup_sql) {
                Ok(tables) => {
                    self.schemas = tables;
                    self.schema_error = None;
                }
                Err(err) => {
                    self.schemas.clear();
                    self.schema_error = Some(err.to_string());
                }
            }
        }

        self.refresh_output_table(&bundle.meta.id, cx);
    }

    fn refresh_output_table(&mut self, problem_id: &str, cx: &mut Context<Self>) {
        let report = self.results_by_id.get(problem_id).cloned();
        self.output_table.update(cx, |table, cx| {
            match report {
                Some(ref rep) if rep.error.is_none() => {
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
                Some(ref rep) => {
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

    fn poll_external_changes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(watcher) = &self._watcher else {
            return;
        };
        let changed = watcher.drain_changed_paths();
        let Some(active_path) = self.active_query_path.clone() else {
            return;
        };
        if changed.is_empty() {
            return;
        }

        let active_canon = fs::canonicalize(&active_path).unwrap_or_else(|_| active_path.clone());
        let matches_active = changed.iter().any(|p| {
            p == &active_path || fs::canonicalize(p).unwrap_or_else(|_| p.clone()) == active_canon
        });
        if !matches_active {
            return;
        }

        let Ok(disk_sql) = fs::read_to_string(&active_path) else {
            return;
        };
        if disk_sql == self.last_disk_content {
            return;
        }

        self.last_disk_content = disk_sql.clone();
        self.editor_state.update(cx, |editor, cx| {
            editor.set_value(disk_sql, window, cx);
        });
        self.status_note = Some("Reloaded external save — running…".to_string());
        self.run_active_query_internal(false, cx);
    }

    pub fn save_active_query(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.active_query_path.clone() else {
            return;
        };
        let sql = self.editor_state.read(cx).value().to_string();
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if fs::write(&path, &sql).is_ok() {
            self.last_disk_content = sql;
            self.status_note = Some("Saved query.sql".to_string());
            cx.notify();
        }
    }

    pub fn reset_active_query(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(bundle) = self.active_sql_bundle(cx) else {
            return;
        };
        let starter = starter_sql_for(&bundle);
        if let Some(ws) = &self.app_state.read(cx).workspace {
            let _ = ws.reset_sql_file(&bundle);
        }
        self.last_disk_content = starter.clone();
        self.editor_state.update(cx, |editor, cx| {
            editor.set_value(starter, window, cx);
        });
        self.results_by_id.remove(&bundle.meta.id);
        self.refresh_output_table(&bundle.meta.id, cx);
        self.status_note = Some("Reset to starter template".to_string());
        cx.notify();
    }

    pub(super) fn active_query_path(&self) -> Option<&Path> {
        self.active_query_path.as_deref()
    }

    pub fn run_active_query(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.run_active_query_internal(true, cx);
    }

    fn run_active_query_internal(&mut self, write_to_disk: bool, cx: &mut Context<Self>) {
        let Some(bundle) = self.active_sql_bundle(cx) else {
            return;
        };
        if self.is_running {
            return;
        }

        let sql = self.editor_state.read(cx).value().to_string();
        if write_to_disk && let Some(path) = &self.active_query_path {
            if let Some(parent) = path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            if fs::write(path, &sql).is_ok() {
                self.last_disk_content = sql.clone();
            }
        }

        self.is_running = true;
        self.status_note = Some("Running query…".to_string());
        let problem_id = bundle.meta.id.clone();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let report = cx
                .background_executor()
                .spawn(async move { run_sql_problem(&bundle, &sql) })
                .await;

            let _ = this.update(cx, |view, cx| {
                view.is_running = false;
                let passed = report.passed;
                view.status_note = if let Some(err) = &report.error {
                    Some(format!("Error: {err}"))
                } else if passed {
                    Some(format!(
                        "Passed ({} row{}, {:.2} ms)",
                        report.user_rows.len(),
                        if report.user_rows.len() == 1 { "" } else { "s" },
                        report.execution_us as f64 / 1000.0
                    ))
                } else {
                    Some("Output or query plan did not match expected criteria".to_string())
                };

                view.results_by_id.insert(problem_id.clone(), report);
                if view.loaded_problem_id.as_deref() == Some(&problem_id) {
                    view.refresh_output_table(&problem_id, cx);
                }
                if passed {
                    view.app_state.update(cx, |state, cx| {
                        state.mark_solved(&problem_id, true);
                        cx.notify();
                    });
                }
                cx.notify();
            });
        })
        .detach();
    }
}

impl Render for SqlPaneView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_with_active_problem(window, cx);

        let Some(bundle) = self.active_sql_bundle(cx) else {
            return div().size_full().into_any_element();
        };

        let report = self.results_by_id.get(&bundle.meta.id).cloned();

        v_flex()
            .size_full()
            .min_h_0()
            .bg(cx.theme().background)
            .child(render_toolbar(&bundle, self.is_running, cx))
            .child(render_schema_inspector(
                &self.schemas,
                self.schema_open,
                self.schema_error.as_deref(),
                self.status_note.as_deref(),
                cx,
            ))
            .child(
                div().flex_1().min_h_0().child(
                    v_resizable("sql-editor-results-split")
                        .child(
                            resizable_panel()
                                .size(px(280.))
                                .size_range(px(120.)..px(560.))
                                .child(
                                    div().size_full().p_2().child(
                                        Editor::new(&self.editor_state)
                                            .h(relative(1.))
                                            .bordered(false),
                                    ),
                                ),
                        )
                        .child(
                            resizable_panel()
                                .size(px(260.))
                                .size_range(px(140.)..px(600.))
                                .child(render_results_panel(
                                    self.active_tab,
                                    report.as_ref(),
                                    &self.output_table,
                                    cx,
                                )),
                        ),
                ),
            )
            .into_any_element()
    }
}
