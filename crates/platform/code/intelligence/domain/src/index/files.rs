//! The index's files: set (shared or packed), removed, and what they hold in memory.

use super::*;

impl SymbolIndex {
    /// Gives back the spare capacity of the lookup tables (after building the whole index:
    /// they grew one entry at a time).
    pub fn shrink_to_fit(&mut self) {
        for map in [&mut self.by_fqn, &mut self.members, &mut self.by_name] {
            map.shrink_to_fit(|entries| entries.shrink_to_fit());
        }
        self.files.shrink_to_fit(|_| {});
    }

    /// The heap it takes (bytes, an estimate: its tables, its files' symbols and their text;
    /// what's shared is counted once per holder). For the Task Manager, once a second at most.
    pub fn memory(&self) -> u64 {
        self.memory_parts().iter().map(|(_, bytes)| bytes).sum()
    }

    /// [`Self::memory`] by part: the files (their paths and symbols), then each lookup table
    /// (its slots and the entries past the one kept inline).
    pub fn memory_parts(&self) -> [(&'static str, u64); 4] {
        let table = |t: &Table| {
            let spilled = |v: &Entries| {
                if v.spilled() { (v.capacity() * std::mem::size_of::<Entry>()) as u64 } else { 0 }
            };
            t.bytes() + t.values().map(spilled).sum::<u64>()
        };
        let files: u64 = self
            .files
            .iter()
            .map(|(path, file)| {
                // Its record (and the `Arc`'s two counts), its path's text, its symbols (a
                // packed one's: its bytes, its names, what's unpacked of it).
                let record = std::mem::size_of::<Indexed>() + 2 * std::mem::size_of::<usize>();
                let packed = file.packed.as_ref().map_or(0, |p| {
                    (p.whole.bytes().len() + p.names.len()) as u64
                        + p.whole.unpacked().map_or(0, FileSymbols::memory)
                });
                record as u64 + path.as_os_str().len() as u64 + file.symbols.memory() + packed
            })
            .sum();
        [
            ("files", self.files.bytes() + files),
            ("by FQN", table(&self.by_fqn)),
            ("members by class", table(&self.members)),
            ("by name", table(&self.by_name)),
        ]
    }

    /// How much of [`Self::memory`] each folder under `root` accounts for (relative, with `/`,
    /// down to `depth` levels): its files' symbols, the tables shared out in proportion.
    pub fn memory_by_folder(&self, root: &Path, depth: usize) -> HashMap<String, u64> {
        let sizes: Vec<(&Arc<Path>, u64)> = self
            .files
            .iter()
            .map(|(path, file)| {
                let packed = file.packed.as_ref().map_or(0, |p| p.whole.bytes().len() as u64);
                (path, path.as_os_str().len() as u64 + file.symbols.memory() + packed)
            })
            .collect();
        let held = sizes.iter().map(|(_, size)| *size).sum::<u64>().max(1);
        let total = self.memory();
        let mut folders: HashMap<String, u64> = HashMap::new();
        for (path, size) in sizes {
            let Ok(relative) = path.strip_prefix(root) else { continue };
            let relative = relative.to_string_lossy().replace('\\', "/");
            let share = u64::try_from(u128::from(size) * u128::from(total) / u128::from(held))
                .unwrap_or(u64::MAX);
            for (at, _) in relative.match_indices('/').take(depth) {
                *folders.entry(relative[..at].to_owned()).or_default() += share;
            }
        }
        folders
    }

    /// Replaces a file's symbols.
    pub fn set_file(&mut self, path: &Path, symbols: FileSymbols) {
        self.changed();
        self.set_file_shared(path, Arc::new(symbols));
    }

    /// Replaces a file's symbols with shared ones (e.g. the indexer's cache entry, so the
    /// symbols exist once in memory).
    pub fn set_file_shared(&mut self, path: &Path, symbols: Arc<FileSymbols>) {
        self.changed();
        self.remove_file(path);
        let path: Arc<Path> = Arc::from(path);
        let file = Arc::new(Indexed { path: Arc::clone(&path), symbols, packed: None });
        let positions = (0..file.symbols.symbols.len()).map(|i| i as u32);
        self.add_entries(&file, &file.symbols.symbols, positions);
        self.files.shard_mut(&*path).insert(path, file);
    }

    /// A library file kept packed (plan 74): its types and functions decoded (completion of
    /// names, definitions, the walks over every file unpack nothing), its members in
    /// `bytes`, unpacked by `codec` at the first ask for them. `whole`: its symbols, all of
    /// them (what `bytes` unpacks to), looked at now for the tables, not kept. The same bytes
    /// with the same codec in another index (another project with that library): what it
    /// holds is shared (plan 76b) — those bytes are returned, for the caller to keep instead
    /// of its own copy.
    pub fn set_file_packed(
        &mut self,
        path: &Path,
        whole: &FileSymbols,
        (bytes, codec): (Arc<[u8]>, Arc<dyn Unpack>),
    ) -> Arc<[u8]> {
        self.remove_file(path);
        self.library_changed();
        let path: Arc<Path> = Arc::from(path);
        let hash = kernel::cache::content_hash(&bytes);
        let packed = LIBRARY.get_or_make(
            hash,
            |held| Arc::ptr_eq(&held.codec, &codec) && **held.whole.bytes() == *bytes,
            || Packed::of(whole, Arc::clone(&bytes), Arc::clone(&codec)),
        );
        let file = Arc::new(Indexed {
            path: Arc::clone(&path),
            symbols: Arc::clone(&packed.slim),
            packed: Some(Arc::clone(&packed)),
        });
        let members = whole.symbols.iter().filter(|s| s.kind.is_member());
        // Its types and functions in every table, where they're kept; its members by their
        // class only, one entry for each class (by name, the file's names find them).
        let kept = Arc::clone(&file.symbols);
        self.add_entries(&file, &kept.symbols, 0..kept.symbols.len() as u32);
        let mut classes: Vec<String> =
            members.filter_map(|m| m.container.as_deref()).map(str::to_lowercase).collect();
        classes.sort_unstable();
        classes.dedup();
        for class in classes {
            let key = key(&class);
            let entry = Entry { file: Arc::clone(&file), index: ALL_MEMBERS };
            self.members.shard_mut(&key).entry(key).or_default().push(entry);
        }
        self.files.shard_mut(&*path).insert(path, file);
        Arc::clone(packed.whole.bytes())
    }

    /// The tables' entries for `symbols` (a file's, all of them), each at its position.
    pub(super) fn add_entries(
        &mut self,
        file: &Arc<Indexed>,
        symbols: &[Symbol],
        positions: impl Iterator<Item = u32>,
    ) {
        // Each table's shards touched only (copied first if a copy of the index holds them).
        let push = |table: &mut Table, key: Key, entry: Entry| {
            table.shard_mut(&key).entry(key).or_default().push(entry);
        };
        for (s, index) in symbols.iter().zip(positions) {
            // More symbols than fit in a position aren't in one file: past it, none is listed.
            if index == ALL_MEMBERS {
                break;
            }
            let entry = Entry { file: Arc::clone(file), index };
            if s.kind.is_member() {
                if let Some(container) = &s.container {
                    push(&mut self.members, key(&container.to_lowercase()), entry.clone());
                }
            } else {
                push(&mut self.by_fqn, key(&s.fqn.to_lowercase()), entry.clone());
            }
            push(&mut self.by_name, key(&s.name.to_lowercase()), entry);
        }
    }

    pub fn remove_file(&mut self, path: &Path) {
        self.changed();
        if !self.files.contains_key(path) {
            return;
        }
        // Its entries hold the very file removed (made once in `set_file_shared`): they are
        // told apart by pointer, not by comparing paths component by component (the
        // short-name buckets are as long as the project: `__construct`, `get`…).
        let Some(held) = self.files.shard_mut(path).remove(path) else { return };
        if held.packed.is_some() {
            self.library_changed();
        }
        // All its symbols (a packed one's unpacked for this, not kept): their keys.
        let old = held.whole_once();
        // Each key once: a file with many `get`s doesn't walk the (large) `get` bucket
        // once per symbol.
        let mut members = HashSet::new();
        let mut fqns = HashSet::new();
        let mut names = HashSet::new();
        for s in &old.symbols {
            if s.kind.is_member() {
                if let Some(container) = &s.container {
                    members.insert(key(&container.to_lowercase()));
                }
            } else {
                fqns.insert(key(&s.fqn.to_lowercase()));
            }
            names.insert(key(&s.name.to_lowercase()));
        }
        let tables =
            [(&mut self.members, members), (&mut self.by_fqn, fqns), (&mut self.by_name, names)];
        for (table, keys) in tables {
            for key in keys {
                // Only a shard holding the key is copied (a key in none touches nothing).
                if table.contains_key(&key)
                    && let Some(entries) = table.shard_mut(&key).get_mut(&key)
                {
                    entries.retain(|e| !Arc::ptr_eq(&e.file, &held));
                }
            }
        }
    }
}
