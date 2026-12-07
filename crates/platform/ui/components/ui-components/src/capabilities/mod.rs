//! What a view does beyond what every view does, each asked of it through [`Viewer`]
//! (`None`: it doesn't): shown beside its file's text ([`BesideText`]), showing web pages
//! ([`WebView`]), shown as a modal ([`ModalView`]). A view implements only those it has.

use std::path::Path;

use kernel::Point;

use crate::palette::Palette;
use crate::tools::panel::KeyReach;
use crate::viewer::{
    KeyPress, ModalButton, ModalStatus, PressMods, ViewMemory, ViewMenuEntry, Viewer, ViewerAction,
    ViewerCursor, ViewerKey, WebEvent, WebPage,
};

mod answers;

/// A view shown beside its file's text (Split, a [`Viewer::beside_text`]): how it shares the
/// keys with the text and follows the text's scroll. Each answer's default is what a view that
/// does none of it says.
pub trait BesideText {
    /// Shown beside the text (Split), it takes the keys once clicked (a grid: arrows,
    /// typing over a cell, ⌘C, ⌘F…) until the text is clicked again. A view that doesn't
    /// leaves every key to the editor (a Markdown preview).
    fn keys_in_split(&self) -> bool {
        false
    }
    /// Shown beside the text (Split), once clicked it takes Select All and Copy (its own
    /// selected text, [`Viewer::select_all`], [`Viewer::selected_text`]) until the text is
    /// clicked again; every other key stays the editor's (a Markdown preview).
    fn selects_in_split(&self) -> bool {
        false
    }
    /// Shown beside its text (Split): the source line (0-based, fractional) at its top, for
    /// the text to follow it; `None`: it doesn't scroll with its text (none of its own, or
    /// turned off).
    fn source_line_at_top(&self) -> Option<f32> {
        None
    }
    /// Its text scrolled: source line `line` (fractional) brought to its top. `true` if it
    /// moved.
    fn scroll_to_source(&mut self, line: f32) -> bool {
        let _ = line;
        false
    }
    /// The text's caret moved to source line `line`: brought into view only if it's out of
    /// it. `true` if it moved.
    fn reveal_source_line(&mut self, line: f32) -> bool {
        let _ = line;
        false
    }
}

/// A view showing web pages over part of it ([`Viewer::web`]): the page, what the page told
/// it, what it has for the page.
pub trait WebView {
    /// A page it has the system's web engine show over part of it (a response's HTML, an
    /// app), as of its last paint. `None`: none now.
    fn web_page(&self) -> Option<WebPage>;
    /// What its app's page `page` (a [`WebPage::id`]) told it, in the order told, before
    /// its next paint.
    fn web_event(&mut self, _page: u128, _event: WebEvent) {}
    /// The messages it has for its app's pages (page id, text), taken by the app after each
    /// paint and handed to the page's `window.__hostReceive`; one for a page not shown yet
    /// is let go.
    fn take_web_sends(&mut self) -> Vec<(u128, String)> {
        Vec::new()
    }
}

/// A view shown as a modal ([`Viewer::modal`]): what its frame takes from it. Each answer's
/// default is the frame's own.
pub trait ModalView {
    /// In a modal window: the height its content needs (logical pixels), the window then
    /// as tall as that (at most its size); `None`: the window's full height.
    fn modal_height(&self) -> Option<f32> {
        None
    }
    /// In a modal window: the narrowest its content reads at (logical pixels), when it's a
    /// short one (a question): the window then as wide as that or as its title needs, never
    /// wider than its size; `None`: the size's width.
    fn modal_width(&self) -> Option<f32> {
        None
    }
    /// With [`ModalView::modal_width`]: whether a long title widens the window (`true`, as a
    /// question's); `false` keeps it as wide as asked, the title cut with `…`.
    fn modal_title_widens(&self) -> bool {
        true
    }
    /// In a modal window: the icon before its title (a name from the app's set).
    fn modal_icon(&self) -> Option<&'static str> {
        None
    }
    /// In a modal window: it can be closed from its header (`esc`); `false` while work under
    /// way mustn't be left (nothing to click there; the view ignores Esc itself).
    fn modal_closable(&self) -> bool {
        true
    }
    /// In a modal window: the view draws the footer itself (its keys beside its buttons),
    /// at the bottom of its area; the window adds none.
    fn draws_footer(&self) -> bool {
        false
    }
    /// In a modal window: its footer's buttons, right of the keys, the first the rightmost
    /// (none by default: only the keys).
    fn modal_buttons(&self) -> Vec<ModalButton> {
        Vec::new()
    }
    /// In a modal window: what its footer says instead of the keys (`None`: the keys).
    fn modal_status(&self) -> Option<ModalStatus> {
        None
    }

    /// In a modal window: the line under its title.
    fn subtitle(&self) -> Option<String> {
        None
    }
    /// In a modal window: the keys shown in its footer (the keys, what they do), before
    /// "esc: close".
    fn key_hints(&self) -> Vec<(Vec<&'static str>, String)> {
        Vec::new()
    }
    /// In a modal window: asked when its × is clicked; `false` keeps it open (the view asks
    /// first — unsaved changes — and closes itself once answered).
    fn may_close(&mut self) -> bool {
        true
    }
    /// Opened bare over the window, it draws every pixel of it: nothing behind is drawn
    /// while it's open (and the views behind are told they're hidden).
    fn covers_window(&self) -> bool {
        false
    }
    /// Opened as a popover: it takes the wheel now (the mouse is over its list, as its last
    /// `hover` saw); `false` (the default) lets the scroll go on to what's under it.
    fn takes_scroll(&self) -> bool {
        false
    }
}

/// The frame's defaults, for a view that says nothing of its modal.
struct PlainModal;

impl ModalView for PlainModal {}

/// A view that edits what it shows and can be locked (read-only) like a text ([`Viewer::lock`]).
pub trait Lockable {
    /// Shown alone in its tab, it edits what it shows and can be locked (read-only) like a
    /// text: the lock in the status bar, the tab's menu. A text's tab (no view, or a
    /// preview beside the text) always can; another view only when it says so.
    fn lockable(&self) -> bool {
        false
    }
    /// Locked (`true`) or unlocked: while locked it refuses every edit (what it shows can
    /// still be selected, copied, searched).
    fn set_locked(&mut self, _locked: bool) {}
}

/// What a view says of its own tab ([`Viewer::in_tab`]): its menu's rows, whether it can be renamed, its icon and its live name.
pub trait InTab {
    /// In a tab: the rows its tab's right-click menu adds for it (a session's "Put to Sleep"),
    /// asked as the menu opens — from what it holds, never the disk. A chosen row's id comes
    /// back as a [`Viewer::command`] (to this view, whichever tab is active).
    fn tab_menu(&self) -> Vec<ViewMenuEntry> {
        Vec::new()
    }
    /// In a tab: the buttons it puts in its corner's bar, after a preview's Editor / Split /
    /// Preview (an engine's choice, "Open In ▾"). Asked as it's drawn: from what it holds.
    /// A click comes back as a [`Viewer::command`] with its id (what it asks done: a question
    /// to the host for what its menu lists); then, for one with a menu, [`Self::corner_menu`].
    fn corner(&self) -> Vec<crate::corner_bar::CornerItem> {
        Vec::new()
    }
    /// The rows of the menu under its corner button `id` (one with a menu), asked at its
    /// click after its command; a chosen row comes back as a [`Viewer::command`].
    fn corner_menu(&self, id: &str) -> Vec<ViewMenuEntry> {
        let _ = id;
        Vec::new()
    }
    /// In a tab: it can be renamed (a session's terminal), its tab's menu offering it.
    fn renamable(&self) -> bool {
        false
    }
    /// In a tab: its icon in place of its file's (an agent's session: the agent's), one the
    /// app or its module has. Asked as the tabs are drawn: kept by the view.
    fn tab_icon(&self) -> Option<&'static str> {
        None
    }
    /// In a tab: the name it goes by now, in place of the one it was opened with (a
    /// terminal's program's title); `None`: that one. Asked as the tabs are drawn: kept by
    /// the view, never made here.
    fn live_title(&self) -> Option<&str> {
        None
    }

    /// Whether choosing row `id` of its tab's menu brings its tab to the front first (a
    /// session woken: shown, it starts again), as a click on the tab would. `false` by
    /// default: the row acts where the tab is.
    fn tab_row_activates(&self, id: &str) -> bool {
        let _ = id;
        false
    }
    /// The breadcrumb of its tab (`Database Consoles › source › console › profile`), in
    /// place of its title; empty: its title.
    fn crumbs(&self) -> Vec<String> {
        Vec::new()
    }
    /// Reopened at the next start, in its window (the terminal's shells).
    fn restorable(&self) -> bool {
        false
    }
    /// The name its module finds it by in its bottom window, the same in every language and
    /// whatever its tab is called (Git's Log: `git.log`); `None`: the name it was opened by.
    fn panel_key(&self) -> Option<&'static str> {
        None
    }
    /// What a restorable view needs to be made again, kept with the session and given back
    /// in [`Restored::memento`] (a file's history: its path); `None`: nothing but its project.
    fn memento(&self) -> Option<String> {
        None
    }
    /// Its tab can be closed. A bottom window's fixed tab (Git's Log and Changes) says no:
    /// no ×, no Close in its menu, left alone by Close Others / Left / Right / All and Close
    /// Group; it still moves (dragged, split) like any other.
    fn closable(&self) -> bool {
        true
    }
    /// It has ended on its own (its shell exited): its tab closes, shown or not.
    fn closed(&self) -> bool {
        false
    }
    /// Renamed `title` by the user (one line, trimmed, not empty): what it asks then.
    fn rename(&mut self, title: &str) -> Option<ViewerAction> {
        let _ = title;
        None
    }
    /// The color its tab carries (a data source's: production in red, development in
    /// green): a dot on the tab's icon and a thin strip along the view's top, drawn by the
    /// app. Asked at each paint: kept, never worked out there.
    fn accent(&self, palette: &Palette) -> Option<kernel::Rgba> {
        let _ = palette;
        None
    }
    /// Its tab split into another group (a second instance of the view, a mirror): what
    /// that one is given ([`Self::set_data`]) to show the same; `None`: nothing (it starts
    /// as its provider opens it).
    fn mirror_data(&self) -> Option<Box<dyn std::any::Any>> {
        None
    }

    /// Info for the status bar (e.g. `1200 × 800 · 245 KB`).
    fn status(&self) -> Option<String> {
        None
    }
    /// Shown inside a panel (a tab of the Services window): the view kind its actions' keys
    /// are bound to (`When::View`), so they work there as in its own tab; `None`: it has none.
    fn actions_view(&self) -> Option<&'static str> {
        None
    }
}

/// A view that takes typed text and editing keys ([`Viewer::text_editing`]): its fields or editors, or the whole keyboard (the terminal).
pub trait TextEditing {
    /// It takes the whole keyboard while it has it (the terminal): every key press
    /// ([`Self::key_press`]) and typed text ([`Self::text_input`]); only the app's shortcuts
    /// (⌘ on macOS, Ctrl+Shift elsewhere) go past it.
    fn takes_keyboard(&self) -> bool {
        false
    }
    /// A key press while it takes the whole keyboard: by default its editing keys go on as
    /// they would otherwise ([`Self::edit_key_with`]: ↵ in a name field, ⌫, the arrows), so a
    /// view that takes the keyboard only to keep the app's one-key shortcuts away loses none
    /// of them. A character pressed as a key (Space comes so) is typed text while it takes
    /// text. A view that reads every key itself (the terminal) says so here.
    fn key_press(&mut self, key: KeyPress) -> bool {
        if let crate::PressedKey::Char(c) = key.key {
            return !key.ctrl && self.wants_text() && self.text_input(c.encode_utf8(&mut [0; 4]));
        }
        match key.viewer_key() {
            Some((key, reach)) => self.edit_key_with(key, reach),
            None => false,
        }
    }
    /// `true` while the viewer receives typed text (one of its fields or editors).
    fn wants_text(&self) -> bool {
        false
    }
    /// The field with the keyboard takes several lines (a commit's message): what's pasted
    /// comes whole, not only its first line (as a one-line field gets it).
    fn field_takes_lines(&self) -> bool {
        false
    }
    /// Typed text (when [`Self::wants_text`]).
    fn text_input(&mut self, _text: &str) -> bool {
        false
    }
    /// An editing key. `true` if it used it.
    fn edit_key(&mut self, _key: ViewerKey) -> bool {
        false
    }
    /// An editing key and how far it reaches in a text field (by word, extending the
    /// selection); a view without text fields gets [`Self::edit_key`].
    fn edit_key_with(&mut self, key: ViewerKey, reach: KeyReach) -> bool {
        let _ = reach;
        self.edit_key(key)
    }
    /// Paste into it. `true` if it took the text.
    fn paste(&mut self, _text: &str) -> bool {
        false
    }
}

/// A view of a file ([`Viewer::file_view`]): given its text, shown alone when it opens, following its file's moves and changes on disk, its unsaved changes and their saving.
pub trait FileView {
    /// The source text (for the preview), on open and after every change.
    fn set_source(&mut self, _source: &str) {}
    /// A preview shown alone when its file opens (the editor a toggle away).
    fn opens_alone(&self) -> bool {
        false
    }
    /// Its file was renamed or moved to `path` (the tab follows): what it holds of the old
    /// path follows too (a data view's file, what it watches).
    fn moved(&mut self, _path: &Path) {}
    /// Its file changed on disk (another program, a checkout): a view that shows the file in
    /// its tab's place reads it again — off the UI thread — unless what's there is what it
    /// wrote itself. The text editor's tabs follow on their own.
    fn file_changed(&mut self) {}
    /// Has unsaved changes (e.g. a rotated image).
    fn is_dirty(&self) -> bool {
        false
    }
    /// Saves the changes to the file.
    fn save(&mut self) -> std::io::Result<()> {
        Ok(())
    }

    /// A preview that reads its file itself (a data grid) takes no text
    /// ([`Viewer::set_source`]): it's told whether the editor's text has unsaved changes
    /// ([`Self::set_unsaved`]) instead.
    fn reads_file(&self) -> bool {
        false
    }
    /// The editor's text of its file has unsaved changes (`true`), or none (a preview
    /// that [`Self::reads_file`]: told on every paint).
    fn set_unsaved(&mut self, _unsaved: bool) {}
}

/// What a view costs and how it moves ([`Viewer::upkeep`]): the memory it holds and lets go, its work going on, its animations and their frames, what it takes while unseen.
pub trait Upkeep {
    /// What it holds now (an estimate it keeps as it goes: asked once a second while the
    /// Task Manager is open).
    fn memory(&self) -> ViewMemory {
        ViewMemory::default()
    }
    /// Clears what can be rebuilt when needed (e.g. decoded images), on "Clear and Rebuild
    /// Caches".
    fn purge(&mut self) {}
    /// Background work is still going on (a comparison's differences): what it shows isn't
    /// complete yet.
    fn working(&self) -> bool {
        false
    }
    /// Work is going on and a loader turns (a log read, a transfer): frames come at a
    /// loader's pace (a few a second), not the display's, for as long as it lasts.
    fn is_loading(&self) -> bool {
        false
    }
    /// An animation is running (a separator's hover): frames are drawn until it ends.
    fn is_animating(&self) -> bool {
        false
    }
    /// An animation at its own pace (a full-window scene at 30 or 60 frames a second, not
    /// the display's): when its next frame is due. `None`: none asked.
    fn frame_deadline(&self) -> Option<std::time::Instant> {
        None
    }
    /// Unseen (a view behind another of the window at the bottom, or its window hidden), it
    /// still has something to take now (an order from elsewhere: a session put to sleep):
    /// the app polls it then. Asked at every poll: from memory only. `false` by default.
    fn wants_poll(&self) -> bool {
        false
    }
}

/// Where a view stands ([`Viewer::placed_mut`]): told when its tab is shown or hidden, made active or not, when its window has the keyboard, how text is shown.
pub trait Placed {
    /// Its tab became visible (`true`) or hidden (`false`): another tab activated in its
    /// group, the tab moved, its group closed or merged, the window hidden. Told by the app
    /// only when it changes (a view starts hidden until told); a view that works in the
    /// background while shown (the Task Manager's sampling) pauses on `false`.
    fn set_shown(&mut self, _shown: bool) {}
    /// Its tab became the active one of its group (`true`) or stopped being it (`false`):
    /// what the user chose, apart from what covers it (a modal over the window, the window
    /// in the background — [`Self::set_shown`] says those). Told by the app when it changes.
    fn set_active(&mut self, _active: bool) {}
    /// The window has the keyboard (`true`) or another program took it (`false`). Told by
    /// the app when it changes, and to a view at its first frame; what moves only for the
    /// user's eye (a preview's effects) stands still while the window is in the background,
    /// as the window's own decorations do.
    fn set_window_focused(&mut self, _focused: bool) {}
    /// How text is shown (word wrap…, [`crate::TextOptions`]): told by the app at its
    /// first frame and each time it changes; a view drawing text follows it.
    fn set_text_options(&mut self, _options: &crate::TextOptions) {}
    /// It shows text that follows [`crate::TextOptions`] (it wraps its lines): the app then
    /// offers their switches (the status bar's Wrap) while it's the active tab, as for a file.
    fn follows_text_options(&self) -> bool {
        false
    }
}

/// A view that zooms what it shows ([`Viewer::zoomable_mut`]): an image, a diagram, the canvas.
pub trait Zoomable {
    /// Zoom (e.g. ⌘ + scroll on images): `factor` > 1 enlarges, around `at`.
    fn zoom(&mut self, _factor: f32, _at: Point) -> bool {
        false
    }
    /// The zoom level to display (1 = 100%), if the viewer has zoom.
    fn zoom_level(&self) -> Option<f32> {
        None
    }
    /// Zoom to 100%. `true` if something changed.
    fn reset_zoom(&mut self) -> bool {
        false
    }
}

/// A view whose text can be selected ([`Viewer::selecting_mut`]): Copy takes its selection, ⌘A selects all it shows (read-only ones too, a `ReadText`).
pub trait Selecting {
    /// The text selected in it (Copy takes it), if any.
    fn selected_text(&self) -> Option<String> {
        None
    }
    /// ⌘A in it (when it takes no text): `true` if it selected everything it shows.
    fn select_all(&mut self) -> bool {
        false
    }
    fn clear_selection(&mut self) -> bool {
        false
    }
}

/// What a view does with the mouse beyond a press, a drag and a hover ([`Viewer::pointing`]): its cursor and tooltips over its parts, a press with the modifiers held, the links under ⌘ / Ctrl.
pub trait Pointing: Viewer {
    /// While ⌘ / Ctrl is held: the link under `p` shown as one (`None`: not held, or the
    /// mouse elsewhere). `true` if it changed.
    fn link_hover(&mut self, _p: Option<Point>) -> bool {
        false
    }
    /// ⌘ / Ctrl + click: what the link under `p` opens.
    fn link_at(&self, _p: Point) -> Option<ViewerAction> {
        None
    }
    /// A press in a view of a bottom window, with the modifiers held (a list's ⇧ / ⌘
    /// selection); by default, a [`Self::press`].
    fn press_with(&mut self, p: Point, clicks: u32, mods: PressMods) -> Option<ViewerAction> {
        let _ = mods;
        self.press(p, clicks)
    }
    /// A press in a view shown in a tab, `clicks` in a row, with the modifiers held (a
    /// grid's ⇧ / ⌘ selection); by default, a [`Self::click`] (what tabs always sent).
    fn pointer_down(&mut self, p: Point, clicks: u32, mods: PressMods) -> Option<ViewerAction> {
        let _ = (clicks, mods);
        self.click(p)
    }
    /// Its [`Self::hover`] says whether what it shows changed (a redraw), not whether
    /// something clickable is under the mouse: a tab showing it redraws only then, not at
    /// each move of the mouse over it.
    fn hover_tells_changes(&self) -> bool {
        false
    }
    /// The tooltip of the item under the mouse (e.g. a tool strip button): the area and the text.
    fn tooltip_at(&self, _p: Point) -> Option<crate::tooltip::Tip> {
        None
    }
    /// The cursor over `p`, if the viewer wants a particular one there.
    fn cursor_at(&self, _p: Point) -> Option<ViewerCursor> {
        None
    }
}
