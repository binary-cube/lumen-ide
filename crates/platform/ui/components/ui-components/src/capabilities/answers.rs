//! What `dyn Viewer` answers for each capability, by the same names the views' methods had:
//! the capability's answer when the view has it, else what a view without it says.

use super::*;

impl dyn Viewer + '_ {
    /// The rows its tab's menu adds ([`InTab::tab_menu`]): none for a plain tab.
    pub fn tab_menu(&self) -> Vec<ViewMenuEntry> {
        self.in_tab().map(InTab::tab_menu).unwrap_or_default()
    }

    /// Its tab can be renamed ([`InTab::renamable`]).
    pub fn renamable(&self) -> bool {
        self.in_tab().is_some_and(InTab::renamable)
    }

    /// Its tab's icon in place of its file's ([`InTab::tab_icon`]).
    pub fn tab_icon(&self) -> Option<&'static str> {
        self.in_tab().and_then(InTab::tab_icon)
    }

    /// The name its tab goes by now ([`InTab::live_title`]).
    pub fn live_title(&self) -> Option<&str> {
        self.in_tab().and_then(InTab::live_title)
    }

    /// It's a preview reading its file itself ([`FileView::reads_file`]).
    pub fn reads_file(&self) -> bool {
        self.file_view().is_some_and(FileView::reads_file)
    }

    /// A preview reading its file itself told whether the editor's text is unsaved.
    pub fn tell_unsaved(&mut self, unsaved: bool) {
        if let Some(view) = self.file_view_mut() {
            view.set_unsaved(unsaved);
        }
    }

    /// It takes the whole keyboard while it has it ([`TextEditing::takes_keyboard`]).
    pub fn takes_keyboard(&self) -> bool {
        self.text_editing().is_some_and(TextEditing::takes_keyboard)
    }

    /// A key press while it takes the whole keyboard ([`TextEditing::key_press`]).
    pub fn key_press(&mut self, key: KeyPress) -> bool {
        self.text_editing_mut().is_some_and(|text| text.key_press(key))
    }

    /// It receives typed text now ([`TextEditing::wants_text`]).
    pub fn wants_text(&self) -> bool {
        self.text_editing().is_some_and(TextEditing::wants_text)
    }

    /// Its field with the keyboard takes several lines ([`TextEditing::field_takes_lines`]).
    pub fn field_takes_lines(&self) -> bool {
        self.text_editing().is_some_and(TextEditing::field_takes_lines)
    }

    /// Typed text ([`TextEditing::text_input`]).
    pub fn text_input(&mut self, text: &str) -> bool {
        self.text_editing_mut().is_some_and(|editing| editing.text_input(text))
    }

    /// An editing key ([`TextEditing::edit_key`]).
    pub fn edit_key(&mut self, key: ViewerKey) -> bool {
        self.text_editing_mut().is_some_and(|text| text.edit_key(key))
    }

    /// An editing key and how far it reaches ([`TextEditing::edit_key_with`]).
    pub fn edit_key_with(&mut self, key: ViewerKey, reach: KeyReach) -> bool {
        self.text_editing_mut().is_some_and(|text| text.edit_key_with(key, reach))
    }

    /// Paste into it ([`TextEditing::paste`]). `true` if it took the text.
    pub fn paste(&mut self, text: &str) -> bool {
        self.text_editing_mut().is_some_and(|editing| editing.paste(text))
    }

    /// What it says as a modal, the frame's defaults where it says nothing.
    pub fn as_modal(&self) -> &dyn ModalView {
        self.modal().unwrap_or(&PlainModal)
    }

    /// [`InTab::tab_row_activates`], or what a view without it answers.
    pub fn tab_row_activates(&self, id: &str) -> bool {
        match self.in_tab() {
            Some(it) => it.tab_row_activates(id),
            None => false,
        }
    }

    /// [`InTab::crumbs`], or what a view without it answers.
    pub fn crumbs(&self) -> Vec<String> {
        match self.in_tab() {
            Some(it) => it.crumbs(),
            None => Vec::new(),
        }
    }

    /// [`InTab::restorable`], or what a view without it answers.
    pub fn restorable(&self) -> bool {
        match self.in_tab() {
            Some(it) => it.restorable(),
            None => false,
        }
    }

    /// [`InTab::panel_key`], or what a view without it answers.
    pub fn panel_key(&self) -> Option<&'static str> {
        match self.in_tab() {
            Some(it) => it.panel_key(),
            None => None,
        }
    }

    /// [`InTab::memento`], or what a view without it answers.
    pub fn memento(&self) -> Option<String> {
        match self.in_tab() {
            Some(it) => it.memento(),
            None => None,
        }
    }

    /// [`InTab::closable`], or what a view without it answers.
    pub fn closable(&self) -> bool {
        match self.in_tab() {
            Some(it) => it.closable(),
            None => true,
        }
    }

    /// [`InTab::closed`], or what a view without it answers.
    pub fn closed(&self) -> bool {
        match self.in_tab() {
            Some(it) => it.closed(),
            None => false,
        }
    }

    /// [`InTab::rename`], or what a view without it answers.
    pub fn rename(&mut self, title: &str) -> Option<ViewerAction> {
        match self.in_tab_mut() {
            Some(it) => it.rename(title),
            None => None,
        }
    }

    /// [`InTab::accent`], or what a view without it answers.
    pub fn accent(&self, palette: &Palette) -> Option<kernel::Rgba> {
        match self.in_tab() {
            Some(it) => it.accent(palette),
            None => None,
        }
    }

    /// [`InTab::mirror_data`], or what a view without it answers.
    pub fn mirror_data(&self) -> Option<Box<dyn std::any::Any>> {
        match self.in_tab() {
            Some(it) => it.mirror_data(),
            None => None,
        }
    }

    /// [`ModalView::subtitle`], or what a view without it answers.
    pub fn subtitle(&self) -> Option<String> {
        match self.modal() {
            Some(it) => it.subtitle(),
            None => None,
        }
    }

    /// [`ModalView::key_hints`], or what a view without it answers.
    pub fn key_hints(&self) -> Vec<(Vec<&'static str>, String)> {
        match self.modal() {
            Some(it) => it.key_hints(),
            None => Vec::new(),
        }
    }

    /// [`ModalView::may_close`], or what a view without it answers.
    pub fn may_close(&mut self) -> bool {
        match self.modal_mut() {
            Some(it) => it.may_close(),
            None => true,
        }
    }

    /// [`ModalView::covers_window`], or what a view without it answers.
    pub fn covers_window(&self) -> bool {
        match self.modal() {
            Some(it) => it.covers_window(),
            None => false,
        }
    }

    /// [`ModalView::takes_scroll`], or what a view without it answers.
    pub fn takes_scroll(&self) -> bool {
        match self.modal() {
            Some(it) => it.takes_scroll(),
            None => false,
        }
    }

    /// [`FileView::set_source`], or what a view without it answers.
    pub fn set_source(&mut self, source: &str) {
        if let Some(it) = self.file_view_mut() {
            it.set_source(source);
        }
    }

    /// [`FileView::opens_alone`], or what a view without it answers.
    pub fn opens_alone(&self) -> bool {
        match self.file_view() {
            Some(it) => it.opens_alone(),
            None => false,
        }
    }

    /// [`FileView::moved`], or what a view without it answers.
    pub fn moved(&mut self, path: &Path) {
        if let Some(it) = self.file_view_mut() {
            it.moved(path);
        }
    }

    /// [`FileView::file_changed`], or what a view without it answers.
    pub fn file_changed(&mut self) {
        if let Some(it) = self.file_view_mut() {
            it.file_changed();
        }
    }

    /// [`FileView::is_dirty`], or what a view without it answers.
    pub fn is_dirty(&self) -> bool {
        match self.file_view() {
            Some(it) => it.is_dirty(),
            None => false,
        }
    }

    /// [`FileView::save`], or what a view without it answers.
    pub fn save(&mut self) -> std::io::Result<()> {
        match self.file_view_mut() {
            Some(it) => it.save(),
            None => Ok(()),
        }
    }

    /// [`Upkeep::memory`], or what a view without it answers.
    pub fn memory(&self) -> ViewMemory {
        match self.upkeep() {
            Some(it) => it.memory(),
            None => ViewMemory::default(),
        }
    }

    /// [`Upkeep::purge`], if it has it.
    pub fn purge(&mut self) {
        if let Some(it) = self.upkeep_mut() {
            it.purge();
        }
    }

    /// [`Upkeep::working`], or what a view without it answers.
    pub fn working(&self) -> bool {
        match self.upkeep() {
            Some(it) => it.working(),
            None => false,
        }
    }

    /// [`Upkeep::is_loading`], or what a view without it answers.
    pub fn is_loading(&self) -> bool {
        match self.upkeep() {
            Some(it) => it.is_loading(),
            None => false,
        }
    }

    /// [`Upkeep::is_animating`], or what a view without it answers.
    pub fn is_animating(&self) -> bool {
        match self.upkeep() {
            Some(it) => it.is_animating(),
            None => false,
        }
    }

    /// [`Upkeep::frame_deadline`], or what a view without it answers.
    pub fn frame_deadline(&self) -> Option<std::time::Instant> {
        match self.upkeep() {
            Some(it) => it.frame_deadline(),
            None => None,
        }
    }

    /// [`Upkeep::wants_poll`], or what a view without it answers.
    pub fn wants_poll(&self) -> bool {
        match self.upkeep() {
            Some(it) => it.wants_poll(),
            None => false,
        }
    }

    /// [`Placed::set_shown`], if it has it.
    pub fn set_shown(&mut self, shown: bool) {
        if let Some(it) = self.placed_mut() {
            it.set_shown(shown);
        }
    }

    /// [`Placed::set_active`], if it has it.
    pub fn set_active(&mut self, active: bool) {
        if let Some(it) = self.placed_mut() {
            it.set_active(active);
        }
    }

    /// [`Placed::set_window_focused`], if it has it.
    pub fn set_window_focused(&mut self, focused: bool) {
        if let Some(it) = self.placed_mut() {
            it.set_window_focused(focused);
        }
    }

    /// [`Placed::follows_text_options`], if it has it.
    pub fn follows_text_options(&self) -> bool {
        self.placed().is_some_and(Placed::follows_text_options)
    }

    /// [`Placed::set_text_options`], if it has it.
    pub fn set_text_options(&mut self, options: &crate::TextOptions) {
        if let Some(it) = self.placed_mut() {
            it.set_text_options(options);
        }
    }

    /// [`Zoomable::zoom`], or what a view without it answers.
    pub fn zoom(&mut self, factor: f32, at: Point) -> bool {
        match self.zoomable_mut() {
            Some(it) => it.zoom(factor, at),
            None => false,
        }
    }

    /// [`Zoomable::zoom_level`], or what a view without it answers.
    pub fn zoom_level(&self) -> Option<f32> {
        match self.zoomable() {
            Some(it) => it.zoom_level(),
            None => None,
        }
    }

    /// [`Zoomable::reset_zoom`], or what a view without it answers.
    pub fn reset_zoom(&mut self) -> bool {
        match self.zoomable_mut() {
            Some(it) => it.reset_zoom(),
            None => false,
        }
    }

    /// [`Selecting::selected_text`], or what a view without it answers.
    pub fn selected_text(&self) -> Option<String> {
        match self.selecting() {
            Some(it) => it.selected_text(),
            None => None,
        }
    }

    /// [`Selecting::select_all`], or what a view without it answers.
    pub fn select_all(&mut self) -> bool {
        match self.selecting_mut() {
            Some(it) => it.select_all(),
            None => false,
        }
    }

    /// [`Selecting::clear_selection`], or what a view without it answers.
    pub fn clear_selection(&mut self) -> bool {
        match self.selecting_mut() {
            Some(it) => it.clear_selection(),
            None => false,
        }
    }

    /// [`Pointing::link_hover`], or what a view without it answers.
    pub fn link_hover(&mut self, p: Option<Point>) -> bool {
        match self.pointing_mut() {
            Some(it) => it.link_hover(p),
            None => false,
        }
    }

    /// [`Pointing::link_at`], or what a view without it answers.
    pub fn link_at(&self, p: Point) -> Option<ViewerAction> {
        match self.pointing() {
            Some(it) => it.link_at(p),
            None => None,
        }
    }

    /// [`Pointing::press_with`], or what a view without it answers.
    pub fn press_with(&mut self, p: Point, clicks: u32, mods: PressMods) -> Option<ViewerAction> {
        match self.pointing_mut() {
            Some(it) => it.press_with(p, clicks, mods),
            None => self.press(p, clicks),
        }
    }

    /// [`Pointing::pointer_down`], or what a view without it answers.
    pub fn pointer_down(&mut self, p: Point, clicks: u32, mods: PressMods) -> Option<ViewerAction> {
        match self.pointing_mut() {
            Some(it) => it.pointer_down(p, clicks, mods),
            None => self.click(p),
        }
    }

    /// [`Pointing::hover_tells_changes`], or what a view without it answers.
    pub fn hover_tells_changes(&self) -> bool {
        match self.pointing() {
            Some(it) => it.hover_tells_changes(),
            None => false,
        }
    }

    /// [`Pointing::tooltip_at`], or what a view without it answers.
    pub fn tooltip_at(&self, p: Point) -> Option<crate::tooltip::Tip> {
        match self.pointing() {
            Some(it) => it.tooltip_at(p),
            None => None,
        }
    }

    /// [`Pointing::cursor_at`], or what a view without it answers.
    pub fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        match self.pointing() {
            Some(it) => it.cursor_at(p),
            None => None,
        }
    }

    /// [`InTab::status`], or what a view without it answers.
    pub fn status(&self) -> Option<String> {
        match self.in_tab() {
            Some(it) => it.status(),
            None => None,
        }
    }

    /// [`InTab::actions_view`], or what a view without it answers.
    pub fn actions_view(&self) -> Option<&'static str> {
        match self.in_tab() {
            Some(it) => it.actions_view(),
            None => None,
        }
    }
}
