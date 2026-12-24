//! Mermaid's plots on axes or areas: an XY chart, a quadrant, a radar, a packet's bits, a treemap squarified.

use super::*;

use crate::mermaid::FRAME_STROKE;

/// A plot's value grid and a radar's (of the lines' color); a radar's area and a total's bar
/// (of their color).
const VALUE_GRID: f32 = 0.25;
const RADAR_GRID: f32 = 0.3;
const RADAR_FILL: f32 = 0.22;
const TOTAL_FILL: f32 = 0.12;

pub fn xychart(c: &XyChart, look: &Look, measure: &mut dyn Measure) -> Scene {
    let size = look.size * 0.88;
    let mut scene = Scene::default();
    let count = c.series.iter().map(|s| match s {
        Series::Bar(v) | Series::Line(v) => v.len(),
    });
    let count = count.max().unwrap_or(0).max(c.categories.len()).max(1);
    let categories = xy_categories(c, count);
    let (lo, hi) = value_range(c);
    let ticks = charts_model::scale::ticks_within(lo, hi, 6);
    let tick_w =
        ticks.iter().map(|t| text_size(measure, &number(*t), (size, false)).0).fold(0.0, f32::max);
    let cat_w =
        categories.iter().map(|t| text_size(measure, t, (size, false)).0).fold(0.0, f32::max);
    let line_h = size * 1.3;
    let top = if c.y_title.is_some() { line_h + 10.0 } else { 6.0 };
    let (plot_w, plot_h) = if c.horizontal {
        (560.0, (count as f32 * 34.0).clamp(200.0, 520.0))
    } else {
        ((count as f32 * 56.0).clamp(320.0, 760.0), 300.0)
    };
    let left = if c.horizontal { cat_w } else { tick_w } + 12.0;
    let plot = Rect::new((left, top), (plot_w, plot_h));
    let band = if c.horizontal { plot_h } else { plot_w } / count as f32;
    let xp = XyPlot { plot, lo, span: (hi - lo).max(f64::EPSILON), horizontal: c.horizontal };
    paint_value_grid(&mut scene, (&xp, &ticks, count as f32 * band), (look, size, line_h));
    let axis = Line::solid(look.line, 1.3);
    scene.polyline(
        &[
            Point::new(plot.min_x(), plot.min_y()),
            Point::new(plot.min_x(), plot.max_y()),
            Point::new(plot.max_x(), plot.max_y()),
        ],
        axis,
    );
    paint_categories(&mut scene, (&xp, &categories, band), (look, size, line_h));
    paint_xy_series(&mut scene, (c, look), (&xp, band, (lo, hi)));
    let mut bottom = plot.max_y() + line_h * 1.6;
    // The axes' titles: the categories' under (or over) their axis, the values' over theirs.
    let (cat_title, value_title) = (c.x_title.as_deref(), c.y_title.as_deref());
    let (under, over) =
        if c.horizontal { (value_title, cat_title) } else { (cat_title, value_title) };
    if let Some(t) = under {
        scene.text(text(
            (Point::new(plot.center().x, bottom + line_h * 0.3), t),
            (size, look.text, true),
            Anchor::Middle,
        ));
        bottom += line_h * 1.4;
    }
    if let Some(t) = over {
        scene.text(text(
            (Point::new(4.0, top - line_h * 0.7), t),
            (size, look.text, true),
            Anchor::Start,
        ));
    }
    scene.width = plot.max_x() + 12.0;
    scene.height = bottom;
    scene
}

/// The plot's area and its value axis: where a place is, along the categories (pixels from
/// their axis' start) at a value.
struct XyPlot {
    plot: Rect,
    lo: f64,
    span: f64,
    horizontal: bool,
}

impl XyPlot {
    fn at(&self, along: f32, v: f64) -> Point {
        let share = ((v - self.lo) / self.span) as f32;
        if self.horizontal {
            Point::new(self.plot.min_x() + share * self.plot.size.width, self.plot.min_y() + along)
        } else {
            Point::new(self.plot.min_x() + along, self.plot.max_y() - share * self.plot.size.height)
        }
    }
}

/// The categories: named, or numbers over the x range, else counted.
fn xy_categories(c: &XyChart, count: usize) -> Vec<String> {
    if !c.categories.is_empty() {
        c.categories.clone()
    } else if let Some((a, b)) = c.x_range {
        (0..count).map(|i| number(a + (b - a) * i as f64 / (count.max(2) - 1) as f64)).collect()
    } else {
        (1..=count).map(|i| i.to_string()).collect()
    }
}

/// The values' range: the chart's own, else from zero (or below) to a little over the most.
fn value_range(c: &XyChart) -> (f64, f64) {
    let values = c.series.iter().flat_map(|s| match s {
        Series::Bar(v) | Series::Line(v) => v.iter().copied(),
    });
    let (min, max) =
        values.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(v), b.max(v)));
    c.y_range.unwrap_or_else(|| {
        if !min.is_finite() {
            (0.0, 1.0)
        } else {
            let lo = min.min(0.0);
            let hi = if max > lo { max + (max - lo) * 0.08 } else { lo + 1.0 };
            (lo, hi)
        }
    })
}

/// The grid and the value axis' ticks (`across`: the categories' whole length).
fn paint_value_grid(
    scene: &mut Scene,
    (xp, ticks, across): (&XyPlot, &[f64], f32),
    (look, size, line_h): (&Look, f32, f32),
) {
    let grid = Line::solid(look.line.with_alpha(VALUE_GRID), 1.0);
    for t in ticks {
        let (a, b) = (xp.at(0.0, *t), xp.at(across, *t));
        scene.polyline(&[a, b], grid);
        let label = number(*t);
        if xp.horizontal {
            scene.text(text(
                (Point::new(a.x, xp.plot.max_y() + line_h * 0.8), &label),
                (size, look.muted, false),
                Anchor::Middle,
            ));
        } else {
            scene.text(text(
                (Point::new(a.x - 6.0, a.y), &label),
                (size, look.muted, false),
                Anchor::End,
            ));
        }
    }
}

/// The categories' labels, each in the middle of its band.
fn paint_categories(
    scene: &mut Scene,
    (xp, categories, band): (&XyPlot, &[String], f32),
    (look, size, line_h): (&Look, f32, f32),
) {
    for (i, name) in categories.iter().enumerate() {
        let mid = band * (i as f32 + 0.5);
        if xp.horizontal {
            scene.text(text(
                (Point::new(xp.plot.min_x() - 6.0, xp.plot.min_y() + mid), name),
                (size, look.text, false),
                Anchor::End,
            ));
        } else {
            scene.text(text(
                (Point::new(xp.plot.min_x() + mid, xp.plot.max_y() + line_h * 0.8), name),
                (size, look.text, false),
                Anchor::Middle,
            ));
        }
    }
}

/// Bars side by side in each band, lines over them (dotted at their values).
fn paint_xy_series(
    scene: &mut Scene,
    (c, look): (&XyChart, &Look),
    (xp, band, (lo, hi)): (&XyPlot, f32, (f64, f64)),
) {
    let bars: Vec<&Vec<f64>> = c
        .series
        .iter()
        .filter_map(|s| if let Series::Bar(v) = s { Some(v) } else { None })
        .collect();
    let base = lo.max(0.0).min(hi);
    let group = band * 0.72;
    let bar = group / bars.len().max(1) as f32;
    for (b, values) in bars.iter().enumerate() {
        let color = series(look, b);
        for (i, v) in values.iter().enumerate() {
            let start = band * i as f32 + (band - group) / 2.0 + bar * b as f32;
            let r = between(xp.at(start + 1.0, base), xp.at(start + bar - 1.0, v.clamp(lo, hi)));
            scene.rect((r, 2.0), (Some(color.mix(look.background, 0.15)), None));
        }
    }
    let mut line_i = bars.len();
    for s in &c.series {
        let Series::Line(values) = s else { continue };
        let color = series(look, line_i);
        line_i += 1;
        let points: Vec<Point> = values
            .iter()
            .enumerate()
            .map(|(i, v)| xp.at(band * (i as f32 + 0.5), v.clamp(lo, hi)))
            .collect();
        scene.polyline(&points, Line::solid(color, 2.2));
        for p in &points {
            circle(scene, (*p, 3.5), (Some(color), None));
        }
    }
}

// ---- quadrant chart ----

pub fn quadrant(q: &Quadrant, look: &Look, measure: &mut dyn Measure) -> Scene {
    let size = look.size * 0.9;
    let mut scene = Scene::default();
    let side = 420.0f32;
    let left =
        [&q.y.0, &q.y.1].iter().map(|t| text_size(measure, t, (size, false)).0).fold(0.0, f32::max)
            + 14.0;
    let plot = Rect::new((left, 4.0), (side, side));
    let half = side / 2.0;
    // Quadrants 1 (top right), 2 (top left), 3 (bottom left), 4 (bottom right).
    let corners = [
        (plot.min_x() + half, plot.min_y()),
        (plot.min_x(), plot.min_y()),
        (plot.min_x(), plot.min_y() + half),
        (plot.min_x() + half, plot.min_y() + half),
    ];
    let tints = [0.22, 0.14, 0.08, 0.14];
    for (i, (x, y)) in corners.iter().enumerate() {
        let r = Rect::new((*x, *y), (half, half));
        scene.rect((r, 0.0), (Some(look.background.mix(look.accent, tints[i])), None));
        if !q.quadrants[i].is_empty() {
            let label =
                super::super::charts::wrap(measure, &q.quadrants[i], (size * 1.05, half - 24.0));
            let lines = label.lines().count().max(1) as f32;
            let at = Point::new(r.center().x, r.min_y() + 14.0 + lines * size * 0.65);
            label_texts(&mut scene, (&label, at), (size * 1.05, look.text, true));
        }
    }
    let line = Line::solid(look.line.with_alpha(FRAME_STROKE), 1.0);
    scene.rect((plot, 0.0), (None, Some(line)));
    scene.polyline(
        &[Point::new(plot.center().x, plot.min_y()), Point::new(plot.center().x, plot.max_y())],
        line,
    );
    scene.polyline(
        &[Point::new(plot.min_x(), plot.center().y), Point::new(plot.max_x(), plot.center().y)],
        line,
    );
    // The axes' ends: x under each half, y beside each half.
    let below = plot.max_y() + size * 1.1;
    scene.text(text(
        (Point::new(plot.min_x() + half / 2.0, below), &q.x.0),
        (size, look.muted, false),
        Anchor::Middle,
    ));
    scene.text(text(
        (Point::new(plot.max_x() - half / 2.0, below), &q.x.1),
        (size, look.muted, false),
        Anchor::Middle,
    ));
    scene.text(text(
        (Point::new(plot.min_x() - 8.0, plot.max_y() - half / 2.0), &q.y.0),
        (size, look.muted, false),
        Anchor::End,
    ));
    scene.text(text(
        (Point::new(plot.min_x() - 8.0, plot.min_y() + half / 2.0), &q.y.1),
        (size, look.muted, false),
        Anchor::End,
    ));
    for (name, x, y) in &q.points {
        let p = Point::new(
            plot.min_x() + x.clamp(0.0, 1.0) as f32 * side,
            plot.max_y() - y.clamp(0.0, 1.0) as f32 * side,
        );
        circle(&mut scene, (p, 5.5), (Some(look.accent), Some(Line::solid(look.background, 1.2))));
        scene.text(text(
            (Point::new(p.x, p.y + 15.0), name),
            (size * 0.92, look.text, false),
            Anchor::Middle,
        ));
    }
    scene.width = plot.max_x() + 8.0;
    scene.height = below + size;
    scene
}

// ---- radar ----

pub fn radar(r: &Radar, look: &Look, measure: &mut dyn Measure) -> Scene {
    let size = look.size * 0.9;
    let mut scene = Scene::default();
    let n = r.axes.len().max(1);
    let radius = 150.0f32;
    let label_w =
        r.axes.iter().map(|(_, l)| text_size(measure, l, (size, false)).0).fold(0.0, f32::max);
    let c = Point::new(label_w + radius + 18.0, radius + size * 1.6 + 6.0);
    let angle =
        |i: usize| -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * i as f32 / n as f32;
    let at = |i: usize, share: f32| {
        let a = angle(i);
        Point::new(c.x + radius * share * a.cos(), c.y + radius * share * a.sin())
    };
    let max = r.max.unwrap_or_else(|| {
        r.curves.iter().flat_map(|(_, v)| v.iter().copied()).fold(0.0, f64::max)
    });
    let span = (max - r.min).max(f64::EPSILON);
    let grid = Line::solid(look.line.with_alpha(RADAR_GRID), 1.0);
    for level in 1..=5 {
        let share = level as f32 / 5.0;
        let points: Vec<Point> = (0..n).map(|i| at(i, share)).collect();
        if n >= 3 {
            scene.path(scene::polygon(&points), None, Some(grid));
        } else {
            circle(&mut scene, (c, radius * share), (None, Some(grid)));
        }
    }
    for (i, (_, label)) in r.axes.iter().enumerate() {
        scene.polyline(&[c, at(i, 1.0)], grid);
        let p = at(i, 1.0);
        let a = angle(i);
        let (dx, dy) = (a.cos(), a.sin());
        let anchor = if dx > 0.2 {
            Anchor::Start
        } else if dx < -0.2 {
            Anchor::End
        } else {
            Anchor::Middle
        };
        let at = Point::new(p.x + dx * 10.0, p.y + dy * (10.0 + size * 0.5));
        scene.text(text((at, label), (size, look.text, false), anchor));
    }
    for (k, (_, values)) in r.curves.iter().enumerate() {
        let color = series(look, k);
        let points: Vec<Point> = (0..n)
            .map(|i| {
                at(
                    i,
                    ((values.get(i).copied().unwrap_or(r.min) - r.min) / span).clamp(0.0, 1.0)
                        as f32,
                )
            })
            .collect();
        scene.path(
            scene::polygon(&points),
            Some(color.with_alpha(RADAR_FILL)),
            Some(Line::solid(color, 2.0)),
        );
        for p in &points {
            circle(&mut scene, (*p, 3.0), (Some(color), None));
        }
    }
    // The curves' legend, beside.
    let lx = c.x + radius + label_w + 28.0;
    let row = size * 1.7;
    let mut right = c.x + radius + label_w + 12.0;
    for (k, (name, _)) in r.curves.iter().enumerate() {
        let y = c.y - radius + row * k as f32;
        scene.rect((Rect::new((lx, y - 7.0), (14.0, 14.0)), 3.0), (Some(series(look, k)), None));
        scene.text(text((Point::new(lx + 22.0, y), name), (size, look.text, false), Anchor::Start));
        right = right.max(lx + 22.0 + text_size(measure, name, (size, false)).0);
    }
    scene.width = right + 4.0;
    scene.height = c.y + radius + size * 1.6 + 6.0;
    scene
}

// ---- packet ----

/// Bits on a row.
pub(super) const BITS: u32 = 32;

pub fn packet(p: &Packet, look: &Look, measure: &mut dyn Measure) -> Scene {
    let size = look.size * 0.88;
    let small = size * 0.78;
    let mut scene = Scene::default();
    let bit = 30.0f32;
    let row_h = 36.0f32;
    let numbers = small * 1.3;
    let row_y = |row: u32| row as f32 * (row_h + numbers) + numbers;
    let mut rows = 0;
    for (i, (start, end, name)) in p.fields.iter().enumerate() {
        let (start, end) = (*start.min(end), *end.max(start));
        // A field over several rows: one box on each.
        let mut a = start;
        while a <= end {
            let row = a / BITS;
            let b = end.min(row * BITS + BITS - 1);
            let x0 = (a % BITS) as f32 * bit;
            let r = Rect::new((x0, row_y(row)), ((b - a + 1) as f32 * bit, row_h));
            let fill = look.fill.mix(series(look, i), 0.08);
            scene.rect((r, 2.0), (Some(fill), Some(Line::solid(look.stroke, 1.1))));
            // Too wide for its box: smaller, then on lines.
            let room = r.size.width - 6.0;
            let fits = |m: &mut dyn Measure, s: f32| text_size(m, name, (s, false)).0 <= room;
            let (label, at) = if fits(measure, size) {
                (name.clone(), size)
            } else if fits(measure, small) {
                (name.clone(), small)
            } else {
                (super::super::charts::wrap(measure, name, (small, room)), small)
            };
            label_texts(&mut scene, (&label, r.center()), (at, look.text, false));
            let ny = r.min_y() - numbers * 0.45;
            scene.text(text(
                (Point::new(r.min_x() + 2.0, ny), &a.to_string()),
                (small, look.muted, false),
                Anchor::Start,
            ));
            if b != a {
                scene.text(text(
                    (Point::new(r.max_x() - 2.0, ny), &b.to_string()),
                    (small, look.muted, false),
                    Anchor::End,
                ));
            }
            rows = rows.max(row + 1);
            a = b + 1;
        }
    }
    scene.width = BITS as f32 * bit;
    scene.height = row_y(rows.max(1)) - numbers + 4.0;
    scene
}

// ---- treemap ----

pub fn treemap(t: &Treemap, look: &Look, measure: &mut dyn Measure) -> Scene {
    let size = look.size * 0.88;
    let mut scene = Scene::default();
    let mut totals = vec![0.0f64; t.nodes.len()];
    fn total(t: &Treemap, n: usize, out: &mut [f64]) -> f64 {
        let own = t.nodes[n].value.unwrap_or(0.0).max(0.0);
        let sum: f64 = t.nodes[n].children.clone().into_iter().map(|c| total(t, c, out)).sum();
        out[n] = if t.nodes[n].children.is_empty() { own } else { sum.max(own) };
        out[n]
    }
    for &r in &t.roots {
        total(t, r, &mut totals);
    }
    let area = Rect::new((0.0, 0.0), (760.0, 460.0));
    let mut stack: Vec<(Vec<usize>, Rect, usize, usize)> = vec![(t.roots.clone(), area, 0, 0)];
    while let Some((items, rect, depth, color)) = stack.pop() {
        let placed = squarify(&items, &totals, rect);
        for (k, (n, r)) in placed.into_iter().enumerate() {
            let color = if depth == 0 { k } else { color };
            let node = &t.nodes[n];
            let r = Rect::new(
                (r.min_x() + 2.0, r.min_y() + 2.0),
                ((r.size.width - 4.0).max(0.0), (r.size.height - 4.0).max(0.0)),
            );
            if r.size.width < 2.0 || r.size.height < 2.0 {
                continue;
            }
            let hue = series(look, color);
            let header = size * 1.6;
            if node.children.is_empty() {
                scene.rect(
                    (r, 3.0),
                    (Some(hue.mix(look.background, 0.2 + 0.12 * depth as f32)), None),
                );
                let label = format!("{}\n{}", node.text, number(totals[n]));
                let (w, h) = text_size(measure, &label, (size, false));
                if w <= r.size.width - 6.0 && h <= r.size.height - 4.0 {
                    label_texts(&mut scene, (&label, r.center()), (size, look.background, false));
                } else if text_size(measure, &node.text, (size, false)).0 <= r.size.width - 6.0
                    && size * 1.3 <= r.size.height
                {
                    label_texts(
                        &mut scene,
                        (&node.text, r.center()),
                        (size, look.background, false),
                    );
                }
            } else {
                scene.rect(
                    (r, 3.0),
                    (
                        Some(hue.with_alpha(TOTAL_FILL)),
                        Some(Line::solid(hue.mix(look.background, 0.3), 1.0)),
                    ),
                );
                if r.size.height > header * 1.5 {
                    let title = format!("{}  {}", node.text, number(totals[n]));
                    scene.text(text(
                        (Point::new(r.min_x() + 6.0, r.min_y() + header / 2.0), &title),
                        (size, look.text, true),
                        Anchor::Start,
                    ));
                    let inner = Rect::new(
                        (r.min_x() + 4.0, r.min_y() + header),
                        (r.size.width - 8.0, r.size.height - header - 4.0),
                    );
                    stack.push((node.children.clone(), inner, depth + 1, color));
                }
            }
        }
    }
    scene.width = area.size.width;
    scene.height = area.size.height;
    scene
}

/// The squarified treemap: `items` (by `value`) into `rect`, in rows whose boxes are as
/// square as they can be.
pub(super) fn squarify(items: &[usize], value: &[f64], rect: Rect) -> Vec<(usize, Rect)> {
    let mut items: Vec<usize> = items.iter().copied().filter(|&i| value[i] > 0.0).collect();
    items.sort_by(|&a, &b| value[b].partial_cmp(&value[a]).unwrap_or(std::cmp::Ordering::Equal));
    let sum: f64 = items.iter().map(|&i| value[i]).sum();
    if sum <= 0.0 {
        return Vec::new();
    }
    let scale = f64::from(rect.size.width) * f64::from(rect.size.height) / sum;
    let mut out = Vec::new();
    let mut free = rect;
    let mut i = 0;
    while i < items.len() {
        let short = f64::from(free.size.width.min(free.size.height));
        let worst = |row: &[usize]| {
            let areas: Vec<f64> = row.iter().map(|&k| value[k] * scale).collect();
            let s: f64 = areas.iter().sum();
            let (mx, mn) =
                areas.iter().fold((0.0f64, f64::INFINITY), |(a, b), &v| (a.max(v), b.min(v)));
            (short * short * mx / (s * s)).max(s * s / (short * short * mn))
        };
        let mut end = i + 1;
        while end < items.len() && worst(&items[i..=end]) <= worst(&items[i..end]) {
            end += 1;
        }
        let row = &items[i..end];
        let area: f64 = row.iter().map(|&k| value[k] * scale).sum();
        let wide = free.size.width >= free.size.height;
        let thick = (area / short) as f32;
        let mut along = 0.0f32;
        for &k in row {
            let len = (value[k] * scale / area * short) as f32;
            let r = if wide {
                Rect::new((free.min_x(), free.min_y() + along), (thick, len))
            } else {
                Rect::new((free.min_x() + along, free.min_y()), (len, thick))
            };
            out.push((k, r));
            along += len;
        }
        free = if wide {
            Rect::new(
                (free.min_x() + thick, free.min_y()),
                ((free.size.width - thick).max(0.0), free.size.height),
            )
        } else {
            Rect::new(
                (free.min_x(), free.min_y() + thick),
                (free.size.width, (free.size.height - thick).max(0.0)),
            )
        };
        i = end;
    }
    out
}
