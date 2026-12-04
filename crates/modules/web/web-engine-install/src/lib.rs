//! The app's web engine (Chromium, plan 99) offered, downloaded and kept up to date, as a
//! module. The app draws web pages with it once it's there; until then they are the
//! system's. The first time a page wants it (the app says so through the engine's install,
//! `web_engine::install::service::want`), the download is offered once — what it is, how
//! big, that it's once — in a notification with Download and Not Now; Not Now is kept, and
//! the download stays in Settings › Web Engine. Its progress goes in the same notification.
//! Once a run, a minute after the first window opens, a newer engine is looked for and
//! downloaded in the background (the one in use stays until the engine starts again), when
//! the user lets it.
//!
//! The install's state is the engine's (`web_engine::install::service`, one for every
//! window); a change is seen by the first window that looks, and told the whole app
//! (`workbench_model::app_wide`): it shows on the window the user is in, a notification
//! updated in place staying on the window showing it.

pub mod settings;

use kernel::sync::Locked;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use command_model::{CommandId, CommandSpec};
use extensions::{Module, ModuleContext, ModuleError, ModuleId, ModuleManifest};
use i18n::{t, tr};
use web_engine::install::service::{self, Failure, Status, Updated};
use workbench_model::{
    CommandContribution, CommandHandler, ModuleThreads, Notification, NotificationId,
    ProjectContext, ProjectService, SettingsContribution, WorkbenchHost, app_wide,
};

static MANIFEST: ModuleManifest = ModuleManifest {
    id: ModuleId::new_static("tools.web_engine"),
    name: "Web Engine",
    description: "Offers, downloads and keeps up to date the engine the app draws web pages with",
    depends_on: &[],
    info: extensions::ModuleInfo { icon: ICON, ..extensions::ModuleInfo::BUILT_IN },
};

/// Download the engine (or try again).
pub const DOWNLOAD: CommandId = CommandId("web_engine.download");
/// The offer not made again (it stays in Settings).
pub const NOT_NOW: CommandId = CommandId("web_engine.not_now");
/// The download under way stopped (what came is kept, resumed next time).
pub const STOP: CommandId = CommandId("web_engine.stop");
/// A newer engine looked for now.
pub const CHECK: CommandId = CommandId("web_engine.check");
/// The engine removed from the disk (downloaded again when wanted).
pub const REMOVE: CommandId = CommandId("web_engine.remove");
/// Its icon (the built-in `globe`).
pub const ICON: &str = "globe";

/// The engine's download as it's published (MB, rounded up): told before it's asked for.
pub const DOWNLOAD_MB: u32 = 100;
/// …and what it takes on the disk once unpacked.
pub const INSTALLED_MB: u32 = 300;

/// How long after the first window opens a newer engine is looked for.
const UPDATE_AFTER: Duration = Duration::from_secs(60);

/// A command contributed: its id, its label (the locales' fallback), what it does.
type Command = (CommandId, &'static str, Arc<dyn CommandHandler>);

#[derive(Debug, Default)]
pub struct WebEngineModule;

impl Module for WebEngineModule {
    fn manifest(&self) -> &ModuleManifest {
        &MANIFEST
    }

    fn activate(&self, ctx: &mut ModuleContext<'_>) -> Result<(), ModuleError> {
        let commands: [Command; 5] = [
            (DOWNLOAD, "Download the Web Engine", Arc::new(Download)),
            (NOT_NOW, "Don't Offer the Web Engine Again", Arc::new(NotNow)),
            (STOP, "Stop the Web Engine's Download", Arc::new(Stop)),
            (CHECK, "Check for a Newer Web Engine", Arc::new(Check)),
            (REMOVE, "Remove the Web Engine", Arc::new(Remove)),
        ];
        for (id, label, handler) in commands {
            ctx.contribute(CommandContribution {
                spec: CommandSpec { id, label, menu: None, shortcuts: &[] },
                icon: Some(ICON),
                handler,
            });
        }
        ctx.contribute::<Arc<dyn ProjectService>>(Arc::new(Announcer));
        ctx.contribute::<Arc<dyn SettingsContribution>>(Arc::new(
            settings::WebEngineSettings::default(),
        ));
        ctx.contribute(ModuleThreads(&[service::THREAD, UPDATE_THREAD]));
        Ok(())
    }
}

// Its texts: `locales/{ro,en}.toml`.
i18n::module_texts!();

mod announce;
#[cfg(test)]
#[path = "../tests/unit/lib.rs"]
mod tests;
pub(crate) use announce::*;
