use gpui::*;

use super::ScratchpadView;
use super::toolbar::ScratchTool;

impl ScratchpadView {
    pub(super) fn on_canvas_scroll(
        &mut self,
        event: &ScrollEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let delta = event.delta.pixel_delta(window.line_height());
        let zoom = self.doc.viewport.zoom;

        if event.modifiers.alt {
            let dy = f32::from(delta.y);
            if dy.abs() > 0.01 {
                let factor = if dy > 0.0 { 1.0 } else { -1.0 };
                self.zoom_canvas_at(factor * 0.12, event.position, cx);
                cx.stop_propagation();
            }
            return;
        }

        if crate::shortcuts::is_zoom_modifier(event.modifiers) {
            return;
        }

        let mut dx = f32::from(delta.x);
        let mut dy = f32::from(delta.y);
        if event.modifiers.shift && dx.abs() < 0.01 {
            dx = dy;
            dy = 0.0;
        }
        if dx.abs() > 0.01 || dy.abs() > 0.01 {
            self.doc.viewport.pan_x -= dx / zoom;
            self.doc.viewport.pan_y -= dy / zoom;
            self.save_now(cx);
            cx.notify();
            cx.stop_propagation();
        }
    }

    pub(super) fn on_canvas_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.text_editor.is_some() {
            if event.keystroke.key == "escape" {
                self.cancel_text_edit(window, cx);
                cx.stop_propagation();
            }
            return;
        }

        let cmd = event.keystroke.modifiers.control || event.keystroke.modifiers.platform;
        let shift = event.keystroke.modifiers.shift;
        match event.keystroke.key.as_str() {
            "space" => {
                self.space_held = true;
                cx.notify();
            }
            "z" if cmd && !shift => {
                self.undo(cx);
                cx.stop_propagation();
            }
            "y" if cmd => {
                self.redo(cx);
                cx.stop_propagation();
            }
            "z" if cmd && shift => {
                self.redo(cx);
                cx.stop_propagation();
            }
            "backspace" | "delete" => {
                if let Some(id) = self.selected_id.take() {
                    self.push_undo_snapshot();
                    self.doc.remove_element(id);
                    self.save_now(cx);
                    cx.notify();
                }
                cx.stop_propagation();
            }
            "escape" => {
                self.drag = None;
                self.selected_id = None;
                self.tool = ScratchTool::Select;
                cx.notify();
            }
            key if !cmd && !event.keystroke.modifiers.alt => {
                let mapped = match key {
                    "v" | "1" => Some(ScratchTool::Select),
                    "h" => Some(ScratchTool::Hand),
                    "r" | "2" => Some(ScratchTool::Rect),
                    "o" | "3" => Some(ScratchTool::Ellipse),
                    "a" | "4" => Some(ScratchTool::Arrow),
                    "l" | "5" => Some(ScratchTool::Line),
                    "p" | "6" => Some(ScratchTool::Pen),
                    "t" | "7" => Some(ScratchTool::Text),
                    "e" | "8" => Some(ScratchTool::Eraser),
                    _ => None,
                };
                if let Some(tool) = mapped {
                    self.set_tool(tool, window, cx);
                    cx.stop_propagation();
                }
            }
            _ => {}
        }
    }

    pub(super) fn on_canvas_key_up(
        &mut self,
        event: &KeyUpEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.keystroke.key == "space" && self.space_held {
            self.space_held = false;
            cx.notify();
        }
    }
}
