mod canvas;
mod mcq;

use crate::state::AppState;
use canvas::CanvasView;
use gpui::*;
use gpui_component::{ActiveTheme, StyledExt, v_flex};
use prep_core::model::Category;

pub struct SystemDesignView {
    app_state: Entity<AppState>,
    canvas: Entity<CanvasView>,
    active_slug: Option<String>,
    answers: Vec<Option<usize>>,
    expanded: Vec<bool>,
}

impl SystemDesignView {
    pub fn new(app_state: Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let canvas = cx.new(|cx| CanvasView::new(app_state.clone(), window, cx));
        Self {
            app_state,
            canvas,
            active_slug: None,
            answers: Vec::new(),
            expanded: Vec::new(),
        }
    }

    fn sync_problem(&mut self, cx: &mut Context<Self>) {
        let selected = self.app_state.read(cx).selected_problem().cloned();
        let slug = selected.as_ref().map(|b| b.slug.clone());
        if slug != self.active_slug {
            self.active_slug = slug;
            let count = selected.as_ref().map(|b| b.meta.mcqs.len()).unwrap_or(0);
            self.answers = vec![None; count];
            self.expanded = vec![false; count];
            self.canvas.update(cx, |canvas, cx| canvas.sync_problem(cx));
        }
    }

    pub(super) fn choose_answer(&mut self, question: usize, answer: usize, cx: &mut Context<Self>) {
        if let Some(slot) = self.answers.get_mut(question) {
            *slot = Some(answer);
        }
        cx.notify();
    }

    pub(super) fn toggle_explanation(&mut self, question: usize, cx: &mut Context<Self>) {
        if let Some(slot) = self.expanded.get_mut(question) {
            *slot = !*slot;
        }
        cx.notify();
    }
}

impl Render for SystemDesignView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_problem(cx);
        let state = self.app_state.read(cx);
        let Some(bundle) = state.selected_problem().cloned() else {
            return div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_color(cx.theme().muted_foreground)
                .child("Select a system-design problem.");
        };
        if bundle.meta.category != Category::SystemDesign {
            return div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_color(cx.theme().muted_foreground)
                .child("System Design workspace");
        }
        let view_entity = cx.entity().clone();
        let answers = self.answers.clone();
        let expanded = self.expanded.clone();
        let questions = bundle.meta.mcqs.clone();
        let mut cards = Vec::with_capacity(questions.len());
        for (ix, question) in questions.into_iter().enumerate() {
            cards.push(mcq::render_card(
                question,
                ix,
                answers.get(ix).copied().flatten(),
                expanded.get(ix).copied().unwrap_or(false),
                view_entity.clone(),
                cx,
            ));
        }
        v_flex()
            .size_full()
            .min_h_0()
            .gap_3()
            .p_4()
            .bg(cx.theme().background)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(div().text_lg().font_semibold().child("Architecture review"))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child("Answer the trade-offs, then sketch the request path."),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(format!(
                                "{} question{}",
                                bundle.meta.mcqs.len(),
                                if bundle.meta.mcqs.len() == 1 { "" } else { "s" }
                            )),
                    ),
            )
            .child(v_flex().gap_2().children(cards))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .rounded(cx.theme().radius_lg)
                    .overflow_hidden()
                    .border_1()
                    .border_color(cx.theme().border)
                    .child(self.canvas.clone()),
            )
    }
}
