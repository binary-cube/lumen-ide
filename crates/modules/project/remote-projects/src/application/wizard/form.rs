//! The wizard's form read into a connection, or why it can't be: the server, the port, the
//! user, the key checked first; editing, what isn't on the form kept as it was.

use super::*;

/// What the text fields hold, as typed (the view's controls), given with what needs them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Form {
    texts: Vec<(Field, String)>,
}
impl Form {
    pub fn new(texts: impl IntoIterator<Item = (Field, String)>) -> Self {
        Self { texts: texts.into_iter().collect() }
    }

    /// `field`'s text as typed (untrimmed: a password keeps its spaces).
    pub fn raw(&self, field: Field) -> &str {
        self.texts.iter().find(|(f, _)| *f == field).map_or("", |(_, t)| t.as_str())
    }

    /// `field`'s text, trimmed.
    pub fn value(&self, field: Field) -> String {
        self.raw(field).trim().to_owned()
    }
}
/// Why the form can't be used as typed: the field to fix (marked), and what to tell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invalid {
    pub field: Option<Field>,
    pub why: String,
}
impl Invalid {
    fn at(field: Field, key: &str) -> Self {
        Self { field: Some(field), why: t(key) }
    }
}
/// Editing with the password left empty: the kept secret, read from where it's kept each
/// time it connects (never held by the form).
struct KeptSecret {
    saved: Saved,
    /// Where it was kept (its identity, its store).
    original: Saved,
    accepted: Option<String>,
    connectors: Connectors,
    stores: Stores,
}
impl Connector for KeptSecret {
    fn connect(&self) -> Result<Box<dyn RemoteFs>, RemoteError> {
        let secret = (self.stores)(&self.original).get(&self.original.connection.id);
        (self.connectors)(&self.saved, secret, self.accepted.clone()).connect()
    }
}

impl Wizard {
    /// The connection as typed (the server's folder: `root`), with its secret — checked
    /// first: the server, the port, the user, the key.
    pub(crate) fn connection(
        &self,
        form: &Form,
        root: &str,
    ) -> Result<(Saved, Option<Secret>), Invalid> {
        let choices = self.choices.get();
        let host = form.value(Field::Host);
        let user = form.value(Field::User);
        if host.is_empty() {
            return Err(Invalid::at(Field::Host, "remote.form_incomplete"));
        }
        if host.contains(char::is_whitespace) || host.contains('/') {
            return Err(Invalid::at(Field::Host, "remote.invalid_host"));
        }
        let port = match form.value(Field::Port) {
            typed if typed.is_empty() => choices.protocol.default_port(),
            typed => match typed.parse::<u16>() {
                Ok(port) if port > 0 => port,
                _ => return Err(Invalid::at(Field::Port, "remote.invalid_port")),
            },
        };
        if user.is_empty() {
            return Err(Invalid::at(Field::User, "remote.form_incomplete"));
        }
        let auth = match (choices.auth, choices.protocol != Protocol::Sftp) {
            (_, true) | (AuthKind::Password, _) => Auth::Password,
            (AuthKind::Key, _) if form.value(Field::Key).is_empty() => {
                return Err(Invalid::at(Field::Key, "remote.invalid_key"));
            }
            (AuthKind::Key, _) => Auth::Key { path: PathBuf::from(form.value(Field::Key)) },
            (AuthKind::Agent, _) => Auth::Agent,
        };
        let name = match form.value(Field::Label) {
            label if label.is_empty() => form.value(Field::Name),
            label => label,
        };
        let mut excluded = vec![".git".to_owned(), kernel::brand::PROJECT_DIR.to_owned()];
        excluded.extend(self.excluded.get().iter().cloned());
        // Editing: what isn't on the form stays as it was (its retries, the certificates
        // trusted, its local copy).
        let original = self.editing.get().as_ref();
        let mut trusted: Vec<String> = original.map(|o| o.trusted.clone()).unwrap_or_default();
        trusted.extend(
            self.accepted.iter().filter(|a| !trusted.contains(a)).cloned().collect::<Vec<_>>(),
        );
        let connection = Connection {
            id: self.connection_id.clone(),
            name: if name.is_empty() { host.clone() } else { name },
            protocol: choices.protocol,
            host,
            port,
            user,
            auth,
            root: root.to_owned(),
            mode: choices.mode,
            excluded,
            saved_in: choices.saved_in,
            secrets_in: choices.secrets_in,
            retry: original.and_then(|o| o.connection.retry),
            uploads: choices.uploads,
            downloads: choices.downloads,
            moves: choices.moves,
            auto_upload: choices.auto_upload,
            write_as: if self.owners_changeable() {
                choices.write_as.clone()
            } else {
                WriteAs::Server
            },
        };
        let secret = Secret::new(form.raw(Field::Secret));
        // The kept one, as read: not a new one (it stays where it is, read when connecting).
        let secret =
            if self.kept_secret.as_ref() == Some(&secret) { Secret::default() } else { secret };
        let local = match original {
            Some(o) => o.local.clone(),
            None => PathBuf::from(form.value(Field::Local)),
        };
        let saved = Saved { connection, local, trusted };
        Ok((saved, (!secret.is_empty()).then_some(secret)))
    }
    /// The whole connection, ready to download (step 3) or to keep (editing).
    pub(crate) fn saved(&self, form: &Form) -> Result<(Saved, Option<Secret>), Invalid> {
        let root = self.root.get().clone();
        let (saved, secret) = self.connection(form, &root)?;
        if !root.starts_with('/') {
            return Err(Invalid { field: None, why: t("remote.invalid_path") });
        }
        if form.value(Field::Name).is_empty() {
            return Err(Invalid::at(Field::Name, "remote.form_incomplete"));
        }
        if saved.local.as_os_str().is_empty() {
            return Err(Invalid::at(Field::Local, "remote.form_incomplete"));
        }
        Ok((saved, secret))
    }
    /// A connector for browsing (paths from the server's root). Editing with the password
    /// left empty: the kept one, read when it connects (on the browsing session's thread).
    pub(super) fn browsing_connector(&self, form: &Form) -> Result<Arc<dyn Connector>, Invalid> {
        let (saved, secret) = self.connection(form, "/")?;
        let accepted = self.accepted.clone();
        Ok(match (self.editing.get(), secret) {
            (Some(original), None) if saved.connection.auth != Auth::Agent => {
                Arc::new(KeptSecret {
                    saved,
                    original: original.clone(),
                    accepted,
                    connectors: self.connectors,
                    stores: self.stores,
                })
            }
            (_, secret) => (self.connectors)(&saved, secret, accepted),
        })
    }
}
