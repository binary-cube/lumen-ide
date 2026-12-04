//! The packs read from their data: the interface's icons, the files' and folders' icons with their index.

use super::*;

/// A pack from its data: one drawing per line, `name<TAB>svg` (`#`: a comment).
#[derive(Debug)]
pub struct DataPack {
    pub(crate) id: &'static str,
    pub(crate) name: &'static str,
    pub(crate) credit: &'static str,
    pub(crate) data: &'static str,
    /// Its drawings by name, read on the first one asked (slices of the data: nothing
    /// copied); `None` until then, and again once released.
    pub(crate) index: Mutex<Option<HashMap<&'static str, &'static str>>>,
}

impl DataPack {
    pub const fn new(
        (id, name): (&'static str, &'static str),
        (credit, data): (&'static str, &'static str),
    ) -> Self {
        Self { id, name, credit, data, index: Mutex::new(None) }
    }

    /// Whether its index is read (it was drawn from since it was last released).
    pub fn is_read(&self) -> bool {
        self.index.lock().is_ok_and(|i| i.is_some())
    }

    pub(crate) fn read(data: &'static str) -> HashMap<&'static str, &'static str> {
        data.lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once('\t')).collect()
    }
}

impl IconPack for DataPack {
    fn id(&self) -> &'static str {
        self.id
    }

    fn name(&self) -> &'static str {
        self.name
    }

    fn credit(&self) -> &'static str {
        self.credit
    }

    fn svg(&self, name: &str) -> Option<Cow<'static, str>> {
        let mut index = self.index.lock().ok()?;
        let index = index.get_or_insert_with(|| Self::read(self.data));
        index.get(name).map(|svg| Cow::Borrowed(*svg))
    }

    fn release(&self) {
        if let Ok(mut index) = self.index.lock() {
            *index = None;
        }
    }
}

/// A file icon set from its data: its rules (`kind<TAB>what<TAB>icon`) and its drawings
/// (`icon<TAB>svg`), read on the first icon asked (slices of the data), dropped when released.
#[derive(Debug)]
pub struct DataFileSet {
    pub(crate) id: &'static str,
    pub(crate) name: &'static str,
    pub(crate) credit: &'static str,
    pub(crate) rules: &'static str,
    pub(crate) svgs: &'static str,
    pub(crate) index: Mutex<Option<FileIndex>>,
}

/// A file icon set's rules and drawings, by what they're for.
#[derive(Debug, Default)]
pub(crate) struct FileIndex {
    pub(crate) extensions: HashMap<&'static str, &'static str>,
    pub(crate) names: HashMap<&'static str, &'static str>,
    pub(crate) languages: HashMap<&'static str, &'static str>,
    pub(crate) folders: HashMap<&'static str, &'static str>,
    pub(crate) open: HashMap<&'static str, &'static str>,
    pub(crate) defaults: HashMap<&'static str, &'static str>,
    pub(crate) svgs: HashMap<&'static str, &'static str>,
}

impl DataFileSet {
    pub const fn new(
        (id, name, credit): (&'static str, &'static str, &'static str),
        (rules, svgs): (&'static str, &'static str),
    ) -> Self {
        Self { id, name, credit, rules, svgs, index: Mutex::new(None) }
    }

    pub fn is_read(&self) -> bool {
        self.index.lock().is_ok_and(|i| i.is_some())
    }

    pub(crate) fn read(&self) -> FileIndex {
        let mut index = FileIndex { svgs: DataPack::read(self.svgs), ..FileIndex::default() };
        for line in self.rules.lines().filter(|l| !l.starts_with('#')) {
            let mut parts = line.splitn(3, '\t');
            let (Some(kind), Some(what), Some(icon)) = (parts.next(), parts.next(), parts.next())
            else {
                continue;
            };
            let table = match kind {
                "e" => &mut index.extensions,
                "n" => &mut index.names,
                "l" => &mut index.languages,
                "f" => &mut index.folders,
                "o" => &mut index.open,
                _ => &mut index.defaults,
            };
            table.insert(what, icon);
        }
        index
    }

    /// `f` with its index (read once).
    pub(crate) fn with<T>(&self, f: impl FnOnce(&FileIndex) -> Option<T>) -> Option<T> {
        let mut index = self.index.lock().ok()?;
        f(index.get_or_insert_with(|| self.read()))
    }
}

impl icons::FileIconSet for DataFileSet {
    fn id(&self) -> &'static str {
        self.id
    }

    fn name(&self) -> &'static str {
        self.name
    }

    fn credit(&self) -> &'static str {
        self.credit
    }

    /// Its exact name first (`composer.json`), then its extensions, the longest first
    /// (`blade.php` before `php`), then its language; else the set's file icon.
    fn file(&self, name: &str, language: &str) -> Option<&'static str> {
        let lower = name.to_lowercase();
        self.with(|index| {
            if let Some(icon) = index.names.get(lower.as_str()) {
                return Some(*icon);
            }
            let by_extension = lower
                .match_indices('.')
                .map(|(i, _)| &lower[i + 1..])
                .find_map(|ext| index.extensions.get(ext));
            by_extension
                .or_else(|| index.languages.get(language))
                .or_else(|| index.defaults.get("file"))
                .copied()
        })
    }

    fn folder(&self, name: &str, open: bool) -> Option<&'static str> {
        let lower = name.to_lowercase();
        self.with(|index| {
            let (table, default) =
                if open { (&index.open, "folder-open") } else { (&index.folders, "folder") };
            table.get(lower.as_str()).or_else(|| index.defaults.get(default)).copied()
        })
    }

    fn svg(&self, key: &str) -> Option<Cow<'static, str>> {
        self.with(|index| index.svgs.get(key).map(|svg| Cow::Borrowed(*svg)))
    }

    fn release(&self) {
        if let Ok(mut index) = self.index.lock() {
            *index = None;
        }
    }
}
