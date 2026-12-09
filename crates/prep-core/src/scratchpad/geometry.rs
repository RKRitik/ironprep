use super::model::{ScratchElement, ScratchKind};

impl ScratchElement {
    /// Returns `(min_x, min_y, max_x, max_y)` in world coordinates.
    pub fn bounds(&self) -> (f32, f32, f32, f32) {
        match &self.kind {
            ScratchKind::Rect {
                x,
                y,
                width,
                height,
                ..
            }
            | ScratchKind::Ellipse {
                x,
                y,
                width,
                height,
                ..
            } => normalize_box(*x, *y, *x + *width, *y + *height),
            ScratchKind::Line { x1, y1, x2, y2 } | ScratchKind::Arrow { x1, y1, x2, y2 } => {
                normalize_box(*x1, *y1, *x2, *y2)
            }
            ScratchKind::Pen { points } => {
                let Some(first) = points.first() else {
                    return (0.0, 0.0, 0.0, 0.0);
                };
                points.iter().fold(
                    (first.x, first.y, first.x, first.y),
                    |(min_x, min_y, max_x, max_y), pt| {
                        (
                            min_x.min(pt.x),
                            min_y.min(pt.y),
                            max_x.max(pt.x),
                            max_y.max(pt.y),
                        )
                    },
                )
            }
            ScratchKind::Text {
                x,
                y,
                text,
                font_size,
            } => {
                let width = (text.chars().count().max(2) as f32 * font_size * 0.62).max(32.0);
                let height = font_size * 1.45;
                (*x, *y, *x + width, *y + height)
            }
        }
    }

    pub fn hit_test(&self, wx: f32, wy: f32, tolerance: f32) -> bool {
        let tol = tolerance.max(self.stroke_width.pixels() * 0.75 + 3.0);
        match &self.kind {
            ScratchKind::Rect {
                x,
                y,
                width,
                height,
                filled,
            } => hit_rect(*x, *y, *width, *height, *filled, wx, wy, tol),
            ScratchKind::Ellipse {
                x,
                y,
                width,
                height,
                filled,
            } => hit_ellipse(*x, *y, *width, *height, *filled, wx, wy, tol),
            ScratchKind::Line { x1, y1, x2, y2 } | ScratchKind::Arrow { x1, y1, x2, y2 } => {
                point_to_segment_dist_sq(wx, wy, *x1, *y1, *x2, *y2) <= tol * tol
            }
            ScratchKind::Pen { points } => {
                if points.is_empty() {
                    return false;
                }
                if points.len() == 1 {
                    let dx = wx - points[0].x;
                    let dy = wy - points[0].y;
                    return dx * dx + dy * dy <= tol * tol;
                }
                points.windows(2).any(|pair| {
                    point_to_segment_dist_sq(wx, wy, pair[0].x, pair[0].y, pair[1].x, pair[1].y)
                        <= tol * tol
                })
            }
            ScratchKind::Text { .. } => {
                let (min_x, min_y, max_x, max_y) = self.bounds();
                wx >= min_x - tol && wx <= max_x + tol && wy >= min_y - tol && wy <= max_y + tol
            }
        }
    }

    pub fn translate(&mut self, dx: f32, dy: f32) {
        match &mut self.kind {
            ScratchKind::Rect { x, y, .. }
            | ScratchKind::Ellipse { x, y, .. }
            | ScratchKind::Text { x, y, .. } => {
                *x += dx;
                *y += dy;
            }
            ScratchKind::Line { x1, y1, x2, y2 } | ScratchKind::Arrow { x1, y1, x2, y2 } => {
                *x1 += dx;
                *y1 += dy;
                *x2 += dx;
                *y2 += dy;
            }
            ScratchKind::Pen { points } => {
                for pt in points {
                    pt.x += dx;
                    pt.y += dy;
                }
            }
        }
    }

    /// Resizes bounding-box shapes to `(min_x, min_y, max_x, max_y)`.
    pub fn resize_box(&mut self, min_x: f32, min_y: f32, max_x: f32, max_y: f32) {
        let (x0, y0, x1, y1) = normalize_box(min_x, min_y, max_x, max_y);
        if let ScratchKind::Rect {
            x,
            y,
            width,
            height,
            ..
        }
        | ScratchKind::Ellipse {
            x,
            y,
            width,
            height,
            ..
        } = &mut self.kind
        {
            *x = x0;
            *y = y0;
            *width = (x1 - x0).max(8.0);
            *height = (y1 - y0).max(8.0);
        }
    }
}

pub(super) fn normalize_box(x0: f32, y0: f32, x1: f32, y1: f32) -> (f32, f32, f32, f32) {
    (x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1))
}

#[allow(clippy::too_many_arguments)]
fn hit_rect(
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    filled: bool,
    wx: f32,
    wy: f32,
    tol: f32,
) -> bool {
    let (min_x, min_y, max_x, max_y) = normalize_box(x, y, x + width, y + height);
    let in_outer = wx >= min_x - tol && wx <= max_x + tol && wy >= min_y - tol && wy <= max_y + tol;
    if filled {
        return in_outer;
    }
    let in_inner = wx >= min_x + tol && wx <= max_x - tol && wy >= min_y + tol && wy <= max_y - tol;
    in_outer && !in_inner
}

#[allow(clippy::too_many_arguments)]
fn hit_ellipse(
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    filled: bool,
    wx: f32,
    wy: f32,
    tol: f32,
) -> bool {
    let (min_x, min_y, max_x, max_y) = normalize_box(x, y, x + width, y + height);
    let rx = ((max_x - min_x) * 0.5).max(1.0);
    let ry = ((max_y - min_y) * 0.5).max(1.0);
    let cx = min_x + rx;
    let cy = min_y + ry;
    let nx = (wx - cx) / (rx + tol);
    let ny = (wy - cy) / (ry + tol);
    let outer = nx * nx + ny * ny <= 1.0;
    if filled {
        return outer;
    }
    let irx = (rx - tol).max(0.0);
    let iry = (ry - tol).max(0.0);
    if irx <= 0.5 || iry <= 0.5 {
        return outer;
    }
    let inx = (wx - cx) / irx;
    let iny = (wy - cy) / iry;
    outer && (inx * inx + iny * iny >= 1.0)
}

fn point_to_segment_dist_sq(px: f32, py: f32, x1: f32, y1: f32, x2: f32, y2: f32) -> f32 {
    let dx = x2 - x1;
    let dy = y2 - y1;
    let len_sq = dx * dx + dy * dy;
    if len_sq <= f32::EPSILON {
        let ex = px - x1;
        let ey = py - y1;
        return ex * ex + ey * ey;
    }
    let t = (((px - x1) * dx + (py - y1) * dy) / len_sq).clamp(0.0, 1.0);
    let proj_x = x1 + t * dx;
    let proj_y = y1 + t * dy;
    let ex = px - proj_x;
    let ey = py - proj_y;
    ex * ex + ey * ey
}
