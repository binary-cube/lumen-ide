//! The modals over the editor as slots of the stack: a question, a module's modal view, About, the settings.

use super::*;

pub(super) struct DialogSlot;

impl OverlaySlot for DialogSlot {
    fn held(&self, wb: &mut Workbench) -> bool {
        wb.over_editor.dialogs.dialog.held()
    }

    fn drag(&self, wb: &mut Workbench, _: &mut TextSystem, p: Point) -> Option<bool> {
        wb.over_editor.dialogs.dialog.held().then(|| wb.over_editor.dialogs.dialog.drag(p))
    }

    fn release(&self, wb: &mut Workbench, _: &mut TextSystem) -> Option<bool> {
        wb.over_editor.dialogs.dialog.release().then_some(true)
    }

    fn is_open(&self, wb: &Workbench) -> bool {
        wb.over_editor.dialogs.dialog.is_open()
    }

    fn key(&self, wb: &mut Workbench, _text: &mut TextSystem, key: EditKey) -> bool {
        match key {
            EditKey::Escape => {
                let answer = wb.over_editor.dialogs.dialog.cancel();
                wb.answer_dialog(answer)
            }
            EditKey::Enter { .. } => {
                let answer = wb.over_editor.dialogs.dialog.confirm();
                wb.answer_dialog(answer)
            }
            EditKey::Tab { shift } => {
                wb.over_editor.dialogs.dialog.move_focus(if shift { -1 } else { 1 })
            }
            // With a text field, the cursor keys move in it (the common handling).
            EditKey::Move { .. } if wb.over_editor.dialogs.dialog.input.is_some() => false,
            EditKey::Backspace { word } => {
                if let Some(input) = &mut wb.over_editor.dialogs.dialog.input {
                    input.backspace(word);
                }
                true
            }
            EditKey::Delete => {
                if let Some(input) = &mut wb.over_editor.dialogs.dialog.input {
                    input.delete();
                }
                true
            }
            EditKey::Move { motion: Motion::Left, .. } => {
                wb.over_editor.dialogs.dialog.move_focus(-1)
            }
            EditKey::Move { motion: Motion::Right, .. } => {
                wb.over_editor.dialogs.dialog.move_focus(1)
            }
            // The list (if any) scrolls a row.
            EditKey::Move { motion: Motion::Up, .. } => {
                wb.over_editor.dialogs.dialog.scroll_rows(-1.0);
                true
            }
            EditKey::Move { motion: Motion::Down, .. } => {
                wb.over_editor.dialogs.dialog.scroll_rows(1.0);
                true
            }
            _ => true,
        }
    }

    fn text(&self, wb: &mut Workbench, _text: &mut TextSystem, typed: &str) -> bool {
        match &mut wb.over_editor.dialogs.dialog.input {
            Some(input) => {
                input.insert(typed);
                true
            }
            // Space toggles the checkbox.
            None => typed == " " && wb.over_editor.dialogs.dialog.toggle_check(),
        }
    }

    /// It gets all clicks (outside it: none).
    fn click(&self, wb: &mut Workbench, _: &mut TextSystem, (p, _): (Point, u32)) -> MouseResult {
        // On a part that holds the mouse (its list's thumb): a drag goes on.
        if wb.over_editor.dialogs.dialog.press(p) {
            return MouseResult::StartDrag;
        }
        if wb.over_editor.dialogs.dialog.check_at(p) {
            return MouseResult::Redraw;
        }
        let answer = wb.over_editor.dialogs.dialog.hit(p);
        if wb.answer_dialog(answer) { MouseResult::Redraw } else { MouseResult::None }
    }

    fn hover(&self, wb: &mut Workbench, p: Point) -> (bool, CursorIcon) {
        (
            wb.over_editor.dialogs.dialog.hover(p),
            pointer_if(wb.over_editor.dialogs.dialog.over_button(p)),
        )
    }

    /// The wheel scrolls its list (if any); nothing behind it scrolls.
    fn scroll(&self, wb: &mut Workbench, _: f32, dy: f32) -> Option<bool> {
        Some(wb.over_editor.dialogs.dialog.scroll(dy))
    }

    fn paint(&self, wb: &mut Workbench, text: &mut TextSystem, scene: &mut Scene) {
        wb.over_editor.dialogs.dialog.paint(Painter {
            text,
            scene,
            palette: &wb.palette,
            icons: &wb.look.icons,
        });
    }

    fn has_input(&self, wb: &Workbench) -> bool {
        wb.over_editor.dialogs.dialog.input.is_some()
    }

    fn input<'a>(&self, wb: &'a Workbench) -> Option<&'a ui_kit::TextInput> {
        wb.over_editor.dialogs.dialog.input.as_ref()
    }

    fn input_mut<'a>(&self, wb: &'a mut Workbench) -> Option<&'a mut ui_kit::TextInput> {
        wb.over_editor.dialogs.dialog.input.as_mut()
    }
}

/// A module's view in a modal window (the remote project wizard).
pub(super) struct ModalViewSlot;

impl OverlaySlot for ModalViewSlot {
    fn held(&self, wb: &mut Workbench) -> bool {
        wb.modal_view_dragging()
    }

    fn drag(&self, wb: &mut Workbench, _: &mut TextSystem, p: Point) -> Option<bool> {
        wb.drag_modal_view(p)
    }

    /// Its view's press let go: what the view decided on it is acted on.
    fn release(&self, wb: &mut Workbench, text: &mut TextSystem) -> Option<bool> {
        let changed = wb.release_modal_view()?;
        wb.take_modal_action(text);
        Some(changed)
    }

    /// A popover when the view opened as one (the color picker), a modal otherwise.
    fn kind(&self, wb: &Workbench) -> OverlayKind {
        if wb.over_editor.modal.as_ref().is_some_and(|m| m.popover) {
            OverlayKind::Popover
        } else {
            OverlayKind::Modal
        }
    }

    fn is_open(&self, wb: &Workbench) -> bool {
        wb.over_editor.modal.is_some()
    }

    /// Floats over the empty screen.
    fn covers_home(&self, _wb: &Workbench) -> bool {
        false
    }

    /// What the view doesn't use goes nowhere.
    fn key(&self, wb: &mut Workbench, text: &mut TextSystem, key: EditKey) -> bool {
        wb.modal_view_key(text, &key).unwrap_or(false)
    }

    fn text(&self, wb: &mut Workbench, text: &mut TextSystem, typed: &str) -> bool {
        wb.modal_view_text(text, typed).unwrap_or(false)
    }

    fn click(
        &self,
        wb: &mut Workbench,
        text: &mut TextSystem,
        (p, clicks): (Point, u32),
    ) -> MouseResult {
        wb.click_modal_view(text, p, clicks).unwrap_or(MouseResult::None)
    }

    fn hover(&self, wb: &mut Workbench, p: Point) -> (bool, CursorIcon) {
        wb.hover_modal_view(p).unwrap_or((false, CursorIcon::Default))
    }

    /// The view's own tooltips, inside its card.
    fn tooltip_at(&self, wb: &Workbench, p: Point) -> Option<ui_workbench::Tip> {
        wb.modal_view_tooltip(p)
    }

    /// A popover lets the scroll go on to what's under it, unless the mouse is over what it
    /// scrolls itself (a list).
    fn scroll(&self, wb: &mut Workbench, dx: f32, dy: f32) -> Option<bool> {
        if self.kind(wb) == OverlayKind::Popover && !wb.modal_view_takes_scroll() {
            return None;
        }
        Some(wb.scroll_modal_view(dx, dy).unwrap_or(false))
    }

    fn paint(&self, wb: &mut Workbench, text: &mut TextSystem, scene: &mut Scene) {
        wb.paint_modal_view(text, scene);
    }

    fn has_input(&self, wb: &Workbench) -> bool {
        wb.modal_view_has_input()
    }

    fn selected_text(&self, wb: &Workbench) -> Option<Option<String>> {
        let modal = wb.over_editor.modal.as_ref()?;
        Some(modal.viewer.selected_text().filter(|s| !s.is_empty()))
    }

    /// ⌘A goes to its view; undo, redo and cut to its field, while it has one.
    fn edit_command(&self, wb: &mut Workbench, id: &str) -> Option<bool> {
        match id {
            "select_all" => wb.modal_view_command(id),
            _ => wb.modal_view_field_command(id),
        }
    }

    fn paste(&self, wb: &mut Workbench, text: &mut TextSystem, line: &str) -> Option<bool> {
        wb.modal_view_text(text, line)
    }
}

pub(super) struct AboutSlot;

impl OverlaySlot for AboutSlot {
    fn is_open(&self, wb: &Workbench) -> bool {
        wb.cards.about.is_open()
    }

    /// Floats over the empty screen.
    fn covers_home(&self, _wb: &Workbench) -> bool {
        false
    }

    /// ↵ closes it too (it only shows).
    fn key(&self, wb: &mut Workbench, _text: &mut TextSystem, key: EditKey) -> bool {
        if matches!(key, EditKey::Escape | EditKey::Enter { .. }) {
            wb.cards.about.close();
            crate::resources::release_splash_art();
        }
        true
    }

    fn click(&self, wb: &mut Workbench, _: &mut TextSystem, (p, _): (Point, u32)) -> MouseResult {
        wb.cards.about.click(p);
        if !wb.cards.about.is_open() {
            crate::resources::release_splash_art();
        }
        MouseResult::Redraw
    }

    fn paint(&self, wb: &mut Workbench, text: &mut TextSystem, scene: &mut Scene) {
        if !wb.cards.about.is_open() {
            return;
        }
        let lines = about_lines(wb.support.module_count);
        let art = crate::resources::splash_art();
        wb.cards.about.paint(
            (concat!("v", env!("CARGO_PKG_VERSION")), &lines, art.as_ref()),
            Painter { text, scene, palette: &wb.palette, icons: &wb.look.icons },
        );
    }
}

// ─── The app's modals ───

pub(super) struct SettingsSlot;

impl OverlaySlot for SettingsSlot {
    fn input<'a>(&self, wb: &'a Workbench) -> Option<&'a ui_kit::TextInput> {
        Some(wb.settings_ui.view.query_input())
    }

    fn input_mut<'a>(&self, wb: &'a mut Workbench) -> Option<&'a mut ui_kit::TextInput> {
        Some(wb.settings_ui.view.query_input_mut())
    }

    fn held(&self, wb: &mut Workbench) -> bool {
        wb.settings_ui.view.slider_held() || wb.settings_ui.view.scrollbar_held()
    }

    /// A scrollbar held (the navigation's, the content's, a dropdown list's) follows; a held
    /// slider chooses each stop it reaches (saved, shown).
    fn drag(&self, wb: &mut Workbench, _: &mut TextSystem, p: Point) -> Option<bool> {
        if wb.settings_ui.view.scrollbar_held() {
            return Some(wb.settings_ui.view.drag_scrollbar(p));
        }
        if !wb.settings_ui.view.slider_held() {
            return None;
        }
        let Some(SettingsAction::Choose { block, key, value }) = wb.settings_ui.view.drag(p) else {
            return Some(false);
        };
        wb.settings_choose(block, key, value);
        wb.settings_ui.model.blocks = wb.settings_blocks();
        Some(true)
    }

    fn release(&self, wb: &mut Workbench, _: &mut TextSystem) -> Option<bool> {
        wb.settings_ui.view.release().then_some(true)
    }

    fn is_open(&self, wb: &Workbench) -> bool {
        wb.settings_ui.view.is_open()
    }

    /// While a module's text field is written, Enter saves it and Esc gives it up. While
    /// searching, Esc clears the search and ↑↓ walk the results; else ↑↓ change the section.
    fn key(&self, wb: &mut Workbench, _text: &mut TextSystem, key: EditKey) -> bool {
        // A dropdown's list open: its keys (↑ ↓ choose, ↵ takes, Esc closes it only).
        if wb.settings_ui.view.picker_open() {
            let key = match key {
                EditKey::Escape => ui_workbench::ViewerKey::Escape,
                EditKey::Enter { .. } => ui_workbench::ViewerKey::Enter,
                EditKey::Move { motion: Motion::Up, .. } => ui_workbench::ViewerKey::Up,
                EditKey::Move { motion: Motion::Down, .. } => ui_workbench::ViewerKey::Down,
                _ => return true,
            };
            if let Some(action) = wb.settings_ui.view.picker_key(key) {
                wb.actions.request = Some(MouseResult::Settings(action));
            }
            return true;
        }
        if wb.settings_ui.view.editing_text() || wb.settings_ui.view.shortcuts_have_keys() {
            match key {
                EditKey::Escape => {
                    wb.settings_ui.view.cancel_text();
                }
                EditKey::Enter { .. } => wb.settings_commit_text(),
                EditKey::Backspace { word } => wb.settings_ui.view.backspace(word),
                _ => return false,
            }
            return true;
        }
        let searching = wb.settings_ui.view.has_query();
        match key {
            EditKey::Escape => {
                wb.close_settings();
                true
            }
            EditKey::Move { motion: Motion::Up, .. } if searching => {
                wb.settings_ui.view.move_result(-1)
            }
            EditKey::Move { motion: Motion::Down, .. } if searching => {
                wb.settings_ui.view.move_result(1)
            }
            EditKey::Move { motion: Motion::Up, .. } => wb.settings_ui.view.step_section(-1),
            EditKey::Move { motion: Motion::Down, .. } => wb.settings_ui.view.step_section(1),
            EditKey::Enter { .. } => {
                let opened = wb.settings_ui.view.confirm(&wb.settings_ui.model);
                wb.settings_result_opened();
                opened
            }
            EditKey::Backspace { word } => {
                wb.settings_ui.view.backspace(word);
                true
            }
            _ => false,
        }
    }

    fn text(&self, wb: &mut Workbench, _text: &mut TextSystem, typed: &str) -> bool {
        wb.settings_ui.view.type_text(typed);
        true
    }

    fn clear_query(&self, wb: &mut Workbench) -> bool {
        // A text field being written: Esc gives up its change first.
        if wb.settings_ui.view.cancel_text() {
            return true;
        }
        let typed = wb.settings_ui.view.has_query();
        if typed {
            wb.settings_ui.view.clear_query();
        }
        typed
    }

    fn click(&self, wb: &mut Workbench, _: &mut TextSystem, (p, _): (Point, u32)) -> MouseResult {
        match wb.settings_ui.view.hit(p) {
            Some(SettingsAction::Close) => {
                wb.close_settings();
                MouseResult::Redraw
            }
            Some(SettingsAction::OpenResult) => {
                wb.settings_ui.view.open_selected(&wb.settings_ui.model);
                wb.settings_result_opened();
                MouseResult::Redraw
            }
            Some(action) => MouseResult::Settings(action),
            // Click on a section (or in the content): redraw.
            None => MouseResult::Redraw,
        }
    }

    fn hover(&self, wb: &mut Workbench, p: Point) -> (bool, CursorIcon) {
        (wb.settings_ui.view.hover(p), pointer_if(wb.settings_ui.view.over_clickable(p)))
    }

    fn scroll(&self, wb: &mut Workbench, _: f32, dy: f32) -> Option<bool> {
        Some(wb.settings_ui.view.scroll_by(dy))
    }

    fn paint(&self, wb: &mut Workbench, text: &mut TextSystem, scene: &mut Scene) {
        wb.settings_ui.view.paint(
            &wb.settings_ui.model,
            Painter { text, scene, palette: &wb.palette, icons: &wb.look.icons },
        );
    }

    fn has_input(&self, _wb: &Workbench) -> bool {
        true
    }
}
