mod results;

use crate::state::AppState;
use gpui::prelude::FluentBuilder;
use gpui::*;
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::input::{Editor, EditorState, InputEvent};
use gpui_component::resizable::{resizable_panel, v_resizable};
use gpui_component::{ActiveTheme, Disableable, Sizable, h_flex, v_flex};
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

    fn render_toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (run_sc, save_sc) = if cfg!(target_os = "macos") {
            ("Cmd+Enter", "Cmd+S")
        } else {
            ("Ctrl+Enter", "Ctrl+S")
        };
        let is_js = self.language == DsaLanguage::JavaScript;

        h_flex()
            .justify_between()
            .h(px(40.))
            .px_3()
            .bg(cx.theme().title_bar)
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                h_flex()
                    .gap_1p5()
                    .child(
                        Button::new("dsa-lang-js")
                            .label("JavaScript")
                            .xsmall()
                            .map(|b| if is_js { b.primary() } else { b.ghost() })
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.switch_language(DsaLanguage::JavaScript, window, cx);
                            })),
                    )
                    .child(
                        Button::new("dsa-lang-java")
                            .label("Java")
                            .xsmall()
                            .map(|b| if !is_js { b.primary() } else { b.ghost() })
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.switch_language(DsaLanguage::Java, window, cx);
                            })),
                    )
                    .when_some(self.status_note.as_ref(), |row, note| {
                        row.child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(note.clone()),
                        )
                    }),
            )
            .child(
                h_flex()
                    .gap_1p5()
                    .child(
                        Button::new("dsa-reset-btn")
                            .label("Reset Starter")
                            .ghost()
                            .xsmall()
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.reset_to_starter(window, cx);
                            })),
                    )
                    .child(
                        Button::new("dsa-ext-btn")
                            .label("Open Folder")
                            .ghost()
                            .xsmall()
                            .on_click(cx.listener(|this, _, _, _| {
                                this.open_external_folder();
                            })),
                    )
                    .child(
                        Button::new("dsa-save-btn")
                            .label(format!("Save ({save_sc})"))
                            .outline()
                            .xsmall()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.save_active_file(cx);
                            })),
                    )
                    .child(
                        Button::new("dsa-run-btn")
                            .label(if self.is_running {
                                "Running...".to_string()
                            } else {
                                format!("Run ({run_sc})")
                            })
                            .primary()
                            .xsmall()
                            .disabled(self.is_running)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.run_active_tests(window, cx);
                            })),
                    ),
            )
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

        v_flex()
            .size_full()
            .min_h_0()
            .bg(cx.theme().background)
            .child(self.render_toolbar(cx))
            .child(
                div().flex_1().min_h_0().child(
                    v_resizable("dsa-workspace-split")
                        .child(
                            resizable_panel()
                                .size(px(360.))
                                .size_range(px(180.)..px(680.))
                                .child(
                                    div()
                                        .size_full()
                                        .p_2()
                                        .child(Editor::new(&self.editor_state)),
                                ),
                        )
                        .child(
                            resizable_panel()
                                .size(px(280.))
                                .size_range(px(140.)..px(540.))
                                .child(render_results_panel(self.active_case, report, cx)),
                        ),
                ),
            )
    }
}
