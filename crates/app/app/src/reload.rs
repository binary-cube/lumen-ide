//! The modules applied without leaving the process: the windows' apps closed as Quit closes
//! them, the old load's modules stopped ([`extensions::Module::deactivate`]), a new load
//! made on a worker from the settings' choice, then each window given a new app from it and
//! its project reopened with its tabs — as a start makes them, so nothing a window derives
//! from a load is kept up to date by hand. The system's windows, the GPU, the fonts and the
//! session stay.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError};

use crate::modules::LanguageSupport;
use crate::themes::Themes;

/// A new load on its way: what the worker sends back.
pub(crate) struct Reloading {
    received: Receiver<(LanguageSupport, Themes)>,
    started: std::time::Instant,
}

/// What a poll of [`Reloading`] says.
pub(crate) enum Polled {
    /// Still loading.
    Waiting,
    /// The new load (its modules registered, its themes read).
    Done(Box<(LanguageSupport, Themes)>),
    /// The worker went without an answer: the app keeps nothing to apply.
    Failed,
}

impl Reloading {
    /// The old load's modules stopped, then the new one made on the loader's thread from
    /// the modules chosen in the settings; `wake` wakes the loop once it's there.
    pub(crate) fn start(old: &LanguageSupport, wake: Option<Arc<dyn Fn() + Send + Sync>>) -> Self {
        old.manager.stop();
        let (send, received) = std::sync::mpsc::channel();
        let spawned =
            std::thread::Builder::new().name(crate::MODULE_LOADER.into()).spawn(move || {
                // Woken however the load ends (a module panicking too: then it's seen gone).
                let mut woken = Woken { send: Some(send), wake };
                let loaded = load();
                if let Some(send) = woken.send.take() {
                    let _ = send.send(loaded);
                }
            });
        if let Err(e) = spawned {
            tracing::error!(error = %e, "can't start loading the modules again");
        }
        Self { received, started: std::time::Instant::now() }
    }

    pub(crate) fn poll(&self) -> Polled {
        match self.received.try_recv() {
            Ok(load) => {
                tracing::info!(elapsed = ?self.started.elapsed(), "the modules loaded again");
                Polled::Done(Box::new(load))
            }
            Err(TryRecvError::Empty) => Polled::Waiting,
            Err(TryRecvError::Disconnected) => Polled::Failed,
        }
    }
}

/// The load's way back, waking the loop as it goes however the worker ends: its sender let
/// go first (a panic is then seen as the worker gone), then the wake.
struct Woken {
    send: Option<std::sync::mpsc::Sender<(LanguageSupport, Themes)>>,
    wake: Option<Arc<dyn Fn() + Send + Sync>>,
}

impl Drop for Woken {
    fn drop(&mut self) {
        drop(self.send.take());
        if let Some(wake) = &self.wake {
            wake();
        }
    }
}

/// A load from the settings' choice, with its themes: what a start makes.
pub(crate) fn load() -> (LanguageSupport, Themes) {
    let (support, _) = crate::modules::load(&crate::modules::selection_from_settings());
    let themes = Themes::load(&support.themes);
    (support, themes)
}

/// What the whole process takes from a load, once it's the one in use: the grammars for
/// code outside the documents, and the environment looked at in the background (the
/// languages' levels: opening a project never waits for it; the windows take the levels
/// found once it's done, `levels::warmed`). The modules' data read ahead is
/// `manager.start()`, once a window is coming.
pub(crate) fn settle(support: &Arc<LanguageSupport>) {
    crate::snippets::Snippets::register(Arc::clone(support));
    let warm = Arc::clone(support);
    let _ = std::thread::Builder::new().name("level-detect".into()).spawn(move || {
        for intel in &warm.intelligence {
            intel.warm();
        }
        crate::levels::warmed();
    });
}

#[cfg(test)]
#[path = "../tests/unit/reload.rs"]
mod tests;
