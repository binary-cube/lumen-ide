//! Composition root: wires together all contexts, modules and drivers.
//!
//! Usage: `lumen [folder] [file...]`. A folder opens as a project, each file in a tab.
//!
//! `lumen --snapshot <output.png> [paths...]` renders the first screen into a PNG, without
//! a window (see the `snapshot` module for the `EDITOR_SNAPSHOT_*` variables); only built
//! with the `snapshot` feature.
//! `EDITOR_NO_SPLASH=1` disables the splash screen at startup.
//!
//! Environment variables: `EDITOR_GPU_API=auto|metal|dx12|vulkan|gl`, `EDITOR_VSYNC=0`,
//! `RUST_LOG=debug`. Diagnostics: `EDITOR_DEBUG_RESIZE=<n>` resizes the window `n` times,
//! logs p50 / p95 / max frame durations and quits the app.

// On Windows, the release build is a GUI app (no console window).
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod app_notifications;
mod autosave;
mod backdrop;
// Written by `cargo xtask modules` from modules.toml.
#[rustfmt::skip]
mod builtin_modules;
mod caret;
mod commands;
mod config;
mod file_settings;
mod final_newline;
mod floating;
mod gpu_settings;
mod icon_style;
mod insight;
mod instance;
mod keymaps;
mod language;
mod levels;
mod logs;
mod module_manager;
mod modules;
mod motion_settings;
mod open_files;
mod over;
mod peers;
mod ports;
mod recent;
mod reload;
mod resources;
mod screen_mark;
mod scrollbars;
mod sessions;
mod settings;
#[cfg(feature = "snapshot")]
mod snapshot;
#[cfg(feature = "snapshot")]
mod snapshot_gpu;
mod snippets;
mod startup;
mod tab_settings;
mod text_options;
mod theme_options;
mod themes;
mod toasts;
mod updating;
mod watchdog;
mod window_menu;
mod windows;
mod workbench;

use std::path::Path;

use anyhow::Context as _;
use platform_api::{Platform, WindowOptions};
use platform_winit::WinitPlatform;
use render_api::{GpuApi, RenderOptions, RendererFactory as _};
use text_layout::{FontFamily, TextSystem};

use crate::themes::Themes;
use crate::workbench::Workbench;

/// Preferred code fonts, in order; the first installed one wins.
const CODE_FONTS: &[&str] =
    &["JetBrains Mono", "SF Mono", "Menlo", "Cascadia Mono", "Consolas", "DejaVu Sans Mono"];

/// The single file of before (`<config>/<id>.log`) moved into the log's default folder once,
/// as `legacy.log`, so what it held isn't lost (let go with the oldest, plan 89).
fn moved_legacy_log() {
    let Some(config) = config::config_dir() else { return };
    let legacy = config.join(format!("{}.log", kernel::brand::ID));
    let Some(dir) = logs::default_dir() else { return };
    if legacy.is_file() && std::fs::create_dir_all(&dir).is_ok() {
        let _ = std::fs::rename(&legacy, dir.join(logging::files::LEGACY));
    }
}

/// On Windows, mimalloc for every allocation: Windows' own heap returns freed memory poorly
/// and fragments with an editor's many small, short-lived allocations. Elsewhere the
/// system's allocator stays: measured on macOS (a 15,000-file PHP project indexed, release),
/// it settled at ~184 MB (peak ~110 MB footprint) against ~215 MB (~160 MB) with mimalloc,
/// which indexed ~10% faster but keeps free pages per thread. The `system-allocator`
/// feature keeps the system's on Windows too (to compare them there).
/// Either way, the heap's live bytes are counted (`kernel::memory::live_heap`: the Task
/// Manager's "data" next to the process's footprint).
#[cfg(all(windows, not(feature = "system-allocator")))]
#[global_allocator]
static ALLOCATOR: kernel::memory::Counting<mimalloc::MiMalloc> =
    kernel::memory::Counting(mimalloc::MiMalloc);
#[cfg(not(all(windows, not(feature = "system-allocator"))))]
#[global_allocator]
static ALLOCATOR: kernel::memory::Counting<std::alloc::System> =
    kernel::memory::Counting(std::alloc::System);

/// mimalloc's free pages back to the system (after something large was freed).
#[cfg(all(windows, not(feature = "system-allocator")))]
fn release_allocator() {
    // SAFETY: mimalloc's own call; it only returns its free pages.
    #[allow(unsafe_code)]
    unsafe {
        libmimalloc_sys::mi_collect(true);
    }
}

fn main() -> anyhow::Result<()> {
    // The release's version: only this package carries it (the others' builds stay as they
    // are across releases); every crate reads it from here.
    kernel::brand::set_version(env!("CARGO_PKG_VERSION"));
    kernel::brand::set_released(env!("APP_RELEASED"));
    // This thread runs the windows: its timed work is the interface's (a profile's).
    kernel::probe::mark_interface_thread();
    #[cfg(all(windows, not(feature = "system-allocator")))]
    kernel::memory::set_allocator_release(release_allocator);
    #[cfg(target_os = "macos")]
    without_large_block_cache();
    // Run by an agent as it connects to the MCP server: nothing else runs.
    if std::env::args_os().nth(1).is_some_and(|a| a == mcp::HELPER_ARG) {
        return print_mcp_header();
    }
    let started = startup::begin();
    // The snapshots' language server (made up, on stdin / stdout): nothing else runs.
    #[cfg(feature = "snapshot")]
    if std::env::args_os().nth(1).is_some_and(|a| a == "--fake-language-server") {
        lsp_client::fake::serve_stdio();
        return Ok(());
    }
    // The log (plan 89): every event a line of JSON, in a file a day in the folder the
    // settings say (`<config>/logs/` by default), at their level, written on a thread of its
    // own; the console gets the same lines when there is one.
    start_log();
    // Enough open files for many terminals, servers and windows (the launcher gives few).
    raise_open_files();

    startup::mark("logging ready");
    // The web engine lives under the app's data folder (its tests choose their own).
    if let Some(data) = files::places::data_dir() {
        web_engine::install::service::place_under(&data);
    }

    let StartArgs { args, snapshot, reopen_session } = read_start_args();
    // This app's place, known before anything can move it.
    let _ = self_update::install::place();
    #[cfg(not(feature = "snapshot"))]
    if snapshot.is_some() {
        anyhow::bail!("this build can't render snapshots (built without the `snapshot` feature)");
    }
    if snapshot.is_none() && handed_to_running(&args) {
        return Ok(());
    }

    // The GPU (its device, shaders, a window's pipelines) made in the background from now,
    // while the settings, the modules and the window come; the window takes it.
    let render_options = gpu_options();
    if snapshot.is_none() {
        render_wgpu::WgpuRendererFactory.prepare(&render_options);
    }

    // Scanning system fonts takes a while; we do it in parallel with the window and the GPU.
    let fonts = load_fonts(started)?;

    read_language_and_keys();
    let loading = load_modules_aside()?;

    #[cfg(feature = "snapshot")]
    if let Some(out) = snapshot {
        let (support, themes) =
            loading.join().map_err(|_| anyhow::anyhow!("loading the modules failed"))?;
        let (mut workbench, mut themes, _, _) = assemble((support, themes), (&args, true))?;
        let options = snapshot::Options::from_env();
        snapshot::prepare(&options, &mut workbench, &mut themes)?;
        return snapshot::render((Path::new(&out), &options), workbench, (&mut themes, fonts));
    }

    let starting = Starting { loading, args, render_options, fonts, started, reopen_session };
    let prepare = move || starting.make();
    let ran = WinitPlatform.run_prepared(Box::new(move || prepare().map_err(|e| format!("{e:#}"))));
    finish();
    ran?;
    Ok(())
}

/// What the app is made of once the event loop is there: the modules loading aside, the
/// command line, the GPU's options, the fonts loading aside, when it started.
struct Starting {
    loading: std::thread::JoinHandle<(modules::LanguageSupport, Themes)>,
    args: Vec<std::ffi::OsString>,
    render_options: RenderOptions,
    fonts: std::thread::JoinHandle<(TextSystem, FontFamily)>,
    started: std::time::Instant,
    reopen_session: Option<u128>,
}

impl Starting {
    /// The window's options and the app (its windows, sessions, the modules' data read ahead
    /// and let go when unused, in the background).
    fn make(self) -> anyhow::Result<(WindowOptions, Box<dyn platform_api::Application>)> {
        let Starting { loading, args, render_options, fonts, started, reopen_session } = self;
        let (support, themes) =
            loading.join().map_err(|_| anyhow::anyhow!("loading the modules failed"))?;
        let transparent = render_options.transparent;
        let (workbench, themes, syntax, ports) = assemble((support, themes), (&args, false))?;
        let options = WindowOptions {
            title: workbench.title(),
            menus: commands::menus(),
            unified_titlebar: Some(40.0),
            transparent,
            // Below this, the panels and the editor no longer fit nicely.
            min_size: kernel::Size::new(900.0, 600.0),
            icon: APP_ICON,
            ..WindowOptions::default()
        };
        let support = workbench.support();
        // The modules' data: read ahead (as chosen) and let go when unused, in the background.
        support.manager.start();
        let shared = app::Shared::new((themes, syntax, fonts), (render_options, started));
        startup::mark("event loop built, app made");
        // Only a project given (no files): its tabs from last time, once the window exists.
        let restore = !args.is_empty() && args.iter().all(|a| Path::new(a).is_dir());
        let sessions = sessions::AppSessions::load();
        let app =
            windows::AppWindows::new((shared, support, ports), (workbench, restore), sessions)
                .reopen_at_start(reopen_session);
        Ok((options, Box::new(app)))
    }
}

/// Run by an agent as it connects to the MCP server: the header it sends, printed from the
/// keychain (the token is never on its command line).
fn print_mcp_header() -> anyhow::Result<()> {
    let service = format!("{}.{}", kernel::brand::ID, mcp::TOKEN_SERVICE);
    let store = secrets::Keychain { service };
    match kernel::SecretStore::get(&store, mcp::TOKEN_ID) {
        Some(token) => {
            println!("{}", mcp::helper_output(token.expose()));
            Ok(())
        }
        None => anyhow::bail!("the MCP server has no token yet"),
    }
}

/// Already running (this executable): the paths go to it, and this start ends (`true`;
/// `EDITOR_NEW_INSTANCE=1` starts another one anyway). Otherwise the app's other instances
/// with these settings are joined (what stands for the whole app is shared with them), and
/// the programs started from now on noted (what an earlier run left looked at).
fn handed_to_running(args: &[std::ffi::OsString]) -> bool {
    if std::env::var_os("EDITOR_NEW_INSTANCE").is_none() {
        let paths: Vec<std::path::PathBuf> = args.iter().map(std::path::PathBuf::from).collect();
        if instance::claim(&paths) == instance::Start::Handed {
            return true;
        }
    }
    peers::join();
    left_behind::start();
    false
}

/// The language and the keymaps read; what shows a command's keys (a toolbar's tooltip)
/// reads them as they are now.
fn read_language_and_keys() {
    startup::timed("language and keymaps read", || {
        language::load();
        keymaps::load();
    });
    ui_workbench::shortcuts::set_reader(|id| {
        commands::by_id(id).and_then(commands::shortcut_label)
    });
}

/// The modules (and the themes they bring: the bundled ones, their format) registered on a
/// thread of their own while the main thread builds the event loop (the system's side of
/// starting); taken right after.
fn load_modules_aside()
-> std::io::Result<std::thread::JoinHandle<(modules::LanguageSupport, Themes)>> {
    std::thread::Builder::new().name(MODULE_LOADER.into()).spawn(|| {
        let selection = modules::selection_from_settings();
        let (support, _) = startup::timed("modules registered", || modules::load(&selection));
        let themes = startup::timed("themes read", || Themes::load(&support.themes));
        (support, themes)
    })
}

/// The log started: the settings' folder and level, panics written, what the work pools
/// tell, the app's start told with the system's basics.
fn start_log() {
    use std::io::IsTerminal;
    moved_legacy_log();
    let settings = crate::config::settings();
    let options = logging::Options {
        dir: logs::dir(settings),
        console: !cfg!(windows) && std::io::stderr().is_terminal(),
        limits: logging::Limits::default(),
    };
    let installed = logging::install(&options, &logs::current_filter(settings));
    logging::log_panics();
    // What the pools tell (plan 104p): their budget passed, a job stuck, `Now` asked for
    // long work, a thread the system refused.
    kernel::work::when_told(|told| match told {
        kernel::work::Told::Over(over) => tracing::warn!(
            alive = over.alive,
            limit = over.limit,
            peak = over.peak,
            over = over.over,
            "the pools' threads past their budget"
        ),
        kernel::work::Told::Stuck { pool, running_for, lent: true } => tracing::warn!(
            pool,
            running_ms = running_for.as_millis() as u64,
            "a pool blocked by a stuck job: a spare thread lent"
        ),
        kernel::work::Told::Stuck { pool, running_for, lent: false } => tracing::info!(
            pool,
            running_ms = running_for.as_millis() as u64,
            "a job runs past its pool's threshold"
        ),
        kernel::work::Told::NowTooLong { pool, took } => tracing::info!(
            pool,
            took_ms = took.as_millis() as u64,
            "a job asked at the most urgent level took long"
        ),
        kernel::work::Told::NoThread { pool } => {
            tracing::warn!(pool, "the system refused a pool a thread: tried again")
        }
    });
    tracing::info!(
        version = kernel::brand::version(),
        os = std::env::consts::OS,
        arch = std::env::consts::ARCH,
        log = %options.dir.as_deref().map_or_else(String::new, |d| d.display().to_string()),
        filter = %logs::current_filter(settings),
        "the app starts"
    );
    if let Err(why) = installed {
        tracing::warn!(%why, "the log's filter couldn't be read: info used");
    }
}

/// The open files' limit raised (the launcher gives few), said in the log.
fn raise_open_files() {
    match open_files::raise() {
        Ok(Some(raised)) => {
            tracing::info!(from = raised.from, to = raised.to, "the open files' limit raised");
        }
        Ok(None) => {}
        Err(error) => tracing::warn!(%error, "can't raise the open files' limit"),
    }
}

/// What the command line asks: the paths to open, a snapshot to render (its output), the
/// session to reopen after an update.
struct StartArgs {
    args: Vec<std::ffi::OsString>,
    snapshot: Option<std::ffi::OsString>,
    reopen_session: Option<u128>,
}

/// The command line read; started again after an update, the app before it waited for until
/// it ends (else, still closing, it would take this start's paths and its place).
fn read_start_args() -> StartArgs {
    let mut args: Vec<_> = std::env::args_os().skip(1).collect();
    let snapshot =
        (args.first().is_some_and(|a| a == "--snapshot") && args.len() >= 2).then(|| {
            args.remove(0);
            args.remove(0)
        });
    // Started again after an update: the session before it, reopened (not a path to open).
    let reopen_session =
        args.iter().position(|a| a == self_update::install::REOPEN_ARG).and_then(|i| {
            let id = args.get(i + 1).and_then(|a| a.to_str()).and_then(kernel::id::parse_uuid);
            args.drain(i..(i + 2).min(args.len()));
            id
        });
    // Started again after an update: the app before it waited for until it ends (else, still
    // closing, it would take this start's paths and its place).
    if let Some(i) = args.iter().position(|a| a == self_update::install::WAIT_ARG) {
        let pid = args.get(i + 1).and_then(|a| a.to_str()).and_then(|a| a.parse().ok());
        args.drain(i..(i + 2).min(args.len()));
        if let Some(pid) = pid {
            self_update::install::wait_for(pid);
        }
    }
    StartArgs { args, snapshot, reopen_session }
}

/// How the GPU is asked for: its API, vsync, the GPU chosen in the settings, and whether the
/// window's surface is transparent (Windows cuts its corners through DirectComposition;
/// `EDITOR_DX12_HWND=1` presents straight to the window, square corners).
fn gpu_options() -> RenderOptions {
    let preferred_api =
        std::env::var("EDITOR_GPU_API").ok().and_then(|v| GpuApi::parse(&v)).unwrap_or_default();
    // Windows: the window's corners are cut by the app (on the GPU, whatever the system
    // does: Windows 10, a virtual machine), through DX12's DirectComposition.
    // `EDITOR_DX12_HWND=1` goes back to presenting straight to the window (square corners).
    let transparent = cfg!(windows)
        && matches!(preferred_api, GpuApi::Auto | GpuApi::Dx12)
        && std::env::var("EDITOR_DX12_HWND").is_err();
    // The GPU chosen in the settings (where there are several).
    let gpu = render_api::GpuPreference::parse(&crate::config::settings().get(&settings::GPU))
        .unwrap_or_default();
    RenderOptions {
        vsync: std::env::var("EDITOR_VSYNC").map_or(true, |v| v != "0"),
        preferred_api,
        gpu,
        transparent,
    }
}

/// The system's fonts scanned on a thread of their own (while the window and the GPU come),
/// with what the first frame draws with found ahead.
fn load_fonts(
    started: std::time::Instant,
) -> std::io::Result<std::thread::JoinHandle<(TextSystem, FontFamily)>> {
    let locale = i18n::locale();
    std::thread::Builder::new().name("font-loader".into()).spawn(move || {
        let mut text = TextSystem::with_locale(&locale);
        let family = text.first_available(CODE_FONTS, FontFamily::Monospace);
        // What the first frame draws with (the interface's weights, the code's), found
        // here while the window opens rather than during that frame (~40 ms).
        let ui = |weight| text_layout::Font::new(FontFamily::SansSerif, 13.0).with_weight(weight);
        text.warm_up(&[
            ui(500),
            ui(text_layout::Font::SEMIBOLD),
            ui(text_layout::Font::BOLD),
            text_layout::Font::new(family.clone(), 13.0),
        ]);
        tracing::info!(font = ?family, elapsed = ?started.elapsed(), "fonts loaded");
        (text, family)
    })
}

/// After the event loop: the settings written behind and the log on disk, a normal exit
/// noted, the pools' threads told.
fn finish() {
    let ended = std::time::Instant::now();
    // The settings still being written behind reach the disk before the process ends.
    storage::settings::flush();
    // A normal exit: nothing left behind to note.
    left_behind::finish();
    let threads = kernel::work::budget();
    tracing::info!(
        after_the_loop = ?ended.elapsed(),
        pool_threads_peak = threads.peak,
        pool_threads_limit = threads.limit,
        pool_threads_over = threads.over,
        "the app ends"
    );
    // What's logged is on disk before the process goes.
    logging::flush();
}

/// The thread the modules are registered on at start-up (it ends once done).
pub(crate) const MODULE_LOADER: &str = "module-loader";

/// The first window's workbench, from the modules loaded: the command line's paths opened
/// in it (`snapshot`: rendering a snapshot, the user's projects forgotten). With the themes,
/// the grammars and the ports the windows share.
fn assemble(
    (support, themes): (modules::LanguageSupport, Themes),
    (args, snapshot): (&[std::ffi::OsString], bool),
) -> anyhow::Result<(Workbench, Themes, std::sync::Arc<syntax_ts::SyntaxConfig>, workbench::Ports)>
{
    let syntax = std::sync::Arc::clone(&support.syntax);
    let support = std::sync::Arc::new(support);
    reload::settle(&support);
    let ports = workbench::Ports::local();
    let mut workbench = startup::timed("workbench made", || Workbench::new(support, ports.clone()));
    if snapshot {
        workbench.forget_projects();
        #[cfg(feature = "snapshot")]
        snapshot::before_open();
    }
    for path in args {
        let path = Path::new(path);
        workbench.open_path(path).with_context(|| format!("can't open {}", path.display()))?;
    }
    startup::mark("command-line paths opened");
    Ok((workbench, themes, syntax, ports))
}

/// The app's icon for the windows (Linux) and the Dock outside the bundle (macOS), made by
/// `cargo xtask icon`. Windows has it among the executable's resources (`build.rs`).
#[cfg(not(windows))]
const APP_ICON: Option<&[u8]> = Some(kernel::brand::ICON_PNG);
#[cfg(windows)]
const APP_ICON: Option<&[u8]> = None;

/// macOS keeps freed large blocks (a decoded image, a purged cache) in a cache that still
/// counts as the app's memory; with `MallocLargeCache=0` they go back to the system at
/// once. The allocator reads it only at startup: the bundle sets it (`LSEnvironment` in
/// `Info.plist`); started otherwise, the process restarts itself once with it (`exec`:
/// same pid, before anything else ran).
#[cfg(target_os = "macos")]
fn without_large_block_cache() {
    use std::os::unix::process::CommandExt;
    const VAR: &str = "MallocLargeCache";
    if std::env::var_os(VAR).is_some() {
        return;
    }
    if let Ok(exe) = std::env::current_exe() {
        // Returns only on failure: then the app simply runs with the cache.
        let _ =
            std::process::Command::new(exe).args(std::env::args_os().skip(1)).env(VAR, "0").exec();
    }
}

#[cfg(test)]
#[path = "../tests/unit/startup_memory.rs"]
mod startup_memory;
