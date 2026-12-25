//! A project's app coming on screen and leaving it while its window stays: the projects
//! sharing a window take turns drawing in it. Leaving is as the window hidden (its work goes
//! on, nothing drawn), its drawing handed to the one that comes; coming is as the window
//! back in front, told what the system said meanwhile, its first frame drawn at once.

use platform_api::Modifiers;

use super::*;

/// What a window is as a project comes on its screen.
#[derive(Debug, Clone, Copy, Default)]
pub struct ScreenState {
    pub cursor: Option<Point>,
    pub modifiers: Modifiers,
    pub focused: bool,
    pub occluded: bool,
    /// Kept above the other windows (the window's, whichever project turned it on).
    pub on_top: bool,
}

impl EditorApp {
    /// Made for a window that shows another project now: nothing drawn till it comes on
    /// screen.
    pub fn start_away(&mut self) {
        self.window_state.away = true;
        self.window_state.occluded = true;
        self.window_state.focused = false;
        self.window_state.focus_turn = 0;
        self.workbench.set_occluded(true);
    }

    /// Off the window's screen, another project coming: its drawing, for that one.
    pub fn leave_screen(&mut self) -> Drawing {
        self.pointer.dragging = false;
        self.workbench.pointer_left();
        self.workbench.set_preedit(None);
        if self.window_state.focused {
            self.focus_changed(false);
            self.on_left();
        }
        self.on_hidden();
        // The time to give the images back is the window's, which another has now.
        self.window_state.hidden = None;
        self.web_views.off_screen();
        self.window_state.away = true;
        // A screen reader is told the next one's tree whole.
        self.frames.access = None;
        self.hand_drawing()
    }

    /// On the window's screen, with the drawing of the one that left (none: made anew).
    pub fn enter_screen(&mut self, drawing: Drawing, state: ScreenState) {
        let Some(window) = self.window.clone() else { return };
        self.window_state.away = false;
        self.take_drawing(drawing);
        self.start_renderer(&window);
        // What the system was last told is another project's: told again.
        self.window_state.ime_area = None;
        self.window_state.menu_context = None;
        self.window_state.recent_menu = None;
        self.pointer.cursor_icon = CursorIcon::Default;
        window.set_cursor_icon(CursorIcon::Default);
        if self.workbench.on_top() != state.on_top {
            self.workbench.toggle_on_top();
        }
        self.workbench.set_keeps_on_top(window.can_keep_on_top());
        self.workbench.resize(window.inner_size(), window.scale_factor() as f32);
        self.on_modifiers_changed(state.modifiers);
        self.frames.dirty = true;
        if state.occluded {
            return;
        }
        if state.focused {
            self.focus_changed(true);
        }
        self.on_shown(state.focused);
        if let Some(cursor) = state.cursor {
            self.on_cursor_moved(cursor);
        }
        // In this event: the window goes from one project to the other with nothing between.
        self.frames.dirty = true;
        self.render();
    }

    /// Its window is another one from now on: what the system tied to the one it had goes
    /// (its pages shown by the system, made again as they're seen).
    pub fn window_changed(&mut self) {
        self.web_views.let_go_window_pages();
    }

    /// The window kept above the others, as this project has it.
    pub fn on_top(&self) -> bool {
        self.workbench.on_top()
    }

    /// Something happened here while the window showed another project, not seen yet.
    pub fn wants_attention(&self) -> bool {
        self.window_state.away
            && (self.workbench.dialog_open() || self.workbench.notifications_waiting())
    }

    /// Closing this project would ask something (a file not saved, work still running; the
    /// `last` one: the whole app's work too).
    pub fn asks_before_closing(&self, last: bool) -> bool {
        let project = self.workbench.project_identity().map(|(id, _)| id);
        let scope = workbench_model::CloseScope::window(project, last);
        (0..self.workbench.tab_count()).any(|i| self.workbench.tab_dirty(i))
            || !self.workbench.running_work_of(&scope, None).is_empty()
    }

    /// A closing under way here waits (on an answer, on work, on the mouse's release).
    pub fn closing_waits(&self) -> bool {
        self.pending.closing.is_some()
            || self.pending.running.is_some()
            || self.pending.ending.is_some()
            || self.pointer.closing.is_some()
    }

    /// Its tabs closed for a window that stays after all (another of its projects said
    /// no): back as they were.
    pub fn take_back_closing(&mut self) {
        self.forget_restart();
        self.workbench.thaw_session();
        self.restore_session();
    }
}
