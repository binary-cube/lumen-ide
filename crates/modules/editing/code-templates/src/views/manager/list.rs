//! The manager's tree: the templates grouped by where they're kept (the project's, the global
//! ones, the built-in ones), then by their first language (those for any language last), each
//! on one line: its abbreviations in the code font, its description beside, quieter, a mark on
//! a broken one; filtered by what's searched (its abbreviations, description, languages, body).

use code_intelligence::templates::TemplateLanguage;
use code_templates_domain::{Entry, EntryKey, Scope};
use kernel::Rgba;
use ui_components::ds::Tone;
use ui_components::list_view::{Decoration, ListSource, Row, RowIcon};
use ui_components::tree_view::TreeSource;

/// A row's identity: a place, a language under it, or a template.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum RowKey {
    Place(Scope),
    /// A place's templates of one language ("": those for any language).
    Language(Scope, String),
    Entry(EntryKey),
}

/// A row as shown.
#[derive(Debug, Clone)]
struct Shown {
    key: RowKey,
    depth: usize,
    label: String,
    detail: String,
    broken: bool,
    /// What its icon is found by: a place's own, a language's file, a template's.
    icon: IconOf,
    /// Its icon as found for the theme it was last drawn with.
    found: Option<(icons::IconId, Rgba)>,
}

/// What a row's icon is found by.
#[derive(Debug, Clone)]
enum IconOf {
    /// An icon of the set, in the folders' color.
    Named(&'static str),
    /// A file of the language (the file icon set's, as the project's tree shows it), and
    /// the language (its color).
    File(String, String),
    /// A template's: quiet.
    Template,
}

/// The rows, made again when the templates or the search change.
#[derive(Debug, Default)]
pub(crate) struct Rows {
    generation: u64,
    shown: Vec<Shown>,
    broken_label: String,
    /// What the icons were found for: the theme (its text and folders' colors stand for
    /// it), the file icon set and the icons' look.
    found_for: Option<IconsFor>,
}

/// What the rows' icons were found for: the theme's text and folders' colors, the file icon
/// set, the icons' look.
type IconsFor = (Rgba, Rgba, Option<u8>, icons::IconLook);

/// The places in the tree's order (the nearest first).
const PLACES: [Scope; 3] = [Scope::Project, Scope::Global, Scope::BuiltIn];

impl Rows {
    /// The rows of `listed` matching `query`, under each place and language (a place without
    /// one left out); `project`: whether there's a project (its place shows even empty).
    /// `languages`: what the load's languages tell of their templates (their icons).
    pub(crate) fn make(
        listed: &[Entry],
        (query, project): (&str, bool),
        (generation, languages): (u64, &[TemplateLanguage]),
    ) -> Self {
        let query = query.trim().to_lowercase();
        let matches = |e: &Entry| {
            query.is_empty()
                || e.data.abbreviations.iter().any(|a| a.to_lowercase().contains(&query))
                || e.data.description.to_lowercase().contains(&query)
                || e.data.languages.iter().any(|l| l.to_lowercase().contains(&query))
                || e.data.body.to_lowercase().contains(&query)
        };
        let mut shown = Vec::new();
        for scope in PLACES {
            let of: Vec<&Entry> =
                listed.iter().filter(|e| e.key.scope == scope && matches(e)).collect();
            if of.is_empty() && !(scope == Scope::Project && project && query.is_empty()) {
                continue;
            }
            shown.push(Shown {
                key: RowKey::Place(scope),
                depth: 0,
                label: place_name(scope),
                detail: of.len().to_string(),
                broken: false,
                icon: IconOf::Named(place_icon(scope)),
                found: None,
            });
            shown.extend(by_language(scope, (of, languages)));
        }
        let broken_label = i18n::t("code_templates.broken");
        Self { generation, shown, broken_label, found_for: None }
    }

    /// Each row's icon found for the theme `palette` and the icons' set (again only when
    /// either changed).
    pub(crate) fn find_icons(
        &mut self,
        (icons, palette): (&icons::Icons, &ui_components::Palette),
    ) {
        let theme = (palette.text, palette.folder_icon, icons.file_set(), icons.look());
        if self.found_for == Some(theme) {
            return;
        }
        self.found_for = Some(theme);
        for shown in &mut self.shown {
            shown.found = Some(match &shown.icon {
                IconOf::Named(name) => (icons.id_or_file(name), palette.folder_icon),
                IconOf::File(file, language) => {
                    let (id, tint) = icons.file(file, "file-code", language);
                    (id, palette.tint(&tint))
                }
                IconOf::Template => (icons.id_or_file("braces"), palette.text_muted),
            });
        }
    }

    /// A generation after this one's.
    pub(crate) fn generation_next(&self) -> u64 {
        self.generation + 1
    }

    /// The first template's row's key (chosen when nothing is).
    pub(crate) fn first_entry(&self) -> Option<EntryKey> {
        self.shown.iter().find_map(|s| match &s.key {
            RowKey::Entry(key) => Some(key.clone()),
            _ => None,
        })
    }

    /// The languages' rows (folded when the tree is first shown: a place lists its languages).
    /// The templates at `key`'s row: its own, or every one under a folder's (as listed now).
    pub(crate) fn templates_at(&self, key: &RowKey) -> Vec<EntryKey> {
        let Some(at) = self.shown.iter().position(|s| &s.key == key) else { return Vec::new() };
        let depth = self.shown[at].depth;
        let under = self.shown[at + 1..].iter().take_while(|s| s.depth > depth);
        std::iter::once(&self.shown[at])
            .chain(under)
            .filter_map(|s| match &s.key {
                RowKey::Entry(entry) => Some(entry.clone()),
                _ => None,
            })
            .collect()
    }

    pub(crate) fn languages(&self) -> impl Iterator<Item = &RowKey> {
        self.shown.iter().map(|s| &s.key).filter(|k| matches!(k, RowKey::Language(..)))
    }
}

/// A place's templates under their first language's row (the languages by name, any language
/// last), each language's by abbreviation.
fn by_language(scope: Scope, (of, languages): (Vec<&Entry>, &[TemplateLanguage])) -> Vec<Shown> {
    let mut groups: std::collections::BTreeMap<(bool, String), Vec<&Entry>> = Default::default();
    for entry in of {
        let language = entry.data.languages.first().map(|l| l.to_lowercase()).unwrap_or_default();
        groups.entry((language.is_empty(), language)).or_default().push(entry);
    }
    let mut shown = Vec::new();
    for ((_, language), mut entries) in groups {
        entries.sort_by_cached_key(|e| e.data.abbreviations.first().map(|a| a.to_lowercase()));
        let label = match language.is_empty() {
            true => i18n::t("code_templates.any_language"),
            false => language.clone(),
        };
        let icon = match language.is_empty() {
            true => IconOf::Named("file-code"),
            false => {
                let told = languages.iter().find(|l| l.language == language);
                let file = told.map_or_else(|| format!("a.{language}"), |l| l.sample.to_owned());
                IconOf::File(file, language.clone())
            }
        };
        shown.push(Shown {
            key: RowKey::Language(scope, language),
            depth: 1,
            label,
            detail: entries.len().to_string(),
            broken: false,
            icon,
            found: None,
        });
        shown.extend(entries.into_iter().map(|e| Shown {
            key: RowKey::Entry(e.key.clone()),
            depth: 2,
            label: label_of(e),
            detail: e.data.description.clone(),
            broken: e.problem.is_some(),
            icon: IconOf::Template,
            found: None,
        }));
    }
    shown
}

/// A template's label: its abbreviations ("(none)" before it has one).
fn label_of(entry: &Entry) -> String {
    match entry.data.abbreviations.is_empty() {
        true => i18n::t("code_templates.unnamed"),
        false => entry.data.abbreviations.join(", "),
    }
}

/// A place's icon: the project's folder, the user's (global) ones, the app's own layer.
fn place_icon(scope: Scope) -> &'static str {
    match scope {
        Scope::Project => "folder",
        Scope::Global => "globe",
        Scope::BuiltIn => "layers",
    }
}

/// A place's name, as the tree titles it.
pub(crate) fn place_name(scope: Scope) -> String {
    i18n::t(match scope {
        Scope::Project => "code_templates.project",
        Scope::Global => "code_templates.global",
        Scope::BuiltIn => "code_templates.built_in",
    })
}

impl ListSource for Rows {
    type Key = RowKey;

    fn generation(&self) -> u64 {
        self.generation
    }

    fn len(&self) -> usize {
        self.shown.len()
    }

    fn key(&self, i: usize) -> RowKey {
        self.shown.get(i).map_or(RowKey::Place(Scope::BuiltIn), |s| s.key.clone())
    }

    fn row(&self, i: usize) -> Row<'_> {
        let Some(shown) = self.shown.get(i) else { return Row::new("") };
        let icon = shown.found.map_or(RowIcon::None, |(id, color)| RowIcon::Icon { id, color });
        match shown.key {
            RowKey::Place(_) => {
                Row::new(&shown.label).icon(icon).strong(true).detail(&shown.detail)
            }
            RowKey::Language(..) => Row::new(&shown.label).icon(icon).detail(&shown.detail),
            RowKey::Entry(_) => {
                let row = Row::new(&shown.label).icon(icon).code(true).detail(&shown.detail);
                match shown.broken {
                    true => row.decorations(&[Decoration::Badge {
                        text: &self.broken_label,
                        tone: Tone::Danger,
                    }]),
                    false => row,
                }
            }
        }
    }
}

impl TreeSource for Rows {
    fn depth(&self, i: usize) -> usize {
        self.shown.get(i).map_or(0, |s| s.depth)
    }

    fn is_folder(&self, i: usize) -> bool {
        self.shown.get(i).is_some_and(|s| !matches!(s.key, RowKey::Entry(_)))
    }
}
