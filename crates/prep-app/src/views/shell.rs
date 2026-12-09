use crate::shortcuts::{
    ResetLayout, RunActive, SaveActive, ToggleTheme, ZoomIn, ZoomOut, ZoomReset,
};
use crate::state::AppState;
use crate::theme::{apply_zoom, toggle_app_theme};
use crate::views::dsa::DsaPaneView;
use crate::views::pane_chrome::{ScrollZoomCapture, render_pane_slot};
use crate::views::prompt_pane::PromptPaneView;
use crate::views::sidebar::SidebarView;
use crate::views::sql::SqlPaneView;
use gpui::*;
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::resizable::{h_resizable, resizable_panel};
use gpui_component::{ActiveTheme, Sizable, StyledExt, ThemeMode, h_flex};
use prep_core::layout::{DEFAULT_ZOOM, MainPaneKind, WindowBoundsConfig, ZOOM_STEP};
use prep_core::model::Category;

pub struct ShellView {
    app_state: Entity<AppState>,
    sidebar: Entity<SidebarView>,
    prompt_pane: Entity<PromptPaneView>,
    sql_pane: Entity<SqlPaneView>,
    dsa_pane: Entity<DsaPaneView>,
    layout_epoch: u64,
    _subscriptions: Vec<Subscription>,
}

impl ShellView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let app_state = cx.new(|_| AppState::load_default());
        let initial_zoom = app_state.read(cx).layout.zoom;
        let applied_zoom = apply_zoom(initial_zoom, window, cx);
        if (applied_zoom - initial_zoom).abs() > f32::EPSILON {
            app_state.update(cx, |s, _| s.set_zoom(applied_zoom));
        }

        let sidebar = cx.new(|cx| SidebarView::new(app_state.clone(), window, cx));
        let prompt_pane = cx.new(|cx| PromptPaneView::new(app_state.clone(), cx));
        let sql_pane = cx.new(|cx| SqlPaneView::new(app_state.clone(), window, cx));
        let dsa_pane = cx.new(|cx| DsaPaneView::new(app_state.clone(), window, cx));

        let bounds_sub = cx.observe_window_bounds(window, |this, window, cx| {
            let wb = window.window_bounds();
            let maximized = matches!(wb, WindowBounds::Maximized(_));
            let b = wb.get_bounds();
            let cfg = WindowBoundsConfig {
                x: f32::from(b.origin.x),
                y: f32::from(b.origin.y),
                width: f32::from(b.size.width),
                height: f32::from(b.size.height),
                maximized,
            };
            this.app_state.update(cx, |state, _| {
                state.set_window_bounds(cfg);
            });
        });

        Self {
            app_state,
            sidebar,
            prompt_pane,
            sql_pane,
            dsa_pane,
            layout_epoch: 0,
            _subscriptions: vec![bounds_sub],
        }
    }

    pub fn reorder_pane(&mut self, from_ix: usize, to_ix: usize, cx: &mut Context<Self>) {
        let moved = self
            .app_state
            .update(cx, |state, _| state.move_pane(from_ix, to_ix));
        if moved {
            self.layout_epoch = self.layout_epoch.wrapping_add(1);
            cx.notify();
        }
    }

    fn adjust_zoom(&mut self, delta: f32, window: &mut Window, cx: &mut Context<Self>) {
        let current = self.app_state.read(cx).layout.zoom;
        let next = apply_zoom(current + delta, window, cx);
        self.app_state.update(cx, |state, _| state.set_zoom(next));
        cx.notify();
    }

    fn reset_zoom(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let next = apply_zoom(DEFAULT_ZOOM, window, cx);
        self.app_state.update(cx, |state, _| state.set_zoom(next));
        cx.notify();
    }

    fn reset_layout_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.app_state.update(cx, |state, _| state.reset_layout());
        let zoom = self.app_state.read(cx).layout.zoom;
        apply_zoom(zoom, window, cx);
        self.layout_epoch = self.layout_epoch.wrapping_add(1);
        cx.notify();
    }

    fn on_run_active(&mut self, _: &RunActive, window: &mut Window, cx: &mut Context<Self>) {
        let cat = self
            .app_state
            .read(cx)
            .selected_problem()
            .map(|b| b.meta.category);
        match cat {
            Some(Category::Sql) => {
                self.sql_pane
                    .update(cx, |pane, cx| pane.run_active_query(window, cx));
            }
            Some(Category::Dsa) => {
                self.dsa_pane
                    .update(cx, |pane, cx| pane.run_active_tests(window, cx));
            }
            _ => {}
        }
    }

    fn on_save_active(&mut self, _: &SaveActive, _window: &mut Window, cx: &mut Context<Self>) {
        self.prompt_pane.read(cx).save_scratchpad(cx);
        let cat = self
            .app_state
            .read(cx)
            .selected_problem()
            .map(|b| b.meta.category);
        match cat {
            Some(Category::Sql) => {
                self.sql_pane
                    .update(cx, |pane, cx| pane.save_active_query(cx));
            }
            Some(Category::Dsa) => {
                self.dsa_pane
                    .update(cx, |pane, cx| pane.save_active_file(cx));
            }
            _ => {}
        }
    }

    fn on_zoom_in(&mut self, _: &ZoomIn, window: &mut Window, cx: &mut Context<Self>) {
        self.adjust_zoom(ZOOM_STEP, window, cx);
    }

    fn on_zoom_out(&mut self, _: &ZoomOut, window: &mut Window, cx: &mut Context<Self>) {
        self.adjust_zoom(-ZOOM_STEP, window, cx);
    }

    fn on_zoom_reset(&mut self, _: &ZoomReset, window: &mut Window, cx: &mut Context<Self>) {
        self.reset_zoom(window, cx);
    }

    fn on_toggle_theme(&mut self, _: &ToggleTheme, window: &mut Window, cx: &mut Context<Self>) {
        let zoom = self.app_state.read(cx).layout.zoom;
        toggle_app_theme(zoom, window, cx);
    }

    fn on_reset_layout(&mut self, _: &ResetLayout, window: &mut Window, cx: &mut Context<Self>) {
        self.reset_layout_all(window, cx);
    }

    fn render_command_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mode_label = match cx.theme().mode {
            ThemeMode::Dark => "Light",
            ThemeMode::Light => "Dark",
        };
        let zoom = self.app_state.read(cx).layout.zoom;
        let zoom_pct = format!("{}%", (zoom * 100.0).round() as i32);

        h_flex()
            .justify_between()
            .h(px(36.))
            .w_full()
            .px_3()
            .bg(cx.theme().title_bar)
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                h_flex()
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
                            .child("Watching user_workspace/"),
                    ),
            )
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        h_flex()
                            .gap_0p5()
                            .child(
                                Button::new("zoom-out-btn")
                                    .label("−")
                                    .ghost()
                                    .xsmall()
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.adjust_zoom(-ZOOM_STEP, window, cx);
                                    })),
                            )
                            .child(
                                Button::new("zoom-reset-btn")
                                    .label(zoom_pct)
                                    .ghost()
                                    .xsmall()
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.reset_zoom(window, cx);
                                    })),
                            )
                            .child(
                                Button::new("zoom-in-btn")
                                    .label("+")
                                    .ghost()
                                    .xsmall()
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.adjust_zoom(ZOOM_STEP, window, cx);
                                    })),
                            ),
                    )
                    .child(
                        Button::new("reset-layout-btn")
                            .label("Reset Layout")
                            .ghost()
                            .xsmall()
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.reset_layout_all(window, cx);
                            })),
                    )
                    .child(
                        Button::new("theme-toggle-btn")
                            .label(mode_label)
                            .ghost()
                            .xsmall()
                            .on_click(cx.listener(|this, _, window, cx| {
                                let zoom = this.app_state.read(cx).layout.zoom;
                                toggle_app_theme(zoom, window, cx);
                            })),
                    ),
            )
    }

    fn render_pane_body(&self, kind: MainPaneKind, cx: &mut Context<Self>) -> AnyElement {
        match kind {
            MainPaneKind::Sidebar => self.sidebar.clone().into_any_element(),
            MainPaneKind::Prompt => self.prompt_pane.clone().into_any_element(),
            MainPaneKind::Workspace => self.render_workspace_pane(cx),
        }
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

        let workspace_file = format!(
            "user_workspace/system-design/{}/design.canvas.json",
            bundle.slug
        );

        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(cx.theme().background)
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
        let (pane_order, pane_sizes) = {
            let layout = &self.app_state.read(cx).layout;
            (layout.pane_order, layout.pane_sizes)
        };
        let state_for_resize = self.app_state.clone();
        let shell_entity = cx.entity().downgrade();

        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .on_action(cx.listener(Self::on_run_active))
            .on_action(cx.listener(Self::on_save_active))
            .on_action(cx.listener(Self::on_zoom_in))
            .on_action(cx.listener(Self::on_zoom_out))
            .on_action(cx.listener(Self::on_zoom_reset))
            .on_action(cx.listener(Self::on_toggle_theme))
            .on_action(cx.listener(Self::on_reset_layout))
            .child(ScrollZoomCapture::new(move |direction, window, cx| {
                if let Some(shell) = shell_entity.upgrade() {
                    shell.update(cx, |view, cx| {
                        view.adjust_zoom(direction * ZOOM_STEP, window, cx);
                    });
                }
            }))
            .child(self.render_command_bar(cx))
            .child(
                div().flex_1().min_h_0().child(
                    h_resizable(("ironprep-main-dock", self.layout_epoch))
                        .on_resize(move |dock_state, _window, cx| {
                            let sizes = dock_state.read(cx).sizes();
                            if sizes.len() == 3 {
                                let arr = [
                                    f32::from(sizes[0]),
                                    f32::from(sizes[1]),
                                    f32::from(sizes[2]),
                                ];
                                state_for_resize.update(cx, |s, _| s.set_pane_sizes(arr));
                            }
                        })
                        .children(pane_order.into_iter().enumerate().map(|(ix, kind)| {
                            let min_w = match kind {
                                MainPaneKind::Sidebar => px(200.),
                                MainPaneKind::Prompt => px(260.),
                                MainPaneKind::Workspace => px(320.),
                            };
                            let max_w = match kind {
                                MainPaneKind::Sidebar => px(520.),
                                MainPaneKind::Prompt => px(900.),
                                MainPaneKind::Workspace => px(1800.),
                            };
                            let body = self.render_pane_body(kind, cx);
                            resizable_panel()
                                .size(px(pane_sizes[ix]))
                                .size_range(min_w..max_w)
                                .child(render_pane_slot(ix, kind, body, cx))
                        })),
                ),
            )
    }
}
