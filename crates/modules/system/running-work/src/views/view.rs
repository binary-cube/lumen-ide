//! The question's view: a line saying what closing does, the work by project and module
//! (each with its icon, what it is, how far and since when, what stopping it costs), the
//! buttons at the bottom. "Cancel" has the keys at first (a stray ↵ loses nothing); Tab /
//! ← / → move them. While waiting the list follows the work (given again by the app) and a
//! loader turns.

use std::time::{Duration, Instant};

use i18n::{t, tr};
use kernel::Rect;
use text_layout::Font;
use ui_components::control::{Control, Controls, Shown, Thumb};
use ui_components::ds::{self, Ctx};
use ui_components::{AppRequest, Viewer, ViewerAction, ViewerKey, ViewerPaint};
use ui_kit::draw_text;
use workbench_model::running::{
    Closing, RunningPrompt, RunningWork, Stopping, WorkGroup, WorkKind,
};
use workbench_model::{CloseAnswer, StopImpact};

const PAD: f32 = 24.0;
/// Above the first line.
const TOP: f32 = 8.0;
const LINE_H: f32 = 20.0;
/// The intro's lines at most.
const INTRO_LINES: usize = 2;
const GROUP_H: f32 = 30.0;
const ROW_H: f32 = 46.0;
/// The rows listed at most (the rest counted in a line).
const MAX_ROWS: usize = 7;
const MORE_H: f32 = 24.0;
const WIDTH: f32 = 540.0;

/// A button of the question.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Button {
    Cancel,
    Wait,
    Stop,
}

impl Button {
    /// Its command (the window draws the buttons; a click comes as it).
    fn id(self) -> &'static str {
        match self {
            Self::Cancel => "running.footer.cancel",
            Self::Wait => "running.footer.wait",
            Self::Stop => "running.footer.stop",
        }
    }

    fn answer(self) -> CloseAnswer {
        match self {
            Self::Cancel => CloseAnswer::Cancel,
            Self::Wait => CloseAnswer::Wait,
            Self::Stop => CloseAnswer::StopAndClose,
        }
    }
}

/// The question's view.
#[derive(Debug, Default)]
pub struct RunningView {
    prompt: Option<RunningPrompt>,
    /// The button with the keys (an index in [`Self::buttons`]).
    focus: usize,
    action: Option<ViewerAction>,
    /// Answered with Stop or Cancel: the modal goes.
    done: bool,
    /// The intro's lines, as last wrapped (the most before the first paint).
    intro_lines: Option<usize>,
    /// How far the stopping programs' list is scrolled (logical pixels).
    scroll: f32,
    /// The last paint's scale (a wheel's pixels are physical).
    scale: f32,
    /// The stopping programs' list's scrollbar (the app's).
    bar: ui_components::EdgeScrollbar,
    /// Its parts' state of use (see [`RunningView::with_controls`]).
    controls: Controls,
}

impl RunningView {
    /// What it shows.
    pub fn prompt(&self) -> Option<&RunningPrompt> {
        self.prompt.as_ref()
    }

    /// The user chose to wait.
    pub fn waiting(&self) -> bool {
        self.prompt.as_ref().is_some_and(|p| p.waiting)
    }

    /// The buttons, left to right (while waiting, no "Wait").
    /// The list scrolled to `offset` (physical pixels, as the scrollbar gives it), within
    /// its end: `true` if it moved.
    fn scroll_to(&mut self, offset: f32) -> bool {
        let Some(most) = self.stopping().map(crate::stopping::max_scroll) else { return false };
        let to = (offset / self.scale.max(1.0)).clamp(0.0, most);
        let moved = (to - self.scroll).abs() > f32::EPSILON;
        self.scroll = to;
        moved
    }

    /// Its parts (while stopping, the list's scrollbar with its offset), with their state of
    /// use. The bar moves physical pixels: the list follows it, within its end.
    fn with_controls<R>(
        &mut self,
        f: impl FnOnce(&mut Controls, &mut [&mut dyn Control]) -> R,
    ) -> R {
        let scale = self.scale.max(1.0);
        let before = self.scroll * scale;
        let mut offset = before;
        let shown = self.prompt.as_ref().is_some_and(|p| p.stopping.is_some());
        let mut list = Thumb { bar: &mut self.bar, offset: &mut offset };
        let mut list = Shown { part: &mut list, shown };
        let mut parts: [&mut dyn Control; 1] = [&mut list];
        let answer = f(&mut self.controls, &mut parts);
        if offset != before {
            self.scroll_to(offset);
        }
        answer
    }

    /// The app is ending, what it started being stopped (nothing to answer).
    pub fn stopping(&self) -> Option<&Stopping> {
        self.prompt.as_ref().and_then(|p| p.stopping.as_ref())
    }

    fn buttons(&self) -> &'static [Button] {
        if self.stopping().is_some() {
            &[]
        } else if self.waiting() {
            &[Button::Cancel, Button::Stop]
        } else {
            &[Button::Cancel, Button::Wait, Button::Stop]
        }
    }

    /// The "Stop" button's label: stopping, then closing — or going on (a restart).
    fn stop_label(&self) -> &'static str {
        match self.prompt.as_ref().map(|p| p.closing) {
            Some(Closing::Restart) => "running.stop_and_continue",
            _ => "running.stop_and_close",
        }
    }

    /// The answer `answer` given: told the app; Wait keeps the question open, following
    /// the work.
    pub fn answer(&mut self, answer: CloseAnswer) {
        match answer {
            CloseAnswer::Wait => {
                if let Some(prompt) = &mut self.prompt {
                    prompt.waiting = true;
                }
                self.focus = 0;
            }
            CloseAnswer::StopAndClose | CloseAnswer::Cancel => self.done = true,
        }
        self.action = Some(ViewerAction::Request(AppRequest::RunningAnswer(answer)));
    }

    /// The rows shown (at most [`MAX_ROWS`]), and how many are left out.
    fn shown(&self) -> (usize, usize) {
        let count = self.prompt.as_ref().map_or(0, RunningPrompt::count);
        (count.min(MAX_ROWS), count.saturating_sub(MAX_ROWS))
    }

    /// The groups with at least one row shown.
    fn shown_groups(&self) -> usize {
        let Some(prompt) = &self.prompt else { return 0 };
        let mut left = MAX_ROWS;
        prompt
            .groups
            .iter()
            .take_while(|g| {
                let shown = left > 0;
                left = left.saturating_sub(g.items.len());
                shown
            })
            .count()
    }
}

/// What closes, said in the intro.
fn intro(prompt: &RunningPrompt) -> String {
    if prompt.waiting {
        return t(match prompt.closing {
            Closing::Window => "running.waiting_window",
            Closing::Project => "running.waiting_project",
            Closing::App => "running.waiting_app",
            Closing::Restart => "running.waiting_restart",
        });
    }
    tr!(
        match prompt.closing {
            Closing::Window => "running.intro_window",
            Closing::Project => "running.intro_project",
            Closing::App => "running.intro_app",
            Closing::Restart => "running.intro_restart",
        },
        count = prompt.count()
    )
}

/// A group's header: its project (or "the app") and its module.
fn group_title(prompt: &RunningPrompt, group: &WorkGroup) -> String {
    let project = match group.project {
        Some(id) => prompt
            .projects
            .iter()
            .find(|(p, _)| *p == id)
            .map_or_else(|| t("running.project"), |(_, name)| name.clone()),
        None => t("running.app"),
    };
    match prompt.module_name(&group.owner) {
        Some(module) => format!("{project} · {module}"),
        None => project,
    }
}

/// The icon of a piece of work.
pub(crate) fn icon(kind: WorkKind) -> &'static str {
    match kind {
        WorkKind::Operation(kind) => kind.icon(),
        WorkKind::Program => "terminal",
        WorkKind::Query => "database",
        WorkKind::Network => "git-branch",
    }
}

/// What a piece of work is, as its row's first line: an operation's kind and subject
/// ("Upload · index.php"), else its title.
pub(crate) fn title(work: &RunningWork) -> String {
    match work.kind {
        WorkKind::Operation(kind) => {
            format!("{} · {}", t(&format!("tasks.op_{}", kind.key())), work.title)
        }
        _ => work.title.clone(),
    }
}

/// `12 s`, `3 min`, `2 h`.
fn running_for(d: Duration) -> String {
    match d.as_secs() {
        s if s < 60 => tr!("running.for_seconds", n = s.max(1)),
        s if s < 3600 => tr!("running.for_minutes", n = s / 60),
        s => tr!("running.for_hours", n = s / 3600),
    }
}

/// A row's second line: its detail, since when, how far, what stopping it costs.
pub(crate) fn detail(work: &RunningWork, now: Instant) -> String {
    let mut parts: Vec<String> = Vec::new();
    if !work.detail.is_empty() {
        parts.push(work.detail.clone());
    }
    if let Some(since) = work.since {
        parts.push(running_for(now.saturating_duration_since(since)));
    }
    if let Some(fraction) = work.progress.and_then(|p| p.fraction()) {
        parts.push(format!("{:.0}%", fraction * 100.0));
    }
    parts.push(match (&work.stop, work.impact) {
        (None, _) => t("running.not_stoppable"),
        (Some(_), StopImpact::LosesWork) => t("running.loses_work"),
        (Some(_), _) => t("running.restarts"),
    });
    parts.join(" · ")
}

impl Viewer for RunningView {
    fn text_editing(&self) -> Option<&dyn ui_components::TextEditing> {
        Some(self)
    }

    fn text_editing_mut(&mut self) -> Option<&mut dyn ui_components::TextEditing> {
        Some(self)
    }

    fn modal(&self) -> Option<&dyn ui_components::ModalView> {
        Some(self)
    }

    fn set_data(&mut self, data: &dyn std::any::Any) {
        if let Some(prompt) = data.downcast_ref::<RunningPrompt>() {
            let buttons_before = self.buttons().len();
            self.prompt = Some(prompt.clone());
            if self.buttons().len() != buttons_before {
                self.focus = 0;
            }
        }
    }

    fn paint(&mut self, mut ctx: ViewerPaint<'_>) {
        self.paint_view(ctx.lend());
        self.frames().ask(ctx.scene, "running-work");
    }

    /// The stopping programs' list, by the wheel.
    fn scroll(&mut self, _dx: f32, dy: f32) -> bool {
        let Some(most) = self.stopping().map(crate::stopping::max_scroll) else { return false };
        let to = (self.scroll + dy / self.scale.max(1.0)).clamp(0.0, most);
        let moved = (to - self.scroll).abs() > f32::EPSILON;
        self.scroll = to;
        moved
    }

    /// A press on the list's scrollbar: its thumb taken, or the list moved there.
    fn press(&mut self, p: kernel::Point, clicks: u32) -> Option<ViewerAction> {
        self.with_controls(|c, parts| c.press(parts, p, clicks));
        None
    }

    /// The held part follows the pointer: `true` if the list moved.
    fn drag(&mut self, p: kernel::Point) -> bool {
        let before = self.scroll;
        self.with_controls(|c, parts| c.drag(parts, p));
        (self.scroll - before).abs() > f32::EPSILON
    }

    fn release(&mut self) -> bool {
        self.with_controls(|c, parts| c.release(parts)).is_some_and(|(_, changed)| changed)
    }

    /// The scrollbar widens under the mouse.
    fn hover(&mut self, p: kernel::Point) -> bool {
        self.with_controls(|c, parts| c.hover(parts, Some(p)))
    }

    fn command(&mut self, id: &str) -> bool {
        let Some(button) = self.buttons().iter().find(|b| b.id() == id).copied() else {
            return false;
        };
        self.answer(button.answer());
        true
    }

    fn take_action(&mut self) -> Option<ViewerAction> {
        self.action.take()
    }

    fn in_tab(&self) -> Option<&dyn ui_components::InTab> {
        Some(self)
    }

    fn in_tab_mut(&mut self) -> Option<&mut dyn ui_components::InTab> {
        Some(self)
    }

    fn modal_mut(&mut self) -> Option<&mut dyn ui_components::ModalView> {
        Some(self)
    }

    fn upkeep(&self) -> Option<&dyn ui_components::Upkeep> {
        Some(self)
    }

    fn upkeep_mut(&mut self) -> Option<&mut dyn ui_components::Upkeep> {
        Some(self)
    }

    fn pointing(&self) -> Option<&dyn ui_components::Pointing> {
        Some(self)
    }

    fn pointing_mut(&mut self) -> Option<&mut dyn ui_components::Pointing> {
        Some(self)
    }
}

mod capabilities;
mod paint;
#[cfg(test)]
#[path = "../../tests/unit/views/view.rs"]
mod tests;
