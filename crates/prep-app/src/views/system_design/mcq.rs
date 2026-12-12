use super::SystemDesignView;
use gpui::prelude::FluentBuilder;
use gpui::*;
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::{ActiveTheme, Sizable, StyledExt, v_flex};
use prep_core::model::McqItem;

pub fn render_card(
    question: McqItem,
    index: usize,
    selected: Option<usize>,
    expanded: bool,
    view: Entity<SystemDesignView>,
    cx: &App,
) -> AnyElement {
    let answer = selected.map(|value| value == question.answer_index);
    let header = if let Some(correct) = answer {
        if correct { "Pass" } else { "Retry" }
    } else {
        "Choose one"
    };
    let header_color = match answer {
        Some(true) => cx.theme().success,
        Some(false) => cx.theme().danger,
        None => cx.theme().muted_foreground,
    };
    let options = question.options.clone();
    let explanation = question.explanation.clone();
    v_flex()
        .gap_2()
        .p_3()
        .rounded(cx.theme().radius_lg)
        .bg(cx.theme().secondary)
        .border_1()
        .border_color(cx.theme().border)
        .child(
            div()
                .flex()
                .justify_between()
                .gap_2()
                .child(div().text_sm().font_semibold().child(format!(
                    "{}. {}",
                    index + 1,
                    question.question
                )))
                .child(div().text_xs().text_color(header_color).child(header)),
        )
        .child(
            v_flex()
                .gap_1()
                .children(options.into_iter().enumerate().map(|(option_ix, option)| {
                    let view = view.clone();
                    let active = selected == Some(option_ix);
                    let correct = selected.is_some() && option_ix == question.answer_index;
                    let label = format!("{}  {}", char::from(b'A' + option_ix as u8), option);
                    Button::new(SharedString::from(format!("mcq-{index}-{option_ix}")))
                        .label(label)
                        .small()
                        .map(|button| {
                            if correct {
                                button.primary()
                            } else if active {
                                button.outline()
                            } else {
                                button.ghost()
                            }
                        })
                        .on_click(move |_, _, cx| {
                            view.update(cx, |state, cx| state.choose_answer(index, option_ix, cx));
                        })
                })),
        )
        .when(answer.is_some(), |card| {
            let view = view.clone();
            card.child(
                Button::new(SharedString::from(format!("mcq-explain-{index}")))
                    .label(if expanded {
                        "Hide explanation"
                    } else {
                        "Why this matters"
                    })
                    .ghost()
                    .xsmall()
                    .on_click(move |_, _, cx| {
                        view.update(cx, |state, cx| state.toggle_explanation(index, cx));
                    }),
            )
        })
        .when(expanded, |card| {
            card.child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(explanation),
            )
        })
        .into_any_element()
}
