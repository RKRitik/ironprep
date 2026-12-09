use gpui::*;
use prep_core::scratchpad::{ScratchElement, ScratchKind, ScratchPoint};

use super::ScratchpadView;
use super::renderer::screen_to_world;
use super::toolbar::ScratchTool;

#[derive(Debug, Clone)]
pub(super) enum DragState {
    Pan {
        last_screen: Point<Pixels>,
    },
    DrawShape {
        start: ScratchPoint,
        current: ScratchPoint,
    },
    DrawPen {
        points: Vec<ScratchPoint>,
    },
    MoveElement {
        id: u64,
        last_world: ScratchPoint,
        snapshot_saved: bool,
    },
    ResizeBox {
        id: u64,
        anchor: ScratchPoint,
        snapshot_saved: bool,
    },
    ResizeEndpoint {
        id: u64,
        moving_start: bool,
        snapshot_saved: bool,
    },
    Erase {
        snapshot_saved: bool,
    },
}

impl ScratchpadView {
    pub(super) fn on_canvas_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.focus_handle.focus(window, cx);
        if self.text_editor.is_some() {
            self.commit_text_edit(window, cx);
        }

        let bounds = self.canvas_bounds.get();
        let zoom = self.doc.viewport.zoom;
        let world = screen_to_world(&self.doc.viewport, bounds.origin, event.position);

        if event.button == MouseButton::Middle
            || event.button == MouseButton::Right
            || (event.button == MouseButton::Left
                && (self.tool == ScratchTool::Hand || self.space_held))
        {
            self.drag = Some(DragState::Pan {
                last_screen: event.position,
            });
            cx.notify();
            return;
        }

        if event.button != MouseButton::Left {
            return;
        }

        match self.tool {
            ScratchTool::Hand => {}
            ScratchTool::Select => {
                self.handle_select_down(world, zoom, event.click_count, window, cx)
            }
            ScratchTool::Rect | ScratchTool::Ellipse | ScratchTool::Arrow | ScratchTool::Line => {
                self.selected_id = None;
                self.drag = Some(DragState::DrawShape {
                    start: world,
                    current: world,
                });
                cx.notify();
            }
            ScratchTool::Pen => {
                self.selected_id = None;
                self.drag = Some(DragState::DrawPen {
                    points: vec![world],
                });
                cx.notify();
            }
            ScratchTool::Text => self.handle_text_down(world, zoom, window, cx),
            ScratchTool::Eraser => {
                self.selected_id = None;
                let mut saved = false;
                if let Some(id) = self.doc.hit_topmost(world.x, world.y, 10.0 / zoom) {
                    self.push_undo_snapshot();
                    saved = true;
                    self.doc.remove_element(id);
                    self.save_now(cx);
                }
                self.drag = Some(DragState::Erase {
                    snapshot_saved: saved,
                });
                cx.notify();
            }
        }
    }

    fn handle_select_down(
        &mut self,
        world: ScratchPoint,
        zoom: f32,
        click_count: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(sel_id) = self.selected_id
            && let Some(sel) = self.doc.elements.iter().find(|e| e.id == sel_id)
        {
            if let Some(drag) = hit_resize_handle(sel, world, zoom) {
                self.drag = Some(drag);
                cx.notify();
                return;
            }
            if click_count >= 2
                && let ScratchKind::Text { x, y, text, .. } = &sel.kind
            {
                self.begin_text_edit(
                    Some(sel_id),
                    ScratchPoint { x: *x, y: *y },
                    text.clone(),
                    window,
                    cx,
                );
                return;
            }
        }

        let hit = self.doc.hit_topmost(world.x, world.y, 8.0 / zoom);
        self.selected_id = hit;
        if let Some(id) = hit {
            if click_count >= 2
                && let Some(el) = self.doc.elements.iter().find(|e| e.id == id)
                && let ScratchKind::Text { x, y, text, .. } = &el.kind
            {
                self.begin_text_edit(
                    Some(id),
                    ScratchPoint { x: *x, y: *y },
                    text.clone(),
                    window,
                    cx,
                );
                return;
            }
            self.drag = Some(DragState::MoveElement {
                id,
                last_world: world,
                snapshot_saved: false,
            });
        }
        cx.notify();
    }

    fn handle_text_down(
        &mut self,
        world: ScratchPoint,
        zoom: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(id) = self.doc.hit_topmost(world.x, world.y, 8.0 / zoom)
            && let Some(el) = self.doc.elements.iter().find(|e| e.id == id)
            && let ScratchKind::Text { x, y, text, .. } = &el.kind
        {
            self.begin_text_edit(
                Some(id),
                ScratchPoint { x: *x, y: *y },
                text.clone(),
                window,
                cx,
            );
        } else {
            self.begin_text_edit(None, world, String::new(), window, cx);
        }
    }

    pub(super) fn on_canvas_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(drag) = self.drag.as_mut() else {
            return;
        };

        let bounds = self.canvas_bounds.get();
        let zoom = self.doc.viewport.zoom;
        let world = screen_to_world(&self.doc.viewport, bounds.origin, event.position);

        match drag {
            DragState::Pan { last_screen } => {
                let dx = f32::from(event.position.x - last_screen.x) / zoom;
                let dy = f32::from(event.position.y - last_screen.y) / zoom;
                self.doc.viewport.pan_x -= dx;
                self.doc.viewport.pan_y -= dy;
                *last_screen = event.position;
                cx.notify();
            }
            DragState::DrawShape { current, .. } => {
                *current = world;
                cx.notify();
            }
            DragState::DrawPen { points } => {
                let min_step = 2.5 / zoom;
                let append = points.last().is_none_or(|last| {
                    (world.x - last.x).powi(2) + (world.y - last.y).powi(2) >= min_step * min_step
                });
                if append {
                    points.push(world);
                    cx.notify();
                }
            }
            DragState::MoveElement {
                id,
                last_world,
                snapshot_saved,
            } => {
                let dx = world.x - last_world.x;
                let dy = world.y - last_world.y;
                if dx.abs() > 0.01 || dy.abs() > 0.01 {
                    let target_id = *id;
                    let needs_snap = !*snapshot_saved;
                    *snapshot_saved = true;
                    *last_world = world;
                    if needs_snap {
                        self.push_undo_snapshot();
                    }
                    self.doc.translate_element(target_id, dx, dy);
                    cx.notify();
                }
            }
            DragState::ResizeBox {
                id,
                anchor,
                snapshot_saved,
            } => {
                let target_id = *id;
                let anchor_pt = *anchor;
                let needs_snap = !*snapshot_saved;
                *snapshot_saved = true;
                if needs_snap {
                    self.push_undo_snapshot();
                }
                if let Some(el) = self.doc.elements.iter_mut().find(|e| e.id == target_id) {
                    el.resize_box(anchor_pt.x, anchor_pt.y, world.x, world.y);
                }
                cx.notify();
            }
            DragState::ResizeEndpoint {
                id,
                moving_start,
                snapshot_saved,
            } => {
                let target_id = *id;
                let is_start = *moving_start;
                let needs_snap = !*snapshot_saved;
                *snapshot_saved = true;
                if needs_snap {
                    self.push_undo_snapshot();
                }
                if let Some(el) = self.doc.elements.iter_mut().find(|e| e.id == target_id) {
                    match &mut el.kind {
                        ScratchKind::Line { x1, y1, x2, y2 }
                        | ScratchKind::Arrow { x1, y1, x2, y2 } => {
                            if is_start {
                                *x1 = world.x;
                                *y1 = world.y;
                            } else {
                                *x2 = world.x;
                                *y2 = world.y;
                            }
                        }
                        _ => {}
                    }
                }
                cx.notify();
            }
            DragState::Erase { snapshot_saved } => {
                if let Some(id) = self.doc.hit_topmost(world.x, world.y, 10.0 / zoom) {
                    let needs_snap = !*snapshot_saved;
                    *snapshot_saved = true;
                    if needs_snap {
                        self.push_undo_snapshot();
                    }
                    self.doc.remove_element(id);
                    cx.notify();
                }
            }
        }
    }

    pub(super) fn on_canvas_mouse_up(&mut self, cx: &mut Context<Self>) {
        let Some(drag) = self.drag.take() else {
            return;
        };

        match drag {
            DragState::Pan { .. } => self.save_now(cx),
            DragState::DrawShape { start, current } => {
                if let Some(kind) = self.build_shape_kind(start, current) {
                    self.push_undo_snapshot();
                    let id = self.doc.push_element(kind, self.color, self.stroke_width);
                    self.selected_id = Some(id);
                    self.save_now(cx);
                }
                cx.notify();
            }
            DragState::DrawPen { points } => {
                if !points.is_empty() {
                    self.push_undo_snapshot();
                    self.doc.push_element(
                        ScratchKind::Pen { points },
                        self.color,
                        self.stroke_width,
                    );
                    self.save_now(cx);
                }
                cx.notify();
            }
            DragState::MoveElement { snapshot_saved, .. }
            | DragState::ResizeBox { snapshot_saved, .. }
            | DragState::ResizeEndpoint { snapshot_saved, .. }
            | DragState::Erase { snapshot_saved } => {
                if snapshot_saved {
                    self.save_now(cx);
                }
                cx.notify();
            }
        }
    }
}

fn hit_resize_handle(el: &ScratchElement, world: ScratchPoint, zoom: f32) -> Option<DragState> {
    let tol_sq = (9.0 / zoom).powi(2);
    let near = |hx: f32, hy: f32| (world.x - hx).powi(2) + (world.y - hy).powi(2) <= tol_sq;

    match &el.kind {
        ScratchKind::Rect { .. } | ScratchKind::Ellipse { .. } => {
            let (min_x, min_y, max_x, max_y) = el.bounds();
            let corners = [
                ((min_x, min_y), (max_x, max_y)),
                ((max_x, min_y), (min_x, max_y)),
                ((min_x, max_y), (max_x, min_y)),
                ((max_x, max_y), (min_x, min_y)),
            ];
            for ((hx, hy), (ax, ay)) in corners {
                if near(hx, hy) {
                    return Some(DragState::ResizeBox {
                        id: el.id,
                        anchor: ScratchPoint { x: ax, y: ay },
                        snapshot_saved: false,
                    });
                }
            }
            None
        }
        ScratchKind::Line { x1, y1, x2, y2 } | ScratchKind::Arrow { x1, y1, x2, y2 } => {
            if near(*x1, *y1) {
                Some(DragState::ResizeEndpoint {
                    id: el.id,
                    moving_start: true,
                    snapshot_saved: false,
                })
            } else if near(*x2, *y2) {
                Some(DragState::ResizeEndpoint {
                    id: el.id,
                    moving_start: false,
                    snapshot_saved: false,
                })
            } else {
                None
            }
        }
        ScratchKind::Pen { .. } | ScratchKind::Text { .. } => None,
    }
}
