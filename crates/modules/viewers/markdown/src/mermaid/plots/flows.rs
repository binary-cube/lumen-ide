//! Mermaid's flows drawn: a Sankey diagram, a user journey and its faces.

use super::*;

use crate::mermaid::FRAME_STROKE;

/// A Sankey's flow (of its source's color).
const FLOW_FILL: f32 = 0.35;

pub fn journey(j: &Journey, look: &Look, measure: &mut dyn Measure) -> Scene {
    let size = look.size;
    let small = size * 0.85;
    let mut scene = Scene::default();
    // The actors' legend, on the left.
    let actor_color = |a: &str| {
        let i = j.actors.iter().position(|x| x == a).unwrap_or(0);
        series(look, i + 2)
    };
    let row = size * 1.6;
    let mut legend_w: f32 = 0.0;
    for (i, a) in j.actors.iter().enumerate() {
        let y = 40.0 + row * i as f32;
        circle(&mut scene, (Point::new(8.0, y), 6.0), (Some(actor_color(a)), None));
        scene.text(text((Point::new(20.0, y), a), (small, look.text, false), Anchor::Start));
        legend_w = legend_w.max(20.0 + text_size(measure, a, (small, false)).0);
    }
    let left = if j.actors.is_empty() { 0.0 } else { legend_w + 24.0 };
    let col = j
        .tasks
        .iter()
        .map(|t| text_size(measure, &t.name, (size, false)).0 + 24.0)
        .fold(120.0, f32::max)
        .min(220.0);
    let gap = 12.0;
    let x_of = |i: usize| left + i as f32 * (col + gap);
    let band_h = size * 2.0;
    let card_y = band_h + 10.0;
    let card_h = size * 3.2;
    paint_journey_sections(&mut scene, (j, look), (&x_of, col, band_h));
    let faces_top = card_y + card_h + 24.0;
    let step = 22.0;
    let faces_bottom = faces_top + 4.0 * step;
    for (i, t) in j.tasks.iter().enumerate() {
        let x = x_of(i);
        let card = Rect::new((x, card_y), (col, card_h));
        paint_journey_task(&mut scene, (j, t, look), (card, faces_top, measure));
    }
    let right = x_of(j.tasks.len().max(1)) - gap;
    // The time axis, under the faces.
    let axis_y = faces_bottom + 26.0;
    let line = Line::solid(look.line, 1.5);
    scene.polyline(&[Point::new(left, axis_y), Point::new(right, axis_y)], line);
    scene::head(
        &mut scene,
        (Point::new(left, axis_y), Point::new(right + 8.0, axis_y)),
        (scene::HeadKind::Arrow, 9.0, look.line, look.background),
    );
    scene.width = right + 12.0;
    scene.height = axis_y + 8.0;
    scene
}

/// The sections, banded over their tasks, each in its color with its name.
fn paint_journey_sections(
    scene: &mut Scene,
    (j, look): (&Journey, &Look),
    (x_of, col, band_h): (&dyn Fn(usize) -> f32, f32, f32),
) {
    let size = look.size;
    for (s, name) in j.sections.iter().enumerate() {
        let tasks: Vec<usize> = j
            .tasks
            .iter()
            .enumerate()
            .filter(|(_, t)| t.section == Some(s))
            .map(|(i, _)| i)
            .collect();
        let (Some(&a), Some(&b)) = (tasks.first(), tasks.last()) else { continue };
        let r = Rect::new((x_of(a), 0.0), (x_of(b) + col - x_of(a), band_h));
        let color = series(look, s);
        scene.rect((r, 4.0), (Some(color.mix(look.background, 0.35)), None));
        label_texts(scene, (name, r.center()), (size, look.background, true));
    }
}

/// A task's card (its wrapped name, who's in it as dots under it), and how it felt: a face
/// on the scale under the cards, higher the better, tied to its card.
fn paint_journey_task(
    scene: &mut Scene,
    (j, t, look): (&Journey, &diagram_text::mermaid::journey::Task, &Look),
    (card, faces_top, measure): (Rect, f32, &mut dyn Measure),
) {
    let size = look.size;
    let step = 22.0;
    let actor_color = |a: &str| {
        let i = j.actors.iter().position(|x| x == a).unwrap_or(0);
        series(look, i + 2)
    };
    let color = t.section.map_or(look.accent, |s| series(look, s));
    let label = super::super::charts::wrap(measure, &t.name, (size, card.size.width - 16.0));
    scene.rect(
        (card, 6.0),
        (Some(look.fill), Some(Line::solid(color.mix(look.background, 0.2), 1.2))),
    );
    label_texts(
        scene,
        (&label, Point::new(card.center().x, card.center().y - 4.0)),
        (size, look.text, false),
    );
    // Who's in it: dots under its text.
    let n = t.actors.len() as f32;
    for (k, a) in t.actors.iter().enumerate() {
        let cx = card.center().x - (n - 1.0) * 7.0 + k as f32 * 14.0;
        circle(scene, (Point::new(cx, card.max_y() - 9.0), 4.5), (Some(actor_color(a)), None));
    }
    // How it felt: a face, higher the better.
    let score = t.score.clamp(1, 5);
    let cy = faces_top + f32::from(5 - score) * step;
    let cx = card.center().x;
    scene.polyline(
        &[Point::new(cx, card.max_y()), Point::new(cx, cy - 14.0)],
        Line { color: look.line.with_alpha(FRAME_STROKE), width: 1.0, dash: Some((3.0, 3.0)) },
    );
    face(scene, (Point::new(cx, cy), score), look);
}

/// A face for a score: smiling (4–5), flat (3), frowning (1–2).
pub(super) fn face(scene: &mut Scene, (c, score): (Point, u8), look: &Look) {
    let color = match score {
        4.. => series(look, 1),
        3 => series(look, 3),
        _ => series(look, 5),
    };
    circle(
        scene,
        (c, 13.0),
        (Some(color.mix(look.background, 0.25)), Some(Line::solid(color, 1.2))),
    );
    let ink = look.background;
    circle(scene, (Point::new(c.x - 4.5, c.y - 3.5), 1.8), (Some(ink), None));
    circle(scene, (Point::new(c.x + 4.5, c.y - 3.5), 1.8), (Some(ink), None));
    let pi = std::f32::consts::PI;
    let mouth = Line::solid(ink, 1.6);
    let (center, a0, a1) = match score {
        4.. => (Point::new(c.x, c.y), 0.2 * pi, 0.8 * pi),
        3 => {
            scene.polyline(
                &[Point::new(c.x - 5.0, c.y + 5.0), Point::new(c.x + 5.0, c.y + 5.0)],
                mouth,
            );
            return;
        }
        _ => (Point::new(c.x, c.y + 10.0), 1.2 * pi, 1.8 * pi),
    };
    let r = 6.5;
    let mut segs = vec![Seg::Move(Point::new(center.x + r * a0.cos(), center.y + r * a0.sin()))];
    arc((center, r), (a0, a1), &mut segs);
    scene.path(segs, None, Some(mouth));
}

// ---- sankey ----

pub fn sankey(s: &Sankey, look: &Look, measure: &mut dyn Measure) -> Scene {
    let size = look.size * 0.9;
    let mut scene = Scene::default();
    let n = s.nodes.len();
    if n == 0 {
        return scene;
    }
    let (depth, last) = sankey_depths(s);
    let value = node_values(s);
    let height = 420.0f32;
    let pad = 12.0f32;
    let columns: Vec<Vec<usize>> =
        (0..=last).map(|c| (0..n).filter(|&i| depth[i] == c).collect()).collect();
    let k = scale_of(&columns, &value, (height, pad));
    let node_w = 14.0;
    let label_w = s
        .nodes
        .iter()
        .enumerate()
        .map(|(i, name)| {
            text_size(measure, &format!("{name} {}", number(value[i])), (size, false)).0
        })
        .fold(0.0, f32::max);
    let gap = (label_w + 60.0).max(160.0);
    let columns = order_columns(s, columns);
    let mut rects = vec![Rect::default(); n];
    for (c, col) in columns.iter().enumerate() {
        let used: f32 = col.iter().map(|&i| value[i] as f32 * k).sum::<f32>()
            + pad * (col.len() as f32 - 1.0).max(0.0);
        let mut y = (height - used) / 2.0;
        for &i in col {
            let h = (value[i] as f32 * k).max(1.0);
            rects[i] = Rect::new((c as f32 * gap, y), (node_w, h));
            y += h + pad;
        }
    }
    let ribbons = ribbon_ends(s, &rects, k);
    for (l, &(a, b, v)) in s.links.iter().enumerate() {
        let t = v as f32 * k;
        let (x0, x1) = (rects[a].max_x(), rects[b].min_x());
        let (y0, y1) = ribbons[l];
        let mid = (x0 + x1) / 2.0;
        let segs = vec![
            Seg::Move(Point::new(x0, y0)),
            Seg::Cubic(Point::new(mid, y0), Point::new(mid, y1), Point::new(x1, y1)),
            Seg::Line(Point::new(x1, y1 + t)),
            Seg::Cubic(Point::new(mid, y1 + t), Point::new(mid, y0 + t), Point::new(x0, y0 + t)),
            Seg::Close,
        ];
        scene.path(segs, Some(series(look, a).with_alpha(FLOW_FILL)), None);
    }
    let mut right: f32 = 0.0;
    for (i, r) in rects.iter().enumerate() {
        scene.rect((*r, 1.0), (Some(series(look, i)), None));
        let label = format!("{} {}", s.nodes[i], number(value[i]));
        let (at, anchor) = if depth[i] == last && last > 0 {
            (Point::new(r.min_x() - 6.0, r.center().y), Anchor::End)
        } else {
            (Point::new(r.max_x() + 6.0, r.center().y), Anchor::Start)
        };
        scene.text(text((at, &label), (size, look.text, false), anchor));
        right = right.max(r.max_x());
    }
    if last == 0 {
        right += label_w + 8.0;
    }
    scene.width = right;
    scene.height = height;
    scene
}

/// Each node's value: what flows in or out of it, whichever is more.
fn node_values(s: &Sankey) -> Vec<f64> {
    (0..s.nodes.len())
        .map(|i| {
            let ins: f64 = s.links.iter().filter(|l| l.1 == i).map(|l| l.2).sum();
            let outs: f64 = s.links.iter().filter(|l| l.0 == i).map(|l| l.2).sum();
            ins.max(outs)
        })
        .collect()
}

/// Pixels per unit of value: as much as the fullest column allows in `height` (`pad` between
/// its nodes).
fn scale_of(columns: &[Vec<usize>], value: &[f64], (height, pad): (f32, f32)) -> f32 {
    let k = columns
        .iter()
        .filter(|c| !c.is_empty())
        .map(|c| {
            let total: f64 = c.iter().map(|&i| value[i]).sum();
            (height - pad * (c.len() as f32 - 1.0)).max(40.0) / total.max(f64::EPSILON) as f32
        })
        .fold(f32::INFINITY, f32::min);
    if k.is_finite() { k } else { 1.0 }
}

/// Each node's column: the longest way to it from a source (cycles cut short), the sinks in
/// the last one. Also the last column.
fn sankey_depths(s: &Sankey) -> (Vec<usize>, usize) {
    let n = s.nodes.len();
    let mut depth = vec![0usize; n];
    for _ in 0..n {
        let mut changed = false;
        for &(a, b, _) in &s.links {
            if a != b && depth[b] < depth[a] + 1 && depth[a] + 1 < n {
                depth[b] = depth[a] + 1;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    // Sinks to the last column.
    let last = depth.iter().copied().max().unwrap_or(0);
    for (i, d) in depth.iter_mut().enumerate() {
        if !s.links.iter().any(|&(a, _, _)| a == i) && s.links.iter().any(|&(_, b, _)| b == i) {
            *d = last;
        }
    }
    (depth, last)
}

/// Each column ordered by where its nodes' flows come from (fewer crossings).
fn order_columns(s: &Sankey, mut columns: Vec<Vec<usize>>) -> Vec<Vec<usize>> {
    let n = s.nodes.len();
    let mut rank: Vec<f32> = (0..n).map(|i| i as f32 / n as f32).collect();
    for col in columns.iter_mut() {
        let center = |i: usize| {
            let (sum, weight) = s
                .links
                .iter()
                .filter(|l| l.1 == i)
                .fold((0.0, 0.0), |(a, w), l| (a + rank[l.0] * l.2 as f32, w + l.2 as f32));
            if weight > 0.0 { sum / weight } else { rank[i] }
        };
        let keys: Vec<(usize, f32)> = col.iter().map(|&i| (i, center(i))).collect();
        let mut keys = keys;
        keys.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
        *col = keys.iter().map(|k| k.0).collect();
        let len = col.len() as f32;
        for (pos, &i) in col.iter().enumerate() {
            rank[i] = (pos as f32 + 0.5) / len;
        }
    }
    columns
}

/// The ribbons' ends: each link leaves its source below the one before and enters its target
/// the same way, sorted so they don't cross needlessly (`k`: pixels per unit of value).
fn ribbon_ends(s: &Sankey, rects: &[Rect], k: f32) -> Vec<(f32, f32)> {
    let mut out_at: Vec<f32> = rects.iter().map(|r| r.min_y()).collect();
    let mut in_at = out_at.clone();
    let mut order: Vec<usize> = (0..s.links.len()).collect();
    order.sort_by(|&a, &b| {
        let (la, lb) = (s.links[a], s.links[b]);
        (la.0, rects[la.1].min_y())
            .partial_cmp(&(lb.0, rects[lb.1].min_y()))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut ribbons = vec![(0.0f32, 0.0f32); s.links.len()];
    for &l in &order {
        let (a, _, v) = s.links[l];
        ribbons[l].0 = out_at[a];
        out_at[a] += v as f32 * k;
    }
    order.sort_by(|&a, &b| {
        let (la, lb) = (s.links[a], s.links[b]);
        (la.1, rects[la.0].min_y())
            .partial_cmp(&(lb.1, rects[lb.0].min_y()))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    for &l in &order {
        let (_, b, v) = s.links[l];
        ribbons[l].1 = in_at[b];
        in_at[b] += v as f32 * k;
    }
    ribbons
}

// ---- xy chart ----
