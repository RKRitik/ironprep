use gpui::{
    App, BorderStyle, Bounds, Hsla, LineCap, LineJoin, PathBuilder, PathStyle, Pixels, Point,
    SharedString, StrokeOptions, TextAlign, TextRun, Window, point, px, quad, size,
};
use prep_core::scratchpad::{ScratchPoint, ScratchpadViewport};

use super::renderer::world_to_screen;

pub(super) fn stroke_builder(width_px: f32) -> PathBuilder {
    PathBuilder::default().with_style(PathStyle::Stroke(StrokeOptions {
        line_width: width_px.max(1.0),
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Default::default()
    }))
}

#[allow(clippy::too_many_arguments)]
pub(super) fn paint_ellipse(
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    filled: bool,
    color: Hsla,
    stroke_px: f32,
    origin: Point<Pixels>,
    vp: &ScratchpadViewport,
    window: &mut Window,
) {
    let rx = (width * 0.5).max(1.0);
    let ry = (height * 0.5).max(1.0);
    let cx_w = x + rx;
    let cy_w = y + ry;
    const K: f32 = 0.552_284_8;
    let kx = rx * K;
    let ky = ry * K;

    let add_curves = |pb: &mut PathBuilder| {
        pb.move_to(world_to_screen(vp, origin, cx_w + rx, cy_w));
        pb.cubic_bezier_to(
            world_to_screen(vp, origin, cx_w, cy_w + ry),
            world_to_screen(vp, origin, cx_w + rx, cy_w + ky),
            world_to_screen(vp, origin, cx_w + kx, cy_w + ry),
        );
        pb.cubic_bezier_to(
            world_to_screen(vp, origin, cx_w - rx, cy_w),
            world_to_screen(vp, origin, cx_w - kx, cy_w + ry),
            world_to_screen(vp, origin, cx_w - rx, cy_w + ky),
        );
        pb.cubic_bezier_to(
            world_to_screen(vp, origin, cx_w, cy_w - ry),
            world_to_screen(vp, origin, cx_w - rx, cy_w - ky),
            world_to_screen(vp, origin, cx_w - kx, cy_w - ry),
        );
        pb.cubic_bezier_to(
            world_to_screen(vp, origin, cx_w + rx, cy_w),
            world_to_screen(vp, origin, cx_w + kx, cy_w - ry),
            world_to_screen(vp, origin, cx_w + rx, cy_w - ky),
        );
        pb.close();
    };

    if filled {
        let mut fill_pb = PathBuilder::fill();
        add_curves(&mut fill_pb);
        if let Ok(path) = fill_pb.build() {
            window.paint_path(path, color.opacity(0.14));
        }
    }

    let mut stroke_pb = stroke_builder(stroke_px);
    add_curves(&mut stroke_pb);
    if let Ok(path) = stroke_pb.build() {
        window.paint_path(path, color);
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn paint_arrow(
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
    color: Hsla,
    stroke_px: f32,
    origin: Point<Pixels>,
    vp: &ScratchpadViewport,
    window: &mut Window,
) {
    let p1 = world_to_screen(vp, origin, x1, y1);
    let p2 = world_to_screen(vp, origin, x2, y2);

    let dx = f32::from(p2.x - p1.x);
    let dy = f32::from(p2.y - p1.y);
    let len = (dx * dx + dy * dy).sqrt();

    let mut shaft = stroke_builder(stroke_px);
    shaft.move_to(p1);
    shaft.line_to(p2);
    if let Ok(path) = shaft.build() {
        window.paint_path(path, color);
    }

    if len < 4.0 {
        return;
    }

    let ux = dx / len;
    let uy = dy / len;
    let head_len = (10.0 + stroke_px * 2.0).min(len * 0.55);
    let head_half = head_len * 0.45;
    let base_x = f32::from(p2.x) - ux * head_len;
    let base_y = f32::from(p2.y) - uy * head_len;
    let left = point(px(base_x - uy * head_half), px(base_y + ux * head_half));
    let right = point(px(base_x + uy * head_half), px(base_y - ux * head_half));

    let mut head = PathBuilder::fill();
    head.add_polygon(&[p2, left, right], true);
    if let Ok(path) = head.build() {
        window.paint_path(path, color);
    }
}

pub(super) fn paint_pen_stroke(
    points: &[ScratchPoint],
    color: Hsla,
    stroke_px: f32,
    origin: Point<Pixels>,
    vp: &ScratchpadViewport,
    window: &mut Window,
) {
    if points.is_empty() {
        return;
    }
    if points.len() == 1 {
        let p = world_to_screen(vp, origin, points[0].x, points[0].y);
        let r = stroke_px * 0.6;
        let dot = Bounds {
            origin: point(p.x - px(r), p.y - px(r)),
            size: size(px(r * 2.0), px(r * 2.0)),
        };
        window.paint_quad(quad(dot, px(r), color, px(0.0), color, BorderStyle::Solid));
        return;
    }

    let mut pb = stroke_builder(stroke_px);
    pb.move_to(world_to_screen(vp, origin, points[0].x, points[0].y));
    for idx in 1..points.len() {
        let prev = points[idx - 1];
        let curr = points[idx];
        let mid_x = (prev.x + curr.x) * 0.5;
        let mid_y = (prev.y + curr.y) * 0.5;
        pb.curve_to(
            world_to_screen(vp, origin, mid_x, mid_y),
            world_to_screen(vp, origin, prev.x, prev.y),
        );
    }
    if let Some(last) = points.last() {
        pb.line_to(world_to_screen(vp, origin, last.x, last.y));
    }
    if let Ok(path) = pb.build() {
        window.paint_path(path, color);
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn paint_text_block(
    wx: f32,
    wy: f32,
    text: &str,
    font_size: f32,
    color: Hsla,
    origin: Point<Pixels>,
    vp: &ScratchpadViewport,
    window: &mut Window,
    cx: &mut App,
) {
    let font_px = px((font_size * vp.zoom).clamp(8.0, 64.0));
    let line_height = px(f32::from(font_px) * 1.35);
    let font = window.text_style().font();

    for (line_ix, raw_line) in text.split('\n').enumerate() {
        let line: SharedString = raw_line.to_string().into();
        if line.is_empty() {
            continue;
        }
        let pos = world_to_screen(vp, origin, wx, wy + line_ix as f32 * font_size * 1.35);
        let run = TextRun {
            len: line.len(),
            font: font.clone(),
            color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let shaped = window.text_system().shape_line(line, font_px, &[run], None);
        let _ = shaped.paint(pos, line_height, TextAlign::Left, None, window, cx);
    }
}
