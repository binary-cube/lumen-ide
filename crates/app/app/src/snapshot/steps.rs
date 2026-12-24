//! Steps a scenario lists (`EDITOR_SNAPSHOT_STEPS`), run in order: what a module's screen
//! needs to be shown (its command, waits, keys, a menu of its view) said by the scenario, so
//! the app names no module. Steps are split by `>`; each is `name` or `name:argument`:
//!
//! - `run:<command>`: a command, by its id;
//! - `wait`: the views settled; `wait-jobs`: the background's jobs; `wait-services`: the
//!   project's services; `wait-annotations`: the editor's decorations and annotations;
//! - `key:<up|down|left|right|enter>`: a key to what has the keyboard;
//! - `type:<text>`: text typed (`\n` a line break);
//! - `editor-menu`: the editor's right-click menu, open;
//! - `tool-menu:<row>`: a row of the bottom window's view menu, run;
//! - `tool-menu-at:<x>,<y>` / `scroll-at:<x>,<y>`: the bottom window's view's right-click
//!   menu opened there / the wheel turned there to the end (a number from its left or top,
//!   a negative one from its right or bottom, `25%` of its size);
//! - `click-at:<x>,<y>`: the bottom window's view pressed and let go there (as `tool-menu-at`,
//!   in the window's pixels: a 2× snapshot counts twice the points);
//! - `frame`: a frame drawn; `settle:<ms>`: a pause (a menu's animation).
//!
//! Each step's time is printed (`step <name>: <ms>`), so a scenario measures what a step costs.

use super::*;

/// The longest a wait step waits.
const WAIT: Duration = Duration::from_secs(20);

/// Where the editor's menu opens (logical pixels).
const EDITOR_MENU_AT: (f32, f32) = (620.0, 160.0);

impl Steps<'_> {
    /// Every step of `list`, in order.
    pub(super) fn steps(&mut self, list: &str) {
        for step in list.split('>').map(str::trim).filter(|s| !s.is_empty()) {
            let (name, argument) = step.split_once(':').unwrap_or((step, ""));
            let started = std::time::Instant::now();
            self.step(name, argument);
            eprintln!("step {name}: {:.1} ms", started.elapsed().as_secs_f64() * 1000.0);
        }
    }

    fn step(&mut self, name: &str, argument: &str) {
        match name {
            "run" => {
                if self.wb.run_command_named(argument).is_none() {
                    tracing::error!(command = argument, "no such command");
                }
            }
            "wait" => self.wait_for_viewers(WAIT),
            "wait-jobs" => self.wait(WAIT, Workbench::poll_jobs),
            "wait-services" => self.wait(WAIT, Workbench::services_settled),
            "wait-annotations" => self.wait(WAIT, |wb| {
                wb.decorations_settled();
                wb.annotations_ready()
            }),
            "key" => {
                if let Some(key) = key_named(argument) {
                    self.wb.edit_key(self.text, key);
                }
            }
            "type" => {
                self.wb.type_text(self.text, &argument.replace("\\n", "\n"));
            }
            "editor-menu" => {
                let entries = self.wb.context_menu(workbench_model::MenuPlace::Editor);
                let (x, y) = EDITOR_MENU_AT;
                self.wb.open_context_menu(entries, kernel::Point::new(x, y));
            }
            "tool-menu" => {
                self.wb.run_tool_view_menu(self.text, argument);
            }
            "tool-menu-at" => {
                let Some(at) = self.in_tool_view(argument) else { return };
                // The mouse there first: a view picks its row by where it's hovered.
                self.wb.hover(at);
                if let Some(entries) = self.wb.tool_view_menu_at(at) {
                    self.wb.open_context_menu(entries, at);
                }
            }
            "scroll-at" => {
                let Some(at) = self.in_tool_view(argument) else { return };
                self.wb.hover(at);
                self.wb.scroll(at, 0.0, 100_000.0);
            }
            "click-at" => {
                let Some(at) = self.in_tool_view(argument) else { return };
                self.wb.hover(at);
                self.wb.mouse_down(self.text, (at, 1), (false, false, false));
                self.wb.mouse_up(self.text);
            }
            "frame" => self.frame(),
            "settle" => settle(argument.parse().unwrap_or(0)),
            _ => tracing::error!(step = name, "no such step"),
        }
    }

    /// The point `x,y` of the bottom window's view (`None`: no view shown there).
    fn in_tool_view(&self, argument: &str) -> Option<Point> {
        let Some(view) = self.wb.tool_view_area() else {
            tracing::error!("no view in the bottom window");
            return None;
        };
        let (x, y) = argument.split_once(',')?;
        let x = along(x, (view.min_x(), view.size.width))?;
        let y = along(y, (view.min_y(), view.size.height))?;
        Some(Point::new(x, y))
    }
}

/// A coordinate along a side starting at `start`, `size` long: `25%` of it, a number from its
/// start, a negative one from its end.
fn along(text: &str, (start, size): (f32, f32)) -> Option<f32> {
    let text = text.trim();
    if let Some(percent) = text.strip_suffix('%') {
        return Some(start + size * percent.parse::<f32>().ok()? / 100.0);
    }
    let n: f32 = text.parse().ok()?;
    Some(if n < 0.0 { start + size + n } else { start + n })
}

/// The key named `name`.
fn key_named(name: &str) -> Option<EditKey> {
    let moved = |motion| Some(EditKey::Move { motion, extend: false });
    match name {
        "up" => moved(document::Motion::Up),
        "down" => moved(document::Motion::Down),
        "left" => moved(document::Motion::Left),
        "right" => moved(document::Motion::Right),
        "enter" => Some(EditKey::Enter { shift: false }),
        _ => None,
    }
}
