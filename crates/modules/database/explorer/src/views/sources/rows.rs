//! The sources' list as the shared tree shows it (`ui_components::tree_view`): the editor's
//! rows (its lists' titles, its folders and sources, a list with nothing in it) read where they
//! are, nothing copied but the few texts every row shares. The editor keeps the folds and the
//! filter (a folder named like the filter shows all it holds), so the source says which
//! folders are open and lists only what they show.

use database::{DataSourceId, FolderId, Scope};
use i18n::t;
use ui_components::ds::Tone;
use ui_components::list_view::RowLook;
use ui_components::list_view::{Decoration, Decorations, ListSource, Row, RowIcon};
use ui_components::list_view::{ListLook, ROOMY_ROW_HEIGHT};
use ui_components::tree_view::{Preset, TreePreset, TreeSource, TreeView};

use crate::sources::form::{Editor, Item, ListRow, Place};

/// A row's identity: a list's title or its empty line, a folder, a source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum RowKey {
    Section(Scope),
    Empty(Scope),
    Folder(FolderId),
    Source(DataSourceId),
}

impl RowKey {
    /// What a row dragged is (a list's title or empty line isn't).
    pub(crate) fn item(self) -> Option<Item> {
        match self {
            Self::Folder(id) => Some(Item::Folder(id)),
            Self::Source(id) => Some(Item::Source(id)),
            Self::Section(_) | Self::Empty(_) => None,
        }
    }

    /// Where a row dropped into this one goes: a folder, a list's top.
    pub(crate) fn place(self) -> Option<Place> {
        match self {
            Self::Folder(id) => Some(Place::Folder(id)),
            Self::Section(scope) | Self::Empty(scope) => Some(Place::Top(scope)),
            Self::Source(_) => None,
        }
    }
}

/// The texts every row shares, made once with the view.
#[derive(Debug)]
pub(crate) struct RowTexts {
    project: String,
    global: String,
    empty: String,
    unnamed: String,
    production: String,
}

impl Default for RowTexts {
    fn default() -> Self {
        Self {
            project: t("datasources.section_project").to_uppercase(),
            global: t("datasources.section_global").to_uppercase(),
            empty: t("datasources.section_empty"),
            unnamed: t("datasources.unnamed"),
            production: t("datasources.badge_production"),
        }
    }
}

/// The editor's rows shown, as the tree reads them.
pub(crate) struct SourceRows<'a> {
    editor: &'a Editor,
    rows: &'a [ListRow],
    texts: &'a RowTexts,
    look: Option<RowLook<'a>>,
    /// The stamp of what the rows are made of (`Editor::rows_stamp`).
    generation: u64,
}

impl<'a> SourceRows<'a> {
    /// Over `editor`'s rows (`rows`, made for `stamp`).
    pub(crate) fn new(
        editor: &'a Editor,
        ((stamp, rows), texts): ((u64, &'a [ListRow]), &'a RowTexts),
        look: Option<RowLook<'a>>,
    ) -> Self {
        Self { editor, rows, texts, look, generation: stamp }
    }

    /// Row `i`'s name, or what a nameless one is called.
    fn named(&self, name: &'a str) -> &'a str {
        if name.is_empty() { &self.texts.unnamed } else { name }
    }
}

/// A row's decorations, rightmost first: a folder's count or a source's driver, then the
/// production badge where it's production.
fn decorations<'a>(editor: &'a Editor, row: &ListRow, texts: &'a RowTexts) -> Decorations<'a> {
    let production = Decoration::Badge { text: &texts.production, tone: Tone::Danger };
    let (first, prod) = match *row {
        ListRow::Folder { id, count, .. } => {
            (Decoration::Count(count), editor.folder(id).is_some_and(|f| f.production))
        }
        ListRow::Source { index, .. } => {
            let Some(e) = editor.entries.get(index) else { return Decorations::NONE };
            let driver = editor.driver(&e.source.driver).map_or(&e.source.driver, |d| &d.name);
            (Decoration::Text(driver), editor.production_of(index))
        }
        ListRow::Section(_) | ListRow::Empty(_) => return Decorations::NONE,
    };
    let all = [first, production];
    Decorations::of(&all[..if prod { 2 } else { 1 }])
}

impl ListSource for SourceRows<'_> {
    type Key = RowKey;

    fn generation(&self) -> u64 {
        self.generation
    }

    fn len(&self) -> usize {
        self.rows.len()
    }

    fn key(&self, i: usize) -> RowKey {
        // Past the rows (never asked): the first list's empty line.
        let none = RowKey::Empty(Scope::Project);
        match self.rows.get(i) {
            Some(ListRow::Section(scope)) => RowKey::Section(*scope),
            Some(ListRow::Empty(scope)) => RowKey::Empty(*scope),
            Some(ListRow::Folder { id, .. }) => RowKey::Folder(*id),
            Some(ListRow::Source { index, .. }) => {
                self.editor.entries.get(*index).map_or(none, |e| RowKey::Source(e.source.id))
            }
            None => none,
        }
    }

    fn row(&self, i: usize) -> Row<'_> {
        let editor = self.editor;
        let Some(row) = self.rows.get(i) else { return Row::new(&self.texts.empty).note() };
        let decorations = decorations(editor, row, self.texts);
        match *row {
            ListRow::Section(Scope::Project) => Row::new(&self.texts.project).header(),
            ListRow::Section(Scope::Global) => Row::new(&self.texts.global).header(),
            ListRow::Folder { id, .. } => {
                let name = editor.folder(id).map_or("", |f| f.name.as_str());
                let icon = self.look.and_then(|RowLook { icons, palette: p }| {
                    let color = editor
                        .folder_color(id)
                        .and_then(|c| ui_components::tag_colors::named(&c.name(), p));
                    Some(RowIcon::Icon {
                        id: icons.id("folder")?,
                        color: color.unwrap_or(p.folder_icon),
                    })
                });
                Row::new(self.named(name))
                    .icon(icon.unwrap_or(RowIcon::None))
                    .decorations(decorations)
            }
            ListRow::Source { index, .. } => {
                let Some(e) = editor.entries.get(index) else { return Row::new("") };
                let Some(RowLook { icons, palette: p }) = self.look else {
                    return Row::new(self.named(&e.source.name)).decorations(decorations);
                };
                let color = editor
                    .color_of(index)
                    .and_then(|c| ui_components::tag_colors::named(&c.name(), p));
                let (icon, tone) = editor
                    .driver(&e.source.driver)
                    .map_or(("database", database::IconTone::Neutral), |d| (d.icon, d.tone));
                let tint = if editor.selected == Some(index) {
                    p.accent
                } else {
                    color.unwrap_or_else(|| {
                        crate::engine_icon::color((icon, tone), (p, p.text_muted))
                    })
                };
                Row::new(self.named(&e.source.name))
                    .icon(RowIcon::Icon { id: icons.id_or_file(icon), color: tint })
                    .mark(color)
                    .flag(e.changed().then_some(p.accent))
                    .decorations(decorations)
            }
            ListRow::Empty(_) => Row::new(&self.texts.empty).note(),
        }
    }
}

impl TreeSource for SourceRows<'_> {
    fn depth(&self, i: usize) -> usize {
        match self.rows.get(i) {
            Some(ListRow::Folder { depth, .. } | ListRow::Source { depth, .. }) => {
                usize::from(*depth)
            }
            _ => 0,
        }
    }

    fn is_folder(&self, i: usize) -> bool {
        matches!(self.rows.get(i), Some(ListRow::Folder { .. }))
    }

    /// The editor keeps the folds.
    fn open(&self, i: usize) -> Option<bool> {
        match self.rows.get(i) {
            Some(ListRow::Folder { open, .. }) => Some(*open),
            _ => None,
        }
    }
}

/// The key of what the editor has chosen (a folder, a source).
pub(crate) fn chosen(editor: &Editor) -> Option<RowKey> {
    if let Some(id) = editor.selected_folder {
        return Some(RowKey::Folder(id));
    }
    let index = editor.selected?;
    editor.entries.get(index).map(|e| RowKey::Source(e.source.id))
}

/// The list among the window's parts: the wheel over it scrolls its rows (its presses, drags
/// and keys reach the tree from the view itself).
pub(crate) struct RowsPart<'a> {
    pub(crate) tree: &'a mut ui_components::tree_view::TreeView<RowKey>,
    pub(crate) area: kernel::Rect,
}

impl ui_components::control::Control for RowsPart<'_> {
    fn hit(&self, p: kernel::Point) -> bool {
        self.area.contains(p)
    }

    fn scroll(&mut self, _dx: f32, dy: f32) -> bool {
        self.tree.list_mut().scroll(dy)
    }
}

/// How the sources' tree is made: rows 30 high (room for PROD), a folder folded by its
/// chevron.
pub(crate) struct SourcesLook;

impl TreePreset<RowKey> for SourcesLook {
    fn made() -> TreeView<RowKey> {
        TreeView::new(ListLook {
            row_height: ROOMY_ROW_HEIGHT,
            fold_by_chevron: true,
            ..ListLook::default()
        })
    }
}

/// The window's tree: rows 30 high, a folder folded only by its chevron (a click on it
/// chooses it), its folds the editor's.
pub(crate) type SourcesTree = Preset<RowKey, SourcesLook>;
