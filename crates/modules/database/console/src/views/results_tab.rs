//! The consoles' results when nobody shows them (no Services window): a tab showing what the
//! last run wanted seen, its Output or its result. The same services the window would ask.

use std::path::Path;
use std::sync::Arc;
use ui_components::ds::Pen;

use kernel::Point;
use render_api::Quad;
use ui_components::ds::{self, Ctx};
use ui_components::{
    ProjectServices, ServiceId, Viewer, ViewerAction, ViewerCursor, ViewerKey, ViewerKind,
    ViewerPaint, ViewerProvider,
};

use crate::services::ConsoleServices;

/// The extension of its virtual tab.
pub const EXTENSION: &str = "view-console-results";

/// What it's opened with: the project whose consoles it shows.
#[derive(Debug, Clone, Copy)]
pub struct ResultsData {
    pub project: kernel::ProjectId,
}

#[derive(Debug)]
pub(crate) struct ResultsProvider;

impl ViewerProvider for ResultsProvider {
    fn id(&self) -> &'static str {
        "database.console.results"
    }

    fn kind(&self, path: &Path) -> Option<ViewerKind> {
        path.extension().is_some_and(|e| e == EXTENSION).then_some(ViewerKind::Replace)
    }

    fn open(&self, _path: &Path) -> std::io::Result<Box<dyn Viewer>> {
        Ok(Box::new(ResultsTab::default()))
    }
}

/// Shows the tab each run asks to be seen.
#[derive(Default)]
pub struct ResultsTab {
    services: Option<ConsoleServices>,
    /// The tab shown and its view.
    shown: Option<(ServiceId, Box<dyn Viewer>)>,
    /// How text is shown, as the app told it: given to the view shown (a later one too).
    text_options: ui_components::TextOptions,
    /// The load's contributions, as the app told it: given to the view shown (a later one
    /// too).
    loaded: Option<workbench_model::LoadedData>,
}

impl std::fmt::Debug for ResultsTab {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ResultsTab").field("shown", &self.shown.is_some()).finish_non_exhaustive()
    }
}

impl ResultsTab {
    /// What a run asked to be seen: its tab, or its console's first.
    fn follow(&mut self) -> bool {
        let Some(services) = &mut self.services else { return false };
        let mut changed = services.poll();
        if let Some((node, tab)) = services.take_reveal() {
            let tab = tab.or_else(|| services.tabs(node).first().map(|t| t.id));
            if let Some((tab, mut view)) = tab.and_then(|t| Some((t, services.open_tab(t)?))) {
                view.set_text_options(&self.text_options);
                if let Some(loaded) = &self.loaded {
                    view.set_data(loaded);
                }
                self.shown = Some((tab, view));
                changed = true;
            }
        }
        changed
    }

    fn view(&mut self) -> Option<&mut Box<dyn Viewer>> {
        self.shown.as_mut().map(|(_, view)| view)
    }
}

impl Viewer for ResultsTab {
    fn text_editing(&self) -> Option<&dyn ui_components::TextEditing> {
        Some(self)
    }

    fn text_editing_mut(&mut self) -> Option<&mut dyn ui_components::TextEditing> {
        Some(self)
    }

    fn set_data(&mut self, data: &dyn std::any::Any) {
        if let Some(loaded) = data.downcast_ref::<workbench_model::LoadedData>() {
            if let Some(view) = self.view() {
                view.set_data(loaded);
            }
            self.loaded = Some(loaded.clone());
            return;
        }
        let Some(data) = data.downcast_ref::<ResultsData>() else { return };
        let Some(consoles) = crate::consoles::consoles(data.project) else { return };
        self.services =
            Some(ConsoleServices::new(consoles, Arc::new(workbench_model::app_wide::wake)));
        self.follow();
    }

    fn poll(&mut self) -> bool {
        let followed = self.follow();
        let view = self.view().is_some_and(|v| v.poll());
        followed || view
    }

    fn paint(&mut self, ctx: ViewerPaint<'_>) {
        if let Some(view) = self.view() {
            view.paint(ctx);
            return;
        }
        let ds = Ctx::new(ctx.palette, ctx.scale);
        let layer = ctx.scene.push_layer(Some(ctx.bounds));
        layer.quad(Quad::filled(ctx.bounds, ctx.palette.editor_background));
        let empty = i18n::t("console.results_none");
        ds::empty_state(
            &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
            ctx.bounds,
            (&empty, None),
        );
    }

    fn scroll(&mut self, dx: f32, dy: f32) -> bool {
        self.view().is_some_and(|v| v.scroll(dx, dy))
    }

    fn click(&mut self, p: Point) -> Option<ViewerAction> {
        self.view()?.click(p)
    }

    fn press(&mut self, p: Point, clicks: u32) -> Option<ViewerAction> {
        self.view()?.press(p, clicks)
    }

    fn context_menu(&mut self, p: Point) -> Option<Vec<ui_components::ViewMenuEntry>> {
        self.view()?.context_menu(p)
    }

    fn take_menu(&mut self) -> Option<(kernel::Rect, Vec<ui_components::ViewMenuEntry>)> {
        self.view()?.take_menu()
    }

    fn drag(&mut self, p: Point) -> bool {
        self.view().is_some_and(|v| v.drag(p))
    }

    fn release(&mut self) -> bool {
        self.view().is_some_and(|v| v.release())
    }

    fn hover(&mut self, p: Point) -> bool {
        self.view().is_some_and(|v| v.hover(p))
    }

    fn command(&mut self, id: &str) -> bool {
        self.view().is_some_and(|v| v.command(id))
    }

    fn take_action(&mut self) -> Option<ViewerAction> {
        self.view()?.take_action()
    }

    fn upkeep(&self) -> Option<&dyn ui_components::Upkeep> {
        Some(self)
    }

    fn upkeep_mut(&mut self) -> Option<&mut dyn ui_components::Upkeep> {
        Some(self)
    }

    fn placed(&self) -> Option<&dyn ui_components::Placed> {
        Some(self)
    }

    fn placed_mut(&mut self) -> Option<&mut dyn ui_components::Placed> {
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

/// The run's Output and results brought to the eye: the Services window, or, with nobody to
/// show one, this tab.
pub fn show(host: &mut dyn workbench_model::WorkbenchHost) {
    if workbench_model::presence::command(workbench_model::TOGGLE_SERVICES) {
        host.show_side_panel(workbench_model::SERVICES_TOOL);
    } else if !host.focus_view(EXTENSION)
        && let Some(project) = host.project_id()
    {
        host.open_view(&i18n::t("console.results_tab"), EXTENSION, &ResultsData { project });
    }
}

mod capabilities;
#[cfg(test)]
#[path = "../../tests/unit/views/results_tab.rs"]
mod tests;
