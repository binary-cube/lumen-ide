//! `EDITOR_SNAPSHOT_FRAMES=<n>`: what a whole frame costs the CPU once the screen settled
//! (plan 107a). The window is painted `n` times as the app paints a whole frame (the scene
//! made again from nothing), and each frame is compared with the one before it as the
//! renderer does. Printed: the scene's size, the paint's time (median, the slowest tenth,
//! the slowest), each part's median time, and the comparison's time and what it found.
//!
//! Nothing changes between the frames: it's the frame a caret's blink, a hover over nothing,
//! a wake that brought nothing pay for today, the whole window drawn again for it.
//!
//! `EDITOR_SNAPSHOT_FRAMES_ACTION=<action>`: something done before each frame instead, timed
//! with its paint (its own time is the part `input`), as the user does it in the editor:
//! - `drag`: a selection dragged through the text, pressed near its top left, then moved a
//!   few pixels each frame (right, then down a line);
//! - `scroll`: the wheel turned down over the text, a few lines each frame;
//! - `type`: a character typed each frame at the end of the first line shown, a new line
//!   every so often.

use std::time::{Duration, Instant};

use kernel::Point;
use render_api::{Damage, DamageTracker, PhysicalSize, Scene};
use text_layout::TextSystem;

use crate::workbench::Workbench;

/// What a scene holds: its layers, quads, glyphs and images.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Held {
    pub layers: usize,
    pub quads: usize,
    pub glyphs: usize,
    pub images: usize,
}

impl Held {
    pub fn of(scene: &Scene) -> Self {
        scene.layers().iter().fold(
            Self { layers: scene.layers().len(), ..Self::default() },
            |held, l| Self {
                quads: held.quads + l.quads.len(),
                glyphs: held.glyphs + l.glyphs.len(),
                images: held.images + l.images.len(),
                ..held
            },
        )
    }
}

/// The median, the slowest tenth's first and the slowest of `times` (sorted here).
pub fn spread(times: &mut [Duration]) -> (Duration, Duration, Duration) {
    times.sort();
    let at = |share: f64| {
        let i = ((times.len() as f64 * share) as usize).min(times.len().saturating_sub(1));
        times.get(i).copied().unwrap_or_default()
    };
    (at(0.5), at(0.9), times.last().copied().unwrap_or_default())
}

/// A part's frame this long is worth naming: past a frame's budget at 120 Hz.
pub(super) const STUTTER: Duration = Duration::from_millis(8);

/// How long the steps' work may take to settle before the frames are measured.
const SETTLE_FIRST: Duration = Duration::from_secs(5);

/// The snapshot's density (its window laid out at it).
const SCALE: f32 = 2.0;

/// Where the drag is at frame `i`, from `start`: a few pixels right each frame, a line down
/// every so often (logical pixels times `scale`).
pub fn drag_point(start: Point, i: u32, scale: f32) -> Point {
    /// The pixels moved right each frame, the frames before a line down, a line's height.
    const STEP: f32 = 3.0;
    const PER_LINE: u32 = 40;
    const LINE: f32 = 18.0;
    let across = (i % PER_LINE) as f32 * STEP;
    let down = (i / PER_LINE) as f32 * LINE;
    Point::new(start.x + across * scale, start.y + down * scale)
}

/// What is done before each frame measured.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Still,
    Drag,
    Scroll,
    Type,
}

impl Action {
    /// From its name (`EDITOR_SNAPSHOT_FRAMES_ACTION`); nothing or an unknown one: still.
    pub fn named(name: Option<&str>) -> Self {
        match name {
            Some("drag") => Self::Drag,
            Some("scroll") => Self::Scroll,
            Some("type") => Self::Type,
            _ => Self::Still,
        }
    }
}

/// The wheel's turn each frame (logical pixels: a few lines).
const WHEEL: f32 = 60.0;

/// The characters typed between two new lines.
const TYPED_PER_LINE: usize = 30;

/// Paints `workbench` `frames` times on a surface of `size` and prints what it cost, `action`
/// done before each frame.
pub fn measure(
    workbench: &mut Workbench,
    text: &mut TextSystem,
    (frames, size, action): (u32, PhysicalSize, Action),
) {
    if frames == 0 {
        return;
    }
    let area = workbench.editor_rect();
    let start = Point::new(area.min_x() + 80.0 * SCALE, area.min_y() + 30.0 * SCALE);
    let scale = SCALE;
    // The work the app hands to its workers goes there here too (what's measured is the
    // UI thread's part), its answers taken each frame as a wake would.
    workbench.work_on_workers();
    // What the steps started settles first (a comparison opened by a module's job, a view's
    // first work): measured is the screen as it then stays.
    let until = Instant::now() + SETTLE_FIRST;
    while Instant::now() < until {
        let busy = workbench.poll_jobs()
            | workbench.poll_viewers()
            | workbench.loading()
            | workbench.viewer_busy()
            | workbench.viewer_working()
            | workbench.indexing();
        workbench.paint(text, &mut Scene::default());
        if !busy {
            break;
        }
        std::thread::sleep(Duration::from_millis(8));
    }
    if action != Action::Still {
        workbench.mouse_down(text, (start, 1), (false, false, false));
    }
    let mut tracker = DamageTracker::new();
    let mut damage = Damage::default();
    let (mut paints, mut compares) = (Vec::new(), Vec::new());
    let mut phases: Vec<(&'static str, Vec<Duration>)> = Vec::new();
    let (mut held, mut changed) = (Held::default(), 0usize);
    let mut scene = Scene::default();
    for _ in 0..frames {
        scene.reset(workbench.background());
        workbench.paint_phases = Default::default();
        workbench.paint_phases.begin();
        let started = Instant::now();
        let i = paints.len();
        match action {
            Action::Still => {}
            Action::Drag => {
                workbench.mouse_drag(text, drag_point(start, i as u32 + 1, scale));
            }
            Action::Scroll => {
                workbench.scroll(start, 0.0, WHEEL * scale);
            }
            Action::Type => {
                let typed = if (i + 1) % TYPED_PER_LINE == 0 { "\n" } else { "x" };
                workbench.type_text(text, typed);
            }
        }
        workbench.paint_phases.mark("input");
        workbench.poll_occurrences();
        workbench.poll_find(text);
        workbench.poll_syntax();
        workbench.paint(text, &mut scene);
        paints.push(started.elapsed());
        workbench.paint_phases.end();
        for (name, took) in workbench.paint_phases.durations() {
            match phases.iter_mut().find(|(n, _)| *n == name) {
                Some((_, times)) => times.push(took),
                None => phases.push((name, vec![took])),
            }
        }
        if tracker.is_valid() {
            let started = Instant::now();
            tracker.damage((&scene, size), (&mut |_| None, &mut damage));
            compares.push(started.elapsed());
            if damage.is_full() || !damage.is_empty() {
                changed += 1;
            }
        }
        tracker.commit(&scene, size);
        held = Held::of(&scene);
    }
    let ms = |d: Duration| d.as_secs_f64() * 1000.0;
    let (paint, paint_slow, paint_max) = spread(&mut paints);
    let (compare, _, compare_max) = spread(&mut compares);
    eprintln!(
        "frames: {frames} · layers {} · quads {} · glyphs {} · images {} · paint {:.2} ms (90% {:.2}, max {:.2}) · compare {:.3} ms (max {:.3}) · frames that changed {changed} of {}",
        held.layers,
        held.quads,
        held.glyphs,
        held.images,
        ms(paint),
        ms(paint_slow),
        ms(paint_max),
        ms(compare),
        ms(compare_max),
        compares.len(),
    );
    let parts: Vec<String> = phases
        .iter_mut()
        .map(|(name, times)| (*name, spread(times).0))
        .map(|(name, median)| format!("{name} {:.3}", ms(median)))
        .collect();
    eprintln!("parts (median ms): {}", parts.join(" · "));
    // A part that once took long (a stutter the median hides): its slowest frame.
    let slow: Vec<String> = phases
        .iter()
        .filter_map(|(name, times)| times.last().map(|max| (*name, *max)))
        .filter(|(_, max)| *max >= STUTTER)
        .map(|(name, max)| format!("{name} {:.2}", ms(max)))
        .collect();
    if !slow.is_empty() {
        eprintln!("slow parts (max ms): {}", slow.join(" · "));
    }
}

#[cfg(test)]
#[path = "../../tests/unit/snapshot/frames.rs"]
mod tests;
