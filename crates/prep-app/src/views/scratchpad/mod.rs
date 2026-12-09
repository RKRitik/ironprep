mod actions;
mod keyboard_scroll;
mod pointer;
mod renderer;
mod shapes;
mod text_edit;
mod toolbar;

use crate::state::AppState;
use gpui::prelude::FluentBuilder;
use gpui::*;
use gpui_component::input::Input;
use gpui_component::{ActiveTheme, Sizable, v_flex};
use pointer::DragState;
use prep_core::scratchpad::{ScratchColor, ScratchKind, ScratchStrokeWidth, ScratchpadDocument};
use renderer::paint_scratchpad;
use std::cell::Cell;
use std::rc::Rc;
use text_edit::ActiveTextInput;
use toolbar::{ScratchTool, ToolbarViewData, render_toolbar};

pub struct ScratchpadView {
    app_state: Entity<AppState>,
    active_slug: Option<String>,
    doc: ScratchpadDocument,
    undo_stack: Vec<ScratchpadDocument>,
    redo_stack: Vec<ScratchpadDocument>,
    tool: ScratchTool,
    color: ScratchColor,
    stroke_width: ScratchStrokeWidth,
    filled: bool,
    selected_id: Option<u64>,
    drag: Option<DragState>,
    space_held: bool,
    collapsed: bool,
    canvas_bounds: Rc<Cell<Bounds<Pixels>>>,
    focus_handle: FocusHandle,
    text_editor: Option<ActiveTextInput>,
}

impl ScratchpadView {
    pub fn new(app_state: Entity<AppState>, cx: &mut Context<Self>) -> Self {
        let mut view = Self {
            app_state,
            active_slug: None,
            doc: ScratchpadDocument::default(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            tool: ScratchTool::Rect,
            color: ScratchColor::Primary,
            stroke_width: ScratchStrokeWidth::Normal,
            filled: false,
            selected_id: None,
            drag: None,
            space_held: false,
            collapsed: false,
            canvas_bounds: Rc::new(Cell::new(Bounds::default())),
            focus_handle: cx.focus_handle(),
            text_editor: None,
        };
        view.sync_with_selected(cx);
        view
    }

    pub fn is_collapsed(&self) -> bool {
        self.collapsed
    }

    pub fn save_now(&self, cx: &App) {
        if let Some(slug) = &self.active_slug {
            self.app_state.read(cx).save_scratchpad_for(slug, &self.doc);
        }
    }

    pub(super) fn sync_with_selected(&mut self, cx: &App) {
        let selected_slug = self
            .app_state
            .read(cx)
            .selected_problem()
            .map(|b| b.slug.clone());
        if selected_slug == self.active_slug {
            return;
        }
        if let Some(prev_slug) = &self.active_slug {
            self.app_state
                .read(cx)
                .save_scratchpad_for(prev_slug, &self.doc);
        }
        self.active_slug = selected_slug.clone();
        self.doc = selected_slug
            .as_deref()
            .map(|slug| self.app_state.read(cx).load_scratchpad_for(slug))
            .unwrap_or_default();
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.selected_id = None;
        self.drag = None;
        self.text_editor = None;
    }

    fn toggle_collapsed(&mut self, cx: &mut Context<Self>) {
        self.collapsed = !self.collapsed;
        cx.notify();
    }

    fn set_tool(&mut self, tool: ScratchTool, window: &mut Window, cx: &mut Context<Self>) {
        if self.text_editor.is_some() {
            self.commit_text_edit(window, cx);
        }
        self.tool = tool;
        self.drag = None;
        if tool != ScratchTool::Select {
            self.selected_id = None;
        }
        cx.notify();
    }

    fn set_color(&mut self, color: ScratchColor, cx: &mut Context<Self>) {
        self.color = color;
        if let Some(sel_id) = self.selected_id
            && let Some(el) = self.doc.elements.iter().find(|e| e.id == sel_id)
            && el.color != color
        {
            self.push_undo_snapshot();
            if let Some(el_mut) = self.doc.elements.iter_mut().find(|e| e.id == sel_id) {
                el_mut.color = color;
            }
            self.save_now(cx);
        }
        cx.notify();
    }

    fn cycle_stroke(&mut self, cx: &mut Context<Self>) {
        self.stroke_width = self.stroke_width.next();
        if let Some(sel_id) = self.selected_id {
            self.push_undo_snapshot();
            if let Some(el_mut) = self.doc.elements.iter_mut().find(|e| e.id == sel_id) {
                el_mut.stroke_width = self.stroke_width;
            }
            self.save_now(cx);
        }
        cx.notify();
    }

    fn toggle_fill(&mut self, cx: &mut Context<Self>) {
        self.filled = !self.filled;
        if let Some(sel_id) = self.selected_id {
            self.push_undo_snapshot();
            if let Some(el_mut) = self.doc.elements.iter_mut().find(|e| e.id == sel_id) {
                match &mut el_mut.kind {
                    ScratchKind::Rect { filled, .. } | ScratchKind::Ellipse { filled, .. } => {
                        *filled = self.filled;
                    }
                    _ => {}
                }
            }
            self.save_now(cx);
        }
        cx.notify();
    }
}

impl Render for ScratchpadView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_with_selected(cx);

        let toolbar_data = ToolbarViewData {
            active_slug: self.active_slug.as_deref(),
            tool: self.tool,
            color: self.color,
            stroke: self.stroke_width,
            filled: self.filled,
            canvas_zoom: self.doc.viewport.zoom,
            element_count: self.doc.elements.len(),
            can_undo: !self.undo_stack.is_empty(),
            can_redo: !self.redo_stack.is_empty(),
            collapsed: self.collapsed,
        };

        let doc_snapshot = self.doc.clone();
        let preview = self.preview_element();
        let selected_id = self.selected_id;
        let bounds_cell = self.canvas_bounds.clone();
        let panning = matches!(self.drag, Some(DragState::Pan { .. }))
            || self.space_held
            || self.tool == ScratchTool::Hand;

        let text_overlay = self.text_editor.as_ref().map(|edit| {
            let b = self.canvas_bounds.get();
            let sx = (edit.world_pos.x - doc_snapshot.viewport.pan_x) * doc_snapshot.viewport.zoom;
            let sy = (edit.world_pos.y - doc_snapshot.viewport.pan_y) * doc_snapshot.viewport.zoom;
            let max_x = (f32::from(b.size.width) - 210.0).max(8.0);
            let max_y = (f32::from(b.size.height) - 38.0).max(8.0);
            (
                edit.input.clone(),
                px(sx.clamp(8.0, max_x)),
                px(sy.clamp(8.0, max_y)),
            )
        });

        v_flex()
            .id("scratchpad-root")
            .size_full()
            .min_h_0()
            .bg(cx.theme().background)
            .child(render_toolbar(toolbar_data, cx))
            .when(!self.collapsed, |col| {
                col.child(
                    div()
                        .id("scratchpad-canvas-surface")
                        .relative()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .overflow_hidden()
                        .track_focus(&self.focus_handle)
                        .map(|d| {
                            if panning {
                                if matches!(self.drag, Some(DragState::Pan { .. })) {
                                    d.cursor_grabbing()
                                } else {
                                    d.cursor_grab()
                                }
                            } else if self.tool == ScratchTool::Text {
                                d.cursor_text()
                            } else if self.tool == ScratchTool::Select {
                                d.cursor_pointer()
                            } else {
                                d.cursor_crosshair()
                            }
                        })
                        .on_mouse_down(MouseButton::Left, cx.listener(Self::on_canvas_mouse_down))
                        .on_mouse_down(MouseButton::Middle, cx.listener(Self::on_canvas_mouse_down))
                        .on_mouse_down(MouseButton::Right, cx.listener(Self::on_canvas_mouse_down))
                        .on_mouse_move(cx.listener(Self::on_canvas_mouse_move))
                        .on_mouse_up(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| this.on_canvas_mouse_up(cx)),
                        )
                        .on_mouse_up(
                            MouseButton::Middle,
                            cx.listener(|this, _, _, cx| this.on_canvas_mouse_up(cx)),
                        )
                        .on_mouse_up(
                            MouseButton::Right,
                            cx.listener(|this, _, _, cx| this.on_canvas_mouse_up(cx)),
                        )
                        .on_mouse_up_out(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| this.on_canvas_mouse_up(cx)),
                        )
                        .on_scroll(cx.listener(Self::on_canvas_scroll))
                        .on_key_down(cx.listener(Self::on_canvas_key_down))
                        .on_key_up(cx.listener(Self::on_canvas_key_up))
                        .child(
                            canvas(
                                move |bounds, _, _| bounds_cell.set(bounds),
                                move |bounds, (), window, cx| {
                                    paint_scratchpad(
                                        bounds,
                                        &doc_snapshot,
                                        preview.as_ref(),
                                        selected_id,
                                        window,
                                        cx,
                                    );
                                },
                            )
                            .size_full(),
                        )
                        .when_some(text_overlay, |surface, (input, x, y)| {
                            surface.child(
                                div()
                                    .absolute()
                                    .left(x)
                                    .top(y)
                                    .w(px(200.))
                                    .bg(cx.theme().popover)
                                    .rounded(cx.theme().radius)
                                    .shadow_md()
                                    .child(Input::new(&input).xsmall()),
                            )
                        })
                        .child(
                            div()
                                .absolute()
                                .right_2()
                                .bottom_1p5()
                                .px_1p5()
                                .py_0p5()
                                .rounded(px(4.))
                                .bg(cx.theme().popover.opacity(0.85))
                                .border_1()
                                .border_color(cx.theme().border)
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child("Scroll pan · Alt+Scroll zoom · Space+Drag hand"),
                        ),
                )
            })
    }
}
