//! Terminal sessions: the system PTY (openpty on Unix, ConPTY on Windows) and
//! the VT emulator, both from `alacritty_terminal`. Implements the domain's
//! [`TerminalSession`] port.
//!
//! The shell gets what a terminal app gives it: colors on (`CLICOLOR`, `LS_COLORS` on the
//! ANSI colors, so the theme's), a UTF-8 locale, its name — each only where the user's
//! environment doesn't set it already ([`shell_env`]). The shells the system has are looked
//! for once ([`shells`]).
//!
//! Reading from the PTY runs on its own thread (the alacritty event loop). On
//! new content a frame is requested via `waker`, at most once until the next
//! grid read (`take_dirty`) and at most once per [`wakes::INTERVAL`] ([`wakes`]), so a
//! `cat` on a large file doesn't flood the UI.
//!
//! A program's request to erase the history (`ESC[3J`) is honored or not as the user chose
//! and by who has the terminal ([`filtered`], [`foreground`]).
//!
//! The history of a terminal not drawn for a while is parked in a compact form and put back
//! before anything reads it ([`parking`]).

mod grid;
use grid::*;
mod shell;
pub use shell::*;
mod drain;
#[cfg(unix)]
mod ending;
mod filtered;
mod foreground;
mod parked;
mod parking;
mod process_wide;
pub mod spill;
mod wakes;

use kernel::sync::Locked;
use std::borrow::Cow;
use std::io;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use alacritty_terminal::event::{Event, EventListener, WindowSize};
use alacritty_terminal::event_loop::{EventLoop, EventLoopSender, Msg};
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::test::TermSize as GridSize;
use alacritty_terminal::term::{Config, Term, TermMode};
use alacritty_terminal::tty;
use alacritty_terminal::vte::ansi::{Color, CursorShape as VtCursor, NamedColor};
use terminal_session::shells::{Platform, Shell, ShellProbe};
use terminal_session::{
    CursorShape, GridSnapshot, InputModes, MouseReport, Rgb8, ShellProfile, TermCell, TermColor,
    TermOptions, TermPalette, TermSize, TerminalSession, flags,
};

/// State shared between the PTY thread (via the listener) and the session.
struct Shared {
    wakes: wakes::Wakes,
    dirty: AtomicBool,
    title: Mutex<Option<String>>,
    exit: Mutex<Option<i32>>,
    /// The channel to the PTY, for the emulator's replies (e.g. the cursor position).
    sender: OnceLock<EventLoopSender>,
    /// What programs' requests to erase the history get (`HistoryClear::to_u8`), read by
    /// the PTY's reader.
    history_clear: Arc<AtomicU8>,
    /// The colors programs are answered (see [`Colors`]).
    colors: Mutex<Colors>,
    /// When it started, and when its program last wrote (ms since then): how long it has
    /// been quiet ([`terminal_session::SessionWatch::quiet_for`]).
    started: Instant,
    output_at: AtomicU64,
}

/// What a program asking a color (OSC 10 / 11 / 12 / 4) is answered: the colors redefined
/// by programs (as last read from the screen), else the view's own (`None` until it's
/// drawn once: nothing answered then). Kept here so the answer goes back while the
/// question is read, before what follows it: a program that asks a sentinel next (the
/// cursor's place, the device attributes) would take a later answer for no answer.
#[derive(Debug, Default)]
struct Colors {
    palette: Option<TermPalette>,
    redefined: std::collections::HashMap<u16, Rgb8>,
}

impl Colors {
    fn answer(&self, index: usize) -> Option<Rgb8> {
        let redefined = u16::try_from(index).ok().and_then(|i| self.redefined.get(&i));
        redefined.copied().or_else(|| self.palette?.color(index))
    }
}

impl Shared {
    /// Its program wrote something just now.
    fn wrote(&self) {
        let ms = u64::try_from(self.started.elapsed().as_millis()).unwrap_or(u64::MAX);
        self.output_at.store(ms, Ordering::Relaxed);
    }

    /// How long since its program last wrote.
    fn quiet_for(&self) -> Duration {
        let at = Duration::from_millis(self.output_at.load(Ordering::Relaxed));
        self.started.elapsed().saturating_sub(at)
    }

    fn mark_dirty(&self) {
        if !self.dirty.swap(true, Ordering::AcqRel) {
            self.wakes.wake();
        }
    }

    fn colors(&self) -> std::sync::MutexGuard<'_, Colors> {
        self.colors.locked()
    }

    /// The colors programs redefined, as the screen was just read (copied only when they
    /// changed).
    fn redefined(&self, now: &std::collections::HashMap<u16, Rgb8>) {
        let mut colors = self.colors();
        if colors.redefined != *now {
            colors.redefined.clone_from(now);
        }
    }
}

#[derive(Clone)]
struct Listener(Arc<Shared>);

impl EventListener for Listener {
    fn send_event(&self, event: Event) {
        let shared = &self.0;
        match event {
            Event::Wakeup => {
                shared.wrote();
                shared.mark_dirty();
            }
            Event::Title(title) => {
                if let Ok(mut t) = shared.title.lock() {
                    *t = Some(title);
                }
                shared.mark_dirty();
            }
            Event::ResetTitle => {
                if let Ok(mut t) = shared.title.lock() {
                    *t = None;
                }
            }
            Event::PtyWrite(text) => {
                if let Some(sender) = shared.sender.get() {
                    let _ = sender.send(Msg::Input(Cow::Owned(text.into_bytes())));
                }
            }
            // A program asks a color: answered at once, in the order of its questions.
            Event::ColorRequest(index, reply) => {
                let answer = shared.colors().answer(index);
                if let (Some((r, g, b)), Some(sender)) = (answer, shared.sender.get()) {
                    let text = reply(alacritty_terminal::vte::ansi::Rgb { r, g, b });
                    let _ = sender.send(Msg::Input(Cow::Owned(text.into_bytes())));
                }
            }
            Event::ChildExit(status) => {
                if let Ok(mut e) = shared.exit.lock() {
                    *e = Some(status.code().unwrap_or(-1));
                }
                shared.mark_dirty();
            }
            Event::Exit => {
                if let Ok(mut e) = shared.exit.lock() {
                    e.get_or_insert(0);
                }
                shared.mark_dirty();
            }
            _ => {}
        }
    }
}

/// A started terminal session.
pub struct PtySession {
    term: Arc<FairMutex<Term<Listener>>>,
    sender: EventLoopSender,
    shared: Arc<Shared>,
    /// The shell's process id.
    pid: Option<u32>,
    /// Who has the terminal (shared with the PTY's reader).
    // shared with workers: the PTY's reader thread asks it who has the terminal.
    probe: Arc<Mutex<foreground::Probe>>,
    /// The program redrawing over its whole screen, if one does (see `filtered::Redrawing`).
    redrawing: filtered::Redrawing,
    /// The sizes the PTY is told, a drag's last one only (see [`ResizeDebounce`]).
    resizes: OnceLock<std::sync::mpsc::Sender<WindowSize>>,
    /// What its grid held last time it was free to be measured (the reader busy: told
    /// again, not waited for).
    memory: AtomicU64,
    /// Its history, parked while it isn't drawn.
    parking: Arc<parking::Parking<Listener>>,
    /// When its program started (a program under its id that started at another time is
    /// another one).
    #[cfg(unix)]
    born: ending::Born,
}

/// How long the panel's size must stay still before the program is told it (`TIOCSWINSZ`,
/// its `SIGWINCH`): a drag of the panel's edge is one resize for it, not one per pixel —
/// each one makes a program like Claude Code redraw, and redraws racing the next sizes (its
/// cursor-relative erases computed for a width already gone) left its top rows stale.
const RESIZE_QUIET: Duration = Duration::from_millis(80);

/// What a run of sizes asked within [`RESIZE_QUIET`] of each other comes to: the last one,
/// once they stop (pure: the time given).
#[derive(Debug, Default)]
pub(crate) struct ResizeDebounce {
    pending: Option<(WindowSize, Instant)>,
}

impl ResizeDebounce {
    /// A size asked at `now`.
    pub(crate) fn ask(&mut self, size: WindowSize, now: Instant) {
        self.pending = Some((size, now));
    }

    /// When to look again (`None`: nothing waits).
    pub(crate) fn due(&self) -> Option<Instant> {
        self.pending.map(|(_, at)| at + RESIZE_QUIET)
    }

    /// The size to tell now, if the sizes have stopped.
    pub(crate) fn take(&mut self, now: Instant) -> Option<WindowSize> {
        match self.pending {
            Some((size, at)) if now >= at + RESIZE_QUIET => {
                self.pending = None;
                Some(size)
            }
            _ => None,
        }
    }
}

impl std::fmt::Debug for PtySession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PtySession").finish_non_exhaustive()
    }
}

/// The rows a grid keeps made ahead of its history (alacritty's cache).
const ROWS_AHEAD: usize = 1000;

fn window_size(size: TermSize) -> WindowSize {
    WindowSize {
        num_lines: size.rows.max(1),
        num_cols: size.cols.max(1),
        cell_width: size.cell_width.max(1),
        cell_height: size.cell_height.max(1),
    }
}

fn grid_size(size: TermSize) -> GridSize {
    GridSize::new(size.cols.max(1) as usize, size.rows.max(1) as usize)
}

/// The shells the system has, the default first; looked for once (a few file checks).
pub fn shells() -> &'static [Shell] {
    process_wide::SHELLS.get_or_init(|| terminal_session::shells::available(&SystemProbe))
}

/// The PTY's options for `profile`: its program and arguments, its folder, its environment
/// (instead of `tty::setup_env()`, which changes the environment of the whole process).
fn pty_options(profile: &ShellProfile) -> tty::Options {
    let env = shell_env(&profile.env, &|key| std::env::var_os(key).is_some());
    tty::Options {
        shell: profile.program.clone().map(|p| tty::Shell::new(p, profile.args.clone())),
        working_directory: profile.cwd.clone(),
        drain_on_exit: true,
        env,
        #[cfg(target_os = "windows")]
        escape_args: true,
    }
}

/// What the session shares with the emulator's loop: its wakes, whether its screen changed,
/// its title and exit, how it clears its history, its colors, when it started and last wrote.
fn new_shared(waker: kernel::Wake, history_clear: Arc<AtomicU8>) -> Arc<Shared> {
    Arc::new(Shared {
        wakes: wakes::Wakes::new(waker),
        dirty: AtomicBool::new(true),
        title: Mutex::new(None),
        exit: Mutex::new(None),
        sender: OnceLock::new(),
        history_clear,
        colors: Mutex::default(),
        started: Instant::now(),
        output_at: AtomicU64::new(0),
    })
}

/// The session's parking (its history put away while it's quiet), its screen marked changed
/// when it's brought back.
fn new_parking(
    term: &Arc<FairMutex<Term<Listener>>>,
    erased: Arc<AtomicU64>,
    shared: &Arc<Shared>,
) -> Arc<parking::Parking<Listener>> {
    let woken = Arc::downgrade(shared);
    Arc::new(parking::Parking::new(
        (term, erased),
        (
            TermOptions::default().scrollback,
            Box::new(move || {
                if let Some(shared) = woken.upgrade() {
                    shared.mark_dirty();
                }
            }),
        ),
    ))
}

/// Starts the shell from `profile` in a PTY of size `size`.
pub fn spawn(
    profile: &ShellProfile,
    size: TermSize,
    waker: kernel::Wake,
) -> io::Result<PtySession> {
    let options = pty_options(profile);
    #[cfg(unix)]
    let after = ending::now_secs();
    let id = process_wide::NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let pty = tty::new(&options, window_size(size), id)?;
    #[cfg(unix)]
    let born = ending::Born { after, before: ending::now_secs() };
    #[cfg(unix)]
    let pid = Some(pty.child().id());
    #[cfg(windows)]
    let pid = pty.child_watcher().pid().map(std::num::NonZeroU32::get);
    #[cfg(unix)]
    let probe = foreground::probe(std::os::fd::AsRawFd::as_raw_fd(pty.file()), pid);
    #[cfg(windows)]
    let probe = foreground::probe(pid);

    let history_clear = Arc::new(AtomicU8::new(TermOptions::default().history_clear.to_u8()));
    // A second handle to the PTY, drained once it's let go (see `drain`).
    #[cfg(unix)]
    let pty_handle = std::os::fd::AsFd::as_fd(pty.file()).try_clone_to_owned();
    let probe = Arc::new(Mutex::new(probe));
    let redrawing = filtered::Redrawing::default();
    let erased = Arc::new(AtomicU64::new(0));
    let shared = new_shared(waker, Arc::clone(&history_clear));
    let drain = drain::Drain::new(still_running(Arc::downgrade(&shared)));
    #[cfg(unix)]
    let drain = drain.through(
        pty_handle
            .map_err(|error| tracing::warn!(%error, "can't keep a terminal's handle to drain it"))
            .ok(),
    );
    #[cfg(windows)]
    let drain = drain.ending(pid);
    let pty = filtered::Filtered::new(
        (pty, history_clear),
        Arc::clone(&probe),
        (Arc::clone(&redrawing), Arc::clone(&erased)),
    )
    .draining(drain);
    let listener = Listener(Arc::clone(&shared));
    let term = Arc::new(FairMutex::new(Term::new(
        term_config(TermOptions::default()),
        &grid_size(size),
        listener.clone(),
    )));
    let parking = new_parking(&term, erased, &shared);
    parking::watch(&parking);
    let event_loop = EventLoop::new(Arc::clone(&term), listener, pty, true, false)?;
    // a stream: what's typed and asked of the emulator's own loop (its thread, its channel).
    let sender = event_loop.channel();
    let _ = shared.sender.set(sender.clone());
    event_loop.spawn();
    tracing::info!(cwd = ?profile.cwd, "terminal started");
    Ok(PtySession {
        term,
        sender,
        shared,
        pid,
        probe,
        redrawing,
        resizes: OnceLock::new(),
        memory: AtomicU64::new(0),
        parking,
        #[cfg(unix)]
        born,
    })
}

/// Whether the program `shared` tells of still runs: not once its end was seen; with the
/// session's state already gone it can't be told, so it's taken as running (a drain of a
/// program gone ends at once).
fn still_running(shared: std::sync::Weak<Shared>) -> drain::Running {
    Box::new(move || shared.upgrade().is_none_or(|s| s.exit.lock().is_ok_and(|e| e.is_none())))
}

impl PtySession {
    /// The program that redraws over its whole screen is still the one in the foreground
    /// (the same start, within a second): it draws its screen again after a resize.
    fn redrawing_now(&self) -> bool {
        let Some(started) = *self.redrawing.locked() else {
            return false;
        };
        let foreground = self.probe.locked().foreground();
        let same = match foreground {
            terminal_session::history::Foreground::Program(age) => {
                Instant::now().checked_sub(age).is_some_and(|now| {
                    let (a, b) = if now > started { (now, started) } else { (started, now) };
                    a.duration_since(b) < Duration::from_secs(1)
                })
            }
            _ => false,
        };
        if !same {
            *self.redrawing.locked() = None;
        }
        same
    }
}

/// `term` resized to `size`. With a program redrawing over its whole screen (`redrawn`: it
/// draws it again after the resize), the history stays as it was: its screen emptied first
/// (nothing of it pushed up into the history by a shrink or a reflow), and what a taller
/// screen pulled down from the history put back (its redraws erase the screen without
/// pushing it: those lines would be lost). Otherwise alacritty's resize as it is.
pub(crate) fn resize_keeping_history<L: alacritty_terminal::event::EventListener>(
    term: &mut Term<L>,
    size: GridSize,
    redrawn: bool,
) {
    use alacritty_terminal::grid::Dimensions as _;
    use alacritty_terminal::index::{Column, Line, Point};
    if !redrawn {
        term.resize(size);
        return;
    }
    let grid = term.grid_mut();
    let template = grid.cursor.template.clone();
    for line in 0..grid.screen_lines() {
        grid[Line(line as i32)].reset(&template);
    }
    grid.cursor.point = Point::new(Line(0), Column(0));
    grid.saved_cursor.point = Point::new(Line(0), Column(0));
    let before = grid.history_size();
    term.resize(size);
    let grid = term.grid_mut();
    let pulled = before.saturating_sub(grid.history_size());
    if pulled > 0 {
        let lines = grid.screen_lines() as i32;
        grid.scroll_up(&(Line(0)..Line(lines)), pulled);
        grid.cursor.point.line = Line(0);
        grid.saved_cursor.point.line = Line(0);
    }
}

/// The thread telling the PTY its size once a run of resizes stops (one per session that is
/// resized, asleep between; it ends with the session: its sender dropped).
#[allow(clippy::disallowed_methods)] // A session's own, for its lifetime.
fn resize_thread(sender: EventLoopSender) -> std::sync::mpsc::Sender<WindowSize> {
    // a stream: the sizes asked, in order, the last of a run told once it stops.
    let (tx, rx) = std::sync::mpsc::channel::<WindowSize>();
    // own thread: tells a terminal's program its new size, in order.
    #[allow(clippy::disallowed_methods)]
    let spawned = std::thread::Builder::new().name("pty-resize".into()).spawn(move || {
        let mut debounce = ResizeDebounce::default();
        loop {
            let asked = match debounce.due() {
                Some(at) => rx.recv_timeout(at.saturating_duration_since(Instant::now())),
                None => rx.recv().map_err(|_| std::sync::mpsc::RecvTimeoutError::Disconnected),
            };
            match asked {
                Ok(size) => debounce.ask(size, Instant::now()),
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                    // The last size still told (the session going: harmless).
                    if let Some((size, _)) = debounce.pending.take() {
                        let _ = sender.send(Msg::Resize(size));
                    }
                    return;
                }
            }
            if let Some(size) = debounce.take(Instant::now()) {
                let _ = sender.send(Msg::Resize(size));
            }
        }
    });
    if let Err(e) = spawned {
        tracing::warn!(error = %e, "can't start the terminal's resize thread");
    }
    tx
}

impl Drop for PtySession {
    fn drop(&mut self) {
        let _ = self.sender.send(Msg::Shutdown);
        // Ended already (its id may be another program's by now): nothing to see to.
        #[cfg(unix)]
        if let Some(pid) = self.pid
            && self.shared.exit.lock().is_ok_and(|e| e.is_none())
        {
            ending::see_ended(pid, self.born);
        }
    }
}

/// A session's [`terminal_session::SessionWatch`]: what it shares with the PTY's reader, held
/// weakly (gone with the session).
struct PtyWatch {
    probe: std::sync::Weak<Mutex<foreground::Probe>>,
    shared: std::sync::Weak<Shared>,
}

impl terminal_session::SessionWatch for PtyWatch {
    fn foreground(&self) -> terminal_session::history::Foreground {
        self.probe
            .upgrade()
            .map_or(terminal_session::history::Foreground::Unknown, |p| p.locked().foreground())
    }

    fn program(&self) -> Option<String> {
        self.probe.upgrade()?.locked().program()
    }

    fn title(&self) -> Option<String> {
        self.shared.upgrade()?.title.lock().ok().and_then(|t| t.clone())
    }

    fn quiet_for(&self) -> Option<Duration> {
        Some(self.shared.upgrade()?.quiet_for())
    }
}

impl TerminalSession for PtySession {
    fn pid(&self) -> Option<u32> {
        self.pid
    }

    fn watch(&self) -> Option<Arc<dyn terminal_session::SessionWatch>> {
        Some(Arc::new(PtyWatch {
            probe: Arc::downgrade(&self.probe),
            shared: Arc::downgrade(&self.shared),
        }))
    }

    /// Asked from the UI thread (the Task Manager): never waits for the reader, never puts
    /// a parked history back (its compact form counted as it is).
    fn memory(&self) -> u64 {
        use alacritty_terminal::grid::Dimensions as _;
        let Some(term) = self.term.try_lock_unfair() else {
            return self.memory.load(Ordering::Relaxed);
        };
        let grid = term.grid();
        // The rows held, with the ones the grid keeps made ahead (up to 1000) and each row's
        // own vector (measured: the cells alone came ~10–20% short).
        let rows = grid.total_lines() + ROWS_AHEAD.min(grid.total_lines());
        let row = grid.columns() * std::mem::size_of::<alacritty_terminal::term::cell::Cell>()
            + std::mem::size_of::<Vec<alacritty_terminal::term::cell::Cell>>()
            + 16;
        let bytes = (rows * row + self.parking.bytes()) as u64;
        self.memory.store(bytes, Ordering::Relaxed);
        bytes
    }

    fn set_options(&mut self, options: TermOptions) {
        self.shared.history_clear.store(options.history_clear.to_u8(), Ordering::Relaxed);
        self.term.lock().set_options(term_config(options));
        self.parking.set_limit(options.scrollback);
    }

    fn write(&self, bytes: &[u8]) {
        if !bytes.is_empty() {
            let _ = self.sender.send(Msg::Input(Cow::Owned(bytes.to_vec())));
        }
    }

    fn resize(&mut self, size: TermSize) {
        {
            let term = self.term.lock();
            if term.columns() == size.cols as usize && term.screen_lines() == size.rows as usize {
                return;
            }
        }
        // Reflowed with the rest of the history.
        self.parking.restore_now();
        // Asked before the terminal is locked (the reader asks it with the terminal held).
        let redrawn = self.redrawing_now();
        let mut term = self.term.lock();
        resize_keeping_history(&mut term, grid_size(size), redrawn);
        drop(term);
        // The grid follows at once (what's shown); the program is told the size once the
        // drag stops.
        let resizes = self.resizes.get_or_init(|| resize_thread(self.sender.clone()));
        if resizes.send(window_size(size)).is_err() {
            // No thread to wait in: told at once.
            let _ = self.sender.send(Msg::Resize(window_size(size)));
        }
    }

    fn snapshot(&self, out: &mut GridSnapshot) {
        self.parking.shown(true);
        let term = self.term.lock();
        if self.parking.must_restore() {
            // Parked just now, scrolled back: what's shown is in the rows parked.
            drop(term);
            self.parking.restore_now();
            self.snapshot_parked(&self.term.lock(), out);
        } else {
            self.snapshot_parked(&term, out);
        }
        self.shared.redefined(&out.palette_overrides);
    }

    /// The reader holds the terminal while it parses (and, for a held `ESC[2J`, while it
    /// waits a moment for its `ESC[3J`: `filtered::HOLD`): a frame doesn't wait for it.
    fn try_snapshot(&self, out: &mut GridSnapshot) -> bool {
        self.try_snapshot_and(out, None) != terminal_session::text::Snapped::Busy
    }

    fn try_snapshot_selecting(
        &self,
        out: &mut GridSnapshot,
        ask: terminal_session::text::SelectionAsk<'_>,
    ) -> terminal_session::text::Snapped {
        self.try_snapshot_and(out, Some(ask))
    }

    fn set_palette(&self, palette: TermPalette) {
        self.shared.colors().palette = Some(palette);
    }

    fn try_modes(&self) -> Option<InputModes> {
        let term = self.term.try_lock_unfair()?;
        let mode = term.mode();
        Some(InputModes {
            app_cursor: mode.contains(TermMode::APP_CURSOR),
            bracketed_paste: mode.contains(TermMode::BRACKETED_PASTE),
        })
    }

    fn selection_text(
        &self,
        selection: &terminal_session::text::TermSelection,
        history: usize,
    ) -> Option<String> {
        // Asked once for a copy: a few short tries while the reader parses, never a wait
        // for the program.
        for _ in 0..COPY_TRIES {
            if let Some(text) = self.try_selection_text(selection, history) {
                return Some(text);
            }
            std::thread::sleep(COPY_RETRY);
        }
        None
    }

    fn try_selection_text(
        &self,
        selection: &terminal_session::text::TermSelection,
        history: usize,
    ) -> Option<String> {
        let term = self.term.try_lock_unfair()?;
        Some(selection_text_of(&term, selection, history))
    }

    fn try_scroll(&mut self, lines: i32) -> bool {
        if !self.parking.restore(false) {
            return false;
        }
        match self.term.try_lock_unfair() {
            Some(mut term) => {
                term.scroll_display(Scroll::Delta(lines));
                true
            }
            None => false,
        }
    }

    fn scroll(&mut self, lines: i32) {
        self.parking.restore_now();
        self.term.lock().scroll_display(Scroll::Delta(lines));
    }

    fn scroll_to_bottom(&mut self) {
        self.parking.restore_now();
        let mut term = self.term.lock();
        if term.grid().display_offset() != 0 {
            term.scroll_display(Scroll::Bottom);
        }
    }

    fn clear_history(&mut self) {
        self.parking.forget();
        clear_history_of(&mut self.term.lock());
        self.shared.mark_dirty();
    }

    fn title(&self) -> Option<String> {
        self.shared.title.lock().ok().and_then(|t| t.clone())
    }

    fn exit_status(&self) -> Option<i32> {
        self.shared.exit.lock().ok().and_then(|e| *e)
    }

    fn take_dirty(&self) -> bool {
        self.shared.dirty.swap(false, Ordering::AcqRel)
    }

    fn set_spill(&mut self, store: Arc<dyn terminal_session::SpillStore>) {
        self.parking.set_spill(store);
    }
}

impl PtySession {
    /// The screen copied if the emulator is free now (see `TerminalSession::try_snapshot`),
    /// and with it, in the same look, the text `ask` wants when its fingerprint changed.
    fn try_snapshot_and(
        &self,
        out: &mut GridSnapshot,
        ask: Option<terminal_session::text::SelectionAsk<'_>>,
    ) -> terminal_session::text::Snapped {
        use terminal_session::text::Snapped;
        if !self.parking.shown(false) {
            return Snapped::Busy;
        }
        let Some(mut term) = self.term.try_lock_unfair() else { return Snapped::Busy };
        if self.parking.must_restore() {
            drop(term);
            if !self.parking.restore(false) {
                return Snapped::Busy;
            }
            let Some(again) = self.term.try_lock_unfair() else { return Snapped::Busy };
            term = again;
        }
        self.snapshot_parked(&term, out);
        let snapped = match ask {
            Some(ask) if ask.made_at != Some(out.fingerprint) => {
                // The emulator's own history: what the snapshot shows, nothing moved since.
                let history = term.grid().history_size();
                Snapped::With(selection_text_of(&term, ask.selection, history))
            }
            _ => Snapped::Taken,
        };
        drop(term);
        self.shared.redefined(&out.palette_overrides);
        snapped
    }

    /// `term` copied into `out`, the history's length with the rows parked (on its own
    /// screen, a full-screen program has none).
    fn snapshot_parked(&self, term: &Term<Listener>, out: &mut GridSnapshot) {
        snapshot_of(term, out);
        if !out.alt_screen {
            out.history = self.parking.history(out.history);
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/lib.rs"]
mod tests;
