//! The menus over the editor as slots of the stack: the context menu, a dropdown's list, a list to choose from, the projects' menu.

use super::*;
use ui_workbench::ds::ScenePen;

pub(super) struct ContextMenuSlot;

impl OverlaySlot for ContextMenuSlot {
    fn kind(&self, _wb: &Workbench) -> OverlayKind {
        OverlayKind::Popover
    }

    fn is_open(&self, wb: &Workbench) -> bool {
        wb.context_menu.is_open()
    }

    fn key(&self, wb: &mut Workbench, _text: &mut TextSystem, key: EditKey) -> bool {
        match key {
            // Esc / ← close the open submenu first; Esc then the menu.
            EditKey::Escape => {
                if !wb.context_menu.enter_submenu(false) {
                    wb.context_menu.close();
                    wb.clear_menu_target();
                }
            }
            EditKey::Move { motion: Motion::Left, .. } => {
                wb.context_menu.enter_submenu(false);
            }
            EditKey::Move { motion: Motion::Right, .. } => {
                wb.context_menu.enter_submenu(true);
            }
            EditKey::Move { motion: Motion::Up, .. } => wb.context_menu.step(-1),
            EditKey::Move { motion: Motion::Down, .. } | EditKey::Tab { .. } => {
                wb.context_menu.step(1)
            }
            EditKey::Enter { .. } => {
                // On a submenu's row it opens instead (the menu stays).
                let switch = wb.context_menu.on_switch();
                if let Some(id) = wb.context_menu.confirm() {
                    wb.request = Some(MouseResult::MenuCommand(id));
                    if !switch {
                        wb.context_menu.close();
                    }
                }
            }
            _ => {}
        }
        true
    }

    fn click(&self, wb: &mut Workbench, _: &mut TextSystem, (p, _): (Point, u32)) -> MouseResult {
        match wb.context_menu.hit(p) {
            // A row that only tells (the status bar's `…` listing a value): the menu closes.
            Some(ui_workbench::ContextAction::Run(id)) if id.is_empty() => {
                wb.context_menu.close();
                MouseResult::Redraw
            }
            Some(ui_workbench::ContextAction::Run(id)) => {
                wb.context_menu.close();
                MouseResult::MenuCommand(id)
            }
            // A setting's row: run, the menu stays and shows how it stands now.
            Some(ui_workbench::ContextAction::Switch(id)) => MouseResult::MenuCommand(id),
            Some(ui_workbench::ContextAction::Close) => {
                wb.context_menu.close();
                wb.clear_menu_target();
                MouseResult::Redraw
            }
            _ => MouseResult::None,
        }
    }

    fn hover(&self, wb: &mut Workbench, p: Point) -> (bool, CursorIcon) {
        (wb.context_menu.hover(p), pointer_if(wb.context_menu.over_item(p)))
    }

    /// A two-finger click on a trackpad comes with small scrolls: they must not close the
    /// menu it opened (nothing behind it scrolls either).
    fn scroll(&self, _: &mut Workbench, _: f32, _: f32) -> Option<bool> {
        Some(false)
    }

    fn paint(&self, wb: &mut Workbench, text: &mut TextSystem, scene: &mut Scene) {
        let support = Arc::clone(&wb.support);
        // The modules' switches and the app's own (the window kept on top).
        let states: Vec<(&'static str, Option<bool>)> = if wb.context_menu.is_open() {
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
        wb.context_menu
            .refresh_switches(&|id| states.iter().find(|(c, _)| *c == id).and_then(|(_, on)| *on));
        wb.context_menu.paint(Painter { text, scene, palette: &wb.palette, icons: &wb.icons });
    }

    fn animating(&self, wb: &Workbench) -> bool {
        wb.context_menu.is_animating()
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
                let ids = std::mem::take(&mut wb.dropdown_ids);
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
        wb.dropdown_list.dragging()
    }

    fn kind(&self, _wb: &Workbench) -> OverlayKind {
        OverlayKind::Popover
    }

    fn is_open(&self, wb: &Workbench) -> bool {
        wb.dropdown_list.is_open()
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
        let event = wb.dropdown_list.key(key, ui_workbench::KeyReach::default());
        let result = Self::answered(wb, event);
        if !matches!(result, MouseResult::None) {
            wb.request = Some(result);
        }
        true
    }

    fn text(&self, wb: &mut Workbench, _text: &mut TextSystem, typed: &str) -> bool {
        wb.dropdown_list.text_input(typed)
    }

    fn click(&self, wb: &mut Workbench, _: &mut TextSystem, (p, _): (Point, u32)) -> MouseResult {
        let event = wb.dropdown_list.press(p);
        match Self::answered(wb, event) {
            MouseResult::None => MouseResult::Redraw,
            result => result,
        }
    }

    fn hover(&self, wb: &mut Workbench, p: Point) -> (bool, CursorIcon) {
        // Its own cursor (a hand on its rows, the text's in its search), never what's under.
        let cursor = wb.dropdown_list.cursor_at(p).map_or(CursorIcon::Default, super::cursor_icon);
        (wb.dropdown_list.hover(p), cursor)
    }

    fn scroll(&self, wb: &mut Workbench, _: f32, dy: f32) -> Option<bool> {
        Some(wb.dropdown_list.scroll(dy))
    }

    fn drag(&self, wb: &mut Workbench, _: &mut TextSystem, p: Point) -> Option<bool> {
        wb.dropdown_list.dragging().then(|| wb.dropdown_list.drag(p))
    }

    fn release(&self, wb: &mut Workbench, _: &mut TextSystem) -> Option<bool> {
        wb.dropdown_list.release().then_some(true)
    }

    fn paint(&self, wb: &mut Workbench, text: &mut TextSystem, scene: &mut Scene) {
        if !wb.dropdown_list.is_open() {
            return;
        }
        let ctx = ui_workbench::ds::Ctx::new(&wb.palette, wb.scale);
        let bounds = kernel::Rect::new((0.0, 0.0), (wb.size.width as f32, wb.size.height as f32));
        let anchor = wb.dropdown_anchor;
        wb.dropdown_list.paint(
            &mut ScenePen { scene, text, icons: &wb.icons, ds: &ctx },
            (anchor, bounds),
            "",
        );
    }

    /// Nothing of its own moves every frame: its scrollbar fades at its own pace.
    fn animating(&self, _wb: &Workbench) -> bool {
        false
    }

    /// Its scrollbar's next change, while it's open (closed, it isn't drawn).
    fn frame_deadline(&self, wb: &Workbench) -> Option<std::time::Instant> {
        wb.dropdown_list.is_open().then(|| wb.dropdown_list.next_frame()).flatten()
    }

    fn has_input(&self, wb: &Workbench) -> bool {
        wb.dropdown_list.searches()
    }
}

pub(super) struct ChoiceMenuSlot;

impl OverlaySlot for ChoiceMenuSlot {
    fn held(&self, wb: &mut Workbench) -> bool {
        wb.choice_menu.scrollbar_held()
    }

    fn drag(&self, wb: &mut Workbench, _: &mut TextSystem, p: Point) -> Option<bool> {
        wb.choice_menu.scrollbar_held().then(|| wb.choice_menu.scrollbar_drag(p))
    }

    fn release(&self, wb: &mut Workbench, _: &mut TextSystem) -> Option<bool> {
        wb.choice_menu.scrollbar_release().then_some(true)
    }

    fn kind(&self, _wb: &Workbench) -> OverlayKind {
        OverlayKind::Popover
    }

    fn is_open(&self, wb: &Workbench) -> bool {
        wb.choice_menu.is_open()
    }

    fn key(&self, wb: &mut Workbench, _text: &mut TextSystem, key: EditKey) -> bool {
        match key {
            EditKey::Escape => wb.choice_menu.close(),
            EditKey::Move { motion: Motion::Up, .. } => wb.choice_menu.step(-1),
            EditKey::Move { motion: Motion::Down, .. } | EditKey::Tab { .. } => {
                wb.choice_menu.step(1)
            }
            EditKey::Enter { .. } => {
                let picked = wb.choice_menu.confirm();
                wb.choice_menu.close();
                wb.request = picked.map(|i| wb.choice_picked(i));
            }
            _ => {}
        }
        true
    }

    fn click(&self, wb: &mut Workbench, _: &mut TextSystem, (p, _): (Point, u32)) -> MouseResult {
        // On its list's scrollbar: the list follows the thumb (a drag goes on).
        if wb.choice_menu.scrollbar_press(p) {
            return MouseResult::StartDrag;
        }
        match wb.choice_menu.hit(p) {
            Some(ui_workbench::ChoiceAction::Pick(i)) => {
                wb.choice_menu.close();
                wb.choice_picked(i)
            }
            Some(ui_workbench::ChoiceAction::Close) => {
                wb.choice_menu.close();
                MouseResult::Redraw
            }
            _ => MouseResult::None,
        }
    }

    fn hover(&self, wb: &mut Workbench, p: Point) -> (bool, CursorIcon) {
        (wb.choice_menu.hover(p), pointer_if(wb.choice_menu.over_clickable(p)))
    }

    fn scroll(&self, wb: &mut Workbench, _: f32, dy: f32) -> Option<bool> {
        Some(wb.choice_menu.scroll(dy))
    }

    fn paint(&self, wb: &mut Workbench, text: &mut TextSystem, scene: &mut Scene) {
        wb.choice_menu.paint(Painter { text, scene, palette: &wb.palette, icons: &wb.icons });
    }

    fn animating(&self, wb: &Workbench) -> bool {
        wb.choice_menu.is_animating()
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
                Some(action) => wb.request = Some(wb.picker_action(action, true)),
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
            wb.home.projects_menu.is_open() && !wb.dialogs.dialog.is_open();
        wb.sync_home_folds();
        let current = wb.current_project();
        wb.home.projects_menu.paint_modal(
            current.as_ref(),
            &wb.home.recent,
            Painter { text, scene, palette: &wb.palette, icons: &wb.icons },
        );
    }

    fn animating(&self, wb: &Workbench) -> bool {
        wb.home.projects_menu.is_animating()
    }

    /// Its list's scrollbar fading out.
    fn frame_deadline(&self, wb: &Workbench) -> Option<std::time::Instant> {
        wb.home.projects_menu.frame_deadline()
    }

    fn has_input(&self, _wb: &Workbench) -> bool {
        true
    }
}
