//! A data view started: its source opened, the console beside it, its window woken.

use super::*;

impl DataView {
    /// The configured source it shows (a file kept as one too), when it writes SQL: only
    /// those have query consoles.
    pub(crate) fn console_source(&self) -> Option<database::DataSource> {
        let open = self.data.model().opened()?;
        let source = match &self.source {
            Some((id, _)) => open.sessions.catalog().get(*id)?,
            None => crate::diagram::configured(
                &open.sessions,
                open.worker.source().id,
                Some(&self.path),
            )?,
        };
        crate::console::has_sql(&open.sessions, &source).then_some(source)
    }

    /// Its source has query consoles (kept for the catalog's generation).
    pub(crate) fn has_console(&mut self) -> bool {
        let Some(generation) =
            self.data.model().opened().map(|o| o.sessions.catalog().generation())
        else {
            return false;
        };
        match self.console_cache {
            Some((g, has)) if g == generation => has,
            _ => {
                let has = self.console_source().is_some();
                self.console_cache = Some((generation, has));
                has
            }
        }
    }

    /// A query console of its source, on table `row` (none: the one shown), opened by the
    /// consoles' command (`new`: a new one).
    pub(super) fn console(&mut self, row: Option<usize>, new: bool) -> bool {
        let Some(source) = self.console_source() else { return false };
        let Some(open) = self.data.model().opened() else { return false };
        let table = row
            .or(self.selected)
            .and_then(|i| self.data.model().tables.get().get(i))
            .map(|t| t.table.clone());
        let schema = table.as_ref().and_then(|t| t.schema.clone());
        let asked = crate::console::ConsoleAsk {
            schema,
            table,
            new,
            ..crate::console::ConsoleAsk::of(source.id)
        };
        let id = crate::console::ask(&open.sessions, asked);
        self.action = Some(ViewerAction::RunCommand(id.to_owned()));
        true
    }

    pub(super) fn wake(&self) -> Arc<dyn Fn() + Send + Sync> {
        self.waker.waker()
    }

    /// Opens a configured source (the first paint): through its project's sessions.
    pub(super) fn start_source(&mut self, id: database::DataSourceId) {
        let Some(sessions) = self.project.and_then(crate::sessions::sessions) else {
            self.data.send(TableMessage::Failed(i18n::t("datasources.project_closed")));
            self.data.drain();
            return;
        };
        let worker = match sessions.source_worker(id) {
            Ok(worker) => worker,
            Err(e) => {
                self.data.send(TableMessage::Failed(message(&e)));
                self.data.drain();
                return;
            }
        };
        let cheap = self.cheap_file(&sessions, &worker);
        let wake = self.wake();
        let watches = vec![self.watch_structure(&sessions, id)];
        let client = worker.client(Arc::clone(&wake));
        let asked = OpenedAsk { sessions, worker, client, lease: None, watches, file: None, cheap };
        self.data.set_waker(&Some(wake));
        self.data.send(TableMessage::Open(Box::new(asked)));
        self.data.drain();
    }

    /// Opens the file's source (the first paint): the project's sessions, else its own.
    pub(super) fn start(&mut self) {
        if self.data.model().opened().is_some() || self.error().is_some() {
            return;
        }
        if let Some((id, _)) = &self.source {
            let id = *id;
            self.start_source(id);
            return;
        }
        if self.path.as_os_str().is_empty() {
            // A source's view not told which yet.
            return;
        }
        let sessions = self.project.and_then(crate::sessions::sessions).unwrap_or_else(|| {
            let root = self.path.parent().unwrap_or(Path::new("")).to_path_buf();
            let sessions =
                Sessions::new((ProjectId::new(), &root), (EventBus::new(), Runtime::pool()), None);
            sessions.set_load_drivers(self.drivers.clone());
            sessions
        });
        let mut options = Vec::new();
        if self.files.text {
            options.push((db_option_sample(), crate::settings::csv_sample().to_string()));
        }
        let (worker, lease) = match sessions.open_file(&self.path, &self.files.driver, &options) {
            Ok(opened) => opened,
            Err(e) => {
                self.data.send(TableMessage::Failed(message(&e)));
                self.data.drain();
                return;
            }
        };
        let wake = self.wake();
        let client = worker.client(Arc::clone(&wake));
        // The disk's changes of the file (or of a SQLite file's journal), and the source's
        // structure changed (its tables, a table's columns): read again.
        let watches = vec![
            watch_file((&sessions, &self.path), (self.data.inbox(), &wake)),
            self.watch_structure(&sessions, worker.source().id),
        ];
        let cheap = self.cheap_file(&sessions, &worker);
        let file = Some(self.path.clone());
        let asked =
            OpenedAsk { sessions, worker, client, lease: Some(lease), watches, file, cheap };
        self.data.set_waker(&Some(wake));
        self.data.send(TableMessage::Open(Box::new(asked)));
        self.data.drain();
    }

    /// The source's structure changed (here, or in another view of it): told to the model.
    fn watch_structure(&self, sessions: &Sessions, id: database::DataSourceId) -> Subscription {
        let (inbox, wake) = (self.data.inbox(), self.wake());
        sessions.events().subscribe(move |e: &database::events::DataChanged| {
            if e.source == id && e.structure {
                let _ = inbox.send(TableMessage::Restructured);
                wake();
            }
        })
    }

    /// The file whose size says every table may be counted exactly: an SQL file (a SQLite
    /// one; a CSV file's one table is counted by its grid). Its size is read in the
    /// background, never here.
    fn cheap_file(&self, sessions: &Sessions, worker: &SessionWorker) -> Option<PathBuf> {
        let source = worker.source();
        if self.files.text || !source.capabilities.file_based || source.dialect.is_none() {
            return None;
        }
        match &self.source {
            Some((id, _)) => sessions.file_of(*id),
            None => self.file().map(Path::to_path_buf),
        }
    }
}
