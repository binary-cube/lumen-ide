//! The stash dialogs (module modals, closed only by ×, Esc or their buttons):
//! - Stash Changes…: a message (git's own when left empty), whether what's staged stays
//!   staged, whether the untracked files go too, whether only what's staged goes (a git that
//!   can't greys it out, and options that don't go together grey each other out); of chosen
//!   files only when opened on them;
//! - Apply Stash…: the stash brought back, dropped after when chosen.
//!
//! What it needs is read in the background before it opens; the work runs on a worker and
//! the dialog closes once it's done, git's refusal shown in it.

use std::path::Path;
use std::sync::Arc;
use ui_components::ds::Pen;
use ui_components::ds::space;
use ui_components::ds::type_scale;

use crate::application::write::{GitWrite, Phase, WriteMessage};
use i18n::{t, tr};
use kernel::{Point, Rect};
use reactive::{Seen, Store};
use ui_components::control::{Control, Controls};

use crate::views::dialog_field::DialogField;
use ui_components::ds::{self, Ctx};
use ui_components::{
    KeyReach, Viewer, ViewerAction, ViewerCursor, ViewerKey, ViewerKind, ViewerPaint,
    ViewerProvider,
};
use ui_kit::{TextInput, draw_text};
use version_control::{Repository, Stash, StashOptions};
use workbench_model::{CommandHandler, Completion, Notification, WorkbenchHost};

use crate::views::dialog_field::CHECK_ROW_H;

/// The extension of the dialogs' view.
pub const EXTENSION: &str = "view-git-stash";

/// What a Stash Changes… starts with.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct StashPreset {
    /// Only what's staged ticked.
    pub staged_only: bool,
    /// Only these files (none: all).
    pub paths: Vec<String>,
}

/// Which dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StashAsked {
    /// The changes put aside: on `branch`; `staged`: this git stashes what's staged alone.
    Push { branch: String, staged: bool, preset_staged: bool, paths: Vec<String> },
    /// A stash brought back.
    Apply(Stash),
}

/// What a dialog is opened with.
#[derive(Clone)]
pub struct StashRequest {
    pub repo: Arc<dyn Repository>,
    pub asked: StashAsked,
}

#[derive(Debug)]
pub(crate) struct StashDialogProvider;

impl ViewerProvider for StashDialogProvider {
    fn id(&self) -> &'static str {
        "git.stash"
    }

    fn kind(&self, path: &Path) -> Option<ViewerKind> {
        path.extension().is_some_and(|e| e == EXTENSION).then_some(ViewerKind::Replace)
    }

    fn open(&self, _path: &Path) -> std::io::Result<Box<dyn Viewer>> {
        Ok(Box::new(StashDialog::default()))
    }
}

/// Stash Changes…, opened on `preset` (what's read first, in the background).
pub(crate) fn open_push(host: &mut dyn WorkbenchHost, preset: StashPreset) -> bool {
    let Some(repo) = host.repository() else { return false };
    host.spawn(Box::new(move || {
        let branch = repo.branch().unwrap_or_else(|| "HEAD".into());
        let staged = repo.stashes_staged();
        let anything = repo.staged_files().map(|f| !f.is_empty()).unwrap_or(false);
        Box::new(move |host: &mut dyn WorkbenchHost| {
            if !anything {
                host.notify(Notification::info(t("git.stash_nothing")));
                return;
            }
            let asked = StashAsked::Push {
                branch,
                staged,
                preset_staged: preset.staged_only && staged,
                paths: preset.paths,
            };
            host.open_modal(&t("git.stash_title"), EXTENSION, &StashRequest { repo, asked });
        }) as Completion
    }));
    true
}

/// Apply Stash… on `stash`, as a view's action.
pub(crate) fn apply_action(stash: Stash) -> ViewerAction {
    ViewerAction::WithHost(ui_components::WithHost::once(move |host| {
        let Some(repo) = host.repository() else { return };
        let request = StashRequest { repo, asked: StashAsked::Apply(stash) };
        host.open_modal(&t("git.stash_apply_title"), EXTENSION, &request);
    }))
}

/// The Git menu's Stash Changes….
pub(crate) struct StashChanges;

impl CommandHandler for StashChanges {
    fn enabled(&self, host: &dyn WorkbenchHost) -> bool {
        host.repository().is_some()
    }

    fn run(&self, host: &mut dyn WorkbenchHost) -> bool {
        open_push(host, StashPreset::default())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hit {
    Message,
    KeepIndex,
    Untracked,
    StagedOnly,
    Pop,
}

#[derive(Default)]
pub struct StashDialog {
    request: Option<StashRequest>,
    message: TextInput,
    keep_index: bool,
    untracked: bool,
    staged_only: bool,
    /// Apply: dropped after.
    pop: bool,
    hits: Vec<(Rect, Hit)>,
    hover: Option<Hit>,
    tips: Vec<(Rect, String)>,
    action: Option<ViewerAction>,
    /// The write and what came of it ([`GitWrite`]), and the outcome last seen.
    write: Store<GitWrite<()>>,
    seen: Seen,
    done: bool,
    notes: Vec<Notification>,
    /// Its parts' state of use (see [`Self::with_controls`]).
    controls: Controls,
}

/// The place of its one part, the message, in [`StashDialog::with_controls`].
const MESSAGE: usize = 0;

impl std::fmt::Debug for StashDialog {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StashDialog").field("done", &self.done).finish_non_exhaustive()
    }
}

impl StashDialog {
    fn pushing(&self) -> bool {
        matches!(self.request.as_ref().map(|r| &r.asked), Some(StashAsked::Push { .. }))
    }

    /// The options as ticked.
    pub fn options(&self) -> StashOptions {
        let paths = match self.request.as_ref().map(|r| &r.asked) {
            Some(StashAsked::Push { paths, .. }) => paths.clone(),
            _ => Vec::new(),
        };
        let message = self.message.text().trim();
        StashOptions {
            message: (!message.is_empty()).then(|| message.to_owned()),
            keep_index: self.keep_index,
            untracked: self.untracked,
            staged_only: self.staged_only,
            paths,
        }
    }

    /// Whether `hit`'s option can be ticked now (one that doesn't go with what's ticked
    /// can't; nor only-staged on a git without it).
    fn can_tick(&self, hit: Hit) -> bool {
        if hit == Hit::Pop {
            return true;
        }
        let Some(StashAsked::Push { staged, paths, .. }) = self.request.as_ref().map(|r| &r.asked)
        else {
            return false;
        };
        match hit {
            Hit::KeepIndex | Hit::Untracked => !self.staged_only,
            Hit::StagedOnly => *staged && !self.keep_index && !self.untracked && paths.is_empty(),
            _ => true,
        }
    }

    fn tick(&mut self, hit: Hit) {
        if !self.can_tick(hit) {
            return;
        }
        match hit {
            Hit::KeepIndex => self.keep_index = !self.keep_index,
            Hit::Untracked => self.untracked = !self.untracked,
            Hit::StagedOnly => self.staged_only = !self.staged_only,
            Hit::Pop => self.pop = !self.pop,
            _ => {}
        }
    }

    /// The stash made or applied on a worker; the dialog closes once it's done.
    pub fn go(&mut self) -> bool {
        if self.write.model().running() {
            return false;
        }
        let Some(r) = self.request.clone() else { return false };
        let options = self.options();
        if options.check().is_err() {
            return false;
        }
        let pop = self.pop;
        self.tell(WriteMessage::Run(
            crate::WRITE_POOL,
            Box::new(move || {
                let result = match &r.asked {
                    StashAsked::Push { .. } => r.repo.stash_push(&options),
                    StashAsked::Apply(stash) => r.repo.stash_apply(&stash.id, pop),
                };
                crate::refs_store::moved(r.repo.root());
                result
            }),
        ));
        true
    }

    /// `message` to the write's model, applied now.
    fn tell(&mut self, message: WriteMessage<()>) {
        self.write.send(message);
        self.write.drain();
    }

    /// Its parts used as controls (the message's field), the topmost first, with their
    /// state of use. The field has the focus from the start and keeps it whatever is
    /// pressed (its controls are sticky).
    fn with_controls<R>(
        &mut self,
        f: impl FnOnce(&mut Controls, &mut [&mut dyn Control]) -> R,
    ) -> R {
        let mut message = DialogField { input: &mut self.message };
        let mut parts: [&mut dyn Control; 1] = [&mut message];
        f(&mut self.controls, &mut parts)
    }

    fn hit(&self, p: Point) -> Option<Hit> {
        self.hits.iter().rev().find(|(r, _)| r.contains(p)).map(|(_, h)| *h)
    }

    fn done_note(&self) -> String {
        if self.pushing() {
            t("git.stash_made")
        } else if self.pop {
            t("git.stash_popped")
        } else {
            t("git.stash_applied")
        }
    }

    /// A checkbox row at `y` with `label`: its rectangle.
    fn check_row(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (x, y, width): (f32, f32, f32),
        (hit, on, label): (Hit, bool, &str),
    ) -> Rect {
        let ds = pen.ds;
        let px = |v: f32| ds.px(v);
        let row = Rect::new((x, y), (width, px(CHECK_ROW_H)));
        let enabled = self.can_tick(hit);
        let state = if on { ds::Check::On } else { ds::Check::Off };
        let mid = row.min_y() + row.size.height / 2.0;
        let r = ds::checkbox(pen, (row.min_x(), mid), (state, enabled));
        let font = ds.ui_font(type_scale::FIELD);
        let shaped = pen.text.shape_line(label, &font);
        let color = if enabled { ds.palette.text } else { ds.palette.text_muted };
        let baseline = ds::optical_baseline(row.min_y(), row.size.height, &font);
        draw_text(pen.layer, (&shaped, (r.max_x() + px(space::SM), baseline), color));
        self.hits.push((row, hit));
        row
    }
}

impl Viewer for StashDialog {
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
        let Some(request) = data.downcast_ref::<StashRequest>() else { return };
        if let StashAsked::Push { preset_staged, .. } = &request.asked {
            self.staged_only = *preset_staged;
        }
        self.request = Some(request.clone());
        // A press beside the field leaves it the focus.
        self.controls = Controls::sticky();
        self.with_controls(|c, parts| c.focus(parts, Some(MESSAGE)));
    }

    fn poll(&mut self) -> bool {
        let drained = self.write.drain().changed;
        if !self.seen.changed(self.write.model().phase.stamp()) {
            return drained;
        }
        if matches!(self.write.model().phase.get(), Phase::Done(())) {
            self.notes.push(Notification::success(self.done_note()));
            self.done = true;
        }
        true
    }

    fn take_notifications(&mut self) -> Vec<Notification> {
        std::mem::take(&mut self.notes)
    }

    fn paint(&mut self, mut ctx: ViewerPaint<'_>) {
        self.paint_view(ctx.lend());
        self.frames().ask(ctx.scene, "git-stash");
    }

    fn press(&mut self, p: Point, clicks: u32) -> Option<ViewerAction> {
        // The field takes its press (the caret put, a word or all of it selected); a press
        // elsewhere leaves it the focus.
        let pressed = self.with_controls(|c, parts| c.press(parts, p, clicks));
        if pressed.is_some() {
            return self.action.take();
        }
        match self.hit(p) {
            Some(Hit::Message) | None => {}
            Some(hit) if !self.write.model().running() => self.tick(hit),
            Some(_) => {}
        }
        self.action.take()
    }

    fn click(&mut self, p: Point) -> Option<ViewerAction> {
        self.press(p, 1)
    }

    fn drag(&mut self, p: Point) -> bool {
        self.with_controls(|c, parts| c.drag(parts, p)).is_some_and(|(_, moved)| moved)
    }

    fn release(&mut self) -> bool {
        self.with_controls(|c, parts| c.release(parts)).is_some_and(|(_, changed)| changed)
    }

    fn hover(&mut self, p: Point) -> bool {
        let hover = self.hit(p);
        let changed = hover != self.hover;
        self.hover = hover;
        self.with_controls(|c, parts| c.hover(parts, Some(p))) | changed
    }

    fn command(&mut self, id: &str) -> bool {
        match id {
            "go" => self.go(),
            "cancel" => {
                self.action = Some(ViewerAction::Close);
                true
            }
            _ => self.with_controls(|c, parts| c.command(parts, id)).is_some(),
        }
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

    fn selecting(&self) -> Option<&dyn ui_components::Selecting> {
        Some(self)
    }

    fn selecting_mut(&mut self) -> Option<&mut dyn ui_components::Selecting> {
        Some(self)
    }

    fn pointing(&self) -> Option<&dyn ui_components::Pointing> {
        Some(self)
    }

    fn pointing_mut(&mut self) -> Option<&mut dyn ui_components::Pointing> {
        Some(self)
    }
}

impl StashDialog {
    fn go_label(&self) -> String {
        if self.pushing() { t("git.stash_go") } else { t("git.stash_apply_go") }
    }
}

mod capabilities;
mod paint;
#[cfg(test)]
#[path = "../../tests/unit/views/stash_dialog.rs"]
mod tests;
