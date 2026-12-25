//! The platform's events, one handler per kind.

use super::*;

/// The lines a wheel's notch scrolls, the editor's and the pages' alike.
pub(super) const WHEEL_LINES: f32 = 3.0;

impl EditorApp {
    pub(super) fn event_inner(&mut self, event: PlatformEvent) -> Control {
        // Off screen its window's drawing is another project's: only its work goes on.
        if self.frames.renderer.is_none() && !self.window_state.away {
            return Control::Close;
        }
        // The app moved its focus since the last event (a command, a tab opened by work
        // done): the pages give the keyboard back before anything else is routed.
        self.pages_follow_focus();
        count_cause(&event);
        match event {
            PlatformEvent::CloseRequested => return self.close_window(),
            PlatformEvent::RedrawRequested => return self.on_redraw_requested(),
            PlatformEvent::Resized(size) => self.on_resized(size),
            PlatformEvent::ScaleFactorChanged(_) => self.relayout(),
            // A frame skipped while the window was hidden is redone when it becomes visible again.
            PlatformEvent::Occluded(false) | PlatformEvent::Focused(true) => {
                self.on_shown(matches!(event, PlatformEvent::Focused(true)));
            }
            PlatformEvent::CursorMoved(p) => self.on_cursor_moved(p),
            PlatformEvent::CursorLeft => {
                self.web_views.pointer_left(self.pointer.cursor);
                self.pointer.over_page = false;
                if self.workbench.pointer_left() {
                    self.redraw();
                }
            }
            PlatformEvent::ModifiersChanged(m) => self.on_modifiers_changed(m),
            PlatformEvent::Pinch(delta) => {
                if self.workbench.zoom_by(1.0 + delta, self.pointer.cursor) {
                    self.redraw();
                }
            }
            PlatformEvent::Scroll(delta) => self.on_scroll(delta),
            PlatformEvent::MouseDown { button, position, modifiers } => {
                self.on_mouse_down(button, position, modifiers)
            }
            PlatformEvent::MouseUp { button, position } => self.on_mouse_up(button, position),
            PlatformEvent::Ime(ime) => self.on_ime(ime),
            PlatformEvent::Access(request) => self.on_access(request),
            PlatformEvent::SystemAppearanceChanged(appearance) => {
                self.on_appearance_changed(appearance)
            }
            PlatformEvent::Wake => self.on_wake(),
            // The menu bar about to show: its rows read again (a module's own state —
            // Revert Change after typing — may have changed without the window's), pushed
            // by `sync_menu_states` after the event.
            PlatformEvent::MenuOpening => self.window_state.menu_context = None,
            PlatformEvent::ScreenColor(color) => self.on_screen_color(color),
            // Files from the system: a page that takes them where it is, else the editor's.
            PlatformEvent::FilesHovered { paths, position } => {
                self.pointer.cursor = position;
                self.web_views.files_entered(&paths);
                self.files_moved(position);
            }
            PlatformEvent::FilesHoverCancelled => {
                self.web_views.files_ended(None);
                if self.workbench.end_file_drag() {
                    self.redraw();
                }
            }
            PlatformEvent::FilesDropped { paths, position } => {
                self.pointer.cursor = position;
                // Where they're let go (the pointer may have moved since the last move told).
                if self.web_views.files_dragged() {
                    self.files_moved(position);
                }
                if !self.web_views.files_ended(Some(position)) {
                    self.drop_files(&paths, position);
                }
            }
            PlatformEvent::Command(id) => return self.on_menu_command(id),
            PlatformEvent::Key(key) => return self.on_key(key),
            PlatformEvent::Occluded(true) => self.on_hidden(),
            PlatformEvent::Focused(false) => self.on_left(),
        }
        Control::Continue
    }

    /// Shown again (back from being hidden, or `focused` from another program: the
    /// repository may have changed meanwhile, the open files are compared off this thread,
    /// the page that had the keyboard has it again): its images given back while it was away
    /// drawn now, in this event (the empty window would show black till the next frame).
    pub(super) fn on_shown(&mut self, focused: bool) {
        // Back from another program: the repository may have changed meanwhile.
        if focused {
            self.workbench.refresh_vcs();
            self.workbench.project_brought_forward();
            // What changed meanwhile in the open files (the folders shown: the
            // project panel's own check), compared off this thread.
            self.workbench.check_open_files();
            // The page that had the keyboard has it again.
            self.web_views.window_back();
        }
        // Its images on screen given back while it was away (left, or hidden long):
        // its first frame is drawn now, in this event.
        let released = self.frames.renderers().any(|r| r.images_released());
        self.window_state.occluded = false;
        self.window_state.hidden = None;
        self.workbench.set_occluded(false);
        // Back in front: the theme's effects move again (stopped while idle, they
        // waited for input — the focus coming back counts as such).
        self.workbench.window_returned(Instant::now(), focused);
        for renderer in self.frames.renderers() {
            renderer.set_visible(true);
        }
        if let Some(resources) = &mut self.resources {
            resources.set_visible(true);
        }
        // Drawn now, in this event (as a resize step is), not at the next frame — the
        // empty window would show black till then.
        if released {
            // The window's own renderer (the floating layer's draws when it has
            // something), with the window; and a frame for sure — not taken for one
            // asked only to give its images back (that would leave the layer empty).
            if let Some(renderer) = &mut self.frames.renderer {
                renderer.show_with_window();
            }
            self.frames.dirty = true;
            self.render();
        } else if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    /// Hidden: the frame kept for partial redraws (a surface-sized texture) goes meanwhile,
    /// and the status bar's figures, not seen, aren't measured.
    pub(super) fn on_hidden(&mut self) {
        self.window_state.occluded = true;
        self.wait_while_hidden();
        self.workbench.set_occluded(true);
        // The frame kept for partial redraws (a surface-sized texture) goes meanwhile.
        for renderer in self.frames.renderers() {
            renderer.set_visible(false);
        }
        // The status bar's figures aren't seen: not measured meanwhile.
        if let Some(resources) = &mut self.resources {
            resources.set_visible(false);
        }
    }

    /// Left for another window or program: its project told (what it holds only for use may
    /// go after a while), its picture as it was (the open projects' list), then the frame kept
    /// for quick redraws given back (a window-sized texture, ~24 MB on a large Retina one): it
    /// rarely draws now; the next frame is drawn whole.
    pub(super) fn on_left(&mut self) {
        // Its buttons' releases go to the program that took the focus.
        self.web_views.window_left(self.pointer.cursor);
        // Its release won't come here: a window's button pressed is let go.
        self.button_released();
        self.workbench.cancel_window_button();
        self.workbench.cancel_rail();
        self.workbench.project_left();
        self.capture_window(false);
        for renderer in self.frames.renderers() {
            renderer.release_idle();
        }
        self.workbench.icons().release_drawings();
    }

    /// A press: a page the app draws under the mouse takes it (and holds the mouse, and has
    /// the keyboard); elsewhere the pages give the keyboard back and it's the window's.
    pub(super) fn on_mouse_down(
        &mut self,
        button: MouseButton,
        position: Point,
        modifiers: platform_api::Modifiers,
    ) {
        let open = (self.pages_open_at(position), self.workbench.overlay_open());
        let taken = self.web_views.pointer_down(button, position, open);
        if taken || button == MouseButton::Left {
            self.double_shift.cancel();
            self.alt_tap.cancel();
        }
        if taken {
            self.page_took_keyboard();
            return;
        }
        if button == MouseButton::Left {
            self.pointer.held = true;
        }
        match button {
            MouseButton::Left => {
                self.mouse_down(position, (modifiers.shift, modifiers.alt, modifiers.primary()))
            }
            MouseButton::Right => self.on_right_click(position),
            MouseButton::Middle => {}
        }
    }

    /// A button let go: the page a press holds gets it; else the window's left one ends a
    /// drag, and the pointer is asked again where the mouse is (a bar let go: the arrow
    /// back without waiting for the mouse to move).
    pub(super) fn on_mouse_up(&mut self, button: MouseButton, position: Point) {
        if button == MouseButton::Left {
            self.button_released();
        }
        if self.web_views.pointer_up(button, position) || button != MouseButton::Left {
            // Not the window's release: a window's button pressed doesn't act on it.
            if button == MouseButton::Left && self.workbench.cancel_window_button() {
                self.redraw();
            }
            return;
        }
        self.pointer.dragging = false;
        // The window's own button pressed acts now, let go over it.
        let pressed = self.workbench.release_window_button(position);
        let mut redraw = self.with_text(Workbench::mouse_up).unwrap_or(false);
        if let Some(result) = pressed {
            self.mouse_result(result);
            redraw = true;
        }
        // What the release decided (a link of a view clicked: its file or page opened).
        if let Some(request) = self.workbench.take_request() {
            self.mouse_result(request);
            redraw = true;
        }
        if !self.pointer.over_page {
            let (hovered, icon) = self.workbench.hover(position);
            redraw |= hovered;
            let icon = if self.workbench.has_link() { CursorIcon::Pointer } else { icon };
            self.set_cursor(icon);
        }
        if redraw {
            self.redraw();
        }
    }

    fn on_redraw_requested(&mut self) -> Control {
        // Sooner than the display shows frames (presenting doesn't wait for it): at its
        // refresh, with what came meanwhile.
        // real time: paced to the display's refresh, against the real start of the last frame.
        if let Some(window) = self.window.clone()
            && self.frames.renderer.as_ref().is_some_and(|r| r.paced_by_app())
            && let Some(at) = self.frames.pace.hold(Instant::now(), || window.refresh_interval())
        {
            window.request_redraw_at(at);
            return Control::Continue;
        }
        self.render();
        if self.startup.first_frame_logged && self.step_resize_test() {
            return Control::Exit;
        }
        Control::Continue
    }

    fn on_resized(&mut self, size: PhysicalSize) {
        if let Some(renderer) = &mut self.frames.renderer {
            renderer.resize(size);
        }
        // No `relayout()`: that also requests a RedrawRequested, so each resize step would
        // be painted twice (once here, synchronously, once after).
        if let Some(window) = self.window.clone() {
            self.workbench.resize(window.inner_size(), window.scale_factor() as f32);
        }
        self.frames.pending_input = None;
        // We paint synchronously, during the resize event: if we waited for the next
        // RedrawRequested, the system would meanwhile show the old frame stretched to the
        // new size (the text appears to jitter).
        self.render();
    }

    pub(super) fn on_cursor_moved(&mut self, p: Point) {
        self.pointer.cursor = p;
        // Files dragged over the window: only where they'd go follows the pointer.
        if self.web_views.files_dragged() {
            self.files_moved(p);
            return;
        }
        if self.workbench.file_drag_active() {
            if self.workbench.move_file_drag(p) {
                self.redraw();
            }
            return;
        }
        // Over a page the app draws (or one a press holds): its, with the pointer it asks;
        // what the app showed hovered (a tab, a button, a tooltip, a bar's window) let go as
        // it's entered.
        if !self.pointer.dragging {
            let open = self.pages_open_at(p);
            if let web_views::Pointer::Page(icon) = self.web_views.pointer_moved(p, open) {
                let redraw = !self.pointer.over_page && self.workbench.hover_cleared();
                self.pointer.over_page = true;
                self.set_cursor(icon);
                if redraw {
                    self.redraw();
                }
                return;
            }
            self.pointer.over_page = false;
        }
        if self.pointer.dragging {
            if self.with_text(|wb, text| wb.mouse_drag(text, p)).unwrap_or(false) {
                self.redraw();
            }
            if let Some(request) = self.workbench.take_request() {
                self.mouse_result(request);
            }
            return;
        }
        let (mut redraw, mut icon) = self.workbench.hover(p);
        // The diagnostics overlay's × (over everything else).
        redraw |= self.frames.overlay.hover(p);
        if self.frames.overlay.close_hovered() {
            icon = CursorIcon::Pointer;
        }
        redraw |= self.with_text(|wb, text| wb.update_link(text, p)).unwrap_or(false);
        redraw |= self.with_text(|wb, text| wb.update_error_tip(text, p)).unwrap_or(false);
        redraw |= self.with_text(|wb, text| wb.update_code_hover(text, p)).unwrap_or(false);
        if let Some(at) = self.workbench.hover_deadline()
            && let Some(window) = &self.window
        {
            window.request_redraw_at(at);
        }
        if self.workbench.has_link() {
            icon = CursorIcon::Pointer;
        }
        self.set_cursor(icon);
        if redraw && let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    pub(super) fn on_modifiers_changed(&mut self, m: platform_api::Modifiers) {
        self.web_views.set_modifiers(m);
        if self.double_shift.modifiers(m, Instant::now()) && self.workbench.open_project_search() {
            self.relayout();
        }
        // Alt alone: the menu drawer (where Alt is the menu's key).
        if self.alt_tap.modifiers(m) && !MAC && self.workbench.toggle_menu_drawer() {
            self.relayout();
        }
        let p = self.pointer.cursor;
        // ⌘ alone: links to declarations; ⌘⌥: the mouse wheel zooms.
        self.workbench.set_wheel_zoom(m.primary() && m.alt);
        let redraw = self
            .with_text(|wb, text| wb.set_link_mode(text, m.primary() && !m.alt, p))
            .unwrap_or(false);
        let icon =
            if self.workbench.has_link() { CursorIcon::Pointer } else { self.workbench.hover(p).1 };
        self.set_cursor(icon);
        if redraw {
            self.redraw();
        }
    }

    fn on_scroll(&mut self, delta: ScrollDelta) {
        self.alt_tap.cancel();
        // Over a page the app draws: its (physical pixels, a notch as far as the editor's).
        let line = self.workbench.line_height();
        let page_delta = super::page_input::page_wheel(delta, line);
        let p = self.pointer.cursor;
        if self.web_views.wheel(p, page_delta, self.pages_open_at(p)) {
            return;
        }
        let (dx, dy) = match delta {
            ScrollDelta::Lines { x, y } => (-x * WHEEL_LINES * line, -y * WHEEL_LINES * line),
            ScrollDelta::Pixels { x, y } => (-x, -y),
        };
        if self.workbench.scroll(self.pointer.cursor, dx, dy) {
            // A panel's row dragged over the text: where it would go follows the text.
            self.with_text(Workbench::refresh_side_drop);
            self.redraw();
        }
    }

    /// The context menu of what was right-clicked, the first that has one.
    fn on_right_click(&mut self, position: Point) {
        // On a notification: nothing (no menu of what's under it).
        if self.workbench.over_toast(position) {
            return;
        }
        // A module's window over everything: its own menu, nothing of what's under it.
        if self.workbench.has_modal_view() {
            if let Some(entries) = self.workbench.viewer_menu_at(position) {
                self.show_entries(entries, Vec::new(), position);
            }
            return;
        }
        if !self.projects_list_menu(position)
            && !self.tool_strip_menu(position)
            && !self.tool_tab_context_menu(position)
            && !self.tool_view_context_menu(position)
            && !self.tree_context_menu(position)
            && !self.side_panel_menu(position)
            && !self.viewer_context_menu(position)
            && !self.editor_context_menu(position)
        {
            self.tab_context_menu(position);
        }
    }

    fn on_ime(&mut self, ime: ImeEvent) {
        match ime {
            // Composed in the page with the keyboard.
            ImeEvent::Preedit { text, cursor }
                if self.web_views.compose(&text, cursor, !self.workbench.overlay_open()) => {}
            ImeEvent::Preedit { text, .. } => {
                if self.workbench.set_preedit(Some(text)) {
                    self.redraw();
                }
            }
            // Control characters (an Enter, a Tab) come as keys: a commit carrying one (some
            // input methods send `\r` after the key) would land wherever the key's action
            // left the keyboard — e.g. in the editor, after Enter closed a modal.
            ImeEvent::Commit(typed) if typed.chars().any(char::is_control) => {
                self.workbench.set_preedit(None);
            }
            // The page the app draws with the keyboard: its.
            ImeEvent::Commit(typed)
                if self.web_views.text(&typed, !self.workbench.overlay_open()) =>
            {
                self.workbench.set_preedit(None);
            }
            ImeEvent::Commit(typed) => {
                self.workbench.set_preedit(None);
                if self.with_text(|wb, text| wb.type_text(text, &typed)).unwrap_or(false) {
                    self.redraw();
                }
            }
        }
    }

    fn on_appearance_changed(&mut self, appearance: SystemAppearance) {
        let follows =
            self.shared.themes.borrow_mut().follow_appearance(theme_appearance(appearance));
        if follows {
            self.theme_changed();
            self.relayout();
        }
    }

    /// Hidden: after [`super::HIDDEN_AFTER`] still hidden, the image on screen goes too
    /// (`EDITOR_KEEP_HIDDEN_SURFACE`: never). The wait wakes this window (a hidden one gets
    /// no frames to look at the time in).
    fn wait_while_hidden(&mut self) {
        if std::env::var_os("EDITOR_KEEP_HIDDEN_SURFACE").is_some() {
            return;
        }
        let Some(window) = &self.window else { return };
        let wake = window.waker();
        let wait = kernel::work::Later::run("hidden-window", super::HIDDEN_AFTER, move || wake());
        self.window_state.hidden = wait.map(|wait| (Instant::now(), wait));
    }

    /// Hidden long enough (woken by [`Self::wait_while_hidden`]'s wait): the image on screen
    /// given back.
    fn release_if_hidden(&mut self) {
        let due = self.window_state.occluded
            && self
                .window_state
                .hidden
                .as_ref()
                .is_some_and(|(since, _)| since.elapsed() >= super::HIDDEN_AFTER);
        if !due {
            return;
        }
        self.window_state.hidden = None;
        for renderer in self.frames.renderers() {
            renderer.release_hidden();
        }
        tracing::debug!("hidden a while: the window's images on screen given back");
    }

    /// What the pages need while the window draws no frames (covered): a view falling asleep
    /// given its page's picture (its copy made now), a page no longer wanted let go — nothing
    /// made (no page is seen), nothing drawn. Twice: what the views do with what they were
    /// told (asleep: their pages let go) followed at once.
    fn follow_pages_unseen(&mut self) {
        for _ in 0..2 {
            for renderer in self.frames.renderers() {
                renderer.make_pending_copies();
            }
            let pages = self.workbench.web_pages();
            if !self.web_views.sleep_work(&pages) {
                return;
            }
            let covered = self.workbench.overlay_open();
            let none = |_: (&ui_workbench::WebSource, ui_workbench::WebEngine), _, _| {
                None::<super::web_views::MadePage>
            };
            self.web_views.sync(pages, (covered, Instant::now()), none);
            let told = self.web_views.take_events();
            if told.is_empty() {
                return;
            }
            for (page, event) in told {
                self.workbench.web_event(page, event);
            }
            self.workbench.poll_viewers();
            self.with_text(|wb, text| wb.run_panel_actions(text));
        }
    }

    /// Background work woke the loop: collects what it finished.
    pub(super) fn on_wake(&mut self) {
        use crate::watchdog::step;
        self.release_if_hidden();
        let mut changed = step("syntax", || self.workbench.poll_syntax());
        changed |= step("index", || self.workbench.poll_index());
        changed |= step("symbols", || self.workbench.poll_symbols());
        changed |= step("indexer", || self.workbench.poll_indexer());
        changed |= step("fs", || self.workbench.poll_fs());
        changed |= step("format_reads", || self.workbench.poll_format_reads());
        changed |= step("viewers", || self.workbench.poll_viewers());
        // Covered, the window draws no frames: its pages followed all the same (after the
        // views took their orders).
        if self.window_state.occluded {
            self.follow_pages_unseen();
        }
        // The pages drawn by the app's engine: what they told (a whole frame hands it to
        // their views), or only a frame come (drawn again where it is, the rest kept).
        let pages = self.web_views.poll();
        changed |= step("line-marks", || self.workbench.poll_decorations());
        changed |= step("jobs", || self.workbench.poll_jobs());
        changed |= step("saves", || self.workbench.poll_saves());
        changed |= step("entry_changes", || self.workbench.poll_entry_changes());
        changed |= step("diagnostics", || self.workbench.poll_diagnostics());
        // A list a module's assist made, its data come since (the columns it asked for).
        changed |= step("assists", || self.workbench.poll_assists());
        // What the language servers answered (a list, a card, a jump: used at the next frame).
        changed |= step("servers", || self.workbench.poll_servers());
        // The active document checked by the project's frameworks (in the background).
        step("frameworks", || self.workbench.poll_frameworks());
        // A large document's selected word searched whole on a worker: its occurrences.
        changed |= step("occurrences", || self.workbench.poll_occurrences());
        // A large document's find searched whole on a worker: its matches.
        changed |= step("find", || self.with_text(|wb, text| wb.poll_find(text))).unwrap_or(false);
        step("panel-actions", || self.with_text(|wb, text| wb.run_panel_actions(text)));
        // What the active tab's bar asks on its own after its poll (a note made, opened).
        self.with_text(|wb, text| wb.take_toolbar_action(text));
        // Background work finished with a request (a project to open).
        if let Some(request) = self.workbench.take_request() {
            step("request", || self.mouse_result(request));
        }
        if let Some(sample) = self.resources.as_ref().and_then(ResourceMonitor::latest) {
            // The window's own memory counts its floating layer's too.
            let floating = self.frames.floating.as_ref().and_then(|f| f.renderer.gpu_memory());
            let gpu = match (self.frames.renderer.as_ref().and_then(|r| r.gpu_memory()), floating) {
                (Some(mut gpu), floating) => {
                    gpu.window += floating.map_or(0, |f| f.window);
                    Some(gpu)
                }
                (None, floating) => floating,
            };
            changed |= self.workbench.set_resources(sample, gpu);
        }
        // A page asked something of the app: its menu (the app's, its rows the page's
        // editing), its caret (read at the next frame).
        if pages.asked
            && let Some(ask) = self.web_views.take_menu()
        {
            self.page_menu(ask);
        }
        // Another pointer under the mouse (the mouse may not move): the window's changed at
        // once, no frame for it.
        if self.pointer.over_page
            && let Some(icon) = self.web_views.hovered_cursor()
        {
            self.set_cursor(icon);
        }
        if pages.told {
            self.frames.dirty = true;
        } else if (pages.framed || pages.asked) && !changed {
            self.frames.only_pages = true;
        }
        changed |= pages.any();
        if changed && let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    /// The window's pointer, `icon` (told only when it changes).
    fn set_cursor(&mut self, icon: CursorIcon) {
        if icon == self.pointer.cursor_icon {
            return;
        }
        self.pointer.cursor_icon = icon;
        if let Some(window) = &self.window {
            window.set_cursor_icon(icon);
        }
    }

    fn on_screen_color(&mut self, color: Option<kernel::Rgba>) {
        tracing::debug!(?color, "eyedropper result");
        self.window_state.sampling = false;
        self.redraw();
        if self.workbench.screen_color(color) {
            self.relayout();
        }
    }

    /// A menu's command: a tool tab's, a row a module listed (a comparison), one on a tab
    /// (`id@doc`) or a plain one.
    fn on_menu_command(&mut self, id: String) -> Control {
        // The Edit menu's (and its keys') on the page with the keyboard: its own.
        if let Some(action) = super::page_input::page_edit(&id)
            && self.web_views.edit(action, !self.workbench.overlay_open())
        {
            return Control::Continue;
        }
        // A row of a part's own menu (the bottom window's view's: Git's history; a view's: a
        // grid's; a bar's: a console's; a side panel's: the "Database" window's): back to it,
        // its request answered.
        let parts: [(&str, MenuRun); 5] = [
            (crate::workbench::TOOL_VIEW_MENU, crate::workbench::Workbench::run_tool_view_menu),
            (crate::workbench::VIEW_MENU, crate::workbench::Workbench::run_view_menu),
            (crate::workbench::BAR_MENU, crate::workbench::Workbench::run_bar_menu),
            (crate::workbench::PANEL_MENU, crate::workbench::Workbench::run_panel_menu),
            (crate::workbench::RAIL_MENU, crate::workbench::Workbench::run_rail_menu),
        ];
        for (prefix, run) in parts {
            if let Some(command) = id.strip_prefix(prefix) {
                let command = command.to_owned();
                self.with_text(|wb, text| run(wb, text, &command));
                if let Some(request) = self.workbench.take_request() {
                    self.mouse_result(request);
                }
                self.relayout();
                return Control::Continue;
            }
        }
        if let Some(control) = self.prefixed_row(&id) {
            return control;
        }
        if let Some(opened) = self.workbench.run_listed(&id) {
            if opened {
                self.relayout();
            }
            return Control::Continue;
        }
        if id.contains('@') {
            match cmd::parse_with_arg(&id) {
                Some((command, doc)) => {
                    let Some(tab) = self.workbench.tab_index_raw(doc) else {
                        return Control::Continue;
                    };
                    if self.tab_command(command, tab) {
                        self.relayout();
                    } else {
                        self.redraw();
                    }
                }
                None => tracing::warn!(%id, "unknown menu command"),
            }
            return Control::Continue;
        }
        match cmd::by_id(&id) {
            Some(id) => self.command(id),
            None => {
                tracing::warn!(%id, "unknown menu command");
                Control::Continue
            }
        }
    }

    /// A menu row named by its prefix: a tab's view's row, a window's options, the status
    /// bar's `…`, a recent project or file, a tool window without a toggle (shown / hidden),
    /// a tool tab's. `None`: not one of these.
    fn prefixed_row(&mut self, id: &str) -> Option<Control> {
        // A row a tab's view added to its tab's menu: back to that view.
        if let Some(row) = id.strip_prefix(crate::workbench::TAB_VIEW_MENU) {
            let row = row.to_owned();
            self.with_text(|wb, text| wb.run_tab_view_menu(text, &row));
            self.redraw();
            return Some(Control::Continue);
        }
        // The app's own rows of a window's options ("⋮"): close its tabs, its size, hide.
        if let Some(row) = id.strip_prefix(crate::workbench::WINDOW_MENU) {
            if self.workbench.window_menu(row) {
                self.relayout();
            }
            return Some(Control::Continue);
        }
        // A row of the status bar's `…` for an item with a window: its window, over the `…`
        // (the resources' Task Manager, when there is one).
        if let Some(action) = id.strip_prefix(crate::workbench::STATUS_MENU) {
            if let Some(command) = self.workbench.status_more_chosen(action) {
                return Some(self.on_menu_command(command.to_owned()));
            }
            self.redraw();
            return Some(Control::Continue);
        }
        if let Some(action) = id.strip_prefix(crate::workbench::RECENT_MENU) {
            if action == "delete" {
                self.ask_delete_project();
            } else if self.workbench.recent_menu(action) {
                self.relayout();
            }
            return Some(Control::Continue);
        }
        if let Some(path) = id.strip_prefix(projects::OPEN_RECENT) {
            self.open_recent(Path::new(path));
            return Some(Control::Continue);
        }
        // File › Open Recent: a file of this window's project.
        if let Some(path) = id.strip_prefix(cmd::OPEN_RECENT_FILE) {
            let path = Path::new(path);
            let opened = self.workbench.show_file(path);
            if self.succeeded(opened, Doing::Opening(path)) {
                self.relayout();
            }
            return Some(Control::Continue);
        }
        // A row of View › Tool Windows for a window without a toggle (Git): shown / hidden.
        if let Some(tool) = id.strip_prefix(cmd::TOOL_WINDOW_PREFIX) {
            let context = self.workbench.menu_context();
            if self.workbench.row_state(&context, id) != crate::workbench::RowState::Enabled {
                return Some(Control::Continue);
            }
            let toggled = self.workbench.toggle_tool(tool);
            if let Some(request) = self.workbench.take_request() {
                self.mouse_result(request);
            }
            if toggled {
                self.relayout();
            }
            return Some(Control::Continue);
        }
        if id.starts_with(cmd::TOOL_TAB_PREFIX) {
            if let Some((action, i)) = cmd::parse_tool_tab(id)
                && self.workbench.tool_tab_action(action, i)
            {
                self.relayout();
            }
            return Some(Control::Continue);
        }
        None
    }

    fn on_key(&mut self, key: KeyEvent) -> Control {
        // A modifier alone (or a key nobody names) never breaks a double Shift; anything
        // else does.
        if key.pressed && !key.is_modifier() && key.key != platform_api::Key::Unidentified {
            self.double_shift.cancel();
            self.alt_tap.cancel();
        }
        // The page the app draws with the keyboard: its keys, but for the app's own
        // shortcuts (its editing ones go to the page as such).
        if self.key_to_page(&key) {
            return Control::Continue;
        }
        self.key(&key)
    }
}

/// A profile recording counts what the user did and what the window went through (a wake
/// isn't counted: the poll it leads to names who had something new).
fn count_cause(event: &PlatformEvent) {
    if kernel::probe::recording() {
        use kernel::probe::{Cause, trigger};
        match event {
            PlatformEvent::RedrawRequested | PlatformEvent::Wake => {}
            PlatformEvent::Resized(_)
            | PlatformEvent::ScaleFactorChanged(_)
            | PlatformEvent::Occluded(_)
            | PlatformEvent::Focused(_)
            | PlatformEvent::CloseRequested
            | PlatformEvent::SystemAppearanceChanged(..)
            | PlatformEvent::MenuOpening
            | PlatformEvent::ScreenColor(..) => trigger("window", Cause::Window),
            _ => trigger("input", Cause::Input),
        }
    }
}

/// A part's own menu's row run: the workbench, the text system, the row's command.
type MenuRun = fn(&mut crate::workbench::Workbench, &mut text_layout::TextSystem, &str) -> bool;
