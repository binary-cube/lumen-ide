//! A diagram's lines and what's around them: edges and their arrows, the dot grid, labels placed clear of the cards.

use super::*;

/// How an edge is drawn: its color, dashed or not, its head, its thickness (logical
/// pixels at 100 %; [`EdgeStyle::LINE`] the usual one).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EdgeStyle {
    pub color: Rgba,
    pub dashed: bool,
    pub head: Head,
    pub width: f32,
}

impl EdgeStyle {
    /// The usual thickness.
    pub const LINE: f32 = 1.5;
}

/// An edge through screen `points` (its tip the last one, pointing `dir`), at scale `k`:
/// its segments, then its head.
pub fn edge(layer: &mut Layer, (points, dir): (&[Point], Dir), (k, style): (f32, EdgeStyle)) {
    let Some(&tip) = points.last() else { return };
    let w = (style.width * k).max(1.0);
    // A thick line's head grows with it (the usual one's stays as it was).
    let head = (10.0 * k).max(5.0).max(w * 2.2);
    let head_w = (11.0 * k).max(6.0).max(w * 2.6);
    // The line stops where the arrow begins.
    let mut line = points.to_vec();
    if let (Some(last), Head::Arrow { .. }) = (line.last_mut(), style.head) {
        match dir {
            Dir::Up => last.y += head,
            Dir::Down => last.y -= head,
            Dir::Right => last.x -= head,
            Dir::Left => last.x += head,
        }
    }
    for pair in line.windows(2) {
        segment(layer, (pair[0], pair[1]), (w, style.dashed, style.color));
    }
    // A thick line's bends filled (a thin one's are a pixel).
    if style.width > EdgeStyle::LINE && !style.dashed && line.len() > 2 {
        for p in &line[1..line.len() - 1] {
            layer
                .quad(Quad::filled(Rect::new((p.x - w / 2.0, p.y - w / 2.0), (w, w)), style.color));
        }
    }
    if let Head::Arrow { hollow } = style.head {
        arrow(layer, (tip, dir), (head, head_w, style.color, hollow));
    }
}

/// A legend's sample of `style`: a short line from `x0` to `x1` at `mid`, ending in its
/// arrow (logical sizes scaled by `ds`).
pub fn legend_sample(
    (layer, ds): (&mut Layer, &Ctx<'_>),
    ((x0, x1), mid): ((f32, f32), f32),
    style: EdgeStyle,
) {
    let px = |v: f32| ds.px(v);
    let w = px(style.width).max(1.0);
    match style.head {
        Head::Arrow { hollow } => {
            segment(
                layer,
                (Point::new(x0, mid), Point::new(x1 - px(7.0), mid)),
                (w, style.dashed, style.color),
            );
            arrow(
                layer,
                (Point::new(x1, mid), Dir::Right),
                (px(8.0), px(9.0), style.color, hollow),
            );
        }
        Head::None => {
            segment(
                layer,
                (Point::new(x0, mid), Point::new(x1, mid)),
                (w, style.dashed, style.color),
            );
        }
    }
}

/// The dot grid's spacing (logical pixels, on screen: it doesn't follow the zoom).
pub const DOT_GRID_STEP: f32 = 24.0;

/// A canvas's dot grid over `area`: the dots' spacing and size stay the same at any zoom
/// (only the cards zoom); the grid moves with the pan, anchored at `origin` (where the
/// diagram's (0, 0) is on screen). Faint, but readable in both themes.
pub fn dot_grid((layer, p): (&mut Layer, &Palette), (area, origin, scale): (Rect, Point, f32)) {
    let step = DOT_GRID_STEP * scale;
    let dot = (1.6 * scale).round().max(1.0);
    let color = p.text.with_alpha(0.14);
    let (x0, y0) = dot_grid_start(area, origin, step);
    let mut y = y0;
    while y < area.max_y() {
        let mut x = x0;
        while x < area.max_x() {
            layer.quad(
                Quad::filled(Rect::new((x.round(), y.round()), (dot, dot)), color)
                    .rounded(dot / 2.0),
            );
            x += step;
        }
        y += step;
    }
}

/// The grid's first dot in `area` (its top left), `step` screen pixels apart from `origin`.
pub fn dot_grid_start(area: Rect, origin: Point, step: f32) -> (f32, f32) {
    (
        area.min_x() + (origin.x - area.min_x()).rem_euclid(step),
        area.min_y() + (origin.y - area.min_y()).rem_euclid(step),
    )
}

/// An axis-aligned segment `a → b`, `w` thick, solid or dashed.
pub fn segment(layer: &mut Layer, (a, b): (Point, Point), (w, dashed, color): (f32, bool, Rgba)) {
    let (len, horizontal) = if (a.y - b.y).abs() < 0.5 {
        ((b.x - a.x).abs(), true)
    } else {
        ((b.y - a.y).abs(), false)
    };
    let (dash, gap) = if dashed { (w * 4.0, w * 3.0) } else { (len, 0.0) };
    let (x0, y0) = (a.x.min(b.x), a.y.min(b.y));
    let mut at = 0.0;
    while at < len {
        let piece = dash.min(len - at);
        let r = if horizontal {
            Rect::new((x0 + at, a.y - w / 2.0), (piece, w))
        } else {
            Rect::new((a.x - w / 2.0, y0 + at), (w, piece))
        };
        layer.quad(Quad::filled(r, color));
        at += dash + gap.max(0.0);
        if gap == 0.0 {
            break;
        }
    }
}

/// How far `p` is from the polyline through `points` (in their units).
pub fn distance_to_polyline(p: Point, points: &[Point]) -> f32 {
    let segment = |a: Point, b: Point| {
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let len2 = dx * dx + dy * dy;
        let t = if len2 > 0.0 {
            (((p.x - a.x) * dx + (p.y - a.y) * dy) / len2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (p.x - (a.x + t * dx)).hypot(p.y - (a.y + t * dy))
    };
    match points {
        [] => f32::INFINITY,
        [one] => (p.x - one.x).hypot(p.y - one.y),
        _ => points.windows(2).map(|w| segment(w[0], w[1])).fold(f32::INFINITY, f32::min),
    }
}

/// `r` grown by `by` on every side.
pub fn inflate(r: Rect, by: f32) -> Rect {
    Rect::new((r.min_x() - by, r.min_y() - by), (r.size.width + 2.0 * by, r.size.height + 2.0 * by))
}

/// `inner` wholly inside `outer`.
pub fn contains_rect(outer: Rect, inner: Rect) -> bool {
    inner.min_x() >= outer.min_x()
        && inner.min_y() >= outer.min_y()
        && inner.max_x() <= outer.max_x()
        && inner.max_y() <= outer.max_y()
}

/// `r` moved (not resized) inside `within` as far as it goes; a side that doesn't fit
/// starts where `within` does.
pub fn clamp_into(r: Rect, within: Rect) -> Rect {
    let x = r.min_x().min(within.max_x() - r.size.width).max(within.min_x());
    let y = r.min_y().min(within.max_y() - r.size.height).max(within.min_y());
    Rect::new((x, y), (r.size.width, r.size.height))
}

/// Where a label `size` (width, height) may go along an edge through `points`, best first
/// (the edge's own space): beside its segments, those that hold it first and the longest
/// first — over or under a horizontal one, right or left of a vertical one, `gap` off the
/// line so the line stays in view — at their middle, then nearer their ends.
pub fn label_spots(points: &[Point], size: (f32, f32), gap: f32) -> Vec<Rect> {
    let (w, h) = size;
    let mut segments: Vec<(Point, Point, bool, f32)> = points
        .windows(2)
        .filter(|s| s[0] != s[1])
        .map(|s| {
            let horizontal = (s[0].y - s[1].y).abs() < 0.5;
            let len = (s[1].x - s[0].x).abs() + (s[1].y - s[0].y).abs();
            // What the label leaves of it (negative: it overhangs).
            (s[0], s[1], horizontal, len - if horizontal { w } else { h })
        })
        .collect();
    segments.sort_by(|a, b| (b.3 >= 0.0).cmp(&(a.3 >= 0.0)).then(b.3.total_cmp(&a.3)));
    let mut spots = Vec::with_capacity(segments.len() * 10);
    for (a, b, horizontal, _) in segments {
        for t in [0.5, 0.3, 0.7, 0.15, 0.85] {
            let (cx, cy) = (a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
            if horizontal {
                spots.push(Rect::new((cx - w / 2.0, cy - gap - h), (w, h)));
                spots.push(Rect::new((cx - w / 2.0, cy + gap), (w, h)));
            } else {
                spots.push(Rect::new((cx + gap, cy - h / 2.0), (w, h)));
                spots.push(Rect::new((cx - gap - w, cy - h / 2.0), (w, h)));
            }
        }
    }
    spots
}

/// `r` overlaps none of `obstacles`.
pub fn clear_of(r: Rect, obstacles: &[Rect]) -> bool {
    obstacles.iter().all(|o| r.intersect(o).is_none())
}

/// Labels placed in their order (the most wanted first): each at its first spot clear of
/// `obstacles` (the cards) and of the labels placed before it; `None` for one without such
/// a spot (shown only when asked for: its edge under the mouse, or selected).
pub fn place_labels(spots: &[Vec<Rect>], obstacles: &[Rect]) -> Vec<Option<usize>> {
    let mut placed: Vec<Rect> = Vec::new();
    spots
        .iter()
        .map(|spots| {
            let chosen = spots.iter().position(|&r| clear_of(r, obstacles) && clear_of(r, &placed));
            if let Some(i) = chosen {
                placed.push(spots[i]);
            }
            chosen
        })
        .collect()
}

/// A triangle pointing `dir` with its tip at `tip`: `len` long, `width` at its base, drawn
/// as one-pixel strips (crisp at any zoom). Hollow: its inside is `fill`.
pub fn arrow(
    layer: &mut Layer,
    (tip, dir): (Point, Dir),
    (len, width, color, hollow): (f32, f32, Rgba, Option<Rgba>),
) {
    let mut strips = |len: f32, width: f32, offset: f32, color: Rgba| {
        let n = len.round().max(1.0) as usize;
        for i in 0..n {
            let t = (i as f32 + 0.5) / n as f32;
            let w = (width * t).max(1.0);
            let d = offset + i as f32;
            let r = match dir {
                Dir::Up => Rect::new((tip.x - w / 2.0, tip.y + d), (w, 1.0)),
                Dir::Down => Rect::new((tip.x - w / 2.0, tip.y - d - 1.0), (w, 1.0)),
                Dir::Right => Rect::new((tip.x - d - 1.0, tip.y - w / 2.0), (1.0, w)),
                Dir::Left => Rect::new((tip.x + d, tip.y - w / 2.0), (1.0, w)),
            };
            layer.quad(Quad::filled(r, color));
        }
    };
    strips(len, width, 0.0, color);
    if let Some(fill) = hollow {
        let border = (len * 0.2).max(2.0);
        strips(len - border * 1.6, width - border * 2.2, border * 1.3, fill);
    }
}
