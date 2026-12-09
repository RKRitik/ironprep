use gpui::*;
use gpui_component::input::{InputEvent, InputState};
use prep_core::scratchpad::{ScratchKind, ScratchPoint};

use super::ScratchpadView;

pub(super) struct ActiveTextInput {
    pub element_id: Option<u64>,
    pub world_pos: ScratchPoint,
    pub input: Entity<InputState>,
    pub _sub: Subscription,
}

impl ScratchpadView {
    pub(super) fn begin_text_edit(
        &mut self,
        element_id: Option<u64>,
        world_pos: ScratchPoint,
        initial: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = cx.new(|cx| {
            let mut state = InputState::new(window, cx).placeholder("Type note, Enter to add...");
            if !initial.is_empty() {
                state.set_value(initial, window, cx);
            }
            state
        });
        input.update(cx, |state, cx| state.focus(window, cx));
        let sub =
            cx.subscribe_in(
                &input,
                window,
                |this, _, event: &InputEvent, window, cx| match event {
                    InputEvent::PressEnter { .. } | InputEvent::Blur => {
                        this.commit_text_edit(window, cx);
                    }
                    _ => {}
                },
            );
        self.text_editor = Some(ActiveTextInput {
            element_id,
            world_pos,
            input,
            _sub: sub,
        });
        cx.notify();
    }

    pub(super) fn commit_text_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(edit) = self.text_editor.take() else {
            return;
        };
        let value = edit.input.read(cx).value().trim().to_string();
        if let Some(el_id) = edit.element_id {
            self.push_undo_snapshot();
            if value.is_empty() {
                self.doc.remove_element(el_id);
                if self.selected_id == Some(el_id) {
                    self.selected_id = None;
                }
            } else if let Some(el) = self.doc.elements.iter_mut().find(|e| e.id == el_id)
                && let ScratchKind::Text { text, .. } = &mut el.kind
            {
                *text = value;
            }
            self.save_now(cx);
        } else if !value.is_empty() {
            self.push_undo_snapshot();
            let id = self.doc.push_element(
                ScratchKind::Text {
                    x: edit.world_pos.x,
                    y: edit.world_pos.y,
                    text: value,
                    font_size: 15.0,
                },
                self.color,
                self.stroke_width,
            );
            self.selected_id = Some(id);
            self.save_now(cx);
        }
        self.focus_handle.focus(window, cx);
        cx.notify();
    }

    pub(super) fn cancel_text_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.text_editor.take().is_some() {
            self.focus_handle.focus(window, cx);
            cx.notify();
        }
    }
}
