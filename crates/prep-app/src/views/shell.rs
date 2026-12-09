use crate::state::AppState;
use crate::theme::toggle_app_theme;
use crate::views::dsa::DsaPaneView;
use crate::views::prompt_pane::PromptPaneView;
use crate::views::sidebar::SidebarView;
use crate::views::sql::SqlPaneView;
use gpui::*;
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::resizable::{h_resizable, resizable_panel};
use gpui_component::{ActiveTheme, Sizable, StyledExt, ThemeMode};
use prep_core::model::Category;

actions!(ironprep, [RunActive, SaveActive]);

pub struct ShellView {
    app_state: Entity<AppState>,
    sidebar: Entity<SidebarView>,
    prompt_pane: Entity<PromptPaneView>,
    sql_pane: Entity<SqlPaneView>,
    dsa_pane: Entity<DsaPaneView>,
}

impl ShellView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let app_state = cx.new(|_| AppState::load_default());
        let sidebar = cx.new(|cx| SidebarView::new(app_state.clone(), window, cx));
        let prompt_pane = cx.new(|_| PromptPaneView::new(app_state.clone()));
        let sql_pane = cx.new(|cx| SqlPaneView::new(app_state.clone(), window, cx));
        let dsa_pane = cx.new(|cx| DsaPaneView::new(app_state.clone(), window, cx));

        Self {
            app_state,
            sidebar,
            prompt_pane,
            sql_pane,
            dsa_pane,
        }
    }

    fn on_run_active(&mut self, _: &RunActive, window: &mut Window, cx: &mut Context<Self>) {
        let cat = self
            .app_state
            .read(cx)
            .selected_problem()
            .map(|b| b.meta.category);
        match cat {
            Some(Category::Sql) => {
                self.sql_pane.update(cx, |pane, cx| {
                    pane.run_active_query(window, cx);
                });
            }
            Some(Category::Dsa) => {
                self.dsa_pane.update(cx, |pane, cx| {
                    pane.run_active_tests(window, cx);
                });
            }
            _ => {}
        }
    }

    fn on_save_active(&mut self, _: &SaveActive, _window: &mut Window, cx: &mut Context<Self>) {
        let cat = self
            .app_state
            .read(cx)
            .selected_problem()
            .map(|b| b.meta.category);
        match cat {
            Some(Category::Sql) => {
                self.sql_pane.update(cx, |pane, cx| {
                    pane.save_active_query(cx);
                });
            }
            Some(Category::Dsa) => {
                self.dsa_pane.update(cx, |pane, cx| {
                    pane.save_active_file(cx);
                });
            }
            _ => {}
        }
    }

    fn render_command_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mode_label = match cx.theme().mode {
            ThemeMode::Dark => "Light",
            ThemeMode::Light => "Dark",
        };

        div()
            .flex()
            .items_center()
            .justify_between()
            .h(px(36.))
            .w_full()
            .px_3()
            .bg(cx.theme().title_bar)
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .font_semibold()
                            .text_color(cx.theme().foreground)
                            .child("IronPrep"),
                    )
                    .child(
                        div()
                            .px_1p5()
                            .py_0p5()
                            .rounded(px(4.))
                            .bg(cx.theme().secondary)
                            .border_1()
                            .border_color(cx.theme().border)
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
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
                            .text_color(cx.theme().muted_foreground)
                            .child(div().size(px(7.)).rounded_full().bg(cx.theme().success))
                            .child("Watching user_workspace/"),
                    )
                    .child(
                        Button::new("theme-toggle-btn")
                            .label(mode_label)
                            .ghost()
                            .xsmall()
                            .on_click(|_, window, cx| {
                                toggle_app_theme(window, cx);
                            }),
                    ),
            )
    }

    fn render_workspace_pane(&self, cx: &mut Context<Self>) -> AnyElement {
        let state = self.app_state.read(cx);
        let Some(bundle) = state.selected_problem() else {
            return div()
                .flex()
                .items_center()
                .justify_center()
                .size_full()
                .bg(cx.theme().background)
                .text_color(cx.theme().muted_foreground)
                .child("No active problem")
                .into_any_element();
        };

        match bundle.meta.category {
            Category::Sql => return self.sql_pane.clone().into_any_element(),
            Category::Dsa => return self.dsa_pane.clone().into_any_element(),
            Category::SystemDesign => {}
        }

        let (engine_label, workspace_file) = (
            "System Design · MCQs + 2D Canvas",
            format!(
                "user_workspace/system-design/{}/design.canvas.json",
                bundle.slug
            ),
        );

        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(cx.theme().background)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .h(px(40.))
                    .px_3()
                    .bg(cx.theme().title_bar)
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(
                        div()
                            .text_xs()
                            .font_semibold()
                            .text_color(cx.theme().foreground)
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
                div().flex().flex_col().flex_1().p_5().gap_3().child(
                    div()
                        .p_4()
                        .rounded(cx.theme().radius_lg)
                        .bg(cx.theme().secondary)
                        .border_1()
                        .border_color(cx.theme().border)
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(
                            div()
                                .text_sm()
                                .font_semibold()
                                .text_color(cx.theme().foreground)
                                .child(format!("{} ({})", bundle.meta.title, bundle.meta.id)),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(format!("BYO-Editor target: {workspace_file}")),
                        ),
                ),
            )
            .into_any_element()
    }
}

impl Render for ShellView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .on_action(cx.listener(Self::on_run_active))
            .on_action(cx.listener(Self::on_save_active))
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
