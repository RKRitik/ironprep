use gpui::prelude::FluentBuilder;
use gpui::*;
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::{ActiveTheme, Disableable, Sizable, StyledExt, h_flex, v_flex};
use prep_core::scratchpad::{ScratchColor, ScratchStrokeWidth};

use super::ScratchpadView;
use super::renderer::theme_color;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScratchTool {
    Select,
    Hand,
    Rect,
    Ellipse,
    Arrow,
    Line,
    Pen,
    Text,
    Eraser,
}

impl ScratchTool {
    pub const ALL: [Self; 9] = [
        Self::Select,
        Self::Hand,
        Self::Rect,
        Self::Ellipse,
        Self::Arrow,
        Self::Line,
        Self::Pen,
        Self::Text,
        Self::Eraser,
    ];

    pub fn id(&self) -> &'static str {
        match self {
            Self::Select => "select",
            Self::Hand => "hand",
            Self::Rect => "rect",
            Self::Ellipse => "ellipse",
            Self::Arrow => "arrow",
            Self::Line => "line",
            Self::Pen => "pen",
            Self::Text => "text",
            Self::Eraser => "eraser",
        }
    }

    pub fn glyph(&self) -> &'static str {
        match self {
            Self::Select => "Sel",
            Self::Hand => "Pan",
            Self::Rect => "□",
            Self::Ellipse => "○",
            Self::Arrow => "↗",
            Self::Line => "╱",
            Self::Pen => "✎",
            Self::Text => "T",
            Self::Eraser => "Del",
        }
    }

    pub fn tooltip(&self) -> &'static str {
        match self {
            Self::Select => "Select & Move (V)",
            Self::Hand => "Pan Canvas (H / Space+Drag)",
            Self::Rect => "Rectangle (R)",
            Self::Ellipse => "Ellipse (O)",
            Self::Arrow => "Arrow (A)",
            Self::Line => "Line (L)",
            Self::Pen => "Freehand Pen (P)",
            Self::Text => "Text Note (T)",
            Self::Eraser => "Eraser (E)",
        }
    }
}

pub(super) struct ToolbarViewData<'a> {
    pub active_slug: Option<&'a str>,
    pub tool: ScratchTool,
    pub color: ScratchColor,
    pub stroke: ScratchStrokeWidth,
    pub filled: bool,
    pub canvas_zoom: f32,
    pub element_count: usize,
    pub can_undo: bool,
    pub can_redo: bool,
    pub collapsed: bool,
}

pub(super) fn render_toolbar(
    data: ToolbarViewData<'_>,
    cx: &mut Context<ScratchpadView>,
) -> impl IntoElement {
    let zoom_pct = format!("{}%", (data.canvas_zoom * 100.0).round() as i32);
    let slug_note = data
        .active_slug
        .map(|s| format!("{s} ({} items)", data.element_count))
        .unwrap_or_else(|| "No problem".to_string());

    v_flex()
        .w_full()
        .bg(cx.theme().title_bar)
        .border_b_1()
        .border_color(cx.theme().border)
        .child(
            h_flex()
                .justify_between()
                .h(px(34.))
                .px_2p5()
                .gap_2()
                .child(
                    h_flex()
                        .gap_1p5()
                        .overflow_hidden()
                        .child(
                            Button::new("scratch-collapse-btn")
                                .label(if data.collapsed { "▸" } else { "▾" })
                                .ghost()
                                .xsmall()
                                .tooltip(if data.collapsed {
                                    "Expand Scratchpad"
                                } else {
                                    "Collapse Scratchpad"
                                })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.toggle_collapsed(cx);
                                })),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_semibold()
                                .text_color(cx.theme().foreground)
                                .child("Scratchpad"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .truncate()
                                .child(slug_note),
                        ),
                )
                .child(
                    h_flex()
                        .gap_1()
                        .flex_shrink_0()
                        .when(!data.collapsed, |row| {
                            row.child(
                                Button::new("scratch-undo-btn")
                                    .label("↶")
                                    .ghost()
                                    .xsmall()
                                    .disabled(!data.can_undo)
                                    .tooltip("Undo (Ctrl+Z)")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.undo(cx);
                                    })),
                            )
                            .child(
                                Button::new("scratch-redo-btn")
                                    .label("↷")
                                    .ghost()
                                    .xsmall()
                                    .disabled(!data.can_redo)
                                    .tooltip("Redo (Ctrl+Y)")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.redo(cx);
                                    })),
                            )
                            .child(
                                Button::new("scratch-zoom-out-btn")
                                    .label("−")
                                    .ghost()
                                    .xsmall()
                                    .tooltip("Zoom Out Canvas (Alt+Scroll)")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.zoom_canvas_center(-0.15, cx);
                                    })),
                            )
                            .child(
                                Button::new("scratch-zoom-reset-btn")
                                    .label(zoom_pct)
                                    .ghost()
                                    .xsmall()
                                    .tooltip("Reset View (Pan & Zoom)")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.reset_viewport(cx);
                                    })),
                            )
                            .child(
                                Button::new("scratch-zoom-in-btn")
                                    .label("+")
                                    .ghost()
                                    .xsmall()
                                    .tooltip("Zoom In Canvas (Alt+Scroll)")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.zoom_canvas_center(0.15, cx);
                                    })),
                            )
                            .child(
                                Button::new("scratch-clear-btn")
                                    .label("Clear")
                                    .ghost()
                                    .xsmall()
                                    .disabled(data.element_count == 0)
                                    .tooltip("Clear Scratchpad")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.clear_canvas(cx);
                                    })),
                            )
                        }),
                ),
        )
        .when(!data.collapsed, |col| {
            col.child(
                h_flex()
                    .justify_between()
                    .px_2p5()
                    .py_1()
                    .gap_2()
                    .flex_wrap()
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .child(h_flex().gap_0p5().flex_wrap().children(
                        ScratchTool::ALL.into_iter().map(|tool| {
                            let selected = tool == data.tool;
                            Button::new(SharedString::from(format!("scratch-tool-{}", tool.id())))
                                .label(tool.glyph())
                                .xsmall()
                                .tooltip(tool.tooltip())
                                .map(|b| if selected { b.primary() } else { b.ghost() })
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.set_tool(tool, window, cx);
                                }))
                        }),
                    ))
                    .child(
                        h_flex()
                            .gap_1()
                            .flex_shrink_0()
                            .children(ScratchColor::ALL.into_iter().map(|swatch| {
                                let is_active = swatch == data.color;
                                let c = theme_color(swatch, cx);
                                div()
                                    .id(SharedString::from(format!(
                                        "scratch-color-{}",
                                        swatch.label()
                                    )))
                                    .w(px(14.))
                                    .h(px(14.))
                                    .rounded_full()
                                    .bg(c)
                                    .border_2()
                                    .border_color(if is_active {
                                        cx.theme().foreground
                                    } else {
                                        cx.theme().border
                                    })
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.set_color(swatch, cx);
                                    }))
                            }))
                            .child(
                                Button::new("scratch-stroke-btn")
                                    .label(data.stroke.label())
                                    .outline()
                                    .xsmall()
                                    .tooltip("Cycle Stroke Width")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.cycle_stroke(cx);
                                    })),
                            )
                            .child(
                                Button::new("scratch-fill-btn")
                                    .label(if data.filled { "Fill" } else { "Line" })
                                    .xsmall()
                                    .tooltip("Toggle Shape Fill")
                                    .map(|b| {
                                        if data.filled {
                                            b.primary()
                                        } else {
                                            b.outline()
                                        }
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.toggle_fill(cx);
                                    })),
                            ),
                    ),
            )
        })
}
