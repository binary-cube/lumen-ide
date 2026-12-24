//! A frame drawn: the scene laid out and handed to the renderer, what asked for it counted
//! while a profile records, the frame skipped when nothing changed, the window's
//! decorations told how it is, and the resize diagnostic.

use super::floating::FLOATING_SHADOW;
use super::*;
use whole::{WholeFrame, paint_whole};

/// The views' soonest time, counted per view (`probe_frame_askers`), not as one more.
const VIEWS: &str = "views";

/// A frame begun: when, the window's size and scale, and whether only the theme's
/// decorations or only the pages' frames are new (the scene kept).
struct Begun {
    frame_start: Instant,
    viewport: kernel::Size,
    scale: f32,
    only_decorations: bool,
    only_pages: bool,
}

impl EditorApp {
    /// The accessibility tree's frame begun (none while no screen reader asks, nor for a
    /// frame that only moves the decorations); the pages' own trees made only while one
    /// runs, the last let go with it (once: nothing held after).
    fn begin_access(&mut self, only_decorations: bool) -> Option<(u64, ui_kit::access::Recording)> {
        let access =
            access::begin(self.window.as_deref(), &mut self.frames.access, only_decorations);
        // The pages' own trees made only while a screen reader runs.
        let reading = self.window.as_deref().and_then(|w| w.access_asked()).is_some();
        self.web_views.set_access(reading);
        if access.is_some() {
            self.workbench.set_page_access(self.web_views.access_trees());
        } else if !reading {
            // The last trees let go with the screen reader (once: nothing held after).
            self.workbench.clear_page_access();
        }
        access
    }

    /// A window left standing gives its kept frame back (and the floating layer its own:
    /// the sooner of the two, `kept` the window's): one redraw at that moment.
    fn ask_kept_release(
        &mut self,
        window: &Arc<dyn Window>,
        (kept, frame_start): (Option<Instant>, Instant),
    ) {
        let floating_at =
            self.frames.floating.as_ref().and_then(|f| f.renderer.kept_frame_release_at());
        let release_at = match (kept, floating_at) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        if let Some(at) = release_at
            && self.frames.kept_frame_check.is_none_or(|check| check <= frame_start)
        {
            self.frames.kept_frame_check = Some(at);
            window.request_redraw_at(at);
        }
    }

    pub(super) fn render(&mut self) {
        let Some(window) = self.window.clone() else { return };
        let Some(Begun { frame_start, viewport, scale, only_decorations, only_pages }) =
            self.begin_frame(&window)
        else {
            return;
        };
        self.ensure_text();
        self.workbench.paint_phases.mark("text_system");
        // A page on screen: what floats is drawn on the layer over it.
        if !only_decorations && !only_pages {
            self.sync_floating(&window);
        }
        let shared = Rc::clone(&self.shared);
        let mut fonts = shared.fonts.borrow_mut();
        let (Fonts::Ready(text), true) = (&mut *fonts, self.frames.renderer.is_some()) else {
            return;
        };
        let only_decorations =
            only_decorations && self.workbench.repaint_decorations(&mut self.frames.scene);
        // The scene kept (its decorations drawn again, or only the pages' frames new).
        let only_decorations = only_decorations || only_pages;
        let access = self.begin_access(only_decorations);
        // The earliest moment the next whole frame is needed, whatever happens meanwhile.
        let looks_ahead = frame_start + Duration::from_secs(1);
        let mut full_due = looks_ahead;
        if !only_decorations {
            paint_whole(WholeFrame {
                frames: &mut self.frames,
                workbench: &mut self.workbench,
                web_views: &mut self.web_views,
                startup: &mut self.startup,
                window: &window,
                text,
                at: (frame_start, viewport, scale),
                full_due: &mut full_due,
            });
        } else {
            self.frames.decoration_frames += 1;
        }

        self.workbench.paint_phases.end();
        // A change held back (told at most ten times a second): a frame when it's due.
        let access_due = access::end(
            (access, &mut self.frames.access),
            (self.window.as_deref(), &self.window_state.title),
            |p| self.workbench.access_tip(p),
        );
        if let Some(at) = access_due {
            window.request_redraw_at(at);
        }
        let Some(renderer) = &mut self.frames.renderer else { return };
        let mut glyphs = WithIcons { text: &mut **text, icons: self.workbench.icons() };
        let painted = frame_start.elapsed();
        // A profile recording's step: the scene handed to the GPU and shown.
        let rendering = kernel::probe::time("app", "render");
        let result = renderer.render(&self.frames.scene, &mut glyphs);
        // What floats, on its layer over the pages (shown once it has a frame).
        if !only_decorations && let Some(floating) = &mut self.frames.floating {
            render_floating(floating, &mut glyphs, &window);
        }
        drop(rendering);
        log_slow_frame(&self.workbench, (frame_start, painted));
        let kept = renderer.kept_frame_release_at();
        self.ask_kept_release(&window, (kept, frame_start));
        match self.frame_ended(&window, (result, frame_start)) {
            Some(true) => full_due = frame_start,
            Some(false) => {}
            None => {
                drop(fonts);
                self.recover_renderer(&window);
                return;
            }
        }
        drop(fonts);
        self.after_frame(&window, (frame_start, only_decorations), (looks_ahead, full_due));
    }

    /// What comes before a frame: the focus the pages follow, an autosave due, a capture
    /// asked, the views polled for a due moment, the pages' events, the idle actions, the
    /// window's decorations. `None`: no frame now (the window hidden, the kept frame released).
    fn begin_frame(&mut self, window: &Arc<dyn Window>) -> Option<Begun> {
        // The app moved its focus since (a command, a tab opened): the pages give the
        // keyboard back.
        self.pages_follow_focus();
        // Typing paused long enough: the changed files are saved.
        self.workbench.autosave(false);
        // The view that took the whole screen closed, however it did.
        if self.window_state.full_screen_for_view && !self.workbench.modal_open() {
            self.window_state.full_screen_for_view = false;
            window.toggle_fullscreen();
        }
        if self.window_state.occluded {
            return None;
        }
        // A module asked for this window's picture: taken from the frame on screen, before
        // this one (a view just opened over it) is drawn.
        if self.workbench.take_capture_wanted() {
            self.capture_window(true);
        }
        let frame_start = Instant::now();
        // A profile recording's outermost step: what each view drew nests under it.
        let _frame = kernel::probe::time("app", "frame");
        self.count_due_askers(frame_start);
        // A part's own frame for later came (a save due a moment after typing, a row rested
        // on): the views are polled for what it brings now, not only at the next wake — or
        // the frames it asked for would follow one another until something else woke the loop.
        if self.workbench.poll_due().is_some_and(|due| due <= frame_start) {
            self.workbench.poll_viewers();
            self.with_text(|wb, text| wb.run_panel_actions(text));
        }
        // What the app pages told their views, before those paint.
        let told = self.web_views.take_events();
        if !told.is_empty() {
            for (page, event) in told {
                self.workbench.web_event(page, event);
            }
            // What they asked for (a tab closed, a link, a Save dialog), now: not at the next
            // unrelated wake.
            self.with_text(|wb, text| wb.run_panel_actions(text));
            self.frames.dirty = true;
        }
        self.workbench.paint_phases.begin();
        // A while without input: what modules start then (Relax mode), drawn in this frame.
        let frontmost = self.window_state.focus_turn == self.shared.focus_turn.get();
        // One due: asked of the system first, the user may be busy in another program.
        if self.workbench.idle_deadline().is_some_and(|due| due <= frame_start)
            && let Some(at) = window.system_idle().and_then(|idle| frame_start.checked_sub(idle))
        {
            self.workbench.active_elsewhere(at);
        }
        if self.workbench.run_idle_actions(frame_start, frontmost) {
            self.frames.dirty = true;
        }
        let viewport = window.inner_size().to_size();
        let scale = window.scale_factor() as f32;
        self.sync_decorations_window(window, frame_start);
        if self.release_without_frame(frame_start) {
            // A renderer not due yet (the floating layer's, the window's): looked at again then.
            if let Some(at) = self.frames.kept_frame_check {
                window.request_redraw_at(at);
            }
            return None;
        }
        // Nothing happened since the last whole frame and nothing else is due: only the
        // theme's decorations are drawn again, over the scene kept.
        let quiet = !self.frames.dirty
            && self.frames.full_due.is_some_and(|due| frame_start < due)
            && self.startup.splash.is_gone()
            && self.startup.first_frame_logged;
        let only_decorations = quiet && self.workbench.decorations_drawn();
        // Only a page the app draws has a new frame: the scene kept is drawn again (the
        // renderer redraws only where its image changed), nothing of the window repainted.
        let only_pages =
            std::mem::take(&mut self.frames.only_pages) && quiet && !self.workbench.animating();
        Some(Begun { frame_start, viewport, scale, only_decorations, only_pages })
    }

    /// What the GPU said of the frame: shown (whether the next whole one is due at once; a
    /// resize's test records it), an error logged, or the device lost (`None`: the renderer is
    /// to be made again).
    fn frame_ended(
        &mut self,
        window: &Arc<dyn Window>,
        (result, frame_start): (Result<render_api::FrameStats, RenderError>, Instant),
    ) -> Option<bool> {
        if let (Some(test), Ok(stats)) = (&mut self.frames.resize_test, &result) {
            test.record(frame_start.elapsed(), stats.skipped);
        }
        match result {
            Ok(stats) => Some(self.frame_shown(window, (stats, frame_start))),
            Err(RenderError::DeviceLost) => {
                tracing::error!("the GPU device was lost; recreating the renderer");
                None
            }
            Err(e) => {
                tracing::error!(error = %e, "render error");
                Some(false)
            }
        }
    }

    /// A frame shown (or skipped by the renderer): what moves unseen told, the overlay's and
    /// the profile's figures, the input's latency, the first frame and the editor ready
    /// logged. `true`: another frame is needed at once (the renderer asked to retry).
    fn frame_shown(
        &mut self,
        window: &Arc<dyn Window>,
        (stats, frame_start): (render_api::FrameStats, Instant),
    ) -> bool {
        self.frames.last_skipped = stats.skipped;
        // A part saying it moves while nothing changes: told (once) by its name.
        let moving = stats.skipped && self.workbench.animating();
        let workbench = &self.workbench;
        if let Some(parts) =
            self.frames
                .unseen_motion
                .frame(frame_start, (moving, stats.skipped), || workbench.moving_parts())
        {
            tracing::warn!(?parts, "parts say they move while nothing on screen changes");
        }
        self.frames.overlay.record(frame_start.elapsed(), stats);
        if !stats.skipped {
            self.frames.pace.shown(frame_start);
            kernel::probe::frame(frame_start.elapsed());
            record_frame(&stats, self.frames.scene.layers().len());
        }
        if stats.retry {
            window.request_redraw();
        } else if !stats.skipped
            && let Some(input) = self.frames.pending_input.take()
        {
            self.frames.overlay.record_latency(input.elapsed());
            // A profile's "key to frame": from the input to the frame showing it.
            kernel::probe::took("app", "input-to-frame", input.elapsed());
        }
        if !self.startup.ready_logged && !stats.skipped && self.workbench.first_paint_ready() {
            self.startup.ready_logged = true;
            crate::startup::mark("editor ready");
        }
        if !self.startup.first_frame_logged && !stats.skipped {
            self.startup.first_frame_logged = true;
            tracing::info!(elapsed = ?self.shared.started.elapsed(), "first frame shown");
            // Diagnostics: `EDITOR_DEBUG_EYEDROPPER=1` starts the screen eyedropper.
            if std::env::var_os("EDITOR_DEBUG_EYEDROPPER").is_some() {
                let started = window.sample_screen_color();
                self.window_state.sampling = started;
                tracing::debug!(started, "eyedropper (diagnostic)");
            }
        }
        stats.retry
    }

    /// After a frame: the decorations' figures now and then, the caret's place for the
    /// input methods, and every redraw asked for (the views' wishes, the pages' clock, the
    /// decorations) with the next whole frame's moment.
    fn after_frame(
        &mut self,
        window: &Arc<dyn Window>,
        (frame_start, only_decorations): (Instant, bool),
        (looks_ahead, mut full_due): (Instant, Instant),
    ) {
        let shared = Rc::clone(&self.shared);
        let mut fonts = shared.fonts.borrow_mut();
        let Fonts::Ready(text) = &mut *fonts else { return };
        // Now and then, how the decorations' frames went (`RUST_LOG=debug`).
        if only_decorations && self.frames.decoration_frames.is_multiple_of(75) {
            tracing::debug!(
                whole = self.frames.whole_frames,
                decorations_only = self.frames.decoration_frames,
                took = ?frame_start.elapsed(),
                "frames"
            );
        }
        // The caret's place for the system's input methods: told when it moves, not each
        // frame (a frame per hover would bring back their popups, macOS's "US").
        // A page with the keyboard composing text: its; else the editor's caret.
        let area = self
            .web_views
            .caret(!self.workbench.overlay_open())
            .or_else(|| self.workbench.caret_rect(text));
        if let Some(area) = area
            && self.window_state.ime_area != Some(area)
        {
            window.set_ime_cursor_area(area);
        }
        self.window_state.ime_area = area;
        // Each frame asked for named: while a profile records, whose time each is is kept, and counted
        // once by the frame that comes for it (`count_due_askers`).
        let recording = kernel::probe::recording();
        let mut asked: Vec<(&'static str, Instant)> = Vec::new();
        if recording {
            self.workbench.probe_frame_askers(&mut asked);
        }
        let mut due = |owner: &'static str, at: Instant| {
            if recording && owner != VIEWS {
                asked.push((owner, at));
            }
            window.request_redraw_at(at);
            full_due = full_due.min(at);
        };
        // What was wished while drawing, for later (a scrollbar fading, a hover card after
        // the mouse rests, an autosave, a hidden page let go): one redraw then, by its name
        // (one already due by now: at once). One wished for now (stamped while painting) is a
        // movement: `animating` paces it above.
        for (by, at) in self.workbench.later_wishes() {
            due(by, at);
        }
        // The pages' own clock, read at every frame (a page's frame comes without the
        // window's paint, and may change it): a hidden page let go when its time's up (its
        // engine holds hundreds of MB), a picture waited for.
        if let Some(at) = self.web_views.deadline() {
            due("web-views", at);
        }
        if recording {
            self.frames.asked = asked;
        }
        if only_decorations {
            // The deadlines the last whole frame set still hold.
            full_due = full_due.min(self.frames.full_due.unwrap_or(full_due));
        } else {
            self.frames.dirty = false;
        }
        self.frames.full_due = Some(full_due);
        self.frames.other_due = (full_due < looks_ahead).then_some(full_due);
        // The theme's decorations moving: their next frame (a low rate; none while the
        // window is hidden, unfocused or idle).
        if let Some(at) = self.workbench.decorations_deadline(Instant::now()) {
            window.request_redraw_at(at);
        }
    }

    /// While a profile records: the times handed for a frame that came (one a little late
    /// still counts), each owner once — who made this frame come.
    fn count_due_askers(&mut self, now: Instant) {
        if self.frames.asked.is_empty() {
            return;
        }
        let late = now + Duration::from_millis(2);
        let mut counted: Vec<&'static str> = Vec::new();
        for (owner, at) in self.frames.asked.drain(..) {
            if at <= late && !counted.contains(&owner) {
                counted.push(owner);
                kernel::probe::trigger(owner, kernel::probe::Cause::Deadline);
            }
        }
    }

    /// The frame asked for only so that the kept frame and the surface's spare image go back
    /// (nothing happened since, nothing else is due, nothing moves): they go without drawing
    /// one, and what's on screen stays. Drawing it would show a frame anew, which starts the
    /// wait for the spare image again — a whole frame every two seconds in a window standing
    /// still, for ever, and two images of it held. `true`: released, no frame.
    pub(super) fn release_without_frame(&mut self, now: Instant) -> bool {
        let only_release = !self.frames.dirty
            && self.frames.kept_frame_check.is_some_and(|at| at <= now)
            && self.frames.other_due.is_none_or(|at| now < at)
            && self.startup.splash.is_gone()
            && self.startup.first_frame_logged
            && !self.workbench.animating()
            && !self.workbench.loading()
            && self.workbench.decorations_deadline(now).is_none();
        let Some(renderer) = self.frames.renderer.as_mut().filter(|_| only_release) else {
            return false;
        };
        if renderer.capture_waits_for_frame() {
            return false;
        }
        // Each renderer at its own time (the floating layer's may come first): one not due
        // yet is looked at again then.
        let due = |r: &dyn Renderer| r.kept_frame_release_at().is_none_or(|at| at <= now);
        if due(renderer.as_ref()) {
            renderer.release_idle();
        }
        let mut later = renderer.kept_frame_release_at().filter(|at| *at > now);
        if let Some(floating) = &mut self.frames.floating {
            if due(floating.renderer.as_ref()) {
                floating.renderer.release_idle();
            }
            let its = floating.renderer.kept_frame_release_at().filter(|at| *at > now);
            later = match (later, its) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (a, b) => a.or(b),
            };
        }
        self.frames.kept_frame_check = later;
        true
    }

    /// The GPU device was lost (a driver reset, a resize that broke the shared texture): the
    /// renderer and the pages' importers are dead. Drop them, make a new one, let the pages
    /// sync again with fresh importers.
    fn recover_renderer(&mut self, window: &Arc<dyn Window>) {
        self.frames.renderer = None;
        self.frames.floating = None;
        self.frames.floating_failed = false;
        self.web_views.let_go_all_pages();
        let size = window.inner_size();
        let target: Arc<dyn RenderTarget> = Arc::new(window.handles());
        let factories: [&dyn RendererFactory; 1] = [&WgpuRendererFactory];
        for factory in factories {
            match factory.create(Arc::clone(&target), size, &self.shared.render_options) {
                Ok(renderer) => {
                    let description = renderer.description();
                    tracing::info!(renderer = %description, "renderer recovered");
                    self.workbench.set_renderer(description.clone());
                    self.frames.overlay = DebugOverlay::new(description);
                    self.workbench.set_backdrop_blur(renderer.backdrop_blur());
                    self.frames.renderer = Some(renderer);
                    break;
                }
                Err(e) => {
                    tracing::error!(driver = factory.name(), error = %e, "recovery failed");
                }
            }
        }
        window.request_redraw();
    }

    /// Tells the decorations how the window is: focused, shown, and whether the system asks
    /// for less motion or saves power (asked of the system every few seconds at most).
    fn sync_decorations_window(&mut self, window: &Arc<dyn Window>, now: Instant) {
        const ASK_EVERY: Duration = Duration::from_secs(5);
        let still = match self.window_state.system_still {
            Some((still, asked)) if now.saturating_duration_since(asked) < ASK_EVERY => still,
            _ => {
                let reduce = window.reduce_motion();
                // The views animating on their own read it too (Relax mode).
                ui_workbench::decorations::set_reduce_motion(reduce);
                // The interface's motion: as the user chose, or as the system asks.
                kernel::anim::set_still(crate::motion_settings::still(reduce));
                let still = reduce || window.power_saving();
                self.window_state.system_still = Some((still, now));
                still
            }
        };
        let (focused, visible) = (self.window_state.focused, !self.window_state.occluded);
        self.workbench.set_decorations_window(focused, visible, still);
    }

    /// The next step of the resize diagnostic. `true` when the test is finished.
    pub(super) fn step_resize_test(&mut self) -> bool {
        let (Some(test), Some(window)) = (&mut self.frames.resize_test, &self.window) else {
            return false;
        };
        if test.steps == 0 {
            test.report();
            self.frames.resize_test = None;
            return true;
        }
        test.steps -= 1;
        let base = PhysicalSize::new(1600, 1000);
        let grow = (test.steps % 10) * 60;
        window.request_inner_size(PhysicalSize::new(base.width + grow, base.height + grow / 2));
        false
    }
}

/// The results of the `EDITOR_DEBUG_RESIZE` diagnostic.
#[derive(Debug)]
pub(super) struct ResizeTest {
    pub(super) steps: u32,
    pub(super) frames: Vec<Duration>,
    pub(super) skipped: u32,
}

impl ResizeTest {
    fn record(&mut self, duration: Duration, skipped: bool) {
        self.frames.push(duration);
        self.skipped += u32::from(skipped);
    }

    fn report(&self) {
        let mut sorted = self.frames.clone();
        sorted.sort();
        let pick = |q: f32| {
            sorted
                .get(((sorted.len() as f32 * q) as usize).min(sorted.len().saturating_sub(1)))
                .copied()
                .unwrap_or_default()
        };
        tracing::debug!(
            frames = sorted.len(),
            skipped = self.skipped,
            p50 = ?pick(0.5),
            p95 = ?pick(0.95),
            max = ?sorted.last().copied().unwrap_or_default(),
            "diagnostic resize"
        );
    }
}

/// What a drawn frame cost the renderer, for a profile recording (`kernel::probe`): what
/// the scene held and what the GPU was asked to do (nothing while nothing records).
pub(super) fn record_frame(stats: &render_api::FrameStats, layers: usize) {
    use kernel::probe::{count, level, recording};
    const OWNER: &str = "render";
    if !recording() {
        return;
    }
    let n = |v: usize| u64::try_from(v).unwrap_or(u64::MAX);
    count(OWNER, "draw calls", n(stats.draw_calls));
    count(OWNER, "quads", n(stats.quads));
    count(OWNER, "glyphs", n(stats.glyphs));
    count(OWNER, "layers", n(layers));
    count(OWNER, "pixels drawn", stats.drawn_pixels);
    count(OWNER, "blurs made", n(stats.blurs));
    level(OWNER, "draw calls a frame", n(stats.draw_calls));
    level(OWNER, "glyphs cached", n(stats.cached_glyphs));
}

/// What drawing the workbench over a frame needs, lent by the app: its parts, the pages, the
/// layers it draws on, the renderer (asked to import a page's frames), the window, when and
/// how big, and the next whole frame's moment (made sooner by what moves).
struct WorkbenchFrame<'a> {
    workbench: &'a mut Workbench,
    web_views: &'a mut web_views::WebViews,
    floating: &'a mut Option<super::state::Floating>,
    scene: &'a mut render_api::Scene,
    /// The last frame showed nothing new: an animation's next frame waits a display's frame.
    last_skipped: bool,
    drawing: &'a dyn render_api::Renderer,
    window: &'a Arc<dyn Window>,
    text: &'a mut TextSystem,
    /// The frame's start, the window's size and its scale.
    at: (Instant, kernel::Size, f32),
    full_due: &'a mut Instant,
}

/// The workbench drawn (with the floating layer), the pages placed over its views and given
/// their holes, corners and messages, and the frames asked for while something moves or loads.
fn paint_workbench(parts: WorkbenchFrame<'_>) {
    let WorkbenchFrame { text, at: (frame_start, viewport, scale), .. } = parts;

    // The window's own buttons in the top bar (Windows), as it is now.
    parts
        .workbench
        .set_window_controls(parts.window.window_controls().then(|| parts.window.is_maximized()));
    let full_screen = parts.window.is_fullscreen();
    parts.workbench.set_full_screen(full_screen);
    parts.workbench.set_maximize_hovered(parts.window.maximize_hovered());
    parts.workbench.set_page_holes(parts.window.web_view_holes());
    let floating = parts.floating.as_mut().map(|f| {
        f.scene.reset(kernel::Rgba::TRANSPARENT);
        &mut f.scene
    });
    parts.workbench.paint_with_floating(text, parts.scene, floating);
    // The pages over the views, where the views just drew themselves; a page
    // something opened over, its picture in its place from the next frame.
    // Asked of the renderer only when a page is made (it copies the frames).
    let drawing: &dyn render_api::Renderer = parts.drawing;
    parts.web_views.set_scale(scale);
    // The engine just installed: the system's pages made again by it.
    if web_engine::became_usable(parts.web_views.engine_seen()) {
        parts.web_views.let_go_system_pages();
    }
    parts.web_views.set_waker(|| parts.window.waker());
    let pictured = parts.web_views.sync(
        parts.workbench.web_pages(),
        (parts.workbench.overlay_open(), frame_start),
        |asked, area, inbox| make_page((parts.window, drawing, scale), (asked, area, inbox)),
    );
    if pictured {
        let popups = parts.web_views.popups();
        parts.workbench.set_page_pictures(&parts.web_views.pictures(), &popups);
        parts.window.request_redraw();
    }
    // What floats over the system's pages: drawn over them on the floating
    // layer, else cut out of them (shows through). The app's engine's pages are
    // drawn under it by the app: nothing to cut.
    let holes = match parts.web_views.any_shown() {
        true => parts.workbench.page_holes(),
        false => Vec::new(),
    };
    parts.web_views.set_holes(&holes, parts.floating.is_none());
    // Their corners as the cards they're in.
    let workbench = &parts.workbench;
    parts.web_views.set_corners(|area| workbench.page_corners(area));
    if let Some(floating) = &parts.floating {
        // Something open over the views (a menu, a dialog; the pages hidden
        // under it): all of the layer; else only where something floats — while
        // the layer is there, even on the frame the last system page hides
        // (what floats was drawn on it: shown nowhere else).
        let shapes = match () {
            _ if parts.workbench.overlay_open() => {
                vec![(kernel::Rect::from_size(viewport), 0.0)]
            }
            _ if parts.web_views.any_shown() => holes,
            _ => parts.workbench.page_holes(),
        };
        floating.layer.set_shapes(&shapes, (FLOATING_SHADOW * scale).ceil());
        floating.layer.raise();
    }
    // What the views have for their app pages, once those are placed.
    parts.web_views.send(parts.workbench.take_web_sends());
    // Its maximize button is the system's (Windows' snap layouts on hover); full
    // screen, it's ours (it leaves full screen).
    if parts.window.window_controls() {
        let button = parts.workbench.maximize_button().filter(|_| !full_screen);
        parts.window.set_maximize_button(button);
    }
    let motion = (parts.last_skipped, frame_start);
    ask_motion_frames((parts.workbench, parts.window), motion, parts.full_due);
}

/// A page made where a view asked for it: by the app's own engine when it's there and not
/// refused (its frames imported by the renderer), else by the system's, unless the page asked
/// for the app's own (`None` then).
fn make_page(
    (window, drawing, scale): (&Arc<dyn Window>, &dyn render_api::Renderer, f32),
    ((source, engine), area, inbox): (
        (&ui_workbench::WebSource, ui_workbench::WebEngine),
        kernel::Rect,
        platform_api::WebInbox,
    ),
) -> Option<web_views::MadePage> {
    let source = match source {
        ui_workbench::WebSource::Html(html) => platform_api::WebSource::Html(html),
        ui_workbench::WebSource::App { root, entry } => {
            platform_api::WebSource::App { root, entry }
        }
        ui_workbench::WebSource::File { root, entry, scripts } => {
            platform_api::WebSource::File { root, entry, scripts: *scripts }
        }
    };
    // Drawn by the app's own engine when it's there and not refused; else
    // the system's, unless the page asked for the app's own.
    let own = engine != ui_workbench::WebEngine::System && web_engine::usable();
    let importer = own.then(|| drawing.frame_importer());
    if let Some(importer) = importer.flatten() {
        let made = web_engine::Made {
            source: &source,
            area,
            scale,
            inbox,
            wake: window.waker(),
            importer,
        };
        let page = web_engine::EnginePage::new(made);
        let drawn = Some(page.image().clone());
        let popup = Some(page.popup_image().clone());
        let view = Box::new(page);
        return Some(web_views::MadePage { view, drawn, popup });
    }
    if engine == ui_workbench::WebEngine::Own {
        return None;
    }
    let view = window.web_view((source, area), (&web_views::data_dir(), inbox))?;
    Some(web_views::MadePage { view, drawn: None, popup: None })
}

/// The frames asked while something moves or loads. Transitions (hover on separators) ask
/// only while they last: the next at once while they show (the display paces what's
/// presented), else a display's frame later — something saying it moves while nothing
/// changes must not spin the processor at thousands of frames a second.
fn ask_motion_frames(
    (workbench, window): (&Workbench, &Arc<dyn Window>),
    (last_skipped, frame_start): (bool, Instant),
    full_due: &mut Instant,
) {
    if workbench.animating() {
        if last_skipped {
            let at = frame_start + ANIMATION_FLOOR;
            window.request_redraw_at(at);
            *full_due = (*full_due).min(at);
        } else {
            window.request_redraw();
            *full_due = frame_start;
        }
    } else if workbench.loading() {
        // A loader turning, a progress bar sweeping: about 30 frames a second
        // (smooth to the eye; only while work goes on).
        const LOADER_FRAME: std::time::Duration = std::time::Duration::from_millis(33);
        let at = std::time::Instant::now() + LOADER_FRAME;
        window.request_redraw_at(at);
        *full_due = (*full_due).min(at);
    }
}

/// What floats, rendered on its layer over the pages (shown once it has a frame; a frame
/// the GPU wasn't ready for asked again).
fn render_floating(
    floating: &mut super::state::Floating,
    glyphs: &mut WithIcons<'_, TextSystem>,
    window: &Arc<dyn Window>,
) {
    match floating.renderer.render(&floating.scene, glyphs) {
        Ok(stats) if stats.retry => window.request_redraw(),
        Ok(_) => floating.layer.set_visible(true),
        Err(e) => tracing::warn!(error = %e, "the floating layer's frame"),
    }
}

/// A long frame (half a second or more) logged with which half took the time (`painted`:
/// the scene's; the rest, the GPU's) and the phases of its painting.
fn log_slow_frame(workbench: &Workbench, (frame_start, painted): (Instant, Duration)) {
    if frame_start.elapsed() >= SLOW_FRAME {
        let phases = workbench.paint_phases.text();
        tracing::info!(?painted, total = ?frame_start.elapsed(), phases, "a slow frame");
    }
}

/// A frame this long is logged as slow.
const SLOW_FRAME: Duration = Duration::from_millis(500);

mod whole;
