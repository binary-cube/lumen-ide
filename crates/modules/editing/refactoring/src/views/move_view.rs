//! The Move preview (a tab): where the file / folder goes — the namespace its classes take
//! (their folder follows it, PSR-4), or the folder for anything else — then every place the
//! move changes, file by file, as the other refactorings show them. The project is scanned
//! once on a background thread; the plan follows the namespace as it's typed.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::application::finding::{Finding, FindingMessage};
use i18n::{t, tr};
use kernel::{Point, Rect};
use reactive::{Seen, Store};
use refactor::Plan;
use refactor::moving::{MoveContext, MoveFacts, plan_move, scan_for_move};
use render_api::Quad;
use text_layout::Font;
use ui_components::control::{Control, Controls};
use ui_components::ds::{self, Ctx, Tone, radius};
use ui_components::tools::panel::KeyReach;
use ui_components::{Viewer, ViewerAction, ViewerKey, ViewerPaint};
use ui_kit::{TextInput, draw_text};

use crate::application::plan_shown::{PlanChoice, PlanMessage, PlanShown};
use crate::views::name_field::NameField;
use crate::views::page::{MIN_LIST, PageScroll};
use crate::views::plan_list::{Places, PlanList};

/// The extension of the view's virtual tab.
pub const EXTENSION: &str = "view-move";

/// What the view is opened with.
#[derive(Debug, Clone)]
pub struct MoveData {
    pub context: MoveContext,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hit {
    Apply,
    Close,
}

/// The field's place among the controls (see [`MoveView::with_controls`]).
const FIELD: usize = 2;

/// Why the move can't be applied as typed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    InvalidNamespace,
    /// Already there (nothing to move).
    Same,
    /// Something with that name is already there.
    Exists,
    /// A folder into itself.
    IntoItself,
}

#[derive(Default)]
pub struct MoveView {
    context: Option<MoveContext>,
    /// The namespace (classes) or the folder, relative to the project (anything else).
    field: TextInput,
    /// Where the field was drawn last.
    field_area: Option<Rect>,
    /// A key or a text reached the field: the plan follows it.
    edited: bool,
    facts: Option<Arc<MoveFacts>>,
    /// The search on its worker (`None` once done: cancelled by a newer one).
    scanning: Store<Finding<MoveFacts>>,
    seen: Seen,
    /// The plan shown and what's chosen in it (its model).
    shown: reactive::Store<PlanShown>,
    /// What its list chose last, for the model.
    chosen: Option<PlanChoice>,
    action: Option<ViewerAction>,
    hits: Vec<(Rect, Hit)>,
    hover: Option<Hit>,
    list: PlanList,
    page: PageScroll,
    /// Its controls' state of use (see [`MoveView::with_controls`]).
    controls: Controls,
    /// What a press on the places decided, taken by the click.
    clicked: Option<ViewerAction>,
    /// Whether each destination typed is taken, asked of the disk on a worker (never on the
    /// UI thread, never again for the same one).
    taken: Taken,
}

/// The pool asking the disk whether a destination is taken.
const TAKEN_POOL: &str = "refactor-destination";
/// The destinations kept with their answer.
const TAKEN_KNOWN: usize = 64;

/// Whether each destination is taken (a file or a folder there).
struct Taken(ui_components::asked::Asked<PathBuf, bool>);

impl Default for Taken {
    fn default() -> Self {
        Self(ui_components::asked::Asked::new(TAKEN_POOL, TAKEN_KNOWN))
    }
}

impl std::fmt::Debug for Taken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

impl std::fmt::Debug for MoveView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MoveView").field("field", &self.field.text()).finish_non_exhaustive()
    }
}

impl MoveView {
    /// Its classes' namespace is typed (else a folder).
    fn by_namespace(&self) -> bool {
        self.context.as_ref().is_some_and(|c| c.rules.is_some() && !c.target.classes.is_empty())
    }

    /// Where the moved entry ends up, as typed.
    pub fn destination(&self) -> Option<PathBuf> {
        let context = self.context.as_ref()?;
        let typed = self.field.text().trim();
        Some(if self.by_namespace() {
            context.target.destination(context.roots.separator.trim(typed), &context.roots)
        } else {
            let folder = typed.trim_matches(|c| c == '/' || c == '\\');
            let dir =
                if folder.is_empty() { context.root.clone() } else { context.root.join(folder) };
            dir.join(context.target.name())
        })
    }

    pub fn problem(&self) -> Option<Problem> {
        let context = self.context.as_ref()?;
        let separator = context.roots.separator;
        let typed = separator.trim(self.field.text().trim());
        if self.by_namespace() && !separator.valid_namespace(typed) {
            return Some(Problem::InvalidNamespace);
        }
        let to = self.destination()?;
        let from = &context.target.from;
        if to == *from {
            // The same place: only the namespace may change.
            let moves = context.target.moves(typed);
            return (!self.by_namespace() || moves.is_empty()).then_some(Problem::Same);
        }
        if to.starts_with(from) {
            return Some(Problem::IntoItself);
        }
        // Not known yet: asked at the paint, no problem shown meanwhile (`can_apply` waits).
        self.taken.0.get(&to).copied().unwrap_or(false).then_some(Problem::Exists)
    }

    pub fn plan(&self) -> Option<&Plan> {
        self.shown.model().plan.get().as_ref()
    }

    /// The destination typed, asked whether it's taken (its answer comes at a paint).
    fn ask_taken(&mut self) {
        if let Some(to) = self.destination() {
            self.taken.0.ask(to, |to| to.exists());
        }
    }

    /// Whether what the disk says of the destination typed is known.
    fn taken_known(&self) -> bool {
        self.destination().is_none_or(|to| self.taken.0.get(&to).is_some())
    }

    pub fn can_apply(&self) -> bool {
        self.taken_known()
            && self.problem().is_none()
            && self
                .shown
                .model()
                .plan
                .get()
                .as_ref()
                .is_some_and(|p| p.chosen().0 > 0 || p.renames.iter().any(|r| r.chosen))
    }

    pub fn apply(&self) -> Option<ViewerAction> {
        let mut plan = self.shown.model().plan.get().clone()?;
        if !self.can_apply() {
            return None;
        }
        // Moved only if it goes somewhere else.
        plan.renames.retain(|r| r.from != r.to);
        Some(ViewerAction::ApplyRefactoring(plan))
    }

    /// Types `text` into the field.
    pub fn type_text(&mut self, text: &str) {
        self.with_controls(|c, parts| c.text(parts, text));
        self.follow_field();
    }

    /// The field was reached by a key or a text: the plan follows it.
    fn follow_field(&mut self) {
        if std::mem::take(&mut self.edited) {
            self.replan();
        }
    }

    /// Sets the scanned files (from the background scan, or directly in tests).
    pub fn set_facts(&mut self, facts: MoveFacts) {
        self.facts = Some(Arc::new(facts));
        self.replan();
    }

    /// The plan for what's typed (quick: the files are scanned already).
    fn replan(&mut self) {
        self.ask_taken();
        let (Some(context), Some(facts)) = (&self.context, &self.facts) else { return };
        let Some(to) = self.destination() else { return };
        let ns = if self.by_namespace() { self.field.text().trim().trim_matches('\\') } else { "" };
        let mut plan = plan_move(context, facts, (ns, &to));
        // The checkboxes chosen by hand stay as they were for the same places.
        if let Some(old) = self.shown.model().plan.get() {
            for file in &mut plan.files {
                let Some(before) = old.files.iter().find(|f| f.path == file.path) else { continue };
                for o in &mut file.occurrences {
                    if let Some(b) = before
                        .occurrences
                        .iter()
                        .find(|b| b.range == o.range && b.replacement == o.replacement)
                    {
                        o.chosen = b.chosen;
                    }
                }
            }
        }
        self.shown.send(PlanMessage::Show(Some(Box::new(plan))));
        self.shown.drain();
    }

    fn scan(&mut self) {
        let Some(context) = self.context.clone() else { return };
        let Some(rules) = context.rules.clone().filter(|_| !context.target.classes.is_empty())
        else {
            self.set_facts(MoveFacts::default());
            return;
        };
        let job = Box::new(move |stopped: &dyn Fn() -> bool| {
            Some(scan_for_move(
                &context.target,
                (context.sources.as_ref(), rules.as_ref(), &stopped),
            ))
        });
        self.scanning.send(FindingMessage::Find("refactor-move", job));
        self.scanning.drain();
    }

    fn relative(&self, path: &Path) -> String {
        let root = self.context.as_ref().map(|c| c.root.as_path());
        let shown = root.and_then(|r| path.strip_prefix(r).ok()).unwrap_or(path);
        shown.to_string_lossy().into_owned()
    }

    /// Its controls (the page's scrollbar, the places, the field), the topmost first. The
    /// field is the page's only one with keys: it has the focus from `set_data` on.
    fn with_controls<R>(
        &mut self,
        f: impl FnOnce(&mut Controls, &mut [&mut dyn Control]) -> R,
    ) -> R {
        let mut places = Places {
            list: &mut self.list,
            plan: self.shown.model().plan.get().as_ref(),
            clicked: &mut self.clicked,
            chosen: &mut self.chosen,
        };
        let mut field =
            NameField { input: &mut self.field, area: self.field_area, edited: &mut self.edited };
        let mut parts: [&mut dyn Control; 3] = [&mut self.page, &mut places, &mut field];
        f(&mut self.controls, &mut parts)
    }
}

impl Viewer for MoveView {
    fn text_editing(&self) -> Option<&dyn ui_components::TextEditing> {
        Some(self)
    }

    fn text_editing_mut(&mut self) -> Option<&mut dyn ui_components::TextEditing> {
        Some(self)
    }

    fn set_data(&mut self, data: &dyn std::any::Any) {
        // The keys' part from the first data on: a press beside it leaves it the focus.
        if self.controls.focused().is_none() {
            self.controls = Controls::sticky();
            self.with_controls(|c, parts| c.focus(parts, Some(FIELD)));
        }
        let Some(data) = data.downcast_ref::<MoveData>() else { return };
        let context = data.context.clone();
        let initial = if context.rules.is_some() && !context.target.classes.is_empty() {
            context.target.initial_namespace()
        } else {
            let into =
                context.target.into.strip_prefix(&context.root).unwrap_or(&context.target.into);
            into.to_string_lossy().into_owned()
        };
        self.context = Some(context);
        self.field.set_text(&initial);
        self.field.end(false);
        self.shown.send(PlanMessage::Show(None));
        self.shown.drain();
        self.facts = None;
        self.ask_taken();
        self.scan();
    }

    fn poll(&mut self) -> bool {
        self.scanning.drain();
        // Still searching: nothing new to draw (its "searching" stays as it is).
        if !self.seen.changed(self.scanning.model().found.stamp()) {
            return false;
        }
        if let Some(found) = self.scanning.model().found.get().clone() {
            self.set_facts(found);
        }
        true
    }

    fn command(&mut self, id: &str) -> bool {
        self.with_controls(|c, parts| c.command(parts, id)).is_some()
    }

    fn take_action(&mut self) -> Option<ViewerAction> {
        self.action.take()
    }

    fn click(&mut self, p: Point) -> Option<ViewerAction> {
        // Nothing under the keys.
        if !self.page.contains(p) {
            return None;
        }
        // The page's scrollbar, a place, the field.
        if self.with_controls(|c, parts| c.press(parts, p, 1)).is_some() {
            if let Some(choice) = self.chosen.take() {
                self.shown.send(PlanMessage::Choose(choice));
                self.shown.drain();
            }
            return self.clicked.take();
        }
        let hit = self.hits.iter().rev().find(|(r, _)| r.contains(p)).map(|(_, h)| *h)?;
        match hit {
            Hit::Apply => self.apply(),
            Hit::Close => Some(ViewerAction::Close),
        }
    }

    fn hover(&mut self, p: Point) -> bool {
        let hover = self.hits.iter().rev().find(|(r, _)| r.contains(p)).map(|(_, h)| *h);
        let changed = hover != self.hover;
        self.hover = hover;
        self.with_controls(|c, parts| c.hover(parts, Some(p))) | changed
    }

    fn scroll(&mut self, _dx: f32, dy: f32) -> bool {
        self.page.scroll(&mut self.list, dy)
    }

    fn drag(&mut self, p: Point) -> bool {
        self.with_controls(|c, parts| c.drag(parts, p)).is_some_and(|(_, moved)| moved)
    }

    fn release(&mut self) -> bool {
        self.with_controls(|c, parts| c.release(parts)).is_some_and(|(_, changed)| changed)
    }

    fn paint(&mut self, ctx: ViewerPaint<'_>) {
        self.paint_view(ctx);
    }
}

mod capabilities;
mod paint;
#[cfg(test)]
#[path = "../../tests/unit/views/move_view.rs"]
mod tests;
