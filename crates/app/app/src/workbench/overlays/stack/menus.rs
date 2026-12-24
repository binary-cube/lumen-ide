//! The menus over the editor as slots of the stack: the context menu, a dropdown's list, a list to choose from, the projects' menu.

use super::*;
use ui_workbench::ds::ScenePen;

pub(super) struct ContextMenuSlot;

impl OverlaySlot for ContextMenuSlot {
    fn kind(&self, _wb: &Workbench) -> OverlayKind {
        OverlayKind::Popover
    }

    fn is_open(&self, wb: &Workbench) -> bool {
        wb.menus.context.is_open()
    }

    fn key(&self, wb: &mut Workbench, _text: &mut TextSystem, key: EditKey) -> bool {
        match key {
            // Esc / ← close the open submenu first; Esc then the menu.
            EditKey::Escape => {
                if !wb.menus.context.enter_submenu(false) {
                    wb.menus.context.close();
                    wb.clear_menu_target();
                }
            }
            EditKey::Move { motion: Motion::Left, .. } => {
                wb.menus.context.enter_submenu(false);
            }
            EditKey::Move { motion: Motion::Right, .. } => {
                wb.menus.context.enter_submenu(true);
            }
            EditKey::Move { motion: Motion::Up, .. } => wb.menus.context.step(-1),
            EditKey::Move { motion: Motion::Down, .. } | EditKey::Tab { .. } => {
                wb.menus.context.step(1)
            }
            EditKey::Enter { .. } => {
                // On a submenu's row it opens instead (the menu stays).
                let switch = wb.menus.context.on_switch();
                if let Some(id) = wb.menus.context.confirm() {
                    wb.actions.request = Some(MouseResult::MenuCommand(id));
                    if !switch {
                        wb.menus.context.close();
                    }
                }
            }
            _ => {}
        }
        true
    }

    fn click(&self, wb: &mut Workbench, _: &mut TextSystem, (p, _): (Point, u32)) -> MouseResult {
        match wb.menus.context.hit(p) {
            // A row that only tells (the status bar's `…` listing a value): the menu closes.
            Some(ui_workbench::ContextAction::Run(id)) if id.is_empty() => {
                wb.menus.context.close();
                MouseResult::Redraw
            }
            Some(ui_workbench::ContextAction::Run(id)) => {
                wb.menus.context.close();
                MouseResult::MenuCommand(id)
            }
            // A setting's row: run, the menu stays and shows how it stands now.
            Some(ui_workbench::ContextAction::Switch(id)) => MouseResult::MenuCommand(id),
            Some(ui_workbench::ContextAction::Close) => {
                wb.menus.context.close();
                wb.clear_menu_target();
                MouseResult::Redraw
            }
            _ => MouseResult::None,
        }
    }

    fn hover(&self, wb: &mut Workbench, p: Point) -> (bool, CursorIcon) {
        (wb.menus.context.hover(p), pointer_if(wb.menus.context.over_item(p)))
    }

    /// A two-finger click on a trackpad comes with small scrolls: they must not close the
    /// menu it opened (nothing behind it scrolls either).
    fn scroll(&self, _: &mut Workbench, _: f32, _: f32) -> Option<bool> {
        Some(false)
    }

    fn paint(&self, wb: &mut Workbench, text: &mut TextSystem, scene: &mut Scene) {
        let support = Arc::clone(&wb.support);
        // The modules' switches and the app's own (the window kept on top).
        let states: Vec<(&'static str, Option<bool>)> = if wb.menus.context.is_open() {
            let app = crate::commands::SPECS.iter().map(|s| (s.id.0, wb.app_switched(s.id)));
            support
                .commands
                .iter()
                .map(|c| (c.spec.id.0, c.handler.switched(&*wb)))
                .chain(app.filter(|(_, on)| on.is_some()))
                .collect()
        } else {
            Vec::new()
        };
        wb.menus
            .context
            .refresh_switches(&|id| states.iter().find(|(c, _)| *c == id).and_then(|(_, on)| *on));
        wb.menus.context.paint(Painter {
            text,
            scene,
            palette: &wb.palette,
            icons: &wb.look.icons,
        });
    }
}

/// A dropdown's list (a bar's): the shared picker under its field — ↑ ↓ move, ↵ takes,
/// Esc or a click outside closes it; a row taken goes back to the bar as its command.
pub(super) struct DropdownListSlot;

impl DropdownListSlot {
    /// What the list answered: a row taken is its bar's command.
    fn answered(
        wb: &mut Workbench,
        event: Option<ui_workbench::picker::PickerEvent>,
    ) -> MouseResult {
        match event {
            Some(ui_workbench::picker::PickerEvent::Chosen(i)) => {
                let ids = std::mem::take(&mut wb.dropdown.ids);
                match ids.into_iter().nth(i) {
                    Some(id) => MouseResult::MenuCommand(format!("{BAR_MENU}{id}")),
                    None => MouseResult::Redraw,
                }
            }
            Some(_) => MouseResult::Redraw,
            None => MouseResult::None,
        }
    }
}

impl OverlaySlot for DropdownListSlot {
    fn held(&self, wb: &mut Workbench) -> bool {
        wb.dropdown.list.dragging()
    }

    fn kind(&self, _wb: &Workbench) -> OverlayKind {
        OverlayKind::Popover
    }

    fn is_open(&self, wb: &Workbench) -> bool {
        wb.dropdown.list.is_open()
    }

    fn key(&self, wb: &mut Workbench, _text: &mut TextSystem, key: EditKey) -> bool {
        let key = match key {
            EditKey::Escape => ui_workbench::ViewerKey::Escape,
            EditKey::Enter { .. } => ui_workbench::ViewerKey::Enter,
            EditKey::Move { motion: Motion::Up, .. } => ui_workbench::ViewerKey::Up,
            EditKey::Move { motion: Motion::Down, .. } => ui_workbench::ViewerKey::Down,
            EditKey::Backspace { .. } => ui_workbench::ViewerKey::Backspace,
            _ => return true,
        };
        let event = wb.dropdown.list.key(key, ui_workbench::KeyReach::default());
        let result = Self::answered(wb, event);
        if !matches!(result, MouseResult::None) {
            wb.actions.request = Some(result);
        }
        true
    }

    fn text(&self, wb: &mut Workbench, _text: &mut TextSystem, typed: &str) -> bool {
        wb.dropdown.list.text_input(typed)
    }

    fn click(&self, wb: &mut Workbench, _: &mut TextSystem, (p, _): (Point, u32)) -> MouseResult {
        let event = wb.dropdown.list.press(p);
        match Self::answered(wb, event) {
            MouseResult::None => MouseResult::Redraw,
            result => result,
        }
    }

    fn hover(&self, wb: &mut Workbench, p: Point) -> (bool, CursorIcon) {
        // Its own cursor (a hand on its rows, the text's in its search), never what's under.
        let cursor = wb.dropdown.list.cursor_at(p).map_or(CursorIcon::Default, super::cursor_icon);
        (wb.dropdown.list.hover(p), cursor)
    }

    fn scroll(&self, wb: &mut Workbench, _: f32, dy: f32) -> Option<bool> {
        Some(wb.dropdown.list.scroll(dy))
    }

    fn drag(&self, wb: &mut Workbench, _: &mut TextSystem, p: Point) -> Option<bool> {
        wb.dropdown.list.dragging().then(|| wb.dropdown.list.drag(p))
    }

    fn release(&self, wb: &mut Workbench, _: &mut TextSystem) -> Option<bool> {
        wb.dropdown.list.release().then_some(true)
    }

    fn paint(&self, wb: &mut Workbench, text: &mut TextSystem, scene: &mut Scene) {
        if !wb.dropdown.list.is_open() {
            return;
        }
        let ctx = ui_workbench::ds::Ctx::new(&wb.palette, wb.scale);
        let bounds = kernel::Rect::new((0.0, 0.0), (wb.size.width as f32, wb.size.height as f32));
        let anchor = wb.dropdown.anchor;
        wb.dropdown.list.paint(
            &mut ScenePen { scene, text, icons: &wb.look.icons, ds: &ctx },
            (anchor, bounds),
            "",
        );
    }

    /// Nothing of its own moves: drawn, the list asks for its own frames (appearing, its
    /// scrollbar fading).
    fn has_input(&self, wb: &Workbench) -> bool {
        wb.dropdown.list.searches()
    }
}

pub(super) struct ChoiceMenuSlot;

impl OverlaySlot for ChoiceMenuSlot {
    fn held(&self, wb: &mut Workbench) -> bool {
        wb.menus.choice.scrollbar_held()
    }

    fn drag(&self, wb: &mut Workbench, _: &mut TextSystem, p: Point) -> Option<bool> {
        wb.menus.choice.scrollbar_held().then(|| wb.menus.choice.scrollbar_drag(p))
    }

    fn release(&self, wb: &mut Workbench, _: &mut TextSystem) -> Option<bool> {
        wb.menus.choice.scrollbar_release().then_some(true)
    }

    fn kind(&self, _wb: &Workbench) -> OverlayKind {
        OverlayKind::Popover
    }

    fn is_open(&self, wb: &Workbench) -> bool {
        wb.menus.choice.is_open()
    }

    fn key(&self, wb: &mut Workbench, _text: &mut TextSystem, key: EditKey) -> bool {
        match key {
            EditKey::Escape => wb.menus.choice.close(),
            EditKey::Move { motion: Motion::Up, .. } => wb.menus.choice.step(-1),
            EditKey::Move { motion: Motion::Down, .. } | EditKey::Tab { .. } => {
                wb.menus.choice.step(1)
            }
            EditKey::Enter { .. } => {
                let picked = wb.menus.choice.confirm();
                wb.menus.choice.close();
                wb.actions.request = picked.map(|i| wb.choice_picked(i));
            }
            _ => {}
        }
        true
    }

    fn click(&self, wb: &mut Workbench, _: &mut TextSystem, (p, _): (Point, u32)) -> MouseResult {
        // On its list's scrollbar: the list follows the thumb (a drag goes on).
        if wb.menus.choice.scrollbar_press(p) {
            return MouseResult::StartDrag;
        }
        match wb.menus.choice.hit(p) {
            Some(ui_workbench::ChoiceAction::Pick(i)) => {
                wb.menus.choice.close();
                wb.choice_picked(i)
            }
            Some(ui_workbench::ChoiceAction::Close) => {
                wb.menus.choice.close();
                MouseResult::Redraw
            }
            _ => MouseResult::None,
        }
    }

    fn hover(&self, wb: &mut Workbench, p: Point) -> (bool, CursorIcon) {
        (wb.menus.choice.hover(p), pointer_if(wb.menus.choice.over_clickable(p)))
    }

    fn scroll(&self, wb: &mut Workbench, _: f32, dy: f32) -> Option<bool> {
        Some(wb.menus.choice.scroll(dy))
    }

    fn paint(&self, wb: &mut Workbench, text: &mut TextSystem, scene: &mut Scene) {
        wb.menus.choice.paint(Painter { text, scene, palette: &wb.palette, icons: &wb.look.icons });
    }
}

// ─── The modals ───

pub(super) struct ProjectsMenuSlot;

impl OverlaySlot for ProjectsMenuSlot {
    /// A row pressed: it may be dragged into a group (the moves follow it).
    fn held(&self, wb: &mut Workbench) -> bool {
        wb.home.projects_menu.pressed()
    }

    fn drag(&self, wb: &mut Workbench, _: &mut TextSystem, p: Point) -> Option<bool> {
        let menu = &mut wb.home.projects_menu;
        menu.pressed().then(|| menu.drag(p))
    }

    /// The press ends: the row's action (a click) or a move (a drop).
    fn release(&self, wb: &mut Workbench, _: &mut TextSystem) -> Option<bool> {
        wb.release_projects_list(true)
    }

    fn input<'a>(&self, wb: &'a Workbench) -> Option<&'a ui_kit::TextInput> {
        Some(&wb.home.projects_menu.query.input)
    }

    fn input_mut<'a>(&self, wb: &'a mut Workbench) -> Option<&'a mut ui_kit::TextInput> {
        Some(&mut wb.home.projects_menu.query.input)
    }

    fn is_open(&self, wb: &Workbench) -> bool {
        wb.home.projects_menu.is_open()
    }

    fn key(&self, wb: &mut Workbench, _text: &mut TextSystem, key: EditKey) -> bool {
        match key {
            EditKey::Escape => wb.home.projects_menu.close(),
            EditKey::Move { motion: Motion::Up, .. } | EditKey::Tab { shift: true } => {
                wb.home.projects_menu.step(-1)
            }
            EditKey::Move { motion: Motion::Down, .. } | EditKey::Tab { shift: false } => {
                wb.home.projects_menu.step(1)
            }
            EditKey::Backspace { .. } => wb.home.projects_menu.backspace(),
            EditKey::Move { motion: Motion::Left, .. } if wb.fold_selected_group(true, true) => {}
            EditKey::Move { motion: Motion::Right, .. } if wb.fold_selected_group(true, false) => {}
            EditKey::Enter { .. } => match wb.home.projects_menu.confirm() {
                Some(action) => wb.actions.request = Some(wb.picker_action(action, true)),
                None => wb.home.projects_menu.close(),
            },
            _ => return false,
        }
        true
    }

    fn text(&self, wb: &mut Workbench, _text: &mut TextSystem, typed: &str) -> bool {
        wb.home.projects_menu.type_text(typed);
        true
    }

    fn clear_query(&self, wb: &mut Workbench) -> bool {
        let typed = wb.home.projects_menu.has_query();
        if typed {
            wb.home.projects_menu.clear_query();
        }
        typed
    }

    fn click(&self, wb: &mut Workbench, _: &mut TextSystem, (p, _): (Point, u32)) -> MouseResult {
        match wb.home.projects_menu.hit(p) {
            Some(action) => wb.picker_action(action, true),
            // A press on a project or a group: a click or a drag, known on release.
            None if wb.home.projects_menu.pressed() => MouseResult::StartDrag,
            None => MouseResult::Redraw,
        }
    }

    fn hover(&self, wb: &mut Workbench, p: Point) -> (bool, CursorIcon) {
        (wb.home.projects_menu.hover(p), pointer_if(wb.home.projects_menu.over_clickable(p)))
    }

    fn scroll(&self, wb: &mut Workbench, _: f32, dy: f32) -> Option<bool> {
        Some(wb.home.projects_menu.scroll_by(dy))
    }

    fn paint(&self, wb: &mut Workbench, text: &mut TextSystem, scene: &mut Scene) {
        // Open, the list has the keyboard (its field shows the caret / selection).
        wb.home.projects_menu.focused =
            wb.home.projects_menu.is_open() && !wb.over_editor.dialogs.dialog.is_open();
        wb.sync_home_folds();
        let current = wb.current_project();
        wb.home.projects_menu.paint_modal(
            current.as_ref(),
            &wb.home.recent,
            Painter { text, scene, palette: &wb.palette, icons: &wb.look.icons },
        );
    }

    fn has_input(&self, _wb: &Workbench) -> bool {
        true
    }
}
