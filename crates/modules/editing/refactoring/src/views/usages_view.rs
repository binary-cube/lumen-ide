//! Find Usages (a tab): every place the symbol at the cursor is used, file by file — found
//! like a rename's places (the language's navigation decides; unsure places marked) —
//! each line shown with the name highlighted; a click opens it.

use crate::application::finding::{Finding, FindingMessage};
use i18n::{t, tr};
use kernel::{Point, Rect};
use reactive::{Seen, Store};
use refactor::application::{RenameContext, plan_rename};
use refactor::{Certainty, Plan};
use render_api::Quad;
use text_layout::Font;
use ui_components::control::{Control, Controls};
use ui_components::ds::{self, Ctx, Tone, radius};
use ui_components::{Viewer, ViewerAction, ViewerKey, ViewerPaint};
use ui_kit::draw_text;

use crate::application::plan_shown::{PlanChoice, PlanMessage, PlanShown};
use crate::views::page::{MIN_LIST, PageScroll};
use crate::views::plan_list::{Places, PlanList};

/// The extension of the view's virtual tab.
pub const EXTENSION: &str = "view-usages";

/// What the view is opened with.
#[derive(Debug, Clone)]
pub struct UsagesData {
    pub context: RenameContext,
}

#[derive(Default)]
pub struct UsagesView {
    context: Option<RenameContext>,
    /// The plan shown and what's chosen in it (its model).
    shown: reactive::Store<PlanShown>,
    /// What its list chose last, for the model.
    chosen: Option<PlanChoice>,
    /// The search on its worker and what it found ([`Finding`]), and the answer last taken.
    finding: Store<Finding<Plan>>,
    seen: Seen,
    list: PlanList,
    page: PageScroll,
    /// Its controls' state of use (see [`UsagesView::with_controls`]).
    controls: Controls,
    /// What a press on the places decided, taken by the click.
    clicked: Option<ViewerAction>,
    action: Option<ViewerAction>,
    close: Rect,
    close_hovered: bool,
}

impl std::fmt::Debug for UsagesView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UsagesView").finish_non_exhaustive()
    }
}

impl UsagesView {
    /// The places found (for tests and the app).
    pub fn usages(&self) -> Option<&Plan> {
        self.shown.model().plan.get().as_ref()
    }

    /// Sets what was found (from the background search, or directly in tests).
    pub fn set_usages(&mut self, mut plan: Plan) {
        // A rename's file renames aren't usages.
        plan.renames.clear();
        self.shown.send(PlanMessage::Show(Some(Box::new(plan))));
        self.shown.drain();
    }

    /// "12 usages in 4 files · 2 unsure".
    fn summary(&self) -> String {
        let Some(plan) = self.shown.model().plan.get() else { return t("refactor.searching") };
        let count: usize = plan.files.iter().map(|f| f.occurrences.len()).sum();
        if count == 0 {
            return t("refactor.no_usages");
        }
        let unsure = plan
            .files
            .iter()
            .flat_map(|f| &f.occurrences)
            .filter(|o| o.certainty == Certainty::Uncertain)
            .count();
        let found = tr!("refactor.usages_found", count = count, files = plan.files.len());
        if unsure == 0 {
            found
        } else {
            format!("{found} · {}", tr!("refactor.unsure_usages", count = unsure))
        }
    }

    fn search(&mut self) {
        let Some(context) = self.context.clone() else { return };
        let job = Box::new(move |stopped: &dyn Fn() -> bool| {
            // The same search as a rename's places: every occurrence, resolved.
            Some(plan_rename(
                &context.target,
                (context.sources.as_ref(), context.resolver.as_ref(), &stopped),
            ))
        });
        self.finding.send(FindingMessage::Find("find-usages", job));
        self.finding.drain();
    }

    /// Its controls (the page's scrollbar, the places), the topmost first.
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
        let mut parts: [&mut dyn Control; 2] = [&mut self.page, &mut places];
        f(&mut self.controls, &mut parts)
    }
}

impl Viewer for UsagesView {
    fn text_editing(&self) -> Option<&dyn ui_components::TextEditing> {
        Some(self)
    }

    fn text_editing_mut(&mut self) -> Option<&mut dyn ui_components::TextEditing> {
        Some(self)
    }

    fn set_data(&mut self, data: &dyn std::any::Any) {
        let Some(data) = data.downcast_ref::<UsagesData>() else { return };
        self.context = Some(data.context.clone());
        self.shown.send(PlanMessage::Show(None));
        self.shown.drain();
        self.list.read_only = true;
        self.search();
    }

    fn poll(&mut self) -> bool {
        self.finding.drain();
        // Still searching: nothing new to draw (its "searching" stays as it is).
        if !self.seen.changed(self.finding.model().found.stamp()) {
            return false;
        }
        if let Some(plan) = self.finding.model().found.get().clone() {
            self.set_usages(plan);
        }
        true
    }

    fn take_action(&mut self) -> Option<ViewerAction> {
        self.action.take()
    }

    fn click(&mut self, p: Point) -> Option<ViewerAction> {
        // Nothing under the keys.
        if !self.page.contains(p) {
            return None;
        }
        // The page's scrollbar, a place.
        if self.with_controls(|c, parts| c.press(parts, p, 1)).is_some() {
            if let Some(choice) = self.chosen.take() {
                self.shown.send(PlanMessage::Choose(choice));
                self.shown.drain();
            }
            return self.clicked.take();
        }
        self.close.contains(p).then_some(ViewerAction::Close)
    }

    fn hover(&mut self, p: Point) -> bool {
        let close = self.close.contains(p);
        let changed = close != self.close_hovered;
        self.close_hovered = close;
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
#[path = "../../tests/unit/views/usages_view.rs"]
mod tests;
