use gpui::{
    App, BorderStyle, Bounds, ContentMask, Hsla, Pixels, Point, Window, fill, point, px, quad, size,
};
use gpui_component::ActiveTheme;
use prep_core::scratchpad::{
    ScratchColor, ScratchElement, ScratchKind, ScratchPoint, ScratchpadDocument, ScratchpadViewport,
};

use super::shapes::{
    paint_arrow, paint_ellipse, paint_pen_stroke, paint_text_block, stroke_builder,
};

pub(super) fn theme_color(color: ScratchColor, cx: &App) -> Hsla {
    match color {
        ScratchColor::Default => cx.theme().foreground,
        ScratchColor::Primary => cx.theme().primary,
        ScratchColor::Info => cx.theme().info,
        ScratchColor::Success => cx.theme().success,
        ScratchColor::Warning => cx.theme().warning,
        ScratchColor::Danger => cx.theme().danger,
    }
}

pub(super) fn world_to_screen(
    vp: &ScratchpadViewport,
    origin: Point<Pixels>,
    wx: f32,
    wy: f32,
) -> Point<Pixels> {
    point(
        origin.x + px((wx - vp.pan_x) * vp.zoom),
        origin.y + px((wy - vp.pan_y) * vp.zoom),
    )
}

pub(super) fn screen_to_world(
    vp: &ScratchpadViewport,
    origin: Point<Pixels>,
    screen_pt: Point<Pixels>,
) -> ScratchPoint {
    let lx = f32::from(screen_pt.x - origin.x);
    let ly = f32::from(screen_pt.y - origin.y);
    ScratchPoint {
        x: vp.pan_x + lx / vp.zoom,
        y: vp.pan_y + ly / vp.zoom,
    }
}

pub(super) fn paint_scratchpad(
    bounds: Bounds<Pixels>,
    doc: &ScratchpadDocument,
    preview: Option<&ScratchElement>,
    selected_id: Option<u64>,
    window: &mut Window,
    cx: &mut App,
) {
    let bg = cx.theme().background;
    window.paint_quad(fill(bounds, bg));

    window.with_content_mask(Some(ContentMask { bounds }), |window| {
        paint_dot_grid(bounds, &doc.viewport, window, cx);

        for el in &doc.elements {
            paint_element(el, bounds.origin, &doc.viewport, window, cx);
        }

        if let Some(draft) = preview {
            paint_element(draft, bounds.origin, &doc.viewport, window, cx);
        }

        if let Some(sel_id) = selected_id
            && let Some(sel) = doc.elements.iter().find(|e| e.id == sel_id)
        {
            paint_selection_overlay(sel, bounds.origin, &doc.viewport, window, cx);
        }
    });
}

fn paint_dot_grid(bounds: Bounds<Pixels>, vp: &ScratchpadViewport, window: &mut Window, cx: &App) {
    let step = (24.0 * vp.zoom).clamp(12.0, 96.0);
    let dot_size = if vp.zoom >= 0.6 { 1.5 } else { 1.0 };
    let dot_color = cx.theme().muted_foreground.opacity(0.24);

    let offset_x = ((-vp.pan_x * vp.zoom).rem_euclid(step)) - step;
    let offset_y = ((-vp.pan_y * vp.zoom).rem_euclid(step)) - step;
    let width = f32::from(bounds.size.width);
    let height = f32::from(bounds.size.height);

    let mut y = offset_y;
    while y <= height {
        if y >= -dot_size {
            let mut x = offset_x;
            while x <= width {
                if x >= -dot_size {
                    let dot_bounds = Bounds {
                        origin: point(bounds.origin.x + px(x), bounds.origin.y + px(y)),
                        size: size(px(dot_size), px(dot_size)),
                    };
                    window.paint_quad(fill(dot_bounds, dot_color));
                }
                x += step;
            }
        }
        y += step;
    }
}

fn paint_element(
    el: &ScratchElement,
    origin: Point<Pixels>,
    vp: &ScratchpadViewport,
    window: &mut Window,
    cx: &mut App,
) {
    let color = theme_color(el.color, cx);
    let stroke_px = (el.stroke_width.pixels() * vp.zoom).clamp(1.0, 12.0);

    match &el.kind {
        ScratchKind::Rect {
            x,
            y,
            width,
            height,
            filled,
        } => {
            let p0 = world_to_screen(vp, origin, *x, *y);
            let w = (*width * vp.zoom).max(2.0);
            let h = (*height * vp.zoom).max(2.0);
            let radius = (8.0 * vp.zoom).clamp(2.0, (w.min(h)) * 0.25);
            let rect_bounds = Bounds {
                origin: p0,
                size: size(px(w), px(h)),
            };
            let bg = if *filled {
                color.opacity(0.14)
            } else {
                gpui::transparent_black()
            };
            window.paint_quad(quad(
                rect_bounds,
                px(radius),
                bg,
                px(stroke_px),
                color,
                BorderStyle::Solid,
            ));
        }
        ScratchKind::Ellipse {
            x,
            y,
            width,
            height,
            filled,
        } => {
            paint_ellipse(
                *x, *y, *width, *height, *filled, color, stroke_px, origin, vp, window,
            );
        }
        ScratchKind::Line { x1, y1, x2, y2 } => {
            let mut pb = stroke_builder(stroke_px);
            pb.move_to(world_to_screen(vp, origin, *x1, *y1));
            pb.line_to(world_to_screen(vp, origin, *x2, *y2));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        }
        ScratchKind::Arrow { x1, y1, x2, y2 } => {
            paint_arrow(*x1, *y1, *x2, *y2, color, stroke_px, origin, vp, window);
        }
        ScratchKind::Pen { points } => {
            paint_pen_stroke(points, color, stroke_px, origin, vp, window);
        }
        ScratchKind::Text {
            x,
            y,
            text,
            font_size,
        } => {
            paint_text_block(*x, *y, text, *font_size, color, origin, vp, window, cx);
        }
    }
}

fn paint_selection_overlay(
    el: &ScratchElement,
    origin: Point<Pixels>,
    vp: &ScratchpadViewport,
    window: &mut Window,
    cx: &App,
) {
    let accent = cx.theme().primary;
    let fill_bg = cx.theme().background;
    let (min_x, min_y, max_x, max_y) = el.bounds();
    let pad = 5.0 / vp.zoom;
    let p0 = world_to_screen(vp, origin, min_x - pad, min_y - pad);
    let p1 = world_to_screen(vp, origin, max_x + pad, max_y + pad);

    let box_bounds = Bounds {
        origin: p0,
        size: size(p1.x - p0.x, p1.y - p0.y),
    };
    window.paint_quad(quad(
        box_bounds,
        px(4.0),
        gpui::transparent_black(),
        px(1.25),
        accent,
        BorderStyle::Dashed,
    ));

    let draw_handle = |screen_pt: Point<Pixels>, window: &mut Window| {
        let r = 4.0;
        let hb = Bounds {
            origin: point(screen_pt.x - px(r), screen_pt.y - px(r)),
            size: size(px(r * 2.0), px(r * 2.0)),
        };
        window.paint_quad(quad(
            hb,
            px(2.0),
            fill_bg,
            px(1.5),
            accent,
            BorderStyle::Solid,
        ));
    };

    match &el.kind {
        ScratchKind::Rect { .. } | ScratchKind::Ellipse { .. } => {
            for (hx, hy) in [
                (min_x, min_y),
                (max_x, min_y),
                (min_x, max_y),
                (max_x, max_y),
            ] {
                draw_handle(world_to_screen(vp, origin, hx, hy), window);
            }
        }
        ScratchKind::Line { x1, y1, x2, y2 } | ScratchKind::Arrow { x1, y1, x2, y2 } => {
            draw_handle(world_to_screen(vp, origin, *x1, *y1), window);
            draw_handle(world_to_screen(vp, origin, *x2, *y2), window);
        }
        ScratchKind::Pen { .. } | ScratchKind::Text { .. } => {}
    }
}
