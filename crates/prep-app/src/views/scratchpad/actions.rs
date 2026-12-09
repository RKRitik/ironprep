use gpui::*;
use prep_core::scratchpad::{
    DEFAULT_CANVAS_ZOOM, MAX_CANVAS_ZOOM, MIN_CANVAS_ZOOM, ScratchElement, ScratchKind,
    ScratchPoint,
};

use super::ScratchpadView;
use super::pointer::DragState;
use super::toolbar::ScratchTool;

const MAX_UNDO_HISTORY: usize = 60;

impl ScratchpadView {
    pub(super) fn push_undo_snapshot(&mut self) {
        if self.undo_stack.len() >= MAX_UNDO_HISTORY {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(self.doc.clone());
        self.redo_stack.clear();
    }

    pub(super) fn undo(&mut self, cx: &mut Context<Self>) {
        let Some(prev) = self.undo_stack.pop() else {
            return;
        };
        let current = std::mem::replace(&mut self.doc, prev);
        self.redo_stack.push(current);
        self.selected_id = None;
        self.save_now(cx);
        cx.notify();
    }

    pub(super) fn redo(&mut self, cx: &mut Context<Self>) {
        let Some(next) = self.redo_stack.pop() else {
            return;
        };
        let current = std::mem::replace(&mut self.doc, next);
        self.undo_stack.push(current);
        self.selected_id = None;
        self.save_now(cx);
        cx.notify();
    }

    pub(super) fn clear_canvas(&mut self, cx: &mut Context<Self>) {
        if self.doc.elements.is_empty() {
            return;
        }
        self.push_undo_snapshot();
        self.doc.elements.clear();
        self.selected_id = None;
        self.save_now(cx);
        cx.notify();
    }

    pub(super) fn reset_viewport(&mut self, cx: &mut Context<Self>) {
        self.doc.viewport.pan_x = 0.0;
        self.doc.viewport.pan_y = 0.0;
        self.doc.viewport.zoom = DEFAULT_CANVAS_ZOOM;
        self.save_now(cx);
        cx.notify();
    }

    pub(super) fn zoom_canvas_center(&mut self, delta: f32, cx: &mut Context<Self>) {
        let bounds = self.canvas_bounds.get();
        let center = point(
            bounds.origin.x + bounds.size.width * 0.5,
            bounds.origin.y + bounds.size.height * 0.5,
        );
        self.zoom_canvas_at(delta, center, cx);
    }

    pub(super) fn zoom_canvas_at(
        &mut self,
        delta: f32,
        screen_pt: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let bounds = self.canvas_bounds.get();
        let old_zoom = self.doc.viewport.zoom;
        let new_zoom = (old_zoom + delta).clamp(MIN_CANVAS_ZOOM, MAX_CANVAS_ZOOM);
        if (new_zoom - old_zoom).abs() < f32::EPSILON {
            return;
        }
        let lx = f32::from(screen_pt.x - bounds.origin.x);
        let ly = f32::from(screen_pt.y - bounds.origin.y);
        let wx = self.doc.viewport.pan_x + lx / old_zoom;
        let wy = self.doc.viewport.pan_y + ly / old_zoom;
        self.doc.viewport.zoom = new_zoom;
        self.doc.viewport.pan_x = wx - lx / new_zoom;
        self.doc.viewport.pan_y = wy - ly / new_zoom;
        self.save_now(cx);
        cx.notify();
    }

    pub(super) fn build_shape_kind(
        &self,
        start: ScratchPoint,
        current: ScratchPoint,
    ) -> Option<ScratchKind> {
        let min_x = start.x.min(current.x);
        let min_y = start.y.min(current.y);
        let w = (current.x - start.x).abs();
        let h = (current.y - start.y).abs();
        let len_sq = (current.x - start.x).powi(2) + (current.y - start.y).powi(2);

        match self.tool {
            ScratchTool::Rect => (w >= 4.0 && h >= 4.0).then_some(ScratchKind::Rect {
                x: min_x,
                y: min_y,
                width: w,
                height: h,
                filled: self.filled,
            }),
            ScratchTool::Ellipse => (w >= 4.0 && h >= 4.0).then_some(ScratchKind::Ellipse {
                x: min_x,
                y: min_y,
                width: w,
                height: h,
                filled: self.filled,
            }),
            ScratchTool::Line => (len_sq >= 16.0).then_some(ScratchKind::Line {
                x1: start.x,
                y1: start.y,
                x2: current.x,
                y2: current.y,
            }),
            ScratchTool::Arrow => (len_sq >= 16.0).then_some(ScratchKind::Arrow {
                x1: start.x,
                y1: start.y,
                x2: current.x,
                y2: current.y,
            }),
            _ => None,
        }
    }

    pub(super) fn preview_element(&self) -> Option<ScratchElement> {
        match &self.drag {
            Some(DragState::DrawShape { start, current }) => self
                .build_shape_kind(*start, *current)
                .map(|kind| ScratchElement {
                    id: 0,
                    kind,
                    color: self.color,
                    stroke_width: self.stroke_width,
                }),
            Some(DragState::DrawPen { points }) => (!points.is_empty()).then(|| ScratchElement {
                id: 0,
                kind: ScratchKind::Pen {
                    points: points.clone(),
                },
                color: self.color,
                stroke_width: self.stroke_width,
            }),
            _ => None,
        }
    }
}
