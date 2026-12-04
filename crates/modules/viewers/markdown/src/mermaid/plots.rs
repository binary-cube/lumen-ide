//! The diagrams that are charts of values: a user journey (sections, tasks and how each
//! felt), a sankey (flows between columns of nodes), an xy chart (bars and lines on two
//! axes), a quadrant chart (points on a 2×2), a radar (curves over axes around a center),
//! a packet (fields over a bit grid) and a treemap (nested shares as rectangles).

mod flows;
pub use flows::*;
mod grids;
use diagram_text::mermaid::journey::Journey;
use diagram_text::mermaid::packet::Packet;
use diagram_text::mermaid::quadrant::Quadrant;
use diagram_text::mermaid::radar::Radar;
use diagram_text::mermaid::sankey::Sankey;
use diagram_text::mermaid::tree::Treemap;
use diagram_text::mermaid::xychart::{Series, XyChart};
pub use grids::*;
use kernel::{Point, Rect, Rgba};

use super::charts::{arc, text};
use super::scene::{self, Anchor, Line, Scene, Seg};
use super::{Look, Measure, label_texts, text_size};

fn series(look: &Look, i: usize) -> Rgba {
    look.series[i % look.series.len()]
}

/// A number as short as it reads (`12`, `2.5`).
fn number(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e15 {
        format!("{v:.0}")
    } else {
        let s = format!("{v:.2}");
        s.trim_end_matches('0').trim_end_matches('.').to_owned()
    }
}

/// A rectangle between two corners, in any order.
fn between(a: Point, b: Point) -> Rect {
    Rect::new((a.x.min(b.x), a.y.min(b.y)), ((a.x - b.x).abs(), (a.y - b.y).abs()))
}

fn circle(scene: &mut Scene, (c, r): (Point, f32), (fill, line): (Option<Rgba>, Option<Line>)) {
    scene.path(scene::ellipse(Rect::new((c.x - r, c.y - r), (2.0 * r, 2.0 * r))), fill, line);
}

// ---- journey ----

#[cfg(test)]
#[path = "../../tests/unit/mermaid/plots.rs"]
mod tests;
