use crate::shortcuts::is_zoom_modifier;
use gpui::*;
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::{ActiveTheme, Sizable, StyledExt, h_flex, v_flex};
use prep_core::layout::MainPaneKind;
use std::rc::Rc;

use super::shell::ShellView;

#[derive(Clone)]
pub(super) struct DraggedPane {
    pub from_ix: usize,
    pub kind: MainPaneKind,
}

impl Render for DraggedPane {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        h_flex()
            .px_3()
            .py_1p5()
            .rounded(cx.theme().radius)
            .bg(cx.theme().popover)
            .border_1()
            .border_color(cx.theme().primary)
            .shadow_md()
            .text_xs()
            .font_semibold()
            .text_color(cx.theme().foreground)
            .child(format!("⋮⋮ {}", self.kind.label()))
    }
}

type ScrollZoomHandler = Rc<dyn Fn(f32, &mut Window, &mut App)>;

/// Zero-layout element placed first in `ShellView` so its `Capture`-phase scroll
/// listener runs before child `Editor` and `Scrollable` widgets.
pub(super) struct ScrollZoomCapture {
    handler: ScrollZoomHandler,
}

impl ScrollZoomCapture {
    pub fn new(handler: impl Fn(f32, &mut Window, &mut App) + 'static) -> Self {
        Self {
            handler: Rc::new(handler),
        }
    }
}

impl Element for ScrollZoomCapture {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let style = Style {
            size: size(px(0.).into(), px(0.).into()),
            ..Default::default()
        };
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        _window: &mut Window,
        _cx: &mut App,
    ) -> Self::PrepaintState {
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        _prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        _cx: &mut App,
    ) {
        let handler = self.handler.clone();
        window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
            if phase != DispatchPhase::Capture
                || !window.is_window_active()
                || !is_zoom_modifier(event.modifiers)
            {
                return;
            }
            let dy = f32::from(event.delta.pixel_delta(window.line_height()).y);
            if dy.abs() > 0.01 {
                handler(if dy > 0.0 { 1.0 } else { -1.0 }, window, cx);
                cx.stop_propagation();
            }
        });
    }
}

pub(super) fn render_pane_slot(
    slot_ix: usize,
    kind: MainPaneKind,
    content: AnyElement,
    cx: &mut Context<ShellView>,
) -> impl IntoElement {
    let header = h_flex()
        .id(SharedString::from(format!("pane-drag-hdr-{slot_ix}")))
        .justify_between()
        .h(px(26.))
        .px_2p5()
        .bg(cx.theme().tab_bar)
        .border_b_1()
        .border_color(cx.theme().border)
        .cursor_grab()
        .on_drag(
            DraggedPane {
                from_ix: slot_ix,
                kind,
            },
            |dragged, _offset, _window, cx| cx.new(|_| dragged.clone()),
        )
        .child(
            h_flex()
                .gap_1p5()
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child("⋮⋮"),
                )
                .child(
                    div()
                        .text_xs()
                        .font_medium()
                        .text_color(cx.theme().muted_foreground)
                        .child(kind.label()),
                ),
        )
        .child(
            h_flex()
                .gap_0p5()
                .child(
                    Button::new(SharedString::from(format!("pane-left-{slot_ix}")))
                        .label("←")
                        .ghost()
                        .xsmall()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if slot_ix > 0 {
                                this.reorder_pane(slot_ix, slot_ix - 1, cx);
                            }
                        })),
                )
                .child(
                    Button::new(SharedString::from(format!("pane-right-{slot_ix}")))
                        .label("→")
                        .ghost()
                        .xsmall()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if slot_ix < 2 {
                                this.reorder_pane(slot_ix, slot_ix + 1, cx);
                            }
                        })),
                ),
        );

    v_flex()
        .id(SharedString::from(format!("pane-drop-slot-{slot_ix}")))
        .size_full()
        .min_w_0()
        .min_h_0()
        .drag_over::<DraggedPane>(|style, _, _, cx| {
            style
                .border_2()
                .border_color(cx.theme().primary.opacity(0.65))
        })
        .on_drop(cx.listener(move |this, dragged: &DraggedPane, _, cx| {
            this.reorder_pane(dragged.from_ix, slot_ix, cx);
        }))
        .child(header)
        .child(div().flex_1().min_h_0().child(content))
}
