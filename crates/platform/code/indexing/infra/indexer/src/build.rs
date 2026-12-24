//! The index built and kept: the project walked and its files indexed, a file updated, the dependency folders found, the cache saved.

use super::*;

impl Worker {
    /// Full build: from the cache (if `use_cache`) plus the changed files.
    pub(super) fn build(&mut self, use_cache: bool) {
        self.busy.store(true, Ordering::Relaxed);
        let started = Instant::now();
        self.find_dependencies();
        // Already built (a refresh): what's in memory is the newest, taken (not copied) and
        // given back if the build is interrupted.
        let in_memory = use_cache && !self.files.is_empty();
        let cached = self.cached_files((in_memory, use_cache));
        let mut files = HashMap::new();
        let (mut reused, mut parsed) = (0usize, 0usize);
        self.usage.builds.fetch_add(1, Ordering::Relaxed);
        self.usage.files_done.store(0, Ordering::Relaxed);
        let all = walk(&self.root, &self.marks.get());
        self.usage.files.store(all.len() as u64, Ordering::Relaxed);
        let readers =
            std::thread::available_parallelism().map_or(1, |n| n.get() / 2).clamp(1, MAX_READERS);
        let mut done = 0usize;
        for batch in all.chunks(READ_BATCH) {
            if self.stop.load(Ordering::Relaxed) {
                self.interrupted = true;
                if in_memory {
                    self.files = cached;
                }
                self.busy.store(false, Ordering::Relaxed);
                self.usage.built.fetch_add(1, Ordering::Relaxed);
                return;
            }
            let entries = self.read_batch(batch, (&cached, readers));
            for mut entry in entries.into_iter().flatten() {
                if entry.1 {
                    parsed += 1;
                    if let Some(symbols) = Arc::get_mut(&mut entry.0.symbols) {
                        self.pool.borrow_mut().share(symbols);
                    }
                } else {
                    reused += 1;
                }
                files.insert(Arc::clone(&entry.0.path), entry.0);
            }
            done += batch.len();
            self.usage.files_done.store(done as u64, Ordering::Relaxed);
            self.usage.note_cpu();
        }
        self.publish_symbols(&mut files);
        tracing::debug!(reused, parsed, elapsed = ?started.elapsed(), "symbol index");
        // The symbols first (navigation, completion), then the search index (slower: the
        // vectors), published to the app as soon as they're ready.
        (self.waker)();
        // Not in memory: left there (read, and brought up to date, when it's asked).
        let search_changed = !(use_cache && self.residency.is_cold())
            && self.search.build((&self.root, &all), (use_cache, &self.stop));
        if !use_cache {
            self.residency.set_warm();
        }
        // Changes not saved yet (updates since the last save) stay to be saved.
        self.dirty |= parsed > 0 || files.len() != cached.len() || search_changed;
        self.files = files;
        if self.dirty {
            self.save();
        }
        self.busy.store(false, Ordering::Relaxed);
        self.usage.note_cpu();
        self.usage.built.fetch_add(1, Ordering::Relaxed);
        // The build's temporary buffers (the files read, the old cache) are freed: their
        // pages go back to the system instead of staying in the process's footprint.
        kernel::memory::release_free();
        (self.waker)();
    }

    /// The files already known: taken from memory (a refresh), read from the cache, or none.
    fn cached_files(
        &mut self,
        (in_memory, use_cache): (bool, bool),
    ) -> HashMap<Arc<str>, CachedFile> {
        if in_memory {
            std::mem::take(&mut self.files)
        } else if use_cache {
            map_file(&self.cache_file())
                .and_then(|bytes| {
                    codec::decode(self.extractors(), &bytes, &mut self.pool.borrow_mut())
                })
                .map(|files| files.into_iter().map(|f| (Arc::clone(&f.path), f)).collect())
                .unwrap_or_default()
        } else {
            HashMap::new()
        }
    }

    /// A batch's files that a language indexes, read and parsed on a few threads (each its
    /// parser), in order; a part lost (a thread that failed) read here.
    fn read_batch(
        &self,
        batch: &[PathBuf],
        (cached, readers): (&HashMap<Arc<str>, CachedFile>, usize),
    ) -> Vec<Option<(CachedFile, bool)>> {
        let wanted: Vec<(&PathBuf, String)> = batch
            .iter()
            .filter(|p| self.intelligence_for(p).is_some())
            .map(|p| (p, relative(&self.root, p)))
            .collect();
        // Read and parsed on a few threads (the parser is each thread's), in order.
        let reader = self.reader();
        let read = |part: &[(&PathBuf, String)]| -> Vec<Option<(CachedFile, bool)>> {
            part.iter()
                .map(|(path, relative)| reader.read(path, relative, cached.get(relative.as_str())))
                .collect()
        };
        let entries: Vec<Option<(CachedFile, bool)>> = if readers > 1 && wanted.len() > 1 {
            let size = wanted.len().div_ceil(readers);
            // own thread: an index build's readers, scoped to that build (joined before it ends).
            #[allow(clippy::disallowed_methods)]
            std::thread::scope(|scope| {
                let parts: Vec<_> = wanted
                    .chunks(size)
                    .skip(1)
                    .map(|part| {
                        let read = &read;
                        let usage = &*self.usage;
                        // own thread: one of an index build's readers, scoped to that build (joined before it ends).
                        #[allow(clippy::disallowed_methods)]
                        std::thread::Builder::new().name("index-read".into()).spawn_scoped(
                            scope,
                            move || {
                                let out = read(part);
                                usage.note_helper_cpu();
                                out
                            },
                        )
                    })
                    .collect();
                let mut all = read(&wanted[..size.min(wanted.len())]);
                for part in parts {
                    // A thread that couldn't start or ended badly: its part is missing
                    // and the batch is read here (below).
                    if let Ok(Ok(out)) = part.map(|h| h.join()) {
                        all.extend(out);
                    }
                }
                all
            })
        } else {
            read(&wanted)
        };
        // A part lost (a thread that failed): its files read here, in order.
        if entries.len() == wanted.len() { entries } else { read(&wanted) }
    }

    /// The files' symbols put in a new index, published to the app's.
    fn publish_symbols(&self, files: &mut HashMap<Arc<str>, CachedFile>) {
        let mut index = SymbolIndex::default();
        for (relative, file) in files.iter_mut() {
            let library = self.is_library(relative);
            give((&mut index, &self.root.join(&**relative)), (file, library));
        }
        index.shrink_to_fit();
        if let Ok(mut shared) = self.index.write() {
            shared.replace_symbols(index);
        }
    }

    /// A file's symbols: from the cache if the fingerprint is the same, otherwise extracted.
    /// `(entry, extracted now)`; `None` if the file can't be read or is too large.
    pub(super) fn index_file(
        &self,
        path: &Path,
        relative: &str,
        cached: Option<&CachedFile>,
    ) -> Option<(CachedFile, bool)> {
        let (mut entry, fresh) = self.reader().read(path, relative, cached)?;
        if fresh && let Some(symbols) = Arc::get_mut(&mut entry.symbols) {
            self.pool.borrow_mut().share(symbols);
        }
        Some((entry, fresh))
    }

    /// Reindexes only the given files (created, modified or deleted).
    pub(super) fn update(&mut self, paths: &[PathBuf]) {
        // A manager's file changed (`composer.json`): its dependency folders read again; if
        // they moved, every file is told apart again (a build).
        let manifests = kernel::paths::finders();
        let manifest_changed =
            paths.iter().any(|p| manifests.iter().any(|f| relative(&self.root, p) == f.manifest));
        if manifest_changed && self.find_dependencies() {
            self.build(true);
            return;
        }
        // Not in memory: it looks at every file when it's read.
        let mut changed =
            usize::from(!self.residency.is_cold() && self.search.update(&self.root, paths));
        let mut declarations = Vec::new();
        for path in paths {
            let relative = relative(&self.root, path);
            let entry = self.index_file(path, &relative, self.files.get(relative.as_str()));
            let Ok(mut index) = self.index.write() else { return };
            match entry {
                Some((mut entry, fresh)) => {
                    if fresh {
                        give((&mut index, path), (&mut entry, self.is_library(&relative)));
                        changed += 1;
                        declarations.push(path.clone());
                    }
                    self.files.insert(Arc::clone(&entry.path), entry);
                }
                None => {
                    if self.files.remove(relative.as_str()).is_some() {
                        index.remove_file(path);
                        changed += 1;
                        declarations.push(path.clone());
                    }
                }
            }
        }
        if !declarations.is_empty()
            && let Ok(mut updated) = self.updated.lock()
        {
            // Each told once (a checkout's thousands: not a search of the list each).
            let mut told: std::collections::HashSet<PathBuf> = updated.iter().cloned().collect();
            for path in declarations {
                if told.insert(path.clone()) {
                    updated.push(path);
                }
            }
        }
        if changed > 0 {
            self.dirty = true;
            self.last_change = Instant::now();
            tracing::debug!(changed, "incremental reindex");
            (self.waker)();
        }
    }

    pub(super) fn save(&mut self) {
        // Resting holds nothing: what's on disk is what it reads back.
        if self.interrupted || self.resting {
            return;
        }
        let path = self.cache_file();
        let Some(dir) = path.parent() else { return };
        let mut files: Vec<CachedFile> = self.files.values().cloned().collect();
        files.sort_by(|a, b| a.path.cmp(&b.path));
        let mut blocks = Vec::new();
        let made = if self.cache.starts_with(&self.root) {
            kernel::paths::make_project_dir(&self.root, dir)
        } else {
            std::fs::create_dir_all(dir)
        };
        let result = made
            .and_then(|()| {
                // The `<project dir>` directory doesn't end up in git.
                let ignore = kernel::paths::project_data(&self.root).join(".gitignore");
                if !self.cache.starts_with(&self.root) || ignore.exists() {
                    Ok(())
                } else {
                    std::fs::write(ignore, "*\n")
                }
            })
            .and_then(|()| {
                let (encoded, written) = codec::encode_with_blocks(self.extractors(), &files);
                blocks = written;
                self.usage.written_bytes(encoded.len());
                ::files::write_atomic_into(&path, &encoded)
            });
        match result {
            Ok(()) => {
                // Each file's block where the file just written has it (read alone later).
                for (file, block) in files.iter().zip(blocks) {
                    if let Some(kept) = self.files.get_mut(&file.path) {
                        kept.block = Some(block);
                    }
                }
                if self.residency.is_cold() {
                    // On disk already; nothing in memory to write.
                } else if let Err(e) = self.search.save() {
                    tracing::warn!(error = %e, "can't save the search index");
                }
                self.dirty = false;
                self.last_save = Instant::now();
            }
            Err(e) => tracing::warn!(path = %path.display(), error = %e, "can't save the index"),
        }
    }

    /// The dependency folders the project's managers' files name (each module's finders:
    /// `composer.json`'s `vendor-dir`…), read now and told to everyone (`kernel::paths`).
    /// `true` if they changed.
    pub(super) fn find_dependencies(&mut self) -> bool {
        let mut found: Vec<String> = kernel::paths::finders()
            .into_iter()
            .filter_map(|finder| {
                let text = std::fs::read_to_string(self.root.join(finder.manifest)).ok()?;
                Some((finder.folders)(&text))
            })
            .flatten()
            .collect();
        found.sort();
        found.dedup();
        if found == self.found {
            return false;
        }
        kernel::paths::set_found_by(self.owner, &self.root, found.clone());
        self.found = found;
        true
    }
}
