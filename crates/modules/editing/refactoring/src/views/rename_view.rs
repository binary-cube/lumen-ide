//! The rename preview (a tab): the new name's field, then every place the rename changes,
//! file by file — each with a checkbox, its line and the line as it will read — and the
//! files renamed with the symbol. The places are found on a background thread; the
//! preview follows the name as it's typed (only the replacements change, nothing is
//! searched again).

use std::sync::Arc;

use crate::application::finding::{Finding, FindingMessage};
use i18n::{t, tr};
use kernel::{Point, Rect};
use reactive::{Seen, Store};
use refactor::application::{Conflict, RenameContext, plan_rename};
use refactor::{Plan, valid_name};
use render_api::Quad;
use text_layout::Font;
use ui_components::control::{Control, Controls};
use ui_components::ds::{self, Ctx, Tone, radius, space};
use ui_components::tools::panel::KeyReach;
use ui_components::{Viewer, ViewerAction, ViewerKey, ViewerPaint};
use ui_kit::{TextInput, TextInputStyle, draw_text};

use crate::application::plan_shown::{PlanChoice, PlanMessage, PlanShown};
use crate::views::name_field::NameField;
use crate::views::page::{MIN_LIST, PageScroll};
#[cfg(test)]
pub use crate::views::plan_list::Row;
use crate::views::plan_list::{Places, PlanList};

/// The extension of the view's virtual tab.
pub const EXTENSION: &str = "view-rename";

/// What the view is opened with.
#[derive(Debug, Clone)]
pub struct RenameData {
    pub context: RenameContext,
    /// The new name already typed (renaming a class's file); `None`: the old one, selected.
    pub name: Option<String>,
}

/// What a click hit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hit {
    Apply,
    /// The `esc` key cap: drops the refactoring.
    Close,
}

/// The name field's place among the controls (see [`RenameView::with_controls`]).
const FIELD: usize = 2;

/// The worker a new name's clashes are found on.
const CONFLICTS_THREAD: &str = "refactor-conflicts";

#[derive(Default)]
pub struct RenameView {
    context: Option<RenameContext>,
    /// What is typed before the name and not shown in the field (a PHP variable's `$`).
    prefix: String,
    name: TextInput,
    /// Where the name's field was drawn last.
    name_area: Option<Rect>,
    /// A key or a text reached the name: the preview follows it.
    edited: bool,
    /// The plan shown and what's chosen in it (its model).
    shown: reactive::Store<PlanShown>,
    /// What its list chose last, for the model.
    chosen: Option<PlanChoice>,
    /// The places on their worker and what it found ([`Finding`]), and the answer last taken.
    planning: Store<Finding<Plan>>,
    planned: Seen,
    /// What the typed name would clash with.
    conflicts: Vec<Conflict>,
    /// The newest name's clashes, on their worker (the index read, maybe a file: never at a
    /// key on the UI thread; a newer name replaces it), and the answer last taken.
    checking: Store<Finding<Vec<Conflict>>>,
    checked: Seen,
    /// An action produced by a key (Enter applies), picked up by the app.
    action: Option<ViewerAction>,
    hits: Vec<(Rect, Hit)>,
    hover: Option<Hit>,
    list: PlanList,
    page: PageScroll,
    /// Its controls' state of use (see [`RenameView::with_controls`]).
    controls: Controls,
    /// What a press on the places decided, taken by the click.
    clicked: Option<ViewerAction>,
}

impl std::fmt::Debug for RenameView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RenameView").field("name", &self.new_name()).finish_non_exhaustive()
    }
}

impl RenameView {
    /// The name as it will be written (`$` included for a PHP variable).
    pub fn new_name(&self) -> String {
        format!("{}{}", self.prefix, self.name.text())
    }

    fn old_name(&self) -> &str {
        self.context.as_ref().map_or("", |c| c.target.name.as_str())
    }

    /// The typed name is a valid identifier, other than the old one.
    pub fn name_ok(&self) -> bool {
        let Some(context) = &self.context else { return false };
        let name = self.new_name();
        name != context.target.name && valid_name(&name, context.target.style)
    }

    /// Can be applied: a valid new name and at least one place chosen.
    pub fn can_apply(&self) -> bool {
        self.name_ok() && self.shown.model().plan.get().as_ref().is_some_and(|p| p.chosen().0 > 0)
    }

    /// The plan, once found (for tests and the app).
    pub fn plan(&self) -> Option<&Plan> {
        self.shown.model().plan.get().as_ref()
    }

    /// Sets the found plan (from the background search, or directly in tests).
    pub fn set_plan(&mut self, plan: Plan) {
        self.shown.send(PlanMessage::Show(Some(Box::new(plan))));
        self.shown.drain();
        self.name_changed();
    }

    /// The name was edited: the replacements follow it.
    fn name_changed(&mut self) {
        let name = self.new_name();
        // Nothing typed yet: the places show the old name.
        let shown =
            if self.name.text().is_empty() { self.old_name().to_owned() } else { name.clone() };
        self.shown.send(PlanMessage::Replace(shown));
        self.shown.drain();
        let Some(context) = self.context.as_ref().filter(|_| self.name_ok()) else {
            self.checking.send(FindingMessage::Set(Vec::new()));
            self.take_found();
            return;
        };
        let check = Arc::clone(&context.conflicts);
        let job = Box::new(move |_: &dyn Fn() -> bool| Some(check.conflicts(&name)));
        self.checking.send(FindingMessage::Find(CONFLICTS_THREAD, job));
        self.take_found();
    }

    /// What the typed name clashes with (for tests and the app).
    pub fn conflicts(&self) -> &[Conflict] {
        &self.conflicts
    }

    /// Types `text` into the name field.
    pub fn type_name(&mut self, text: &str) {
        self.with_controls(|c, parts| c.text(parts, text));
        self.follow_name();
    }

    /// The name was reached by a key or a text: the preview follows it.
    fn follow_name(&mut self) {
        if std::mem::take(&mut self.edited) {
            self.name_changed();
        }
    }

    /// The action applying the chosen places (`None` if it can't be applied).
    pub fn apply(&self) -> Option<ViewerAction> {
        if !self.can_apply() {
            return None;
        }
        Some(ViewerAction::ApplyRefactoring(self.shown.model().plan.get().clone()?))
    }

    #[cfg(test)]
    pub(crate) fn toggle(&mut self, row: Row) {
        self.shown.send(PlanMessage::Choose(PlanChoice::Toggle(row)));
        self.shown.drain();
    }

    fn search(&mut self) {
        let Some(context) = self.context.clone() else { return };
        let job = Box::new(move |stopped: &dyn Fn() -> bool| {
            Some(plan_rename(
                &context.target,
                (context.sources.as_ref(), context.resolver.as_ref(), &stopped),
            ))
        });
        self.planning.send(FindingMessage::Find("refactor-rename", job));
        self.take_found();
    }

    /// What the searches found since they were last looked at, taken: the places (the
    /// replacements following the name), the clashes. Whether anything came.
    fn take_found(&mut self) -> bool {
        // A job run at once (a runner of the caller's) has its answer at the second drain.
        for _ in 0..2 {
            let planned = self.planning.drain().changed;
            if !(self.checking.drain().changed || planned) {
                break;
            }
        }
        let mut changed = false;
        if self.checked.changed(self.checking.model().found.stamp()) {
            self.conflicts = self.checking.model().found.get().clone().unwrap_or_default();
            changed = true;
        }
        if self.planned.changed(self.planning.model().found.stamp())
            && let Some(plan) = self.planning.model().found.get().clone()
        {
            self.set_plan(plan);
            changed = true;
        }
        changed
    }

    /// Its controls (the page's scrollbar, the places, the name's field), the topmost first.
    /// The field is the page's only one with keys: it has the focus from `set_data` on.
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
            NameField { input: &mut self.name, area: self.name_area, edited: &mut self.edited };
        let mut parts: [&mut dyn Control; 3] = [&mut self.page, &mut places, &mut field];
        f(&mut self.controls, &mut parts)
    }
}

impl Viewer for RenameView {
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
        let Some(data) = data.downcast_ref::<RenameData>() else { return };
        let name = data.context.target.name.clone();
        // The language's sigil (`$total`) stays: only the name after it is typed.
        let sigil = data.context.target.style.sigil.filter(|s| name.starts_with(*s));
        self.prefix = sigil.map(String::from).unwrap_or_default();
        self.name.set_text(&name[self.prefix.len()..]);
        self.name.select_all();
        self.context = Some(data.context.clone());
        if let Some(new) = &data.name {
            self.name.set_text(new);
            self.name.end(false);
        }
        self.shown.send(PlanMessage::Show(None));
        self.shown.drain();
        self.conflicts = Vec::new();
        self.name_changed();
        self.search();
    }

    fn poll(&mut self) -> bool {
        // The newest name's clashes, the places once found.
        self.take_found()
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
        // The page's scrollbar, a place, the name's field.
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
#[path = "../../tests/unit/views/rename_view.rs"]
mod tests;
