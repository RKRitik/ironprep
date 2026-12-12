mod results;
mod toolbar;

use crate::state::AppState;
use crate::views::format::format_source;
use gpui::*;
use gpui_component::input::{Editor, EditorState, InputEvent};
use gpui_component::resizable::{resizable_panel, v_resizable};
use gpui_component::{ActiveTheme, v_flex};
use prep_core::model::{Category, ProblemBundle};
use prep_core::runner_dsa::{
    DsaLanguage, DsaRunReport, JsBackend, run_java_problem, run_js_problem,
};
use prep_core::workspace::WorkspaceWatcher;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use results::render_results_panel;
use toolbar::render_toolbar;

pub struct DsaPaneView {
    app_state: Entity<AppState>,
    editor_state: Entity<EditorState>,
    language: DsaLanguage,
    loaded_key: Option<(String, DsaLanguage)>,
    active_file_path: Option<PathBuf>,
    last_disk_content: String,
    active_case: usize,
    is_running: bool,
    results_by_key: HashMap<(String, DsaLanguage), DsaRunReport>,
    status_note: Option<String>,
    _subscriptions: Vec<Subscription>,
    _watcher: Option<WorkspaceWatcher>,
    _watcher_task: Option<Task<()>>,
}

impl DsaPaneView {
    pub fn new(app_state: Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let editor_state = cx.new(|cx| EditorState::new(window, cx).language("javascript"));
        let sub = cx.subscribe_in(
            &editor_state,
            window,
            |this, _editor, event: &InputEvent, window, cx| {
                if let InputEvent::PressEnter {
                    secondary: true, ..
                } = event
                {
                    this.run_active_tests(window, cx);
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
            language: DsaLanguage::JavaScript,
            loaded_key: None,
            active_file_path: None,
            last_disk_content: String::new(),
            active_case: 0,
            is_running: false,
            results_by_key: HashMap::new(),
            status_note: None,
            _subscriptions: vec![sub],
            _watcher: watcher,
            _watcher_task: watcher_task,
        };
        view.sync_with_selected(window, cx);
        view
    }

    pub fn set_active_case(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.active_case = ix;
        cx.notify();
    }

    pub fn switch_language(
        &mut self,
        lang: DsaLanguage,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.language == lang {
            return;
        }
        self.save_active_file(cx);
        self.language = lang;
        let lang_name = match lang {
            DsaLanguage::JavaScript => "javascript",
            DsaLanguage::Java => "java",
        };
        self.editor_state = cx.new(|cx| EditorState::new(window, cx).language(lang_name));
        let sub = cx.subscribe_in(
            &self.editor_state,
            window,
            |this, _editor, event: &InputEvent, window, cx| {
                if let InputEvent::PressEnter {
                    secondary: true, ..
                } = event
                {
                    this.run_active_tests(window, cx);
                }
            },
        );
        self._subscriptions = vec![sub];
        self.sync_with_selected(window, cx);
        cx.notify();
    }

    fn sync_with_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(bundle) = self.active_dsa_bundle(cx) else {
            return;
        };
        let key = (bundle.meta.id.clone(), self.language);
        if self.loaded_key.as_ref() == Some(&key) {
            return;
        }

        let file_path = self.app_state.read(cx).workspace.as_ref().map(|ws| {
            let _ = ws.ensure_starter_files(&bundle);
            ws.dsa_file_path(&bundle.slug, self.language)
        });

        let content = file_path
            .as_ref()
            .and_then(|p| fs::read_to_string(p).ok())
            .unwrap_or_default();

        self.editor_state.update(cx, |ed, cx| {
            ed.set_value(content.clone(), window, cx);
        });
        self.loaded_key = Some(key);
        self.active_file_path = file_path;
        self.last_disk_content = content;
        self.status_note = None;
    }

    fn active_dsa_bundle(&self, cx: &App) -> Option<ProblemBundle> {
        let state = self.app_state.read(cx);
        let bundle = state.selected_problem()?;
        (bundle.meta.category == Category::Dsa).then(|| bundle.clone())
    }

    pub fn save_active_file(&mut self, cx: &mut Context<Self>) {
        let Some(path) = &self.active_file_path else {
            return;
        };
        let code = self.editor_state.read(cx).value().to_string();
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if fs::write(path, &code).is_ok() {
            self.last_disk_content = code;
            self.status_note = Some(format!("Saved {}", self.language.filename()));
            cx.notify();
        }
    }

    pub fn format_active_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let source = self.editor_state.read(cx).value().to_string();
        let formatted = format_source(&source);
        if formatted != source {
            self.editor_state.update(cx, |editor, cx| {
                editor.set_value(formatted, window, cx);
            });
            self.status_note = Some(format!(
                "Formatted {}; save to keep changes",
                self.language.filename()
            ));
            cx.notify();
        }
    }

    pub fn reset_to_starter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(bundle) = self.active_dsa_bundle(cx) else {
            return;
        };
        let lang = self.language;
        let path = self
            .app_state
            .read(cx)
            .workspace
            .as_ref()
            .and_then(|ws| ws.reset_dsa_file(&bundle, lang).ok());

        if let Some(p) = path
            && let Ok(content) = fs::read_to_string(&p)
        {
            self.editor_state.update(cx, |ed, cx| {
                ed.set_value(content.clone(), window, cx);
            });
            self.last_disk_content = content;
            self.status_note = Some("Reset to starter".to_string());
            cx.notify();
        }
    }

    pub fn open_external_folder(&self) {
        let Some(path) = self.active_file_path.as_deref() else {
            return;
        };
        let target_dir = path.parent().unwrap_or(path);
        #[cfg(target_os = "windows")]
        let _ = std::process::Command::new("explorer")
            .arg(target_dir)
            .spawn();
        #[cfg(target_os = "macos")]
        let _ = std::process::Command::new("open").arg(target_dir).spawn();
        #[cfg(all(unix, not(target_os = "macos")))]
        let _ = std::process::Command::new("xdg-open")
            .arg(target_dir)
            .spawn();
    }

    pub fn run_active_tests(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_running {
            return;
        }
        let Some(bundle) = self.active_dsa_bundle(cx) else {
            return;
        };

        self.save_active_file(cx);
        let code = self.editor_state.read(cx).value().to_string();
        let lang = self.language;
        self.is_running = true;
        cx.notify();

        let id = bundle.meta.id.clone();
        cx.spawn_in(window, async move |this, cx| {
            let report = cx
                .background_executor()
                .spawn(async move {
                    match lang {
                        DsaLanguage::JavaScript => run_js_problem(&bundle, &code, JsBackend::Boa),
                        DsaLanguage::Java => run_java_problem(&bundle, &code),
                    }
                })
                .await;

            let _ = this.update_in(cx, |view, _, cx| {
                view.is_running = false;
                view.active_case = 0;
                if report.all_passed {
                    view.app_state.update(cx, |s, cx| {
                        if !s.is_solved(&id) {
                            s.toggle_solved(&id);
                        }
                        cx.notify();
                    });
                }
                view.results_by_key.insert((id, lang), report);
                cx.notify();
            });
        })
        .detach();
    }

    fn poll_external_changes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(watcher) = &self._watcher else {
            return;
        };
        let changed = watcher.drain_changed_paths();
        let Some(active_path) = &self.active_file_path else {
            return;
        };
        if !changed.iter().any(|p| same_file(p, active_path)) {
            return;
        }
        let Ok(disk) = fs::read_to_string(active_path) else {
            return;
        };
        if disk == self.last_disk_content {
            return;
        }
        self.last_disk_content = disk.clone();
        self.editor_state.update(cx, |ed, cx| {
            ed.set_value(disk, window, cx);
        });
        self.status_note = Some("Reloaded from external save".to_string());
        self.run_active_tests(window, cx);
    }
}

fn same_file(a: &Path, b: &Path) -> bool {
    a == b || (a.canonicalize().ok() == b.canonicalize().ok() && a.canonicalize().is_ok())
}

impl Render for DsaPaneView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_with_selected(window, cx);
        let key = self
            .active_dsa_bundle(cx)
            .map(|b| (b.meta.id, self.language));
        let report = key.as_ref().and_then(|k| self.results_by_key.get(k));
        let split_sizes = self.app_state.read(cx).layout.dsa_split_sizes;
        let state_for_split = self.app_state.clone();

        v_flex()
            .size_full()
            .min_h_0()
            .bg(cx.theme().background)
            .child(render_toolbar(
                self.language,
                self.is_running,
                self.status_note.as_deref(),
                cx,
            ))
            .child(
                div().flex_1().min_h_0().child(
                    v_resizable("dsa-workspace-split")
                        .on_resize(move |split_state, _, cx| {
                            let sz = split_state.read(cx).sizes();
                            if sz.len() == 2 {
                                let pair = [f32::from(sz[0]), f32::from(sz[1])];
                                state_for_split.update(cx, |s, _| s.set_dsa_split_sizes(pair));
                            }
                        })
                        .child(
                            resizable_panel()
                                .size(px(split_sizes[0]))
                                .size_range(px(180.)..px(680.))
                                .child(
                                    div().size_full().min_h_0().p_2().child(
                                        Editor::new(&self.editor_state)
                                            .h(relative(1.))
                                            .bordered(false),
                                    ),
                                ),
                        )
                        .child(
                            resizable_panel()
                                .size(px(split_sizes[1]))
                                .size_range(px(140.)..px(540.))
                                .child(render_results_panel(self.active_case, report, cx)),
                        ),
                ),
            )
    }
}
