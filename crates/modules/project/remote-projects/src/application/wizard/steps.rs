//! The wizard's steps: signing in (or only testing), editing a saved connection, a field
//! typed in (what follows it), back, stop, the download and the save asked, and how they
//! ended.

use super::*;

impl Wizard {
    pub(super) fn sign_in(&mut self, write: &mut Write, form: &Form, test: bool) {
        // The fingerprint shown: going on trusts it.
        if let Some(fingerprint) = self.unknown.get().clone() {
            self.unknown.set(write, None);
            self.accepted = Some(fingerprint);
        }
        let connector = match self.browsing_connector(form) {
            Ok(c) => c,
            Err(invalid) => return self.reject(write, invalid),
        };
        self.invalid.set_if_changed(write, None);
        self.close_session(write);
        self.sessions += 1;
        self.opening = Some(connector);
        self.ask(write, Request::Home);
        self.testing.set(write, test && *self.waiting.get() > 0);
        self.say(write, t("remote.testing"), Said::Neutral);
        self.asked.count.update(write, |n| *n += 1);
    }

    pub(super) fn edit(&mut self, write: &mut Write, saved: Saved) {
        let c = &saved.connection;
        let auth = match &c.auth {
            Auth::Password => AuthKind::Password,
            Auth::Key { .. } => AuthKind::Key,
            Auth::Agent => AuthKind::Agent,
        };
        let key = match &c.auth {
            Auth::Key { path } => path.display().to_string(),
            _ => String::new(),
        };
        let name = saved.local.file_name().map(|n| n.to_string_lossy().into_owned());
        self.fill(
            write,
            vec![
                (Field::Host, c.host.clone()),
                (Field::Port, c.port.to_string()),
                (Field::User, c.user.clone()),
                (Field::Secret, String::new()),
                (Field::Key, key),
                (Field::Name, name.unwrap_or_default()),
                (Field::Label, c.name.clone()),
                (Field::Local, saved.local.display().to_string()),
                (Field::Path, c.root.clone()),
            ],
        );
        self.choices.set(
            write,
            Choices {
                protocol: c.protocol,
                auth,
                mode: c.mode,
                uploads: c.uploads,
                downloads: c.downloads,
                moves: c.moves,
                auto_upload: c.auto_upload,
                saved_in: c.saved_in,
                secrets_in: c.secrets_in,
                write_as: c.write_as.clone(),
            },
        );
        self.root.set(write, c.root.clone());
        self.current.set(write, c.root.clone());
        // Git's folder and the project's data always stay out: not listed as choices.
        let excluded = c
            .excluded
            .iter()
            .filter(|e| *e != ".git" && *e != kernel::brand::PROJECT_DIR)
            .cloned()
            .collect();
        self.excluded.set(write, excluded);
        self.connection_id.clone_from(&c.id);
        self.typed.set(write, Typed { local: true, name: true, label: true });
        self.step.set(write, Step::Connection);
        self.status.set(write, None);
        self.invalid.set(write, None);
        // Its kept password read in the background (never with the agent: it has none).
        self.kept_secret = None;
        self.asked.secret = (c.auth != Auth::Agent).then(|| saved.clone());
        self.asked.count.update(write, |n| *n += 1);
        self.editing.set(write, Some(saved));
    }

    pub(super) fn edited(&mut self, write: &mut Write, field: Field, form: &Form) {
        if *self.invalid.get() == Some(field) {
            self.invalid.set(write, None);
        }
        match field {
            Field::Name => {
                self.typed.update(write, |t| t.name = true);
                let name = form.value(Field::Name);
                let typed = *self.typed.get();
                let mut texts = Vec::new();
                if !typed.local {
                    texts.push((Field::Local, default_local(&name)));
                }
                if !typed.label {
                    texts.push((Field::Label, name));
                }
                if !texts.is_empty() {
                    self.fill(write, texts);
                }
            }
            Field::Label => self.typed.update(write, |t| t.label = true),
            Field::Local => {
                self.typed.update(write, |t| t.local = true);
                self.asked.folders = Some(form.value(Field::Local));
                self.asked.count.update(write, |n| *n += 1);
            }
            Field::Path => {}
            _ => self.unknown.set_if_changed(write, None),
        }
    }

    pub(super) fn back(&mut self, write: &mut Write) {
        let step = match self.step.get() {
            Step::Connection | Step::Folder => Step::Connection,
            Step::Contents => Step::Folder,
        };
        self.step.set(write, step);
        self.status.set(write, None);
        self.local_folders.set(write, None);
        if step == Step::Connection {
            self.close_session(write);
            self.server_folders.set(write, HashMap::new());
        }
    }

    pub(super) fn stop(&mut self, write: &mut Write) {
        if self.downloading {
            self.cancel.store(true, Ordering::Relaxed);
        }
        if *self.waiting.get() > 0 {
            self.waiting.set(write, 0);
            self.testing.set_if_changed(write, false);
            // Still connecting: that session is dropped (a new one on Continue).
            if *self.step.get() == Step::Connection {
                self.close_session(write);
            }
        }
        self.say(write, t("remote.stopped"), Said::Neutral);
    }

    pub(super) fn connect(&mut self, write: &mut Write, form: &Form) {
        let (saved, secret) = match self.saved(form) {
            Ok(s) => s,
            Err(invalid) => return self.reject(write, invalid),
        };
        if self.downloading {
            return;
        }
        // The browsing session closed first: one connection less for the server to count.
        self.close_session(write);
        self.downloading = true;
        self.asked.download = Some((saved, secret));
        self.asked.count.update(write, |n| *n += 1);
        self.say(write, t("remote.downloading"), Said::Neutral);
    }

    pub(super) fn save(&mut self, write: &mut Write, form: &Form) {
        let Some(original) = self.editing.get().clone() else { return };
        if self.busy() {
            return;
        }
        let (saved, secret) = match self.saved(form) {
            Ok(s) => s,
            Err(invalid) => return self.reject(write, invalid),
        };
        self.invalid.set_if_changed(write, None);
        self.saving = true;
        self.asked.save = Some((original, saved, secret));
        self.asked.count.update(write, |n| *n += 1);
        self.say(write, t("remote.saving"), Said::Neutral);
    }

    pub(super) fn downloaded(&mut self, write: &mut Write, outcome: Downloaded) {
        self.downloading = false;
        match outcome {
            Ok((local, done, failed)) => {
                let message = if failed == 0 {
                    tr!("remote.downloaded", count = done)
                } else {
                    tr!("remote.downloaded_failed", count = done, failed = failed)
                };
                self.say(write, message, Said::Success);
                // The local copy opens as the project.
                self.ended.set(write, Some(Ended::Opened(local)));
            }
            Err(Failure::Remote(e)) => self.failed(write, e),
            Err(Failure::Secret(why)) => {
                self.say(write, tr!("remote.error_secret", reason = why.as_str()), Said::Danger);
            }
            Err(Failure::Save(why)) => {
                self.say(write, tr!("remote.error_save", reason = why.as_str()), Said::Danger);
            }
        }
    }

    pub(super) fn kept(&mut self, write: &mut Write, outcome: Kept) {
        self.saving = false;
        match outcome {
            Ok((saved, secret)) => {
                let key = if session::reconnect_later(saved, secret) {
                    "remote.saved_reconnecting"
                } else {
                    "remote.saved"
                };
                self.say(write, t(key), Said::Success);
                self.ended.set(write, Some(Ended::Closed));
            }
            Err(config::Unsaved::Secret(why)) => {
                self.say(write, tr!("remote.error_secret", reason = why.as_str()), Said::Danger);
            }
            Err(config::Unsaved::Save(why)) => {
                self.say(write, tr!("remote.error_save", reason = why.as_str()), Said::Danger);
            }
        }
    }
}
