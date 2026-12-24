//! The list's rows as the shared tree shows them: each item's texts, icon and colors made
//! once when the list changes (titles uppercased, counts and paths written, avatars'
//! colors found), never per frame; and the tree's source over them (an adapter: the rows
//! read where they are kept). The folds are the picker's (a group's, a session's, a
//! section's): the source says which are open and the tree hides nothing itself.

use std::path::PathBuf;

use icons::Icons;
use kernel::Rgba;
use ui_components::ds::{AvatarMark, Tone};
use ui_components::list_view::{
    Decoration, Decorations, HeaderLook, LabelCut, ListLook, ListSource, Row, RowIcon,
};
use ui_components::tree_view::TreeSource;
use workspace::recent::GroupId;

use super::{Item, Section, group_name};
use crate::ds::Ctx;

/// A row's identity: it survives the list being made again (a filter, a fold, a move).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) enum Key {
    /// An action, by its place among the actions.
    Action(usize),
    /// A plain title, by its place in the list.
    Heading(usize),
    /// A section's title (it folds the section).
    Title(Section),
    Group(GroupId),
    Project(PathBuf),
    /// The project open here.
    Current,
    File(PathBuf),
    Session(u128),
    Window(u128, usize),
    /// A file of a past session's window: the session, the window, its place among the
    /// window's files (rows listed above it never change it).
    SessionFile(u128, usize, usize),
}

/// The rows' heights (logical pixels), the room between two highlights included.
const ACTION_H: f32 = 40.0;
const PROJECT_H: f32 = 52.0;
const GROUP_H: f32 = 38.0;
const SESSION_H: f32 = 46.0;
const WINDOW_H: f32 = 36.0;
const SESSION_FILE_H: f32 = 34.0;
/// The room between two rows' highlights (logical pixels).
const ROW_GAP: f32 = 2.0;
/// A title's height, the room above its text, its font below the UI's, the room before its
/// text (logical pixels, points).
const TITLE_H: f32 = 34.0;
const TITLE_TOP: f32 = 8.0;
const TITLE_FONT: f32 = -2.5;
const TITLE_PAD: f32 = 12.0;
/// How far each level is indented (logical pixels).
const INDENT: f32 = 28.0;
/// The scrollbar's lane right of the rows, in the margin (logical pixels).
const BAR_LANE: f32 = 14.0;
/// A project's avatar (logical pixels).
const AVATAR: f32 = 26.0;

/// How the projects' list looks: rows of their own heights with room between their
/// highlights, filling the list's width; small uppercase titles, the sections' chosen by the
/// keys and folded by their chevron, always shown; a row dragged between two others; the
/// scrollbar in a lane of its own right of the rows, shown while it's used.
pub(super) fn look() -> ListLook {
    ListLook {
        indent: INDENT,
        header_height: TITLE_H,
        own_heights: true,
        row_gap: Some(ROW_GAP),
        row_inset: 0.0,
        reorder: true,
        fold_by_chevron: true,
        bar_beside: Some(BAR_LANE),
        bar_hides: true,
        headers: HeaderLook {
            font: TITLE_FONT,
            pad: TITLE_PAD,
            text_top: TITLE_TOP,
            chevron_always: true,
            chosen: true,
        },
        ..ListLook::default()
    }
}

/// A row's icon, found when the list is made.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Pic {
    None,
    /// An icon of the set; in `lit` while its row is chosen (an action's, in the accent).
    Icon {
        id: icons::IconId,
        color: Rgba,
        lit: Option<Rgba>,
    },
    /// A group's folder, open or closed as its fold.
    Folder(Rgba),
    /// A project's avatar (its label's initials) with what it is on its corner.
    Avatar {
        color: Rgba,
        mark: AvatarMark,
    },
}

/// What a row shows on its right.
#[derive(Debug, Clone, PartialEq)]
enum Right {
    None,
    Text(String),
    Count(usize),
    Badge(String, Tone),
    /// An action of the row (a session's "Reopen", the history's "New group").
    Button(String),
}

/// A row as shown.
#[derive(Debug, Clone, PartialEq)]
struct Line {
    key: Key,
    depth: usize,
    /// It folds: open or not.
    folder: Option<bool>,
    title: bool,
    label: String,
    detail: String,
    subtitle: Option<String>,
    icon: Pic,
    height: Option<f32>,
    strong: bool,
    file_name: bool,
    tag: Option<(String, Tone)>,
    right: Right,
}

/// The rows made from the items, and their generation.
#[derive(Debug, Default)]
pub(super) struct Listed {
    lines: Vec<Line>,
    generation: u64,
    /// The items, the sections folded, the colors and the icon set they were made for.
    made_for: Option<Made>,
}

/// What the rows were made from: the items, the sections folded, the colors, and the icon
/// set the rows' icon ids belong to (by its address: a set made anew, its ids too).
type Made = (Vec<Item>, Vec<Section>, [Rgba; 2], usize);

/// Where the walk through the items is: the actions counted, the past session and its
/// window the next files belong to.
#[derive(Default)]
struct Walk {
    actions: usize,
    session: u128,
    window: usize,
    /// The files of the current window listed so far.
    files: usize,
}

impl Listed {
    /// The rows of `items`, the sections `folded` (made again only when they or the theme
    /// changed).
    pub(super) fn take(
        &mut self,
        (items, folded): (&[Item], Vec<Section>),
        look: (&Ctx<'_>, &Icons),
    ) {
        let p = look.0.palette;
        let colors = [p.accent, p.text_muted];
        let set = std::ptr::from_ref(look.1) as usize;
        let same = |(made, sections, c, s): &Made| {
            made == items && *sections == folded && *c == colors && *s == set
        };
        if self.made_for.as_ref().is_some_and(same) {
            return;
        }
        let mut walk = Walk::default();
        self.lines = items
            .iter()
            .enumerate()
            .map(|(i, item)| line(item, (i, &mut walk, &folded), look))
            .collect();
        self.made_for = Some((items.to_vec(), folded, colors, set));
        self.generation += 1;
    }

    /// Where the row of `key` is.
    pub(super) fn index_of(&self, key: &Key) -> Option<usize> {
        self.lines.iter().position(|l| l.key == *key)
    }

    /// The key of row `i`.
    pub(super) fn key(&self, i: usize) -> Option<&Key> {
        self.lines.get(i).map(|l| &l.key)
    }
}

/// Item `i`'s row, on the `walk` through the items, the sections `folded`.
fn line(
    item: &Item,
    (i, walk, folded): (usize, &mut Walk, &[Section]),
    (ctx, icons): (&Ctx<'_>, &Icons),
) -> Line {
    let p = ctx.palette;
    let icon = |name: &str, color: Rgba| Pic::Icon { id: icons.id_or_file(name), color, lit: None };
    let open = |section: Section| Some(!folded.contains(&section));
    match item {
        Item::Action { label, icon: name, shortcut, .. } => {
            walk.actions += 1;
            let id = icons.id_or_file(name);
            Line {
                icon: Pic::Icon { id, color: p.text_muted, lit: Some(p.accent) },
                height: Some(ACTION_H),
                right: Right::Text(shortcut.clone()),
                ..plain_line(Key::Action(walk.actions - 1), label)
            }
        }
        Item::Header(title) => {
            Line { title: true, ..plain_line(Key::Heading(i), &title.to_uppercase()) }
        }
        Item::FoldHeader(title, section) => Line {
            title: true,
            folder: open(*section),
            ..plain_line(Key::Title(*section), &title.to_uppercase())
        },
        Item::HistoryHeader(title) => Line {
            title: true,
            folder: open(Section::Projects),
            right: Right::Button(i18n::t("home.new_group")),
            ..plain_line(Key::Title(Section::Projects), &title.to_uppercase())
        },
        Item::Group { id, name, depth, collapsed, count } => Line {
            depth: *depth,
            folder: Some(!collapsed),
            icon: Pic::Folder(p.accent),
            height: Some(GROUP_H),
            strong: true,
            right: Right::Count(*count),
            ..plain_line(Key::Group(*id), &group_name(name))
        },
        Item::Project { project, current, depth, place, .. } => {
            project_line(project, (*current, *depth, place.as_deref()))
        }
        Item::File(f) => file_line(Key::File(f.path.clone()), f, ACTION_H),
        Item::Session { id, when, detail, crashed, expanded } => {
            walk.session = *id;
            Line {
                folder: Some(*expanded),
                icon: icon("clock", p.accent),
                height: Some(SESSION_H),
                strong: true,
                subtitle: Some(detail.clone()),
                tag: crashed.then(|| (i18n::t("home.session_crashed"), Tone::Warning)),
                right: Right::Button(i18n::t("home.session_reopen")),
                ..plain_line(Key::Session(*id), when)
            }
        }
        Item::SessionWindow { session, index, name, detail, project, count, expanded, .. } => {
            walk.window = *index;
            walk.files = 0;
            Line {
                depth: 1,
                folder: (*count > 0).then_some(*expanded),
                detail: detail.clone(),
                icon: icon(if *project { "folder" } else { "app-window" }, p.text_muted),
                height: Some(WINDOW_H),
                right: if *count > 0 { Right::Count(*count) } else { Right::None },
                ..plain_line(Key::Window(*session, *index), name)
            }
        }
        // Its window: the last one listed before it.
        Item::SessionFile(f) => {
            let key = Key::SessionFile(walk.session, walk.window, walk.files);
            walk.files += 1;
            Line { depth: 2, ..file_line(key, f, SESSION_FILE_H) }
        }
    }
}

/// A row of `label` and nothing else: what every row starts from.
fn plain_line(key: Key, label: &str) -> Line {
    Line {
        key,
        depth: 0,
        folder: None,
        title: false,
        label: label.to_owned(),
        detail: String::new(),
        subtitle: None,
        icon: Pic::None,
        height: None,
        strong: false,
        file_name: false,
        tag: None,
        right: Right::None,
    }
}

/// A file's row: its name, its detail, its icon, `height` tall.
fn file_line(key: Key, file: &super::HomeFile, height: f32) -> Line {
    Line {
        detail: file.detail.clone(),
        icon: file.icon.map_or(Pic::None, |(id, color)| Pic::Icon { id, color, lit: None }),
        height: Some(height),
        file_name: true,
        ..plain_line(key, &file.name)
    }
}

/// A project's row: its avatar (its kind's mark), its name, where it is (and where it's
/// from) under it, its kind's tag, "open now" on the current one.
fn project_line(
    project: &super::RecentProject,
    (current, depth, place): (bool, usize, Option<&str>),
) -> Line {
    let (mark, label, tone) = match &project.kind {
        Some(kind) => {
            (AvatarMark { icon: kind.icon, accent: true }, kind.label.clone(), Tone::Accent)
        }
        None => {
            let local = i18n::t("home.project_local");
            (AvatarMark { icon: "folder", accent: false }, local, Tone::Neutral)
        }
    };
    let mut shown = match project.kind.as_ref().and_then(|k| k.detail.as_deref()) {
        Some(from) => format!("{}  ·  {from}", project.display),
        None => project.display.clone(),
    };
    if let Some(place) = place {
        shown = format!("{place}  ·  {shown}");
    }
    let key = if current { Key::Current } else { Key::Project(project.path.clone()) };
    let color = ui_components::tag_colors::project(&project.name);
    Line {
        depth,
        icon: Pic::Avatar { color, mark },
        height: Some(PROJECT_H),
        subtitle: Some(shown),
        tag: Some((label, tone)),
        right: match current {
            true => Right::Badge(i18n::t("home.open_now"), Tone::Accent),
            false => Right::None,
        },
        ..plain_line(key, &project.name)
    }
}

/// The tree's source: the rows, the one chosen (its icon lit) and the row whose button the
/// mouse is on.
pub(super) struct PickerRows<'a> {
    pub(super) listed: &'a Listed,
    pub(super) chosen: Option<&'a Key>,
    pub(super) on_button: Option<&'a Key>,
}

impl ListSource for PickerRows<'_> {
    type Key = Key;

    fn generation(&self) -> u64 {
        self.listed.generation
    }

    fn len(&self) -> usize {
        self.listed.lines.len()
    }

    fn key(&self, i: usize) -> Key {
        self.listed.lines[i].key.clone()
    }

    fn is_key(&self, i: usize, key: &Key) -> bool {
        self.listed.lines.get(i).is_some_and(|l| l.key == *key)
    }

    fn row(&self, i: usize) -> Row<'_> {
        let line = &self.listed.lines[i];
        let hovered = self.on_button == Some(&line.key);
        let right = match &line.right {
            Right::None => Decorations::NONE,
            Right::Text(text) => Decorations::of(&[Decoration::Text(text)]),
            Right::Count(n) => Decorations::of(&[Decoration::Count(*n)]),
            Right::Badge(text, tone) => Decorations::of(&[Decoration::Badge { text, tone: *tone }]),
            Right::Button(text) => {
                Decorations::of(&[Decoration::Button { text, tone: Tone::Neutral, hovered }])
            }
        };
        let mut row = Row::new(&line.label).decorations(right);
        if line.title {
            return row.header();
        }
        let chosen = self.chosen == Some(&line.key);
        row = row.icon(match line.icon {
            Pic::None => RowIcon::None,
            Pic::Icon { id, color, lit } => {
                let color = lit.filter(|_| chosen).unwrap_or(color);
                RowIcon::Icon { id, color }
            }
            Pic::Folder(color) => RowIcon::Folder { name: "folder", color },
            Pic::Avatar { color, mark } => {
                RowIcon::Avatar { name: &line.label, color, size: AVATAR, mark: Some(mark) }
            }
        });
        if let Some((text, tone)) = &line.tag {
            row = row.tags(Decorations::of(&[Decoration::Badge { text, tone: *tone }]));
        }
        if !line.detail.is_empty() {
            row = row.detail(&line.detail);
        }
        if line.file_name {
            row = row.cut(LabelCut::FileName);
        }
        row.height(line.height).subtitle(line.subtitle.as_deref()).strong(line.strong)
    }
}

impl TreeSource for PickerRows<'_> {
    fn depth(&self, i: usize) -> usize {
        self.listed.lines[i].depth
    }

    fn is_folder(&self, i: usize) -> bool {
        self.listed.lines[i].folder.is_some()
    }

    fn open(&self, i: usize) -> Option<bool> {
        self.listed.lines[i].folder
    }
}

/// The source over `listed`, `chosen` lit, the mouse on `on_button`'s button.
pub(super) fn of<'a>(
    listed: &'a Listed,
    (chosen, on_button): (Option<&'a Key>, Option<&'a Key>),
) -> PickerRows<'a> {
    PickerRows { listed, chosen, on_button }
}
