use crate::state::AppState;
use gpui::*;
use gpui_component::button::Button;
use gpui_component::{ActiveTheme, Disableable, Sizable, StyledExt, h_flex, v_flex};
use prep_core::model::{ArchNode, ArchNodeKind, CanvasDocument, Viewport};
use std::cell::Cell;
use std::rc::Rc;

pub struct CanvasView {
    app_state: Entity<AppState>,
    active_slug: Option<String>,
    document: CanvasDocument,
    reference: Option<CanvasDocument>,
    show_reference: bool,
    selected: Option<String>,
    last_pointer: Option<Point<Pixels>>,
    bounds: Rc<Cell<Bounds<Pixels>>>,
}

impl CanvasView {
    pub fn new(app_state: Entity<AppState>, _window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut view = Self {
            app_state,
            active_slug: None,
            document: blank_canvas(),
            reference: None,
            show_reference: false,
            selected: None,
            last_pointer: None,
            bounds: Rc::new(Cell::new(Bounds::default())),
        };
        view.sync_problem(cx);
        view
    }

    pub fn sync_problem(&mut self, cx: &mut Context<Self>) {
        let Some(bundle) = self.app_state.read(cx).selected_problem().cloned() else {
            return;
        };
        if self.active_slug.as_deref() == Some(bundle.slug.as_str()) {
            return;
        }
        self.active_slug = Some(bundle.slug.clone());
        self.document = self
            .app_state
            .read(cx)
            .load_design_canvas(&bundle.slug)
            .or_else(|| match &bundle.content {
                prep_core::model::ProblemContent::SystemDesign { starter_canvas, .. } => {
                    Some(starter_canvas.clone())
                }
                _ => None,
            })
            .unwrap_or_else(blank_canvas);
        self.reference = self.app_state.read(cx).reference_canvas_for(&bundle.slug);
        self.selected = None;
    }

    fn save(&self, cx: &App) {
        if let Some(slug) = &self.active_slug {
            self.app_state
                .read(cx)
                .save_design_canvas(slug, &self.document);
        }
    }

    fn add_node(&mut self, kind: ArchNodeKind, cx: &mut Context<Self>) {
        let id = format!("node-{}", self.document.nodes.len() + 1);
        self.document.nodes.push(ArchNode {
            id: id.clone(),
            kind,
            label: "New component".into(),
            x: 80.0 + self.document.nodes.len() as f32 * 24.0,
            y: 80.0 + self.document.nodes.len() as f32 * 24.0,
            width: 160.0,
            height: 72.0,
            notes: String::new(),
        });
        self.selected = Some(id);
        self.save(cx);
        cx.notify();
    }
}

impl Render for CanvasView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let bounds = self.bounds.clone();
        let document = self.document.clone();
        let reference = self.reference.clone();
        let show_reference = self.show_reference;
        let selected = self.selected.clone();
        let read_only = show_reference;
        v_flex()
            .size_full()
            .min_h_0()
            .bg(cx.theme().background)
            .child(
                h_flex()
                    .h(px(38.))
                    .px_3()
                    .gap_2()
                    .items_center()
                    .bg(cx.theme().title_bar)
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(div().text_sm().font_semibold().child("Architecture canvas"))
                    .child(
                        Button::new("add-service")
                            .label("+ Service")
                            .small()
                            .disabled(read_only)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.add_node(ArchNodeKind::Service, cx)
                            })),
                    )
                    .child(
                        Button::new("add-cache")
                            .label("+ Cache")
                            .small()
                            .disabled(read_only)
                            .on_click(
                                cx.listener(|this, _, _, cx| {
                                    this.add_node(ArchNodeKind::Cache, cx)
                                }),
                            ),
                    )
                    .child(
                        Button::new("add-database")
                            .label("+ Database")
                            .small()
                            .disabled(read_only)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.add_node(ArchNodeKind::NoSQLDatabase, cx)
                            })),
                    )
                    .child(
                        Button::new("toggle-reference")
                            .label(if show_reference {
                                "Edit canvas"
                            } else {
                                "Reference solution"
                            })
                            .small()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.show_reference = !this.show_reference;
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .id("system-design-canvas")
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .on_mouse_down(MouseButton::Left, cx.listener(Self::mouse_down))
                    .on_mouse_down(MouseButton::Middle, cx.listener(Self::mouse_down))
                    .on_mouse_move(cx.listener(Self::mouse_move))
                    .on_mouse_up(MouseButton::Left, cx.listener(Self::mouse_up))
                    .on_mouse_up(MouseButton::Middle, cx.listener(Self::mouse_up))
                    .on_scroll(cx.listener(Self::scroll))
                    .child(
                        canvas(
                            move |b, _, _| bounds.set(b),
                            move |b, (), window, cx| {
                                paint(
                                    b,
                                    if show_reference {
                                        reference.as_ref().unwrap_or(&document)
                                    } else {
                                        &document
                                    },
                                    selected.as_deref(),
                                    window,
                                    cx,
                                )
                            },
                        )
                        .size_full(),
                    )
                    .child(
                        div()
                            .absolute()
                            .left_3()
                            .bottom_3()
                            .px_2()
                            .py_1()
                            .rounded(px(4.))
                            .bg(cx.theme().popover.opacity(0.9))
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(if read_only {
                                "Read-only reference solution"
                            } else {
                                "Drag components · Cmd+S saves canvas"
                            }),
                    ),
            )
    }
}

impl CanvasView {
    fn mouse_down(
        &mut self,
        event: &MouseDownEvent,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        self.last_pointer = Some(event.position);
        if event.button == MouseButton::Middle || self.show_reference {
            return;
        }
        let bounds = self.bounds.get();
        let zoom = self.document.viewport.zoom;
        let x =
            (f32::from(event.position.x - bounds.origin.x) / zoom) + self.document.viewport.pan_x;
        let y =
            (f32::from(event.position.y - bounds.origin.y) / zoom) + self.document.viewport.pan_y;
        self.selected = self
            .document
            .nodes
            .iter()
            .rev()
            .find(|node| {
                x >= node.x && x <= node.x + node.width && y >= node.y && y <= node.y + node.height
            })
            .map(|node| node.id.clone());
    }
    fn mouse_move(&mut self, event: &MouseMoveEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if self.show_reference {
            return;
        }
        let Some(last) = self.last_pointer else {
            return;
        };
        let dx = f32::from(event.position.x - last.x) / self.document.viewport.zoom;
        let dy = f32::from(event.position.y - last.y) / self.document.viewport.zoom;
        self.last_pointer = Some(event.position);
        if let Some(id) = &self.selected {
            if let Some(node) = self.document.nodes.iter_mut().find(|n| &n.id == id) {
                node.x += dx;
                node.y += dy;
                cx.notify();
            }
        }
    }
    fn mouse_up(&mut self, _event: &MouseUpEvent, _window: &mut Window, cx: &mut Context<Self>) {
        self.last_pointer = None;
        self.save(cx);
    }

    fn scroll(&mut self, event: &ScrollEvent, window: &mut Window, cx: &mut Context<Self>) {
        let delta = event.delta.pixel_delta(window.line_height());
        if event.modifiers.alt {
            self.document.viewport.zoom = (self.document.viewport.zoom
                + if f32::from(delta.y) > 0.0 { 0.1 } else { -0.1 })
            .clamp(0.4, 2.5);
        } else {
            self.document.viewport.pan_x -= f32::from(delta.x) / self.document.viewport.zoom;
            self.document.viewport.pan_y -= f32::from(delta.y) / self.document.viewport.zoom;
        }
        self.save(cx);
        cx.notify();
    }
}

fn blank_canvas() -> CanvasDocument {
    CanvasDocument {
        version: 1,
        viewport: Viewport {
            pan_x: 0.0,
            pan_y: 0.0,
            zoom: 1.0,
        },
        nodes: Vec::new(),
        edges: Vec::new(),
    }
}

pub fn paint(
    bounds: Bounds<Pixels>,
    document: &CanvasDocument,
    selected: Option<&str>,
    window: &mut Window,
    cx: &mut App,
) {
    window.paint_quad(fill(bounds, cx.theme().background));
    let zoom = document.viewport.zoom;
    let origin = bounds.origin;
    let screen = |x: f32, y: f32| {
        point(
            origin.x + px((x - document.viewport.pan_x) * zoom),
            origin.y + px((y - document.viewport.pan_y) * zoom),
        )
    };
    for edge in &document.edges {
        let (Some(from), Some(to)) = (
            document.nodes.iter().find(|n| n.id == edge.from_node),
            document.nodes.iter().find(|n| n.id == edge.to_node),
        ) else {
            continue;
        };
        let mut path = PathBuilder::default().with_style(PathStyle::Stroke(StrokeOptions {
            line_width: 1.5,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Default::default()
        }));
        path.move_to(screen(from.x + from.width, from.y + from.height / 2.0));
        path.line_to(screen(to.x, to.y + to.height / 2.0));
        if let Ok(path) = path.build() {
            window.paint_path(path, cx.theme().muted_foreground);
        }
    }
    for node in &document.nodes {
        let color = if selected == Some(node.id.as_str()) {
            cx.theme().primary
        } else {
            cx.theme().border
        };
        let area = Bounds {
            origin: screen(node.x, node.y),
            size: size(px(node.width * zoom), px(node.height * zoom)),
        };
        window.paint_quad(quad(
            area,
            px(8.),
            cx.theme().secondary,
            px(1.5),
            color,
            BorderStyle::Solid,
        ));
    }
}
