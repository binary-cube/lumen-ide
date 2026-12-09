//! "Your changes are in the way": the modal shown when switching would lose changes (the
//! files being worked on differ on the target too). It lists those files with their states
//! and offers to put the work aside and switch (the default, `↵`), to throw the changes away
//! and switch (asked once more: the button arms first), to commit first, or to cancel. The
//! work runs on a worker; the dialog closes once it's done, git's refusal shown in it.

use std::path::Path;
use std::sync::Arc;

use crate::application::write::{GitWrite, Phase, WriteMessage};
use i18n::{t, tr};
use kernel::{Point, Rect};
use reactive::{Seen, Store};
use ui_components::control::{Control, Controls, Scrolled};
use ui_components::ds::{self, Ctx};
use ui_components::{
    EdgeScrollbar, Viewer, ViewerAction, ViewerCursor, ViewerKey, ViewerKind, ViewerPaint,
    ViewerProvider,
};
use ui_kit::draw_text;
use version_control::{Repository, SwitchTarget};
use workbench_model::Notification;

use crate::switch::InTheWay;

/// The extension of the dialog's view.
pub const EXTENSION: &str = "view-git-switch";

/// What the dialog is opened with.
#[derive(Clone)]
pub struct SwitchRequest {
    pub repo: Arc<dyn Repository>,
    pub target: SwitchTarget,
    /// What's switched to, for the user.
    pub label: String,
    pub files: Vec<InTheWay>,
}

#[derive(Debug)]
pub(crate) struct SwitchDialogProvider;

impl ViewerProvider for SwitchDialogProvider {
    fn id(&self) -> &'static str {
        "git.switch"
    }

    fn kind(&self, path: &Path) -> Option<ViewerKind> {
        path.extension().is_some_and(|e| e == EXTENSION).then_some(ViewerKind::Replace)
    }

    fn open(&self, _path: &Path) -> std::io::Result<Box<dyn Viewer>> {
        Ok(Box::new(SwitchDialog::default()))
    }
}

/// A footer's button (its command id is [`Hit::id`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hit {
    Stash,
    Discard,
    Commit,
    Cancel,
}

impl Hit {
    const ALL: [Self; 4] = [Self::Stash, Self::Discard, Self::Commit, Self::Cancel];

    fn id(self) -> &'static str {
        match self {
            Self::Stash => "stash",
            Self::Discard => "discard",
            Self::Commit => "commit_first",
            Self::Cancel => "cancel",
        }
    }
}

/// A file's row height (logical pixels).
const ROW_H: f32 = 26.0;
/// The rows shown before the list scrolls.
const ROWS_SHOWN: usize = 8;

#[derive(Default)]
pub struct SwitchDialog {
    request: Option<SwitchRequest>,
    /// The discard button was pressed once: the next press throws the changes away.
    armed: bool,
    /// The switch and what came of it ([`GitWrite`]: the work put aside, if any), and the
    /// outcome last seen.
    write: Store<GitWrite<Option<String>>>,
    seen: Seen,
    done: bool,
    notes: Vec<Notification>,
    action: Option<ViewerAction>,
    list: Rect,
    scroll: f32,
    /// How far the files scroll, and where the dialog was drawn (the wheel is the files'
    /// anywhere over it): from the last paint.
    max_scroll: f32,
    bounds: Rect,
    bar: EdgeScrollbar,
    badges: Vec<(Rect, version_control::FileState)>,
    /// Its parts' state of use (see [`Self::with_controls`]).
    controls: Controls,
}

impl std::fmt::Debug for SwitchDialog {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SwitchDialog").field("done", &self.done).finish_non_exhaustive()
    }
}

impl SwitchDialog {
    /// The switch run on a worker: the work put aside first when `stash`, else thrown away.
    pub fn go(&mut self, stash: bool) -> bool {
        if self.write.model().running() {
            return false;
        }
        let Some(r) = self.request.clone() else { return false };
        self.write.send(WriteMessage::Run(
            crate::WRITE_POOL,
            Box::new(move || {
                let done = if stash {
                    let options = crate::switch::put_aside_options(&r.label);
                    let before = r.repo.stashes().first().map(|s| s.id.clone());
                    r.repo.stash_push(&options).and_then(|()| {
                        let made = r.repo.stashes().first().map(|s| s.id.clone());
                        let made = made.filter(|id| Some(id) != before.as_ref());
                        match r.repo.switch(&r.target, false) {
                            Ok(()) => Ok(made),
                            Err(e) => {
                                // Not switched: the work put back where it was.
                                if let Some(id) = &made {
                                    let _ = r.repo.stash_apply(id, true);
                                }
                                Err(e)
                            }
                        }
                    })
                } else {
                    r.repo.switch(&r.target, true).map(|()| None)
                };
                crate::refs_store::moved(r.repo.root());
                done
            }),
        ));
        self.write.drain();
        true
    }

    fn press_hit(&mut self, hit: Hit) {
        match hit {
            Hit::Stash => {
                self.go(true);
            }
            Hit::Discard if self.armed => {
                self.go(false);
            }
            Hit::Discard => self.armed = true,
            Hit::Commit => {
                self.action = Some(ViewerAction::RunCommand(crate::COMMIT.0.to_owned()));
                self.done = true;
            }
            Hit::Cancel => self.action = Some(ViewerAction::Close),
        }
    }

    fn content(&self) -> f32 {
        self.request.as_ref().map_or(0, |r| r.files.len()) as f32 * ROW_H
    }

    /// Its parts used as controls (the files' scrollbar with the offset it moves, the wheel
    /// anywhere over the dialog), the topmost first, with their state of use.
    fn with_controls<R>(
        &mut self,
        f: impl FnOnce(&mut Controls, &mut [&mut dyn Control]) -> R,
    ) -> R {
        let mut files = Scrolled {
            bar: &mut self.bar,
            offset: &mut self.scroll,
            area: self.bounds,
            max: self.max_scroll,
        };
        let mut parts: [&mut dyn Control; 1] = [&mut files];
        f(&mut self.controls, &mut parts)
    }
}

impl Viewer for SwitchDialog {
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
        let Some(request) = data.downcast_ref::<SwitchRequest>() else { return };
        self.request = Some(request.clone());
    }

    fn poll(&mut self) -> bool {
        let drained = self.write.drain().changed;
        if !self.seen.changed(self.write.model().phase.stamp()) {
            return drained;
        }
        match self.write.model().phase.get().clone() {
            Phase::Done(made) => {
                let label = self.request.as_ref().map(|r| r.label.clone()).unwrap_or_default();
                if let (Some(id), Some(r)) = (&made, &self.request) {
                    crate::switch::remember_put_aside(r.repo.root(), id.clone());
                }
                self.notes.push(crate::switch::switched(&label, 0, made.is_some()));
                self.done = true;
            }
            Phase::Failed(_) => self.armed = false,
            Phase::Idle | Phase::Running => {}
        }
        true
    }

    fn take_notifications(&mut self) -> Vec<Notification> {
        std::mem::take(&mut self.notes)
    }

    fn paint(&mut self, mut ctx: ViewerPaint<'_>) {
        self.paint_view(ctx.lend());
        self.frames().ask(ctx.scene, "git-switch");
    }

    fn press(&mut self, p: Point, clicks: u32) -> Option<ViewerAction> {
        self.with_controls(|c, parts| c.press(parts, p, clicks));
        None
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

    /// The files', wherever the mouse is over the dialog (told no point: its middle).
    fn scroll(&mut self, dx: f32, dy: f32) -> bool {
        let over = self.bounds.center();
        self.with_controls(|c, parts| c.scroll(parts, over, (dx, dy))).is_some()
    }

    fn hover(&mut self, p: Point) -> bool {
        self.with_controls(|c, parts| c.hover(parts, Some(p)))
    }

    fn command(&mut self, id: &str) -> bool {
        let Some(hit) = Hit::ALL.into_iter().find(|h| h.id() == id) else { return false };
        if !self.write.model().running() {
            self.press_hit(hit);
        }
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
#[path = "../../tests/unit/views/switch_dialog.rs"]
mod tests;
