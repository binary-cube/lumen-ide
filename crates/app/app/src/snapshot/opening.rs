//! `EDITOR_SNAPSHOT_FRAMES_OPEN=<command>` (with `FRAMES=<n>`): what opening a window costs
//! (plan 107i). Once the screen settled, the command is run `n` times, each time drawn until
//! what it opened has settled (its appearing done, its views' work back), then closed again
//! (Esc, or the command once more for a tool window's toggle). Printed for the first opening
//! (the window made then) and the others (made already): the command's time, the first
//! frame's, the slowest frame's, the frames and the time until it settled, and any part of a
//! frame past a frame's budget.

use std::time::{Duration, Instant};

use render_api::Scene;
use text_layout::TextSystem;

use super::frames::{STUTTER, spread};
use crate::workbench::{EditKey, Workbench};

/// How long an opening may take to settle before it's measured as it is.
const SETTLE: Duration = Duration::from_secs(5);

/// The pause between two frames while it settles: about a display's frame.
const FRAME_GAP: Duration = Duration::from_millis(8);

/// One opening, measured.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Opening {
    /// The command's own time.
    pub command: Duration,
    /// The first frame showing it.
    pub first: Duration,
    /// The slowest frame until it settled.
    pub slowest: Duration,
    /// The frames drawn until it settled.
    pub frames: u32,
    /// From the command to the frame it settled in (waits between frames included).
    pub ready: Duration,
}

/// Paints the whole window into `scene` once, timing it; the parts past a frame's budget
/// noted in `slow`.
fn frame(
    workbench: &mut Workbench,
    (text, scene): (&mut TextSystem, &mut Scene),
    slow: &mut Vec<(&'static str, Duration)>,
) -> Duration {
    scene.reset(workbench.background());
    workbench.paint_phases = Default::default();
    workbench.paint_phases.begin();
    let started = Instant::now();
    workbench.paint(text, scene);
    let took = started.elapsed();
    workbench.paint_phases.end();
    slow.extend(workbench.paint_phases.durations().into_iter().filter(|(_, d)| *d >= STUTTER));
    took
}

/// Drawn until nothing moves or loads (or [`SETTLE`] passed), the views' and the modules'
/// work taken each frame: the frames drawn and the slowest.
fn settle(
    workbench: &mut Workbench,
    (text, scene): (&mut TextSystem, &mut Scene),
    slow: &mut Vec<(&'static str, Duration)>,
) -> (u32, Duration) {
    let until = Instant::now() + SETTLE;
    let (mut frames, mut slowest) = (0u32, Duration::ZERO);
    while (workbench.animating() || workbench.loading()) && Instant::now() < until {
        std::thread::sleep(FRAME_GAP);
        workbench.poll_viewers();
        workbench.poll_jobs();
        slowest = slowest.max(frame(workbench, (text, scene), slow));
        frames += 1;
    }
    (frames, slowest)
}

/// Opens with `command` `opens` times, printing what it cost.
pub fn measure(workbench: &mut Workbench, text: &mut TextSystem, (opens, command): (u32, &str)) {
    let id = command_model::CommandId(Box::leak(command.to_owned().into_boxed_str()));
    let toggle = command.starts_with("view.toggle");
    workbench.work_on_workers();
    let mut scene = Scene::default();
    let (mut runs, mut slow) = (Vec::new(), Vec::new());
    for _ in 0..opens {
        let started = Instant::now();
        if workbench.run_command(id).is_none() {
            eprintln!("opening: no command `{command}`");
            return;
        }
        let command_took = started.elapsed();
        let first = frame(workbench, (text, &mut scene), &mut slow);
        let (frames, slowest) = settle(workbench, (text, &mut scene), &mut slow);
        runs.push(Opening {
            command: command_took,
            first,
            slowest: slowest.max(first),
            frames: frames + 1,
            ready: started.elapsed(),
        });
        // Closed again, its closing let finish (not measured).
        if toggle {
            workbench.run_command(id);
        } else {
            workbench.edit_key(text, EditKey::Escape);
        }
        frame(workbench, (text, &mut scene), &mut Vec::new());
        settle(workbench, (text, &mut scene), &mut Vec::new());
    }
    report(command, &runs, &slow);
}

/// The first opening and the median of the others, and the slow parts.
fn report(command: &str, runs: &[Opening], slow: &[(&'static str, Duration)]) {
    let ms = |d: Duration| d.as_secs_f64() * 1000.0;
    let line = |label: &str, o: &Opening| {
        eprintln!(
            "opening `{command}` {label}: command {:.2} ms · first frame {:.2} ms · slowest {:.2} ms · {} frames · ready in {:.0} ms",
            ms(o.command),
            ms(o.first),
            ms(o.slowest),
            o.frames,
            ms(o.ready),
        );
    };
    let Some(cold) = runs.first() else { return };
    line("first", cold);
    let rest = &runs[1..];
    if !rest.is_empty() {
        let median = |pick: fn(&Opening) -> Duration| {
            let mut times: Vec<Duration> = rest.iter().map(pick).collect();
            spread(&mut times).0
        };
        let mut frames: Vec<u32> = rest.iter().map(|o| o.frames).collect();
        frames.sort_unstable();
        let warm = Opening {
            command: median(|o| o.command),
            first: median(|o| o.first),
            slowest: median(|o| o.slowest),
            frames: frames[frames.len() / 2],
            ready: median(|o| o.ready),
        };
        line("again (median)", &warm);
    }
    if !slow.is_empty() {
        let mut worst: Vec<(&str, Duration)> = Vec::new();
        for &(name, took) in slow {
            match worst.iter_mut().find(|(n, _)| *n == name) {
                Some((_, d)) => *d = (*d).max(took),
                None => worst.push((name, took)),
            }
        }
        let parts: Vec<String> =
            worst.iter().map(|(name, d)| format!("{name} {:.2}", ms(*d))).collect();
        eprintln!("slow parts (max ms): {}", parts.join(" · "));
    }
}
