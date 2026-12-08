use crate::state::AppState;
use crate::theme::ThemeMode;
use crate::views::prompt_pane::PromptPaneView;
use crate::views::sidebar::SidebarView;
use gpui::*;
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::resizable::{h_resizable, resizable_panel};
use gpui_component::{Sizable, StyledExt};
use prep_core::model::Category;

pub struct ShellView {
    app_state: Entity<AppState>,
    sidebar: Entity<SidebarView>,
    prompt_pane: Entity<PromptPaneView>,
}

impl ShellView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let app_state = cx.new(|_| AppState::load_default());
        let sidebar = cx.new(|cx| SidebarView::new(app_state.clone(), window, cx));
        let prompt_pane = cx.new(|_| PromptPaneView::new(app_state.clone()));

        Self {
            app_state,
            sidebar,
            prompt_pane,
        }
    }

    fn render_command_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.app_state.read(cx);
        let theme = state.theme();
        let mode_label = match state.theme_mode {
            ThemeMode::Dark => "Light",
            ThemeMode::Light => "Dark",
        };
        let state_handle = self.app_state.clone();

        div()
            .flex()
            .items_center()
            .justify_between()
            .h(px(36.))
            .w_full()
            .px_3()
            .bg(theme.surface_low)
            .border_b_1()
            .border_color(theme.border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .font_semibold()
                            .text_color(theme.on_surface)
                            .child("IronPrep"),
                    )
                    .child(
                        div()
                            .px_1p5()
                            .py_0p5()
                            .rounded(px(4.))
                            .bg(theme.surface)
                            .border_1()
                            .border_color(theme.border)
                            .text_xs()
                            .text_color(theme.on_surface_variant)
                            .child("Cmd+K Quick Switch"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .text_xs()
                            .text_color(theme.on_surface_variant)
                            .child(
                                div()
                                    .size(px(7.))
                                    .rounded_full()
                                    .bg(theme.success),
                            )
                            .child("Watching user_workspace/"),
                    )
                    .child(
                        Button::new("theme-toggle-btn")
                            .label(mode_label)
                            .ghost()
                            .xsmall()
                            .on_click(move |_, _, cx| {
                                state_handle.update(cx, |s, cx| {
                                    s.toggle_theme();
                                    cx.notify();
                                });
                            }),
                    ),
            )
    }

    fn render_workspace_pane(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.app_state.read(cx);
        let theme = state.theme();
        let Some(bundle) = state.selected_problem() else {
            return div()
                .flex()
                .items_center()
                .justify_center()
                .size_full()
                .bg(theme.background)
                .text_color(theme.on_surface_variant)
                .child("No active problem");
        };

        let (engine_label, workspace_file) = match bundle.meta.category {
            Category::Dsa => (
                "DSA Workspace · JS / Java",
                format!("user_workspace/dsa/{}/Solution.js", bundle.slug),
            ),
            Category::Sql => (
                "SQL & Index Tuning · SQLite",
                format!("user_workspace/sql/{}/query.sql", bundle.slug),
            ),
            Category::SystemDesign => (
                "System Design · MCQs + 2D Canvas",
                format!(
                    "user_workspace/system-design/{}/design.canvas.json",
                    bundle.slug
                ),
            ),
        };

        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(theme.background)
            .child(
                // Consistent Right-Pane Action Bar
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .h(px(40.))
                    .px_3()
                    .bg(theme.surface_low)
                    .border_b_1()
                    .border_color(theme.border)
                    .child(
                        div()
                            .text_xs()
                            .font_semibold()
                            .text_color(theme.on_surface)
                            .child(engine_label),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .child(
                                Button::new("ws-open-ext-btn")
                                    .label("Open in External Editor")
                                    .ghost()
                                    .xsmall(),
                            )
                            .child(
                                Button::new("ws-save-btn")
                                    .label("Save (Cmd+S)")
                                    .outline()
                                    .xsmall(),
                            )
                            .child(
                                Button::new("ws-run-btn")
                                    .label("Run (Cmd+Enter)")
                                    .primary()
                                    .xsmall(),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .p_5()
                    .gap_3()
                    .child(
                        div()
                            .p_4()
                            .rounded(px(8.))
                            .bg(theme.surface)
                            .border_1()
                            .border_color(theme.border)
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(
                                div()
                                    .text_sm()
                                    .font_semibold()
                                    .text_color(theme.on_surface)
                                    .child(format!(
                                        "{} ({})",
                                        bundle.meta.title, bundle.meta.id
                                    )),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.on_surface_variant)
                                    .child(format!("BYO-Editor target: {workspace_file}")),
                            ),
                    ),
            )
    }
}

impl Render for ShellView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.app_state.read(cx).theme();
        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(theme.background)
            .text_color(theme.on_surface)
            .child(self.render_command_bar(cx))
            .child(
                div().flex_1().min_h_0().child(
                    h_resizable("ironprep-main-dock")
                        .child(
                            resizable_panel()
                                .size(px(280.))
                                .size_range(px(220.)..px(420.))
                                .child(self.sidebar.clone()),
                        )
                        .child(
                            resizable_panel()
                                .size(px(460.))
                                .size_range(px(300.)..px(720.))
                                .child(self.prompt_pane.clone()),
                        )
                        .child(
                            resizable_panel()
                                .size(px(540.))
                                .child(self.render_workspace_pane(cx)),
                        ),
                ),
            )
    }
}
