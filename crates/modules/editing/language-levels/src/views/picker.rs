//! The language level's picker: the levels the project may use, the one chosen.

use kernel::Point;
use ui_components::{
    AppRequest, LevelChoices, LevelClick, LevelPick, LevelPicker, Painter, Viewer, ViewerAction,
    ViewerPaint,
};

#[derive(Debug, Default)]
pub(crate) struct PickerView {
    pub(crate) picker: LevelPicker,
    pub(crate) choices: Option<LevelChoices>,
    pub(crate) action: Option<ViewerAction>,
    /// Chosen or given up: the app closes it.
    pub(crate) done: bool,
    /// A press on the filter holds the pointer: a drag selects in it until it's let go.
    pub(crate) selecting: bool,
}

impl PickerView {
    /// Chosen: the app applies it (and closes the popover, done after its request).
    fn pick(&mut self, pick: LevelPick) {
        self.finish(ViewerAction::Request(AppRequest::SetLevel(pick)));
    }

    /// Given up (Esc, a click outside): the app closes the popover.
    fn close(&mut self) {
        self.finish(ViewerAction::Close);
    }

    fn finish(&mut self, action: ViewerAction) {
        self.picker.close();
        self.action = Some(action);
        self.done = true;
    }
}

impl Viewer for PickerView {
    fn text_editing(&self) -> Option<&dyn ui_components::TextEditing> {
        Some(self)
    }

    fn text_editing_mut(&mut self) -> Option<&mut dyn ui_components::TextEditing> {
        Some(self)
    }

    fn set_data(&mut self, data: &dyn std::any::Any) {
        let Some(choices) = data.downcast_ref::<LevelChoices>() else { return };
        self.picker.open(choices);
        self.choices = Some(choices.clone());
    }

    /// Over the whole window (it places itself above its item).
    fn paint(&mut self, ctx: ViewerPaint<'_>) {
        let Some(choices) = &self.choices else { return };
        self.picker.set_viewport(ctx.bounds, ctx.scale);
        let painter =
            Painter { text: ctx.text, scene: ctx.scene, palette: ctx.palette, icons: ctx.icons };
        self.picker.paint(choices, painter);
    }

    /// On the filter: its caret put (two a word, three all of it), × emptying it, a drag
    /// from there selecting; anywhere else as a click.
    fn press(&mut self, p: Point, clicks: u32) -> Option<ViewerAction> {
        self.selecting = self.picker.press_field(p, clicks);
        if self.selecting {
            return None;
        }
        self.click(p)
    }

    fn drag(&mut self, p: Point) -> bool {
        self.selecting && self.picker.drag(p)
    }

    fn release(&mut self) -> bool {
        self.selecting = false;
        false
    }

    /// A pill chooses; outside, it closes (and does nothing else).
    fn click(&mut self, p: Point) -> Option<ViewerAction> {
        match self.picker.click(p) {
            LevelClick::Pick(pick) => self.pick(pick),
            LevelClick::Inside => {}
            LevelClick::Outside => self.close(),
        }
        self.action.take()
    }

    fn hover(&mut self, p: Point) -> bool {
        self.picker.hover(p)
    }

    /// The filter's edit commands (⌘A, ⌘X, ⌘Z, ⇧⌘Z).
    fn command(&mut self, id: &str) -> bool {
        self.picker.command(id)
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

#[path = "capabilities.rs"]
mod capabilities;
