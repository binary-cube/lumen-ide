//! Downloading the chosen folder (the wizard's use case, on its worker), its progress
//! counted: listed, planned, transferred in parallel, then the manifest, the secret and the
//! connection kept.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use remote::Mode;
use remote::application::{Connector, Direction, Run, apply, list_remote, plan};
use remote::manifest::Manifest;

use super::wizard::{Downloaded, Failure};
use crate::config::{self, Saved};
use crate::session;

/// A download asked: the connection, its new secret (if any), how the server is reached, the
/// progress counted (files done, files in all), its stop, who to wake as files come.
pub(crate) struct Download<'a> {
    pub saved: &'a Saved,
    pub secret: Option<remote::Secret>,
    pub connector: &'a dyn Connector,
    pub progress: &'a (AtomicUsize, AtomicUsize),
    pub cancel: &'a AtomicBool,
    pub wake: &'a (dyn Fn() + Sync),
}

/// The download itself (a background thread): listed, planned, transferred in parallel,
/// then the manifest, the secret and the connection kept.
pub(crate) fn download(asked: Download<'_>) -> Downloaded {
    let Download { saved, secret, connector, progress, cancel, wake } = asked;
    // The secret first: if it can't be kept, nothing is downloaded for nothing.
    if let Some(secret) = &secret {
        config::secret_store(saved)
            .set(&saved.connection.id, secret.expose())
            .map_err(Failure::Secret)?;
    }
    // On the server: nothing comes down now (files are brought when opened); the server
    // answered, the local folder is made, the connection kept.
    if saved.connection.mode == Mode::OnDemand {
        drop(connector.connect()?);
        config::make_data_dir(&saved.local).map_err(|e| Failure::Save(e.to_string()))?;
        session::save_manifest(&saved.local, &Manifest::default());
        config::save(saved).map_err(|e| Failure::Save(e.to_string()))?;
        return Ok((saved.local.clone(), 0, 0));
    }
    let mut fs = connector.connect()?;
    let remote = list_remote(&saved.connection, fs.as_mut(), &|| cancel.load(Ordering::Relaxed))?;
    drop(fs);
    let local = session::local_copy(&saved.local);
    let mut manifest = Manifest::default();
    let here = remote::application::LocalFiles::list(&local);
    let changes =
        plan((&saved.connection, &manifest), (&here, &remote), (Direction::Pull, &|_| None));
    progress.1.store(changes.len(), Ordering::Relaxed);
    let run = Run {
        workers: crate::settings::defaults().limits.downloads,
        retry: saved.connection.retry.unwrap_or_default(),
        now: &session::now,
        on_transfer: &|_| {
            progress.0.fetch_add(1, Ordering::Relaxed);
            wake();
        },
        on_bytes: &|action, n| session::count(&session::OPENING.1, action, n),
        cancelled: &|| cancel.load(Ordering::Relaxed),
        parallel: &session::threads,
        pause: &std::thread::sleep,
    };
    let done = apply((&changes, connector), (&local, &mut manifest, &run));
    let failed = done.iter().filter(|t| t.error.is_some()).count();
    session::save_manifest(&saved.local, &manifest);
    config::save(saved).map_err(|e| Failure::Save(e.to_string()))?;
    Ok((saved.local.clone(), done.len() - failed, failed))
}
