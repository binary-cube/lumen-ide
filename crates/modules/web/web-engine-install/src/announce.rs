//! What's told about the web engine: its download offered once to every window, its updates looked for and planned, a failure in the user's words.

use super::*;

/// The thread a newer engine is waited for on (it only sleeps until it looks).
pub(crate) const UPDATE_THREAD: &str = "web-engine-update";

/// What the windows told, for the whole app.
#[derive(Debug, Default)]
pub(crate) struct Told {
    /// The offer was made this run.
    pub(crate) offered: bool,
    /// The user asked for the download (its progress and its end are told; an update's
    /// aren't).
    pub(crate) asked: bool,
    /// The user asked for a newer engine (how the look ended is told; the background's
    /// isn't).
    pub(crate) checking: bool,
    /// The notification it's told in (offer, progress, done: one, updated).
    pub(crate) notification: Option<NotificationId>,
}

// process-wide: the install on this machine, one for the app.
pub(crate) static TOLD: Mutex<Option<Told>> = Mutex::new(None);
/// The install's state last looked at by a window (the one that sees a change tells it).
// process-wide: the install on this machine, one for the app.
pub(crate) static SEEN: AtomicU64 = AtomicU64::new(0);
/// The look for a newer engine is planned (once a run).
// process-wide: the install on this machine, one for the app.
pub(crate) static UPDATE_PLANNED: AtomicBool = AtomicBool::new(false);
/// The planned look, held until it runs.
// process-wide: the install on this machine, one for the app.
pub(crate) static UPDATE: Mutex<Option<kernel::work::Later>> = Mutex::new(None);

pub(crate) fn told<T>(f: impl FnOnce(&mut Told) -> T) -> T {
    let mut guard = TOLD.locked();
    f(guard.get_or_insert_with(Told::default))
}

/// `generation` is new to the windows, and this one is the first to see it (the others
/// polling after it don't tell it again). A plain load while nothing changed.
pub(crate) fn first_to_see(seen: &AtomicU64, generation: u64) -> bool {
    seen.load(Ordering::Acquire) != generation
        && seen.swap(generation, Ordering::AcqRel) != generation
}

/// The windows, woken at each change of the install (the first one to look tells the app).
#[derive(Debug)]
pub(crate) struct Announcer;

impl ProjectService for Announcer {
    fn attach(&self, _project: &ProjectContext<'_>) -> Vec<kernel::Subscription> {
        Vec::new()
    }

    fn window_opened(&self, wake: &Arc<dyn Fn() + Send + Sync>) -> Vec<kernel::Subscription> {
        service::follow(wake);
        plan_update();
        Vec::new()
    }

    /// Nothing changes in this window by itself: what's told is the app's to show.
    fn poll(&self, _host: &mut dyn WorkbenchHost) -> bool {
        if !first_to_see(&SEEN, service::generation()) {
            return false;
        }
        let look = Look {
            status: service::status(),
            wanted: service::wanted(),
            declined: settings::config().declined,
            updated: service::updated(),
        };
        show(told(|t| t.tell(look)));
        false
    }
}

/// What's told, told the whole app (the window the user is in shows it, or the one showing
/// its notification already): `true` when something was.
pub(crate) fn show(telling: Telling) -> bool {
    match telling {
        Telling::Nothing => return false,
        Telling::Show(notification) => app_wide::post_update(notification),
        Telling::Dismiss(id) => app_wide::post_dismiss(id),
    }
    true
}

/// A newer engine looked for once a run, a while after the first window opened, when the
/// settings let it (an engine there: one missing waits for the user).
pub(crate) fn plan_update() {
    if UPDATE_PLANNED.swap(true, Ordering::AcqRel) {
        return;
    }
    let later = kernel::work::Later::run(UPDATE_THREAD, UPDATE_AFTER, || {
        if settings::config().check && matches!(service::status(), Status::Installed { .. }) {
            service::start();
        }
    });
    *UPDATE.locked() = later;
}

/// What a window looked at after a change of the install.
#[derive(Debug, Clone)]
pub(crate) struct Look {
    pub(crate) status: Status,
    /// A page wanted the engine while it was missing.
    pub(crate) wanted: bool,
    /// The offer was refused (saved in the settings).
    pub(crate) declined: bool,
    /// How the last look for a newer engine ended (`None`: one runs, or none ran).
    pub(crate) updated: Option<Updated>,
}

/// What a change of the install tells the user.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Telling {
    Nothing,
    /// Its notification shown, or updated in place (the same id).
    Show(Notification),
    /// Its notification gone (the download stopped by the user).
    Dismiss(NotificationId),
}

impl Told {
    /// What's told now: the offer (a page wanted it, it's missing, not refused, not
    /// offered yet this run), the download's progress and its end (asked for by the user),
    /// how a look for a newer one the user asked for ended.
    pub(crate) fn tell(&mut self, look: Look) -> Telling {
        let Look { status, wanted, declined, updated } = look;
        let id = *self.notification.get_or_insert_with(NotificationId::new);
        let ours = |n: Notification| Telling::Show(n.with_id(id));
        if self.checking
            && let Some(updated) = updated
        {
            self.checking = false;
            self.notification = None;
            return ours(checked(updated, &status));
        }
        match status {
            Status::Missing if wanted && !declined && !self.offered => {
                self.offered = true;
                ours(offer())
            }
            Status::Downloading { received, total } if self.asked => {
                let mut progress = Notification::progress(t("web_engine.downloading_title"))
                    .with_detail(downloaded(received, total));
                // A size not known: the bar sweeps instead of standing at 0 %.
                if total > 0 {
                    progress = progress.with_progress(received as f32 / total as f32);
                }
                ours(progress.with_action(t("web_engine.stop"), STOP))
            }
            Status::Unpacking if self.asked => {
                ours(Notification::progress(t("web_engine.unpacking")))
            }
            Status::Installed { version, .. } if self.asked => {
                self.asked = false;
                self.notification = None;
                ours(
                    Notification::success(t("web_engine.ready_title"))
                        .with_detail(tr!("web_engine.ready_detail", version = version.as_str())),
                )
            }
            Status::Failed(failure) if self.asked => {
                self.asked = false;
                let detail = failure_text(failure);
                ours(
                    Notification::warning(t("web_engine.failed_title"))
                        .with_detail(detail)
                        .with_action(t("web_engine.retry"), DOWNLOAD),
                )
            }
            // Stopped by the user: its notification goes (a new one for the next try).
            Status::Missing if self.asked => {
                self.asked = false;
                self.notification = None;
                Telling::Dismiss(id)
            }
            _ => Telling::Nothing,
        }
    }
}

/// How a look for a newer engine the user asked for ended, as they're told it (`status`:
/// the one installed now).
pub(crate) fn checked(updated: Updated, status: &Status) -> Notification {
    match updated {
        Updated::Newer(version) => Notification::success(t("web_engine.updated_title"))
            .with_detail(tr!("web_engine.updated_detail", version = version.as_str())),
        Updated::UpToDate | Updated::UpToDateForThisApp => {
            let up_to_date = Notification::info(t("web_engine.up_to_date_title"));
            // A newer engine waits for a newer app: said, never "the newest there is".
            let detail = if updated == Updated::UpToDateForThisApp {
                "web_engine.up_to_date_for_app_detail"
            } else {
                "web_engine.up_to_date_detail"
            };
            match status {
                Status::Installed { version, .. } => {
                    up_to_date.with_detail(tr!(detail, version = version.as_str()))
                }
                _ => up_to_date,
            }
        }
        Updated::Failed(failure) => Notification::warning(t("web_engine.update_failed_title"))
            .with_detail(failure_text(failure))
            .with_action(t("web_engine.retry"), CHECK),
    }
}

/// What the user is told of why the last try failed: its kind, in their language (never a
/// path, an address or the system's own message).
pub(crate) fn failure_text(failure: Failure) -> String {
    t(match failure {
        Failure::Offline => "web_engine.offline",
        Failure::NoDataFolder => "web_engine.failure_no_data_folder",
        Failure::NoPackage => "web_engine.failure_no_package",
        Failure::Untrusted => "web_engine.failure_untrusted",
        Failure::Damaged => "web_engine.failure_damaged",
        Failure::Server => "web_engine.failure_server",
        Failure::Disk => "web_engine.failure_disk",
    })
}

/// How much of the download came: "of" its size when it's known, else only what came.
pub(crate) fn downloaded(received: u64, total: u64) -> String {
    if total == 0 {
        return tr!("web_engine.downloading_received", received = i18n::bytes(received));
    }
    tr!(
        "web_engine.downloading_detail",
        received = i18n::bytes(received),
        total = i18n::bytes(total)
    )
}

/// The offer: what the engine is, how big, that it's once; Download and Not Now.
pub(crate) fn offer() -> Notification {
    Notification::info(t("web_engine.offer_title"))
        .with_detail(tr!(
            "web_engine.offer_detail",
            download = DOWNLOAD_MB as i64,
            installed = INSTALLED_MB as i64
        ))
        .with_action(t("web_engine.download"), DOWNLOAD)
        .with_action(t("web_engine.not_now"), NOT_NOW)
        .with_timeout(workbench_model::Timeout::Never)
}

/// The download asked for by the user: its progress told from now on (as it was, if one was
/// under way already and nothing new started).
pub(crate) fn download() {
    let before = told(|t| std::mem::replace(&mut t.asked, true));
    if !service::start() {
        told(|t| t.asked = before);
    }
}

/// [`DOWNLOAD`]: the engine downloaded (or tried again), its progress told.
pub(crate) struct Download;

impl CommandHandler for Download {
    fn enabled(&self, _host: &dyn WorkbenchHost) -> bool {
        matches!(service::status(), Status::Missing | Status::Failed(_))
    }

    fn run(&self, _host: &mut dyn WorkbenchHost) -> bool {
        download();
        true
    }
}

/// [`NOT_NOW`]: the offer not made again (saved, and said once it is); its notification
/// goes.
pub(crate) struct NotNow;

impl CommandHandler for NotNow {
    fn run(&self, host: &mut dyn WorkbenchHost) -> bool {
        let saved = host.user_settings().is_some_and(settings::decline);
        if let Some(id) = told(|t| t.notification.take()) {
            app_wide::post_dismiss(id);
        }
        // "Not offered again" only once it's kept (this run doesn't offer it again anyway).
        if saved {
            app_wide::post(Notification::info(t("web_engine.declined")));
        }
        true
    }
}

/// [`STOP`]: the download under way stopped.
pub(crate) struct Stop;

impl CommandHandler for Stop {
    fn enabled(&self, _host: &dyn WorkbenchHost) -> bool {
        service::status().busy()
    }

    fn run(&self, _host: &mut dyn WorkbenchHost) -> bool {
        service::stop();
        true
    }
}

/// [`CHECK`]: a newer engine looked for (and downloaded) now.
pub(crate) struct Check;

impl CommandHandler for Check {
    fn enabled(&self, _host: &dyn WorkbenchHost) -> bool {
        matches!(service::status(), Status::Installed { .. }) && !service::updating()
    }

    /// The look said in a notification only once it started, that notification then telling
    /// how it ended.
    fn run(&self, _host: &mut dyn WorkbenchHost) -> bool {
        if !service::start() {
            return true;
        }
        let id = told(|t| {
            t.checking = true;
            *t.notification.get_or_insert_with(NotificationId::new)
        });
        // Shown where the user asked (brought from another window showing it): how the
        // look ended replaces it there.
        app_wide::post_brought(Notification::info(t("web_engine.checking")).with_id(id));
        true
    }
}

/// [`REMOVE`]: the engine removed (its versions no engine runs from, then the pages'
/// storage); pages are the system's until it's downloaded again.
pub(crate) struct Remove;

impl CommandHandler for Remove {
    fn enabled(&self, _host: &dyn WorkbenchHost) -> bool {
        matches!(service::status(), Status::Installed { .. } | Status::Failed(_))
            && !service::updating()
    }

    /// Said only when it's done (never while a download or an update is under way).
    fn run(&self, _host: &mut dyn WorkbenchHost) -> bool {
        if service::remove() {
            app_wide::post(Notification::info(t("web_engine.removed")));
        }
        true
    }
}
