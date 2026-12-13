//! What the tree makes and changes: a collection named on its own row, a request made,
//! renamed, moved, copied or removed, written on a worker and the list read again at once.

use super::*;

/// A message for the user, as the tree's action.
fn notice(text: String) -> TreeAction {
    TreeAction::View(ViewerAction::WithHost(WithHost::once(move |host| {
        host.notify(workbench_model::Notification::error(text));
    })))
}

/// What a change found its request changed (or gone) meanwhile answers: nothing written,
/// the user told.
fn changed_outside() -> workbench_model::Completion {
    Box::new(|host: &mut dyn WorkbenchHost| {
        host.notify(workbench_model::Notification::error(t("http.changed_outside")))
    })
}

/// A request a write looks for in its file: by its block's fingerprint, else (its block
/// changed meanwhile: the editor beside wrote it) the one at its place with its name.
#[derive(Debug, Clone)]
pub(super) struct Sought {
    pub hash: u64,
    pub index: usize,
    pub label: String,
}

impl Sought {
    /// Request `index` of `listed`, as the list read it.
    fn of(listed: &collections::RequestFile, index: usize) -> Option<Self> {
        let found = listed.requests.get(index)?;
        Some(Self { hash: found.hash, index, label: found.label.clone() })
    }

    /// Its place in `text` now (`None`: gone, or changed past knowing).
    pub(super) fn in_text(&self, text: &str) -> Option<usize> {
        http_requests::draft::find_by_hash(text, self.hash).or_else(|| {
            let parsed = http_requests::parse(text);
            let there = parsed.requests.get(self.index)?;
            (there.label() == self.label).then_some(self.index)
        })
    }
}

/// A disk's failure as the user reads it (the error itself in the log).
fn unchanged(error: &std::io::Error) -> String {
    tracing::warn!(error = %error, "http request file not changed");
    t("http.file_unchanged")
}

impl RequestTree {
    /// Work for the host's worker writing `files` (absolute): what it gives back runs on
    /// the UI thread (the list read again first). Its owner runs it once nothing else
    /// writes those files.
    fn job(
        &mut self,
        files: Vec<PathBuf>,
        work: impl FnOnce() -> workbench_model::Completion + Send + 'static,
    ) {
        let inbox = self.work.inbox();
        let wrote = files.clone();
        let action = ViewerAction::WithHost(WithHost::once(move |host| {
            host.spawn(Box::new(move || {
                let then = work();
                inbox.send(ListingMessage::Wrote(wrote));
                then
            }));
        }));
        self.action = Some(TreeAction::Write { files, action });
    }

    /// A name to be typed for `naming` on its row (a new one's in its folder), `text` first
    /// in it (selected).
    pub(super) fn start_naming(&mut self, naming: Naming, text: &str) {
        let mut field = TextInput::new(text);
        field.select_all();
        self.restart_naming(naming, field);
    }

    /// The shared tree's field opened for `naming`, holding `field`.
    fn restart_naming(&mut self, naming: Naming, field: TextInput) {
        // The name takes the keys from the search: one caret only.
        self.typing = false;
        let list = match &naming {
            Naming::NewCollection { parent } => {
                self.collapsed.remove(&collections::collapse_key(parent));
                self.filtered();
                let top = parent.is_empty() || *parent == self.within;
                let item = NewItem {
                    under: (!top).then(|| RowKey::Folder(parent.clone())),
                    folder: true,
                    icon: RowIcon::Folder { name: "folder", color: self.palette.text_muted },
                    hint: t("http.collection_name"),
                };
                self.tree.0.begin_new(item);
                let list = self.tree.0.list_mut();
                if let Some(typed) = list.field_mut() {
                    *typed = field;
                }
                list
            }
            Naming::Rename { path } => self.edit_in_place(RowKey::Folder(path.clone()), field),
            Naming::RenameRequest { file, request, .. } => {
                self.edit_in_place(RowKey::Request(file.clone(), *request), field)
            }
        };
        list.set_edit_error(None);
        self.naming = Some(naming);
        self.typing = false;
    }

    /// Row `key` shown and its name typed in its place, `field` holding it.
    fn edit_in_place(
        &mut self,
        key: RowKey,
        field: TextInput,
    ) -> &mut ui_components::list_view::ListView<RowKey> {
        let source = requests!(self);
        self.tree.0.reveal(key.clone(), &source);
        let list = self.tree.0.list_mut();
        list.begin_edit_with(key, field);
        list
    }

    /// A new collection to be named, in `parent` (`None`: where the tree is: its own
    /// folder, or the project's collections).
    pub fn new_collection(&mut self, parent: Option<String>) {
        let parent = parent.unwrap_or_else(|| {
            if self.within.is_empty() {
                collections::COLLECTIONS.to_owned()
            } else {
                self.within.clone()
            }
        });
        self.start_naming(Naming::NewCollection { parent }, "");
    }

    pub(super) fn cancel_naming(&mut self) {
        self.naming = None;
        self.tree.0.list_mut().cancel_edit();
    }

    /// The name typed, done (Enter, or `settled`: the keyboard gone elsewhere, a press
    /// away). Not a name: asked again on Enter, given up when settled.
    pub(super) fn finish_naming(&mut self, settled: bool) {
        // The field taken whole: asked again, its caret and its undo stay.
        let field = self.tree.0.list_mut().field_mut().map(std::mem::take);
        self.tree.0.list_mut().cancel_edit();
        let (Some(naming), Some(field)) = (self.naming.take(), field) else { return };
        let typed = field.text().to_owned();
        let unchanged = match &naming {
            Naming::Rename { path } => collections::base_name(path) == typed.trim(),
            Naming::RenameRequest { label, .. } => label == typed.trim(),
            Naming::NewCollection { .. } => false,
        };
        if typed.trim().is_empty() || unchanged {
            return;
        }
        // Refused at once, from the list read (a name taken, not a folder's name): asked
        // again on Enter (the field kept, red, why in a tip under it), given up when settled
        // (told apart).
        if let Some(why) = self.refused(&naming, &typed) {
            if settled {
                self.action = Some(notice(why));
            } else {
                self.restart_naming(naming, field);
                self.tree.0.list_mut().set_edit_error(Some(why));
            }
            return;
        }
        // A request's name is any text on its line (it's written in its file, not a path).
        if let Naming::RenameRequest { file, request, hash, label } = naming {
            // Nowhere to write it (no project): nothing shown either.
            if self.root().is_none() {
                return;
            }
            let shown = typed.trim().replace(['\r', '\n'], " ");
            let renamed = Renamed::Request { file: file.clone(), request, label: shown };
            self.show_renamed(renamed);
            let sought = Sought { hash, index: request, label };
            self.rename_request(&file, sought, typed.trim());
            return;
        }
        let Some(name) = collections::valid_name(&typed) else { return };
        match naming {
            Naming::NewCollection { parent } => self.make_folder(&parent, &name),
            Naming::Rename { path } => {
                if self.root().is_none() {
                    return;
                }
                let to = match path.rsplit_once('/') {
                    Some((parent, _)) => format!("{parent}/{name}"),
                    None => name.clone(),
                };
                self.show_renamed(Renamed::Folder { from: path.clone(), to });
                self.rename(&path, &name);
            }
            Naming::RenameRequest { .. } => {}
        }
    }

    /// A new name shown at once, before it's written (the list keeps it until a read after
    /// its write has it from the disk).
    fn show_renamed(&mut self, renamed: Renamed) {
        // A folder keeps its folds (its own and those under it) and stays the one chosen.
        let chosen = match &renamed {
            Renamed::Folder { from, to } => {
                let old = collections::collapse_key(from);
                let moved: Vec<String> = self
                    .collapsed
                    .iter()
                    .filter_map(|k| {
                        let rest = k.strip_prefix(old.as_str())?;
                        (rest.is_empty() || rest.starts_with('/')).then(|| k.clone())
                    })
                    .collect();
                let new = collections::collapse_key(to);
                for key in moved {
                    self.collapsed.remove(&key);
                    self.collapsed.insert(format!("{new}{}", &key[old.len()..]));
                }
                Some(RowKey::Folder(to.clone()))
            }
            Renamed::Request { .. } => None,
        };
        self.work.send(ListingMessage::Renamed(renamed));
        self.work.drain();
        self.take_read();
        if let Some(key) = chosen {
            let source = requests!(self);
            self.tree.0.reveal(key, &source);
        }
    }

    /// Folder `name` made in `parent` (nothing else: no file, nothing opened).
    fn make_folder(&mut self, parent: &str, name: &str) {
        let Some(root) = self.root() else { return };
        let path = if parent.is_empty() { name.to_owned() } else { format!("{parent}/{name}") };
        let folder = root.join(&path);
        self.work.send(ListingMessage::Made(Made::Folder(path)));
        self.job(Vec::new(), move || {
            let made = if crate::files().exists(&folder) {
                Err(i18n::tr!("http.name_taken", name = folder.display().to_string().as_str()))
            } else {
                crate::files().make_dir(&folder).map_err(|e| unchanged(&e))
            };
            Box::new(move |host: &mut dyn WorkbenchHost| match made {
                Ok(()) => {
                    if let Some(dir) = folder.parent() {
                        host.relist(dir);
                    }
                }
                Err(why) => host.notify(workbench_model::Notification::error(why)),
            })
        });
    }

    /// A new request in folder `folder` (relative): at the end of its `requests.http`
    /// (made if it has none), then selected.
    pub fn new_request(&mut self, folder: Option<String>) {
        let Some(root) = self.root() else { return };
        let folder = folder.unwrap_or_else(|| self.within.clone());
        let relative = if folder.is_empty() {
            "requests.http".to_owned()
        } else {
            format!("{folder}/requests.http")
        };
        let file = root.join(&relative);
        let inbox = self.work.inbox();
        self.job(vec![file.clone()], move || {
            let text = crate::files().load(&file).unwrap_or_default();
            let mut out = text.trim_end().to_owned();
            if !out.is_empty() {
                out.push_str("\n\n");
            }
            out.push_str(TEMPLATE);
            let index = http_requests::parse(&out).requests.len().saturating_sub(1);
            let written = crate::files().write(&file, out.as_bytes()).map_err(|e| unchanged(&e));
            // Told back on the UI thread (the tree reads it there), never from the worker.
            Box::new(move |host: &mut dyn WorkbenchHost| match written {
                Ok(()) => {
                    inbox.send(ListingMessage::Made(Made::Request(relative, index)));
                    if let Some(dir) = file.parent() {
                        host.relist(dir);
                    }
                }
                Err(why) => host.notify(workbench_model::Notification::error(why)),
            })
        });
    }

    /// `path` (relative) renamed `name`, by the app (its tabs follow).
    pub(super) fn rename(&mut self, path: &str, name: &str) {
        let Some(root) = self.root() else { return };
        let from = root.join(path);
        let Some(to) = from.parent().map(|dir| dir.join(name)) else { return };
        let inbox = self.work.inbox();
        self.action = Some(TreeAction::View(ViewerAction::WithHost(WithHost::once(move |host| {
            if let Err(why) = host.rename_entry(&from, &to) {
                host.notify(workbench_model::Notification::error(why));
            }
            inbox.send(ListingMessage::Stale);
        }))));
    }

    /// Why the name `typed` for `naming` can't be, from the list as read (`None`: it may be;
    /// what only its file tells, the worker says).
    pub(super) fn refused(&self, naming: &Naming, typed: &str) -> Option<String> {
        let listing = self.listing();
        if let Naming::RenameRequest { file, request, .. } = naming {
            let name = typed.trim().replace(['\r', '\n'], " ");
            let listed = listing.files.iter().find(|f| f.path == *file)?;
            let taken =
                listed.requests.iter().enumerate().any(|(i, r)| i != *request && r.label == name);
            return taken.then(|| t("http.request_name_taken"));
        }
        let Some(name) = collections::valid_name(typed) else { return Some(t("http.bad_name")) };
        let (parent, own) = match naming {
            Naming::NewCollection { parent } => (parent.as_str(), None),
            Naming::Rename { path } => (collections::parent(path), Some(path.as_str())),
            Naming::RenameRequest { .. } => return None,
        };
        let path = if parent.is_empty() { name } else { format!("{parent}/{name}") };
        // Another entry there (its case aside: some disks don't tell); itself isn't one.
        let other = |f: &str| f.eq_ignore_ascii_case(&path) && Some(f) != own;
        let taken = listing.folders.iter().any(|f| other(f))
            || listing.files.iter().any(|f| other(&f.path));
        taken.then(|| i18n::tr!("http.name_taken", name = path.as_str()))
    }

    /// Row `i` renamed in its place: a folder's name, a request's (its `@name`, else its
    /// `###` title). `false`: no such row (the list read again meanwhile).
    pub(super) fn rename_row(&mut self, i: usize) -> bool {
        match self.rows.get(i).cloned() {
            Some(Row::Folder { path, .. }) => {
                let name = collections::base_name(&path).to_owned();
                self.start_naming(Naming::Rename { path }, &name);
            }
            Some(Row::Request { file, request, .. }) => {
                let Some(listed) = self.listing().files.get(file) else { return false };
                let Some(found) = listed.requests.get(request) else { return false };
                let (label, hash) = (found.label.clone(), found.hash);
                let file = listed.path.clone();
                let naming = Naming::RenameRequest { file, request, hash, label: label.clone() };
                self.start_naming(naming, &label);
            }
            None => return false,
        }
        true
    }

    /// The chosen row renamed (F2, ⇧F6 while the rows have the keys: not the search, not a
    /// name being typed); none chosen: nothing.
    pub fn rename_chosen(&mut self) -> bool {
        if self.naming.is_some() || self.typing {
            return false;
        }
        self.chosen_row().is_some_and(|i| self.rename_row(i))
    }

    /// Request `sought` of file `file` (relative) renamed `name`, in its file (on a worker):
    /// changed meanwhile, nothing written, the user told.
    fn rename_request(&mut self, file: &str, sought: Sought, name: &str) {
        let Some(root) = self.root() else { return };
        let (path, name) = (root.join(file), name.to_owned());
        self.job(vec![path.clone()], move || {
            use http_requests::rename::Unrenamed;
            let renamed = crate::files().load(&path).map_err(|e| unchanged(&e)).and_then(|text| {
                let at = sought.in_text(&text);
                let renamed = at
                    .ok_or(Unrenamed::Missing)
                    .and_then(|at| http_requests::rename::rename(&text, at, &name));
                renamed.map_err(|why| {
                    t(match why {
                        Unrenamed::Missing | Unrenamed::Empty => "http.changed_outside",
                        Unrenamed::Taken => "http.request_name_taken",
                        Unrenamed::Spaced => "http.request_name_called",
                    })
                })
            });
            let written = renamed.and_then(|text| {
                crate::files().write(&path, text.as_bytes()).map_err(|e| unchanged(&e))
            });
            Box::new(move |host: &mut dyn WorkbenchHost| {
                if let Err(why) = written {
                    host.notify(workbench_model::Notification::error(why));
                }
            })
        });
    }

    /// Request `request` of file `file` moved to the end of `into` (relative; on a worker).
    pub(super) fn move_request(&mut self, file: usize, request: usize, into: &str) {
        let (Some(root), Some(from)) = (self.root(), self.listing().files.get(file)) else {
            return;
        };
        let Some(sought) = Sought::of(from, request) else { return };
        let (from, into) = (root.join(&from.path), root.join(into));
        if from == into {
            return;
        }
        self.job(vec![from.clone(), into.clone()], move || {
            let files = crate::files();
            let source = files.load(&from).unwrap_or_default();
            let target = files.load(&into).unwrap_or_default();
            // Found by its text (the list may be older than the file); moved as it is.
            let moved = sought
                .in_text(&source)
                .and_then(|at| http_requests::draft::move_raw(&source, at, &target));
            let Some((left, into_text)) = moved else { return changed_outside() };
            // Written where it goes first: never lost between the two.
            if files.write(&into, into_text.as_bytes()).is_ok() {
                let _ = files.write(&from, left.as_bytes());
            }
            Box::new(|_: &mut dyn WorkbenchHost| {})
        });
    }

    /// Request `request` of file `file` changed in it (on a worker): removed, or copied at
    /// its end.
    pub(super) fn change_request(&mut self, file: usize, request: usize, duplicate: bool) {
        let (Some(root), Some(listed)) = (self.root(), self.listing().files.get(file)) else {
            return;
        };
        let Some(sought) = Sought::of(listed, request) else { return };
        let path = root.join(&listed.path);
        self.job(vec![path.clone()], move || {
            let Ok(text) = crate::files().load(&path) else {
                return Box::new(|_: &mut dyn WorkbenchHost| {});
            };
            let Some(at) = sought.in_text(&text) else {
                return changed_outside();
            };
            let changed = if duplicate {
                http_requests::draft::duplicate_raw(&text, at, &t("http.copy"))
            } else {
                Some(http_requests::draft::remove_from(&text, at))
            };
            if let Some(changed) = changed {
                let _ = crate::files().write(&path, changed.as_bytes());
            }
            Box::new(|_: &mut dyn WorkbenchHost| {})
        });
    }

    /// The environments of folder `folder` (relative) in their tab.
    pub(super) fn edit_environments(&mut self, folder: &str) {
        let Some(root) = self.root() else { return };
        // A request file of the folder stands for it (its environments are the nearest).
        let file = root.join(folder).join("requests.http");
        let data = crate::views::env_view::EnvData { file, root: Some(root) };
        self.action = Some(TreeAction::View(ViewerAction::OpenView(ui_components::OpenView::new(
            t("http.edit_environments"),
            crate::views::env_view::EXTENSION,
            data,
        ))));
    }
}
