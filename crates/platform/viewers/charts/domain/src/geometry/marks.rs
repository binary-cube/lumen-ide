//! The parts of a chart's layout: its legend's names, its plot's room, its points, its
//! bars, its lines, its categories along X.

use super::*;

/// The legend's names: a pie's slices (and its rest), else the series when there are some.
pub(super) fn legend_names(p: &Prepared) -> Vec<(usize, String)> {
    match &p.shape {
        Shape::Slices { slices, rest } => slices
            .iter()
            .map(|s| s.name.clone())
            .chain(rest.map(|(n, _)| format!("+{n}")))
            .enumerate()
            .collect(),
        _ if p.series_count() > 1 => {
            (0..p.series_count()).map(|i| (i, p.series_name(i).to_owned())).collect()
        }
        _ => Vec::new(),
    }
}

/// The plot's room in `body`, left of it the values' labels as they'll be written (the
/// owner's format wider than the ticks' own: `50.0%`), under it the categories'.
pub(super) fn plot_room(
    view: &View<'_>,
    (body, y_ticks): (Rect, &Ticks),
    measure: &mut dyn FnMut(&str) -> f32,
) -> Rect {
    let m = view.metrics;
    let y_label_w = match view.y_label {
        Some(Written(write)) => {
            y_ticks.values.iter().map(|v| measure(&write(*v))).fold(0.0f32, f32::max)
        }
        None => y_ticks.labels.iter().map(|l| measure(l)).fold(0.0f32, f32::max),
    };
    Rect::new(
        (body.min_x() + y_label_w + m.tick + m.pad, body.min_y() + m.label_h / 2.0),
        (
            (body.size.width - y_label_w - m.tick - m.pad * 2.0).max(1.0),
            (body.size.height - m.label_h * 1.5 - m.tick - m.pad).max(1.0),
        ),
    )
}

/// Points (a scatter's, a bubbles' sized by their third value), those in the plot.
pub(super) fn points_of(
    (g, p): (&mut Geometry, &Prepared),
    (view, points): (&View<'_>, &[crate::prepare::Points]),
    (y_of, shown): (&dyn Fn(f64) -> f32, &dyn Fn(usize) -> bool),
) {
    let (m, plot) = (view.metrics, g.plot);
    let xs = points.iter().flat_map(|s| s.points.iter().map(|q| q[0]));
    let ticks = x_ticks(xs, p.x_time, view.zoom);
    let x_of = place(&ticks.scale, plot);
    g.x_ticks = ticks_at(&ticks, &x_of);
    g.x_scale = Some(ticks.scale);
    let biggest = points.iter().flat_map(|s| s.points.iter().map(|q| q[2])).fold(0.0, f64::max);
    for (si, s) in points.iter().enumerate().filter(|(i, _)| shown(*i)) {
        for (i, q) in s.points.iter().enumerate() {
            let center = Point::new(x_of(q[0]), y_of(q[1]));
            if !plot.contains(center) {
                continue;
            }
            let radius = if p.kind == ChartKind::Bubble && biggest > 0.0 {
                (m.bubble * ((q[2].max(0.0) / biggest).sqrt() as f32)).max(m.point)
            } else {
                m.point
            };
            g.marks.push(Mark { series: si, index: i, shape: MarkShape::Point { center, radius } });
        }
    }
}

/// A histogram's bars, over its bins' range.
pub(super) fn bins_of(
    (g, p, m): (&mut Geometry, &Prepared, Metrics),
    bins: &[crate::prepare::Bin],
    (y_of, floor_y): (&dyn Fn(f64) -> f32, f32),
) {
    let plot = g.plot;
    let lo = bins.first().map_or(0.0, |b| b.from);
    let hi = bins.last().map_or(1.0, |b| b.to);
    let ticks = x_ticks([lo, hi].into_iter(), p.y_time, None);
    let x_of = place(&Scale { lo, hi, log: false }, plot);
    g.x_ticks = ticks_at(&ticks, &x_of)
        .into_iter()
        .filter(|t| t.at >= plot.min_x() - 0.5 && t.at <= plot.max_x() + 0.5)
        .collect();
    let gap = m.point * 0.3;
    for (i, b) in bins.iter().enumerate() {
        let (x0, x1) = (x_of(b.from), x_of(b.to));
        let top = y_of(b.count);
        let rect = Rect::new((x0 + gap, top), ((x1 - x0 - 2.0 * gap).max(1.0), floor_y - top));
        g.marks.push(Mark { series: 0, index: i, shape: MarkShape::Bar(rect) });
        g.slots.push((x0 + x1) / 2.0);
    }
    g.slot_width = plot.size.width / bins.len().max(1) as f32;
}

/// Where each category is along X: at its measure (a time, a number: a line over time), or
/// evenly apart, every k-th label shown so they don't run into each other.
pub(super) fn place_categories(
    (g, p): (&mut Geometry, &Prepared),
    (view, labels, xs): (&View<'_>, &[String], Option<&[f64]>),
    measure: Measure<'_>,
) {
    let plot = g.plot;
    let m = view.metrics;
    let n = labels.len().max(1);
    match xs {
        Some(xs) if p.kind.lined() => {
            let ticks = x_ticks(xs.iter().copied(), p.x_time, view.zoom);
            let x_of = place(&ticks.scale, plot);
            g.slots = xs.iter().map(|&x| x_of(x)).collect();
            g.x_ticks = ticks_at(&ticks, &x_of);
            g.x_scale = Some(ticks.scale);
            g.slot_width = plot.size.width / n as f32;
        }
        _ => {
            let w = plot.size.width / n as f32;
            g.slot_width = w;
            g.slots = (0..n).map(|i| plot.min_x() + (i as f32 + 0.5) * w).collect();
            // Every k-th label, so they don't run into each other.
            let widest = labels.iter().map(|l| measure(l)).fold(0.0f32, f32::max) + m.pad;
            let every = ((widest / w).ceil() as usize).max(1);
            g.x_ticks = labels
                .iter()
                .enumerate()
                .filter(|(i, _)| i % every == 0)
                .map(|(i, l)| Tick { at: g.slots[i], value: i as f64, label: l.clone() })
                .collect();
        }
    }
}

/// Bars, grouped by category or stacked (each sign its own pile).
pub(super) fn bars(
    (g, p, m): (&mut Geometry, &Prepared, Metrics),
    (count, shown): (usize, &[usize]),
    (value, y_of): (ValueOf<'_>, YOf<'_>),
) {
    let group = g.slot_width * 0.8;
    let stacked = p.kind == ChartKind::StackedBar;
    let width = if stacked { group } else { group / shown.len().max(1) as f32 };
    let gap = if width > 6.0 { m.point * 0.3 } else { 0.0 };
    for i in 0..count {
        let left = g.slots[i] - group / 2.0;
        let (mut up, mut down) = (0.0, 0.0);
        for (k, &s) in shown.iter().enumerate() {
            let Some(v) = value(s, i) else { continue };
            let (from, to) = if stacked {
                let base = if v >= 0.0 { &mut up } else { &mut down };
                let from = *base;
                *base += v;
                (from, *base)
            } else {
                (0.0, v)
            };
            let (a, b) = (y_of(from), y_of(to));
            let x = if stacked { left } else { left + k as f32 * width };
            let rect =
                Rect::new((x + gap / 2.0, a.min(b)), ((width - gap).max(1.0), (a - b).abs()));
            g.marks.push(Mark { series: s, index: i, shape: MarkShape::Bar(rect) });
        }
    }
}

/// Lines and areas: a run of points per series, split where a value is missing (stacked
/// areas on the ones under them).
pub(super) fn lines(
    (g, p, view): (&mut Geometry, &Prepared, &View<'_>),
    (count, shown): (usize, &[usize]),
    ((value, y_of), floor_y): ((ValueOf<'_>, YOf<'_>), f32),
) {
    let (plot, m) = (g.plot, view.metrics);
    let stacked = p.kind == ChartKind::StackedArea;
    let mut under: Vec<f64> = vec![0.0; count];
    for &s in shown {
        let mut ys: Vec<Option<f32>> = vec![None; count];
        let mut runs: Vec<Vec<Point>> = Vec::new();
        let mut floors: Vec<Vec<Point>> = Vec::new();
        let (mut run, mut floor) = (Vec::new(), Vec::new());
        for (i, below) in under.iter_mut().enumerate() {
            let Some(v) = value(s, i) else {
                if !run.is_empty() {
                    runs.push(std::mem::take(&mut run));
                    floors.push(std::mem::take(&mut floor));
                }
                continue;
            };
            let base = if stacked { *below } else { 0.0 };
            let top = base + v;
            if stacked {
                *below = top;
            }
            let at = Point::new(g.slots[i], y_of(top));
            ys[i] = Some(at.y);
            run.push(at);
            floor.push(Point::new(g.slots[i], if stacked { y_of(base) } else { floor_y }));
            if view.options.points || p.kind == ChartKind::Line && count == 1 {
                let shape = MarkShape::Point { center: at, radius: m.point };
                g.marks.push(Mark { series: s, index: i, shape });
            }
        }
        if !run.is_empty() {
            runs.push(run);
            floors.push(floor);
        }
        let runs = runs.into_iter().map(|r| thin(r, plot.size.width)).collect();
        let floor = (p.kind != ChartKind::Line)
            .then(|| floors.into_iter().map(|f| thin(f, plot.size.width)).collect());
        g.lines.push(Line { series: s, runs, floor, stepped: view.options.stepped });
        g.levels.push(Level { series: s, ys });
    }
}
