use super::*;
use crate::palette::Palette;
use crate::viewer::PressMods;
use text_layout::TextSystem;

/// A flat list for the tests: names, keyed by their place.
struct Names(Vec<&'static str>);

impl ListSource for Names {
    type Key = usize;
    fn generation(&self) -> u64 {
        1
    }
    fn len(&self) -> usize {
        self.0.len()
    }
    fn key(&self, i: usize) -> usize {
        i
    }
    fn row(&self, i: usize) -> Row<'_> {
        Row::new(self.0[i]).detail("a detail")
    }
}

fn paint<S: ListSource<Key = usize>>(list: &mut ListView<usize>, source: &S) {
    let palette = Palette::dark();
    let ctx = crate::ds::Ctx::new(&palette, 1.0);
    let icons = icons::Icons::builtin();
    let mut text = TextSystem::new();
    let mut scene = render_api::Scene::default();
    let mut pen =
        crate::ds::ScenePen { scene: &mut scene, text: &mut text, icons: &icons, ds: &ctx };
    list.paint(&mut pen, (Rect::new((0.0, 0.0), (300.0, 84.0)), source));
}

/// A flat list: ↑ ↓ Home End move the choice and scroll to it, letters jump to a name, ← →
/// do nothing (no folds), a click chooses and opens; a row being edited leaves its label's
/// place to its owner's field.
#[test]
fn a_flat_list_moves_and_opens() {
    let source = Names(vec!["alpha", "beta", "gamma", "delta", "epsilon"]);
    let mut list = ListView::<usize>::default();
    paint(&mut list, &source);
    assert_eq!(list.drawn().len(), 3, "84 high: three whole rows, none past the edge");
    assert_eq!(list.key(ViewerKey::Down, &source), Some(ListEvent::Chosen(0)));
    assert_eq!(list.key(ViewerKey::End, &source), Some(ListEvent::Chosen(4)));
    paint(&mut list, &source);
    assert!(list.drawn().iter().any(|(_, n)| *n == 4), "scrolled to the last");
    assert_eq!(list.key(ViewerKey::Right, &source), None, "a flat list doesn't fold");
    assert_eq!(list.typed("g", &source), Some(ListEvent::Chosen(2)));
    // Scrolled to the end: rows 2 to 4 in view.
    list.begin_edit(2, "gamma");
    paint(&mut list, &source);
    let (rect, _) = *list.drawn().iter().find(|(_, n)| *n == 2).expect("drawn");
    assert_eq!(list.key_at(rect.center(), &source), Some(2));
    assert_eq!(list.click(rect.center(), &source), Some(ListEvent::Opened(2)));
    assert!(list.editing_at().is_some_and(|r| rect.contains(r.center())), "its field's place");
}

/// Branches as a list shows them: two pinned at the top, a title, the rest.
struct Branches;

impl ListSource for Branches {
    type Key = usize;
    fn generation(&self) -> u64 {
        1
    }
    fn len(&self) -> usize {
        40
    }
    fn key(&self, i: usize) -> usize {
        i
    }
    fn row(&self, i: usize) -> Row<'_> {
        const COUNT: [Decoration<'static>; 1] = [Decoration::Count(1_204)];
        match i {
            0 => Row::new("All branches"),
            1 => Row::new("HEAD").current(true),
            2 => Row::new("LOCAL").header(),
            _ => Row::new("feature").decorations(&COUNT),
        }
    }
    fn pinned(&self) -> usize {
        2
    }
}

fn paint_into(list: &mut ListView<usize>, source: &dyn ListSource<Key = usize>, frame: Frame<'_>) {
    let ctx = crate::ds::Ctx::new(frame.palette, 1.0);
    frame.scene.reset(frame.palette.editor_background);
    let mut pen =
        crate::ds::ScenePen { scene: frame.scene, text: frame.text, icons: frame.icons, ds: &ctx };
    list.paint_in(
        &mut pen,
        (Rect::new((0.0, 0.0), (300.0, 140.0)), source, &Flat(source.len(), source.generation())),
    );
}

/// What a test frame is drawn with, kept between frames.
struct Frame<'a> {
    palette: &'a Palette,
    icons: &'a icons::Icons,
    text: &'a mut TextSystem,
    scene: &'a mut render_api::Scene,
}

/// Rows pinned at the top stay there while the rest scrolls under them; a title between rows
/// is never chosen nor clicked, the keys pass over it.
#[test]
fn pinned_rows_stay_and_titles_are_passed_over() {
    let (palette, icons) = (Palette::dark(), icons::Icons::builtin());
    let (mut text, mut scene) = (TextSystem::new(), render_api::Scene::default());
    let mut list = ListView::<usize>::default();
    let mut frame = |list: &mut ListView<usize>| {
        paint_into(
            list,
            &Branches,
            Frame { palette: &palette, icons: &icons, text: &mut text, scene: &mut scene },
        )
    };
    frame(&mut list);
    assert!(list.scroll(28.0 * 10.0));
    frame(&mut list);
    let top = |list: &ListView<usize>, n: usize| {
        list.drawn().iter().find(|(_, k)| *k == n).map(|(r, _)| r.min_y())
    };
    assert_eq!(top(&list, 0), Some(0.0), "pinned: still at the top");
    assert_eq!(top(&list, 1), Some(28.0));
    assert!(top(&list, 2).is_none(), "the title scrolled away under them");
    let under = list.drawn().iter().filter(|(_, n)| *n > 1).map(|(r, _)| r.min_y());
    assert!(under.clone().all(|y| y >= 56.0), "scrolling rows below the pinned");
    // The keys: from HEAD down passes over the title.
    list.choose(1);
    assert_eq!(list.key(ViewerKey::Down, &Branches), Some(ListEvent::Chosen(3)));
    assert_eq!(list.key(ViewerKey::Up, &Branches), Some(ListEvent::Chosen(1)), "back over it");
    list.scroll_to(0.0);
    frame(&mut list);
    let title = list.drawn().iter().find(|(_, n)| *n == 2).map(|(r, _)| r.center());
    assert_eq!(list.click(title.expect("the title drawn"), &Branches), None, "not clickable");
    assert_eq!(list.chosen(), Some(&1), "the choice stays");
}

/// A frame drawn again, the same (warmed up, its scene kept): nothing allocated — counts,
/// titles, pinned rows, a label cut short included.
#[test]
fn an_identical_repaint_allocates_nothing() {
    let (palette, icons) = (Palette::dark(), icons::Icons::builtin());
    let (mut text, mut scene) = (TextSystem::new(), render_api::Scene::default());
    let mut list = ListView::<usize>::default();
    list.choose(5);
    let mut frame = |list: &mut ListView<usize>| {
        paint_into(
            list,
            &Branches,
            Frame { palette: &palette, icons: &icons, text: &mut text, scene: &mut scene },
        )
    };
    for _ in 0..3 {
        frame(&mut list);
    }
    let n = crate::allocations::during(|| frame(&mut list));
    assert_eq!(n, 0, "{n} allocations");
}

/// A count is written without allocating, every digit kept.
#[test]
fn a_count_is_written_whole() {
    let mut digits = [0; 20];
    assert_eq!(paint::count_text(0, &mut digits), "0");
    assert_eq!(paint::count_text(1_204, &mut digits), "1204");
    assert_eq!(paint::count_text(usize::MAX, &mut digits), usize::MAX.to_string());
}

/// The chosen row's edge for the keys: off by default; asked for, drawn while the list has
/// the keys, never under the field of a row being renamed.
#[test]
fn the_keys_edge_is_asked_for_and_never_under_a_field() {
    let mut list = ListView::<usize>::default();
    list.choose(1);
    list.cursor_mut().take_keys();
    assert!(!list.edged(&|k: &usize| *k == 1), "off by default");
    let mut list = ListView::<usize>::new(ListLook { keys_edge: true, ..ListLook::default() });
    list.choose(1);
    list.cursor_mut().take_keys();
    assert!(list.edged(&|k: &usize| *k == 1));
    list.begin_edit(1, "beta");
    assert!(!list.edged(&|k: &usize| *k == 1), "its field shows the keys");
    list.cancel_edit();
    list.focus_lost();
    assert!(!list.edged(&|k: &usize| *k == 1), "the keys elsewhere");
}

/// Five names, all in view.
fn tall(list: &mut ListView<usize>, source: &Names) {
    let palette = Palette::dark();
    let ctx = crate::ds::Ctx::new(&palette, 1.0);
    let icons = icons::Icons::builtin();
    let mut text = TextSystem::new();
    let mut scene = render_api::Scene::default();
    let mut pen =
        crate::ds::ScenePen { scene: &mut scene, text: &mut text, icons: &icons, ds: &ctx };
    list.paint(&mut pen, (Rect::new((0.0, 0.0), (300.0, 200.0)), source));
}

/// Where its owner orders the rows, one dragged goes before a row (its top half) or after it
/// (its bottom half), a line drawn there at the row's start; without it, a leaf's drop is the
/// top level's.
#[test]
fn a_row_dragged_goes_between_two() {
    let source = Names(vec!["alpha", "beta", "gamma", "delta", "epsilon"]);
    let look = ListLook { reorder: true, ..ListLook::default() };
    let mut list = ListView::<usize>::new(look);
    tall(&mut list, &source);
    let accepts = |_: &usize, _: &DropInto<usize>| true;
    assert!(list.press(Point::new(100.0, 14.0), &source));
    list.drag(Point::new(100.0, 31.0), &source, &accepts);
    tall(&mut list, &source);
    let line = list.dragging.as_ref().and_then(|d| d.line).expect("a line drawn");
    assert!((line.center().y - 28.0).abs() <= 1.0, "between alpha and beta: {line:?}");
    list.drag(Point::new(100.0, 53.0), &source, &accepts);
    tall(&mut list, &source);
    let line = list.dragging.as_ref().and_then(|d| d.line).expect("a line drawn");
    assert!((line.center().y - 56.0).abs() <= 1.0, "between beta and gamma: {line:?}");
    let dropped = Some(ListEvent::Dropped { from: 0, into: DropInto::After(1) });
    assert_eq!(list.release(&source).event, dropped);
    // Not asked for: onto a top-level leaf is the top level.
    let mut list = ListView::<usize>::default();
    tall(&mut list, &source);
    list.press(Point::new(100.0, 14.0), &source);
    list.drag(Point::new(100.0, 31.0), &source, &accepts);
    let dropped = Some(ListEvent::Dropped { from: 0, into: DropInto::Top });
    assert_eq!(list.release(&source).event, dropped);
}

/// Where its owner asks for it, ⌘-click adds a row to those chosen or takes it out, ⇧-click
/// chooses the run from the last row clicked; a plain click or a key leaves one. Without it,
/// a click with ⌘ is a plain click.
#[test]
fn several_rows_are_chosen_with_the_modifiers() {
    let source = Names(vec!["alpha", "beta", "gamma", "delta", "epsilon"]);
    let look = ListLook { multi: true, ..ListLook::default() };
    let mut list = ListView::<usize>::new(look);
    tall(&mut list, &source);
    let row = |n: f32| Point::new(100.0, n * 28.0 + 14.0);
    let primary = PressMods { primary: true, ..PressMods::default() };
    let shift = PressMods { shift: true, ..PressMods::default() };
    let click = |list: &mut ListView<usize>, (p, mods)| {
        list.press_with((p, mods), &source);
        list.release(&source).event
    };
    let chosen = |list: &ListView<usize>| {
        let mut keys: Vec<usize> = list.selection().copied().collect();
        keys.sort_unstable();
        keys
    };
    assert_eq!(click(&mut list, (row(0.0), PressMods::default())), Some(ListEvent::Opened(0)));
    assert_eq!(click(&mut list, (row(2.0), primary)), Some(ListEvent::Chosen(2)));
    assert_eq!(chosen(&list), [0, 2]);
    assert_eq!(list.chosen(), Some(&2), "the last one has the keys");
    tall(&mut list, &source);
    click(&mut list, (row(0.0), primary));
    assert_eq!(chosen(&list), [2], "taken out");
    // The run starts from the row clicked last, even one taken out (as the files' trees do).
    click(&mut list, (row(4.0), shift));
    assert_eq!(chosen(&list), [0, 1, 2, 3, 4], "from the last clicked");
    assert!(list.is_selected(&3));
    list.key(ViewerKey::Up, &source);
    assert_eq!(chosen(&list), [3], "a key leaves one");
    let mut list = ListView::<usize>::default();
    tall(&mut list, &source);
    click(&mut list, (row(0.0), PressMods::default()));
    assert_eq!(click(&mut list, (row(2.0), primary)), Some(ListEvent::Opened(2)));
    assert_eq!(chosen(&list), [2], "not asked for: one");
}

/// A new row is named in its place at the top: the rows a row lower while it's there; Esc
/// gives it up, ↵ gives the name.
#[test]
fn a_new_row_is_named_in_its_place() {
    let source = Names(vec!["alpha", "beta", "gamma"]);
    let mut list = ListView::<usize>::default();
    let item = NewItem { under: None, folder: false, icon: RowIcon::None, hint: String::new() };
    list.begin_new(item.clone());
    tall(&mut list, &source);
    let field = list.editing_at().expect("its field drawn");
    assert!(field.max_y() <= 28.0, "first: {field:?}");
    let top = |list: &ListView<usize>| list.drawn().first().map(|(r, n)| (r.min_y(), *n));
    assert_eq!(top(&list), Some((28.0, 0)), "alpha a row lower");
    assert_eq!(list.edit_key(ViewerKey::Escape), EditKey::Taken);
    tall(&mut list, &source);
    assert_eq!(top(&list), Some((0.0, 0)), "given up: back");
    list.begin_new(item);
    list.edit_text("notes.txt");
    let created = ListEvent::Created { under: None, name: "notes.txt".into(), folder: false };
    assert_eq!(list.edit_key(ViewerKey::Enter), EditKey::Done(created));
}

/// Titles 28 high in a list of rows 30 high: each row starts where the ones above it end; a
/// key scrolling to a row brings it whole into view.
#[test]
fn titles_keep_their_height_among_taller_rows() {
    struct Sections;
    impl ListSource for Sections {
        type Key = usize;
        fn generation(&self) -> u64 {
            1
        }
        fn len(&self) -> usize {
            40
        }
        fn key(&self, i: usize) -> usize {
            i
        }
        fn row(&self, i: usize) -> Row<'_> {
            if i.is_multiple_of(10) { Row::new("TITLE").header() } else { Row::new("row") }
        }
    }
    let look = ListLook { row_height: 30.0, ..ListLook::default() };
    let mut list = ListView::<usize>::new(look);
    let source = Sections;
    paint(&mut list, &source);
    let tops: Vec<(f32, f32)> =
        list.drawn().iter().map(|(r, _)| (r.min_y(), r.size.height)).collect();
    assert_eq!(tops[..2], [(0.0, 28.0), (28.0, 30.0)], "a title, then a row under it");
    assert_eq!(list.key(ViewerKey::End, &source), Some(ListEvent::Chosen(39)));
    paint(&mut list, &source);
    let last = list.drawn().iter().find(|(_, n)| *n == 39).map(|(r, _)| r.max_y());
    assert_eq!(last, Some(84.0), "the last row whole at the bottom");
    // Four titles of 28 and 36 rows of 30, less the 84 in view.
    assert!((list.offset() - (4.0 * 28.0 + 36.0 * 30.0 - 84.0)).abs() < 0.5);
}

/// Rows with an icon each, a dot on the second's, details after names of two lengths.
struct Typed(icons::IconId);

impl ListSource for Typed {
    type Key = usize;
    fn generation(&self) -> u64 {
        1
    }
    fn len(&self) -> usize {
        2
    }
    fn key(&self, i: usize) -> usize {
        i
    }
    fn row(&self, i: usize) -> Row<'_> {
        let icon = RowIcon::Icon { id: self.0, color: kernel::Rgba::WHITE };
        let name = if i == 0 { "id" } else { "a much longer name" };
        let dot = (i == 1).then_some(kernel::Rgba::WHITE);
        Row::new(name).icon(icon).icon_dot(dot).detail("integer")
    }
}

/// A row's icon is found under the mouse (a tooltip's anchor); with `aligned_details`, the
/// details of rows next to each other start in one column, after the longest name; without,
/// each right after its own.
#[test]
fn icons_are_found_and_details_line_up() {
    let source = Typed(icons::Icons::builtin().id_or_file("table"));
    let mut list = ListView::<usize>::default();
    paint(&mut list, &source);
    assert_eq!(list.detail_column(0), None, "off by default");
    let &(icon, n) = list.icons_drawn().first().expect("an icon drawn");
    assert_eq!(list.icon_at(icon.center()), Some((n, icon)));
    assert_eq!(list.icon_at(Point::new(icon.max_x() + 60.0, icon.center().y)), None);
    let look = ListLook { aligned_details: true, ..Default::default() };
    let mut list = ListView::<usize>::new(look);
    paint(&mut list, &source);
    let (short, long) = (list.detail_column(0), list.detail_column(1));
    assert!(short.is_some_and(|c| c > 60.0), "after the longest name: {short:?}");
    assert_eq!(short, long, "one column");
}

/// A folder with a count and PROD, a source with PROD only.
struct Marked;

impl ListSource for Marked {
    type Key = usize;
    fn generation(&self) -> u64 {
        1
    }
    fn len(&self) -> usize {
        2
    }
    fn key(&self, i: usize) -> usize {
        i
    }
    fn row(&self, i: usize) -> Row<'_> {
        let prod = Decoration::Badge { text: "PROD", tone: crate::ds::Tone::Danger };
        let first = if i == 0 { Decoration::Count(12) } else { Decoration::Empty };
        Row::new("name").decorations(Decorations::of(&[first, prod]))
    }
}

/// An empty decoration keeps its column: PROD lines up whether a row has a count or not.
#[test]
fn an_empty_decoration_keeps_its_column() {
    let palette = Palette::dark();
    let ctx = crate::ds::Ctx::new(&palette, 1.0);
    let icons = icons::Icons::builtin();
    let mut text = TextSystem::new();
    let mut scene = render_api::Scene::default();
    let mut list = ListView::<usize>::default();
    let mut pen =
        crate::ds::ScenePen { scene: &mut scene, text: &mut text, icons: &icons, ds: &ctx };
    list.paint(&mut pen, (Rect::new((0.0, 0.0), (300.0, 84.0)), &Marked));
    // Each row's badge: its pill, the only filled shape on it.
    let pill_right = |row: f32| {
        let quads = scene.layers().iter().flat_map(|l| l.quads.iter());
        quads
            .filter(|q| q.bounds.min_y() >= row * 28.0 && q.bounds.max_y() <= (row + 1.0) * 28.0)
            .filter(|q| q.bounds.size.width > 20.0)
            .map(|q| q.bounds.max_x())
            .fold(f32::MIN, f32::max)
    };
    let (folder, source) = (pill_right(0.0), pill_right(1.0));
    assert!(folder > 0.0 && source > 0.0, "both badges drawn: {folder} {source}");
    assert_eq!(folder, source, "PROD in one column");
}

/// A file far too long for its row, a cloud after it; a row with a note on its right.
struct Files(icons::IconId);

impl ListSource for Files {
    type Key = usize;
    fn generation(&self) -> u64 {
        1
    }
    fn len(&self) -> usize {
        2
    }
    fn key(&self, i: usize) -> usize {
        i
    }
    fn row(&self, i: usize) -> Row<'_> {
        match i {
            0 => Row::new("a_name_much_too_long_for_the_row_it_is_drawn_in_at_all.php")
                .file_name(true)
                .dimmed(true)
                .after(Some((self.0, Palette::dark().text_muted))),
            _ => Row::new("short").decorations(&[Decoration::Text(
                "a note long enough to leave the name too little room",
            )]),
        }
    }
}

/// A name cut short is found under the mouse (its whole text in a tooltip), the icon after
/// it too; a decoration that would leave the label less than its least room isn't drawn,
/// one that leaves enough is.
#[test]
fn cut_names_and_icons_after_them_are_found_and_notes_yield() {
    let source = Files(icons::Icons::builtin().id_or_file("cloud"));
    let mut list = ListView::<usize>::default();
    paint(&mut list, &source);
    let &(cut, n) = list.cut_drawn.first().expect("the long name cut");
    assert_eq!(n, 0);
    assert_eq!(list.cut_at(cut.center()), Some((0, cut)));
    let &(after, n) = list.afters_drawn.first().expect("its icon after it");
    assert_eq!((n, list.after_at(after.center())), (0, Some((0, after))));
    assert!(after.max_x() <= 300.0, "inside the row: {after:?}");
    assert_eq!(list.decorations_drawn().len(), 1, "no least room: the note is drawn");
    let mut list =
        ListView::<usize>::new(ListLook { label_room: Some(90.0), ..Default::default() });
    paint(&mut list, &source);
    assert!(list.decorations_drawn().is_empty(), "the note yields to the name");
    assert!(list.cut_at(Point::new(150.0, 42.0)).is_none(), "the short name isn't cut");
}

/// A name refused shows as an error until the edit ends; a new row's field says its hint
/// while empty; a target lit from elsewhere tells whether it changed.
#[test]
fn a_refused_name_shows_until_the_edit_ends() {
    let source = Names(vec!["a", "b"]);
    let mut list = ListView::<usize>::new(ListLook { snug_field: true, ..Default::default() });
    let hint = "New file".to_owned();
    list.begin_new(NewItem { under: None, folder: false, icon: RowIcon::None, hint });
    list.set_edit_error(Some("Taken".into()));
    paint(&mut list, &source);
    assert_eq!(list.edit_error(), Some("Taken"));
    assert_eq!(list.new_item().map(|i| i.hint.as_str()), Some("New file"));
    list.cancel_edit();
    assert!(list.edit_error().is_none(), "gone with the edit");
    list.begin_edit_with(1, ui_kit::TextInput::new("b"));
    assert_eq!(list.edited(), Some(&1));
    assert_eq!(list.field().map(|f| f.text().to_owned()).as_deref(), Some("b"));
    assert!(list.set_drop_target(Some(0)));
    assert!(!list.set_drop_target(Some(0)), "the same: nothing changed");
    assert_eq!(list.drop_target(), Some(&0));
}

/// A row with an action ("Revert") and one without, each with a size after it.
struct Actions;

impl ListSource for Actions {
    type Key = usize;
    fn generation(&self) -> u64 {
        1
    }
    fn len(&self) -> usize {
        2
    }
    fn key(&self, i: usize) -> usize {
        i
    }
    fn row(&self, i: usize) -> Row<'_> {
        let button = if i == 0 {
            Decoration::Button { text: "Revert", tone: crate::ds::Tone::Accent, hovered: false }
        } else {
            Decoration::Empty
        };
        Row::new("version").decorations(Decorations::of(&[button, Decoration::Text("12 KB")]))
    }
}

/// A row's button is found where it's drawn (its owner's click), and the rows without it keep
/// its column: the sizes line up.
#[test]
fn a_row_s_button_is_found_and_keeps_its_column() {
    let mut list = ListView::<usize>::default();
    paint(&mut list, &Actions);
    let drawn = list.decorations_drawn();
    let (button, _, _) = *drawn.iter().find(|(_, n, k)| (*n, *k) == (0, 0)).expect("the button");
    assert!(button.size.width > 30.0, "a button's width: {button:?}");
    assert_eq!(list.decoration_at(button.center()).map(|(n, k, _)| (n, k)), Some((0, 0)));
    assert!(!drawn.iter().any(|(_, n, k)| (*n, *k) == (1, 0)), "nothing drawn for an empty one");
    let size = |row: usize| drawn.iter().find(|(_, n, k)| (*n, *k) == (row, 1)).map(|d| d.0);
    let (with, without) = (size(0).expect("first size"), size(1).expect("second size"));
    assert_eq!(with.max_x(), without.max_x(), "the sizes in one column");
    assert!(with.max_x() <= button.min_x(), "the size left of the button");
}

/// Rows as cards: each filled at rest, the whole width when inset by nothing, the gap asked
/// between two; by default nothing is drawn under a row at rest.
#[test]
fn rows_rest_as_cards_with_a_gap_between() {
    let fills = |look: ListLook| {
        let palette = Palette::dark();
        let ctx = crate::ds::Ctx::new(&palette, 1.0);
        let icons = icons::Icons::builtin();
        let mut text = TextSystem::new();
        let mut scene = render_api::Scene::default();
        let mut list = ListView::<usize>::new(look);
        let mut pen =
            crate::ds::ScenePen { scene: &mut scene, text: &mut text, icons: &icons, ds: &ctx };
        list.paint(&mut pen, (Rect::new((0.0, 0.0), (300.0, 120.0)), &Names(vec!["a", "b"])));
        let quads = scene.layers().iter().flat_map(|l| l.quads.iter());
        quads.filter(|q| q.bounds.size.width >= 290.0).map(|q| q.bounds).collect::<Vec<_>>()
    };
    assert!(fills(ListLook::default()).is_empty(), "nothing under a row at rest");
    let look = ListLook {
        row_height: 40.0,
        row_inset: 0.0,
        row_gap: Some(4.0),
        rest_fill: Some(0.02),
        ..ListLook::default()
    };
    let cards = fills(look);
    assert_eq!(cards.len(), 2, "a card per row: {cards:?}");
    assert_eq!((cards[0].min_x(), cards[0].size.width), (0.0, 300.0), "the whole width");
    assert_eq!(cards[0].size.height, 36.0);
    assert_eq!(cards[1].min_y() - cards[0].max_y(), 4.0, "the gap between");
}

/// Plain rows (no icons): a short label, its detail in a column kept apart, its tags right
/// after the detail.
struct Plain;

impl ListSource for Plain {
    type Key = usize;
    fn generation(&self) -> u64 {
        1
    }
    fn len(&self) -> usize {
        1
    }
    fn key(&self, i: usize) -> usize {
        i
    }
    fn row(&self, _: usize) -> Row<'_> {
        let saved = Decoration::Badge { text: "saved", tone: crate::ds::Tone::Neutral };
        Row::new("now").detail("2026-01-01 10:00").tags(Decorations::of(&[saved]))
    }
}

/// Without room for icons a label starts at the row's padding; `detail_from` keeps the
/// detail's column that far from it; a tag follows the detail, not the row's right.
#[test]
fn plain_rows_keep_their_detail_apart_and_tags_follow_it() {
    let look = ListLook {
        icon_room: false,
        aligned_details: true,
        detail_from: Some(150.0),
        row_inset: 0.0,
        ..ListLook::default()
    };
    let palette = Palette::dark();
    let ctx = crate::ds::Ctx::new(&palette, 1.0);
    let icons = icons::Icons::builtin();
    let mut text = TextSystem::new();
    let mut scene = render_api::Scene::default();
    let mut list = ListView::<usize>::new(look);
    let mut pen =
        crate::ds::ScenePen { scene: &mut scene, text: &mut text, icons: &icons, ds: &ctx };
    list.paint(&mut pen, (Rect::new((0.0, 0.0), (600.0, 84.0)), &Plain));
    assert_eq!(list.detail_column(0), Some(150.0 - 8.0), "the column, the gap counted in it");
    let glyphs = scene.layers().iter().flat_map(|l| l.glyphs.iter()).map(|g| g.origin.x);
    let first = glyphs.fold(f32::MAX, f32::min);
    assert!(first < crate::tree::ROW_PADDING + 2.0, "the label at the padding: {first}");
    // The tag's pill: after the detail (150 + its text), far from the right edge.
    let mut pills = scene.layers().iter().flat_map(|l| l.quads.iter());
    let pill = pills.find(|q| q.bounds.size.width > 20.0 && q.bounds.size.width < 100.0);
    let pill = pill.expect("the tag drawn").bounds;
    assert!(pill.min_x() > 150.0 + 60.0 && pill.max_x() < 400.0, "after the detail: {pill:?}");
}

/// The scrollbar over the rows' right edge by default; with `bar_beside`, in its lane right
/// of them.
#[test]
fn the_bar_goes_beside_the_rows_when_asked() {
    let names = Names((0..40).map(|_| "row").collect());
    let bar_x = |look: ListLook| {
        let mut list = ListView::<usize>::new(look);
        paint(&mut list, &names);
        list.scroll(1.0);
        paint(&mut list, &names);
        (0..80).map(|d| 320.0 - d as f32).find(|x| list.on_bar(Point::new(*x, 10.0)))
    };
    let over = bar_x(ListLook::default()).expect("a bar");
    assert!(over <= 300.0, "over the rows: {over}");
    let beside = bar_x(ListLook { bar_beside: Some(14.0), ..ListLook::default() });
    assert!(beside.is_some_and(|x| x > 300.0), "in its lane: {beside:?}");
}

/// Rows of several heights: an action, a project on two lines, a title between them.
struct Kinds;

impl ListSource for Kinds {
    type Key = usize;
    fn generation(&self) -> u64 {
        1
    }
    fn len(&self) -> usize {
        4
    }
    fn key(&self, i: usize) -> usize {
        i
    }
    fn row(&self, i: usize) -> Row<'_> {
        match i {
            0 => Row::new("action").height(Some(38.0)),
            1 => Row::new("Recent").header(),
            _ => Row::new("project").height(Some(50.0)),
        }
    }
}

/// With `own_heights` each row is as high as it says (a title the list's title height), drawn
/// there and found there by the mouse; without it, the heights asked are ignored.
#[test]
fn rows_take_their_own_heights_when_asked() {
    let tall = |list: &mut ListView<usize>| {
        let palette = Palette::dark();
        let ctx = crate::ds::Ctx::new(&palette, 1.0);
        let icons = icons::Icons::builtin();
        let mut text = TextSystem::new();
        let mut scene = render_api::Scene::default();
        let mut pen =
            crate::ds::ScenePen { scene: &mut scene, text: &mut text, icons: &icons, ds: &ctx };
        list.paint(&mut pen, (Rect::new((0.0, 0.0), (300.0, 300.0)), &Kinds));
    };
    let look = ListLook { own_heights: true, ..ListLook::default() };
    let mut list = ListView::<usize>::new(look);
    tall(&mut list);
    let heights: Vec<f32> = list.drawn().iter().map(|(r, _)| r.size.height).collect();
    let title = ListLook::default().header_height;
    assert_eq!(heights[..3], [38.0, title, 50.0], "as each says: {heights:?}");
    let tops: Vec<f32> = list.drawn().iter().map(|(r, _)| r.min_y()).collect();
    assert_eq!(tops[..3], [0.0, 38.0, 38.0 + title]);
    assert_eq!(list.key_at(Point::new(40.0, 38.0 + title + 45.0), &Kinds), Some(2));
    let mut plain = ListView::<usize>::default();
    tall(&mut plain);
    let row = ListLook::default().row_height;
    assert_eq!(plain.drawn()[0].0.size.height, row, "not asked: the list's height");
}

/// A project on two lines: its name, a tag after it, its path under it.
struct TwoLines;

impl ListSource for TwoLines {
    type Key = usize;
    fn generation(&self) -> u64 {
        1
    }
    fn len(&self) -> usize {
        1
    }
    fn key(&self, i: usize) -> usize {
        i
    }
    fn row(&self, _: usize) -> Row<'_> {
        let local = Decoration::Badge { text: "local", tone: crate::ds::Tone::Neutral };
        Row::new("project")
            .height(Some(50.0))
            .subtitle(Some("~/work/project"))
            .tags(Decorations::of(&[local]))
    }
}

/// With a subtitle the label sits above the row's middle, the subtitle below it, and the tags
/// on the label's line.
#[test]
fn a_subtitle_goes_under_the_label_and_tags_stay_on_its_line() {
    let palette = Palette::dark();
    let ctx = crate::ds::Ctx::new(&palette, 1.0);
    let icons = icons::Icons::builtin();
    let mut text = TextSystem::new();
    let mut scene = render_api::Scene::default();
    let look = ListLook { own_heights: true, icon_room: false, ..ListLook::default() };
    let mut list = ListView::<usize>::new(look);
    let mut pen =
        crate::ds::ScenePen { scene: &mut scene, text: &mut text, icons: &icons, ds: &ctx };
    list.paint(&mut pen, (Rect::new((0.0, 0.0), (400.0, 200.0)), &TwoLines));
    let glyphs: Vec<f32> =
        scene.layers().iter().flat_map(|l| l.glyphs.iter()).map(|g| g.origin.y).collect();
    let (high, low) = glyphs.iter().fold((f32::MAX, f32::MIN), |(a, b), y| (a.min(*y), b.max(*y)));
    assert!(high < 25.0 && low > 25.0, "two lines around the middle: {high} {low}");
    let mut pills = scene.layers().iter().flat_map(|l| l.quads.iter());
    let tag = pills.find(|q| q.bounds.size.width > 20.0 && q.bounds.size.width < 100.0);
    let tag = tag.map(|q| q.bounds).expect("the tag drawn");
    assert!(tag.center().y < 25.0, "the tag on the label's line: {tag:?}");
}

/// A project's row: its avatar in the icon's place, a sign on its corner.
struct Projects;

impl ListSource for Projects {
    type Key = usize;
    fn generation(&self) -> u64 {
        1
    }
    fn len(&self) -> usize {
        1
    }
    fn key(&self, i: usize) -> usize {
        i
    }
    fn row(&self, _: usize) -> Row<'_> {
        let mark = Some(crate::ds::AvatarMark { icon: "server", accent: true });
        let color = kernel::Rgba::rgb(0x3366cc);
        Row::new("project").height(Some(50.0)).icon(RowIcon::Avatar {
            name: "project",
            color,
            size: 26.0,
            mark,
        })
    }
}

/// An avatar as large as asked, centered on its row, found as the row's icon; its label
/// after it.
#[test]
fn an_avatar_takes_the_icon_s_place() {
    let look = ListLook { own_heights: true, ..ListLook::default() };
    let mut list = ListView::<usize>::new(look);
    let palette = Palette::dark();
    let ctx = crate::ds::Ctx::new(&palette, 1.0);
    let icons = icons::Icons::builtin();
    let mut text = TextSystem::new();
    let mut scene = render_api::Scene::default();
    let mut pen =
        crate::ds::ScenePen { scene: &mut scene, text: &mut text, icons: &icons, ds: &ctx };
    list.paint(&mut pen, (Rect::new((0.0, 0.0), (400.0, 200.0)), &Projects));
    let (avatar, n) = list.icons_drawn()[0];
    assert_eq!((n, avatar.size.width, avatar.size.height), (0, 26.0, 26.0));
    assert_eq!(avatar.center().y, 25.0, "centered on its row");
    let quads: Vec<Rect> =
        scene.layers().iter().flat_map(|l| l.quads.iter()).map(|q| q.bounds).collect();
    assert!(quads.iter().any(|q| q.size.width == 15.0 && q.max_x() > avatar.max_x()), "its sign");
    let letters = scene.layers().iter().flat_map(|l| l.glyphs.iter()).map(|g| g.origin.x);
    assert!(letters.clone().any(|x| x > avatar.max_x()), "the label after it");
}

/// Six rows of 50, in pages of 300.
struct Tall;

impl ListSource for Tall {
    type Key = usize;
    fn generation(&self) -> u64 {
        1
    }
    fn len(&self) -> usize {
        20
    }
    fn key(&self, i: usize) -> usize {
        i
    }
    fn row(&self, _: usize) -> Row<'_> {
        Row::new("tall").height(Some(50.0))
    }
}

fn paint_at(list: &mut ListView<usize>, source: &dyn ListSource<Key = usize>, size: (f32, f32)) {
    let palette = Palette::dark();
    let ctx = crate::ds::Ctx::new(&palette, 1.0);
    let icons = icons::Icons::builtin();
    let mut text = TextSystem::new();
    let mut scene = render_api::Scene::default();
    let mut pen =
        crate::ds::ScenePen { scene: &mut scene, text: &mut text, icons: &icons, ds: &ctx };
    list.paint(&mut pen, (Rect::new((0.0, 0.0), size), source));
}

/// Rows of their own heights: a page is the rows that fit, a row renamed gets a field as
/// high as it is.
#[test]
fn rows_of_their_own_heights_page_and_rename_by_their_height() {
    let mut list = ListView::<usize>::new(ListLook { own_heights: true, ..ListLook::default() });
    paint_at(&mut list, &Tall, (300.0, 300.0));
    assert_eq!(list.page(), 6, "300 over rows of 50");
    list.begin_edit(1, "tall");
    paint_at(&mut list, &Tall, (300.0, 300.0));
    let field = list.editing_at().map(|r| r.size.height);
    assert!(field.is_some_and(|h| h > 40.0), "as high as its row: {field:?}");
}

/// A row's tags are found where they're drawn (`MOST_DECORATIONS` + which), so a button
/// among them answers.
#[test]
fn a_row_s_tags_are_found_where_drawn() {
    let mut list = ListView::<usize>::new(ListLook { own_heights: true, ..ListLook::default() });
    paint_at(&mut list, &TwoLines, (400.0, 200.0));
    let tag = list.decorations_drawn().iter().find(|(_, n, k)| *n == 0 && *k == MOST_DECORATIONS);
    let Some(&(at, ..)) = tag else { panic!("the tag isn't recorded") };
    assert_eq!(
        list.decoration_at(at.center()).map(|(n, k, _)| (n, k)),
        Some((0, MOST_DECORATIONS))
    );
}

/// Without room kept for icons, a row that has one still puts its label after it: the
/// letters over its avatar are only its initials, as with the room kept.
#[test]
fn a_label_goes_after_its_icon_without_room_kept_for_icons() {
    let over_avatar = |icon_room: bool| {
        let look = ListLook { own_heights: true, icon_room, ..ListLook::default() };
        let mut list = ListView::<usize>::new(look);
        let palette = Palette::dark();
        let ctx = crate::ds::Ctx::new(&palette, 1.0);
        let icons = icons::Icons::builtin();
        let mut text = TextSystem::new();
        let mut scene = render_api::Scene::default();
        let mut pen =
            crate::ds::ScenePen { scene: &mut scene, text: &mut text, icons: &icons, ds: &ctx };
        list.paint(&mut pen, (Rect::new((0.0, 0.0), (400.0, 200.0)), &Projects));
        let (avatar, _) = list.icons_drawn()[0];
        let glyphs = scene.layers().iter().flat_map(|l| l.glyphs.iter()).map(|g| g.origin.x);
        glyphs.filter(|x| *x >= avatar.min_x() && *x < avatar.max_x()).count()
    };
    assert_eq!(over_avatar(false), over_avatar(true));
}

/// A row standing for a declaration: its kind's letter, its label in the code font.
struct Declaration(bool);

impl ListSource for Declaration {
    type Key = usize;
    fn generation(&self) -> u64 {
        1
    }
    fn len(&self) -> usize {
        1
    }
    fn key(&self, i: usize) -> usize {
        i
    }
    fn row(&self, _: usize) -> Row<'_> {
        let color = kernel::Rgba::rgb(0x3366cc);
        Row::new("iiiiWWWW").icon(RowIcon::Glyph { text: "ƒ", color }).code(self.0)
    }
}

/// The glyphs a list drew: where each starts.
fn glyph_xs(list: &mut ListView<usize>, source: &dyn ListSource<Key = usize>) -> Vec<f32> {
    let palette = Palette::dark();
    let ctx = crate::ds::Ctx::new(&palette, 1.0);
    let icons = icons::Icons::builtin();
    let mut text = TextSystem::new();
    let mut scene = render_api::Scene::default();
    let mut pen =
        crate::ds::ScenePen { scene: &mut scene, text: &mut text, icons: &icons, ds: &ctx };
    list.paint(&mut pen, (Rect::new((0.0, 0.0), (400.0, 200.0)), source));
    scene.layers().iter().flat_map(|l| l.glyphs.iter()).map(|g| g.origin.x).collect()
}

/// A kind's letter sits in the icon's place, found as the row's icon, the label after it; a
/// label in the code font is laid out by it (its letters all as wide), not the UI's.
#[test]
fn a_kind_s_letter_takes_the_icon_s_place_and_code_labels_use_the_code_font() {
    let mut list = ListView::<usize>::new(ListLook::default());
    let code = glyph_xs(&mut list, &Declaration(true));
    let (icon, n) = list.icons_drawn()[0];
    assert_eq!((n, icon.size.width), (0, 16.0));
    assert!(code[0] >= icon.min_x() && code[0] < icon.max_x(), "the letter in it: {code:?}");
    assert!(code[1..].iter().all(|x| *x > icon.max_x()), "the label after it");
    let ui = glyph_xs(&mut ListView::<usize>::new(ListLook::default()), &Declaration(false));
    // The widest step between two letters less the narrowest: "i" against "W".
    let spread = |xs: &[f32]| {
        let steps = xs.windows(2).map(|w| w[1] - w[0]);
        let (low, high) = steps.fold((f32::MAX, f32::MIN), |(a, b), s| (a.min(s), b.max(s)));
        high - low
    };
    assert!(spread(&code[1..]) <= 1.5, "monospace: {code:?}");
    assert!(spread(&ui[1..]) > 3.0, "the UI's font isn't: {ui:?}");
}

/// Rows whose owner scrolls them with more (`bar_by_owner`) draw no scrollbar of their own.
#[test]
fn rows_scrolled_by_their_owner_have_no_bar() {
    let names = Names((0..40).map(|_| "row").collect());
    let mut list = ListView::<usize>::new(ListLook { bar_by_owner: true, ..ListLook::default() });
    paint(&mut list, &names);
    list.scroll(1.0);
    paint(&mut list, &names);
    assert!(!(0..400).any(|x| list.on_bar(Point::new(x as f32, 10.0))), "no bar");
    assert!(list.content_height() > 400.0, "its rows' height told");
}

/// Rows with a state on their right: an icon and a spinner.
struct States(icons::IconId);

impl ListSource for States {
    type Key = usize;
    fn generation(&self) -> u64 {
        1
    }
    fn len(&self) -> usize {
        3
    }
    fn key(&self, i: usize) -> usize {
        i
    }
    fn row(&self, i: usize) -> Row<'_> {
        let state = match i {
            0 => Decoration::Icon { id: self.0, color: Palette::dark().danger },
            1 => Decoration::Busy,
            _ => Decoration::Empty,
        };
        Row::new("service").decorations(&[state])
    }
}

/// A state's icon and spinner are drawn on their rows' right, each found under the mouse
/// (a tooltip's anchor); an empty one takes nothing.
#[test]
fn an_icon_and_a_spinner_are_a_row_s_decorations() {
    let source = States(icons::Icons::builtin().id_or_file("circle-alert"));
    let mut list = ListView::<usize>::default();
    paint(&mut list, &source);
    let drawn = list.decorations_drawn().to_vec();
    assert_eq!(drawn.iter().map(|(_, n, _)| *n).collect::<Vec<_>>(), [0, 1]);
    for (at, n, _) in drawn {
        assert!(at.size.width > 0.0 && at.max_x() <= 300.0, "inside the row: {at:?}");
        assert_eq!(list.decoration_at(at.center()).map(|(row, ..)| row), Some(n));
    }
}

/// Rows with an icon's button (hidden on the first: its room kept), a dot, and a tint.
struct StarRows;

/// The tint of the second row.
const TINT: kernel::Rgba = kernel::Rgba::new((0.9, 0.2, 0.1), 0.18);
/// The dot before the second row's icon.
const LEAD: kernel::Rgba = kernel::Rgba::new((0.1, 0.3, 0.9), 1.0);

impl ListSource for StarRows {
    type Key = usize;
    fn generation(&self) -> u64 {
        1
    }
    fn len(&self) -> usize {
        2
    }
    fn key(&self, i: usize) -> usize {
        i
    }
    fn row(&self, i: usize) -> Row<'_> {
        let shown = i == 1;
        let star = Decoration::Ghost { icon: "star", on: shown, hovered: false, shown };
        let dot = Decoration::Dot(Palette::dark().accent);
        let row = Row::new("session")
            .icon(RowIcon::Folder { name: "file", color: Palette::dark().text_muted });
        let row = row.lead(shown.then_some(crate::list_view::Lead::Dot(LEAD)));
        row.decorations(&[star, dot][..]).tint(shown.then_some(TINT))
    }
}

/// An icon's button in one column on every row, found under the mouse, drawn only where
/// shown; a dot beside it; a row's tint as its fill; a dot before its icon.
#[test]
fn an_icon_button_keeps_its_column_and_a_row_is_tinted() {
    let palette = Palette::dark();
    let ctx = crate::ds::Ctx::new(&palette, 1.0);
    let icons = icons::Icons::builtin();
    let mut text = TextSystem::new();
    let mut scene = render_api::Scene::default();
    let mut list = ListView::<usize>::default();
    let mut pen =
        crate::ds::ScenePen { scene: &mut scene, text: &mut text, icons: &icons, ds: &ctx };
    list.paint(&mut pen, (Rect::new((0.0, 0.0), (300.0, 84.0)), &StarRows));
    let buttons: Vec<Rect> =
        list.decorations_drawn().iter().filter(|(.., k)| *k == 0).map(|(r, ..)| *r).collect();
    assert_eq!(buttons.len(), 2, "the hidden one keeps its room");
    assert_eq!(buttons[0].min_x(), buttons[1].min_x(), "in one column");
    assert_eq!(list.decoration_at(buttons[0].center()).map(|(n, k, _)| (n, k)), Some((0, 0)));
    let dots = list.decorations_drawn().iter().filter(|(.., k)| *k == 1).count();
    assert_eq!(dots, 2);
    let icon = list.icons_drawn().iter().find(|(_, n)| *n == 1).map(|(r, _)| *r);
    let icon = icon.expect("the second row's icon drawn");
    let quads: Vec<_> = scene.layers().iter().flat_map(|l| l.quads.iter()).collect();
    assert!(quads.iter().any(|q| q.color == TINT), "the second row tinted");
    let leads: Vec<_> = quads.iter().filter(|q| q.color == LEAD).collect();
    assert_eq!(leads.len(), 1, "one dot, on the second row only");
    assert!(leads[0].bounds.max_x() < icon.min_x(), "before its icon");
    assert!(leads[0].bounds.min_y() > icon.min_y() - 4.0, "on its row");
}

/// Requests: their method as a word in the icon's place.
struct Methods;

impl ListSource for Methods {
    type Key = usize;
    fn generation(&self) -> u64 {
        1
    }
    fn len(&self) -> usize {
        2
    }
    fn key(&self, i: usize) -> usize {
        i
    }
    fn row(&self, i: usize) -> Row<'_> {
        let text = if i == 0 { "GET" } else { "PROPPATCH" };
        Row::new("request").icon(RowIcon::Word { text, color: Palette::dark().accent })
    }
}

/// A word in the icon's place takes a column's room at least (the labels after the short ones
/// line up), more when it's longer; found as the row's icon.
#[test]
fn a_word_in_the_icon_s_place_keeps_its_column() {
    let mut list = ListView::<usize>::default();
    paint(&mut list, &Methods);
    let words: Vec<Rect> = list.icons_drawn().iter().map(|(r, _)| *r).collect();
    assert_eq!(words.len(), 2);
    assert!(words[0].size.width >= 39.0, "a column at least: {:?}", words[0]);
    assert!(words[1].size.width > words[0].size.width, "a long one takes its own room");
}

/// Entries by size: a swatch before the icon (their slice's color), a bar of their share.
struct Shares;

/// The swatch's color.
const SWATCH: kernel::Rgba = kernel::Rgba::new((0.2, 0.7, 0.4), 1.0);

impl ListSource for Shares {
    type Key = usize;
    fn generation(&self) -> u64 {
        1
    }
    fn len(&self) -> usize {
        2
    }
    fn key(&self, i: usize) -> usize {
        i
    }
    fn row(&self, i: usize) -> Row<'_> {
        let share = if i == 0 { 1.0 } else { 0.25 };
        let bar = Decoration::Bar { share, color: SWATCH, width: 120.0 };
        Row::new("entry")
            .icon(RowIcon::Folder { name: "folder", color: Palette::dark().text_muted })
            .lead(Some(crate::list_view::Lead::Swatch(SWATCH)))
            .decorations(&[bar][..])
    }
}

/// A bar as wide as its owner says, in one column on every row; a swatch before the icon.
#[test]
fn a_bar_and_a_swatch_are_drawn_where_they_go() {
    let palette = Palette::dark();
    let ctx = crate::ds::Ctx::new(&palette, 1.0);
    let icons = icons::Icons::builtin();
    let mut text = TextSystem::new();
    let mut scene = render_api::Scene::default();
    let mut list = ListView::<usize>::default();
    let mut pen =
        crate::ds::ScenePen { scene: &mut scene, text: &mut text, icons: &icons, ds: &ctx };
    list.paint(&mut pen, (Rect::new((0.0, 0.0), (400.0, 84.0)), &Shares));
    let bars: Vec<Rect> = list.decorations_drawn().iter().map(|(r, ..)| *r).collect();
    assert_eq!(bars.len(), 2);
    assert!(bars.iter().all(|b| b.size.width == 120.0), "{bars:?}");
    assert_eq!(bars[0].min_x(), bars[1].min_x(), "in one column");
    let icon = list.icons_drawn()[0].0;
    let quads: Vec<_> = scene.layers().iter().flat_map(|l| l.quads.iter()).collect();
    let swatches: Vec<_> =
        quads.iter().filter(|q| q.color == SWATCH && q.bounds.size.width == 10.0).collect();
    assert_eq!(swatches.len(), 2, "one per row");
    assert!(swatches[0].bounds.max_x() < icon.min_x(), "before the icon");
}

/// A file with the line found in it: its badge after its name or after its folder, the
/// line's code under them.
struct Found(bool);

impl ListSource for Found {
    type Key = usize;
    fn generation(&self) -> u64 {
        1
    }
    fn len(&self) -> usize {
        1
    }
    fn key(&self, i: usize) -> usize {
        i
    }
    fn row(&self, _: usize) -> Row<'_> {
        let line = Decoration::Badge { text: "12", tone: crate::ds::Tone::Accent };
        Row::new("name.txt")
            .detail("some/folder/deeper")
            .tags(&[line][..])
            .tags_first(self.0)
            .subtitle(Some("let x = 1;"))
            .subtitle_code(true)
            .height(Some(56.0))
    }
}

/// Where a row's first tag was drawn (its badge), and the scene it drew.
fn badge_x(source: &Found, opacity: f32) -> (f32, render_api::Scene) {
    let palette = Palette::dark();
    let ctx = crate::ds::Ctx::new(&palette, 1.0);
    let icons = icons::Icons::builtin();
    let mut text = TextSystem::new();
    let mut scene = render_api::Scene::default();
    let look = ListLook { own_heights: true, ..ListLook::default() };
    let mut list = ListView::<usize>::new(look);
    list.set_opacity(opacity);
    let mut pen =
        crate::ds::ScenePen { scene: &mut scene, text: &mut text, icons: &icons, ds: &ctx };
    list.paint(&mut pen, (Rect::new((0.0, 0.0), (500.0, 100.0)), source));
    let (at, ..) = list.decorations_drawn()[0];
    (at.min_x(), scene)
}

/// Tags first: the badge right after the name, before its folder; otherwise after the
/// folder.
#[test]
fn a_row_s_tags_come_before_its_detail_when_asked() {
    let (first, _) = badge_x(&Found(true), 1.0);
    let (after, _) = badge_x(&Found(false), 1.0);
    assert!(first < after, "{first} before {after}");
}

/// A list at its owner's opacity: everything it drew faded by it.
#[test]
fn a_list_is_drawn_at_its_owner_s_opacity() {
    let alphas = |scene: &render_api::Scene| -> Vec<f32> {
        let layers = scene.layers().iter();
        layers.flat_map(|l| l.glyphs.iter().map(|g| g.color.a)).collect()
    };
    let (_, whole) = badge_x(&Found(true), 1.0);
    let (_, faded) = badge_x(&Found(true), 0.5);
    let (whole, faded) = (alphas(&whole), alphas(&faded));
    assert!(!whole.is_empty() && whole.len() == faded.len());
    assert!(whole.iter().zip(&faded).all(|(w, f)| (w * 0.5 - f).abs() < 1e-4), "{faded:?}");
}

/// A new list's rows appear one after another: the first faded at its start.
#[test]
fn a_new_list_s_rows_appear_one_after_another() {
    let mut list = ListView::<usize>::default();
    let now = kernel::time::now();
    list.appear_rows(now);
    assert!(list.rows_appearing(now));
    assert!(!list.rows_appearing(now + std::time::Duration::from_secs(5)));
}

/// Rows filtered by what's typed: fewer (none) at a new generation.
struct Filtered(Vec<&'static str>, u64);

impl ListSource for Filtered {
    type Key = usize;
    fn generation(&self) -> u64 {
        self.1
    }
    fn len(&self) -> usize {
        self.0.len()
    }
    fn key(&self, i: usize) -> usize {
        // As an owner's own rows are read: by their place, past the end a panic.
        assert!(i < self.0.len(), "row {i} asked of {}", self.0.len());
        i
    }
    fn row(&self, i: usize) -> Row<'_> {
        Row::new(self.0[i])
    }
}

/// Rows listed anew (a filter typed) between a paint and the mouse: the places drawn last
/// name no row until the list is drawn again, so the mouse, a press or a click never ask the
/// source for a row it no longer has.
#[test]
fn rows_listed_anew_before_a_paint_are_never_read_by_their_old_places() {
    let mut list = ListView::<usize>::default();
    paint(&mut list, &Filtered(vec!["a", "b", "c"], 1));
    let on_last = Point::new(50.0, 2.0 * ROW_HEIGHT + 4.0);
    assert_eq!(list.key_at(on_last, &Filtered(vec!["a", "b", "c"], 1)), Some(2));
    let none = Filtered(Vec::new(), 2);
    assert_eq!(list.key_at(on_last, &none), None);
    assert!(!list.press(on_last, &none));
    assert_eq!(list.click(on_last, &none), None);
    // Fewer rows, the one under the mouse gone: nothing until drawn again.
    let fewer = Filtered(vec!["a"], 3);
    assert_eq!(list.key_at(on_last, &fewer), None);
    paint(&mut list, &fewer);
    assert_eq!(list.key_at(Point::new(50.0, 4.0), &fewer), Some(0));
}

/// A key after a quiet moment tells its row at once; keys coming fast (↓ held) tell only
/// the last row, once they stop; a click tells none, and a list that didn't ask nothing.
#[test]
fn a_row_rested_on_is_told_once() {
    let clock = kernel::time::TestClock::stopped();
    let source = Names(vec!["alpha", "beta", "gamma"]);
    let look = ListLook { rest_after: Some(REST_AFTER), ..ListLook::default() };
    let mut list = ListView::<usize>::new(look);
    paint(&mut list, &source);
    list.key(ViewerKey::Down, &source);
    assert_eq!(list.take_rested(), Some(0), "one key: at once");
    assert_eq!(list.take_rested(), None, "once");
    clock.advance(REST_AFTER / 4);
    list.key(ViewerKey::Down, &source);
    clock.advance(REST_AFTER / 4);
    list.key(ViewerKey::Down, &source);
    assert_eq!(list.take_rested(), None, "keys coming fast: not yet");
    assert_eq!(list.next_frame(), Some(kernel::time::now() + REST_AFTER), "one frame then");
    clock.advance(REST_AFTER);
    assert_eq!(list.take_rested(), Some(2), "the last one chosen");
    assert_eq!(list.next_frame(), None);
    clock.advance(REST_AFTER);
    list.key(ViewerKey::Up, &source);
    let (rect, _) = list.drawn()[0];
    list.press(rect.center(), &source);
    assert_eq!(list.take_rested(), None, "the mouse took over");
    let mut plain = ListView::<usize>::default();
    paint(&mut plain, &source);
    plain.key(ViewerKey::Down, &source);
    clock.advance(REST_AFTER);
    assert_eq!(plain.take_rested(), None, "not asked");
}

/// Three rows: a short name opened, its row, a long name beside it at its level.
struct Opened;

impl ListSource for Opened {
    type Key = usize;
    fn generation(&self) -> u64 {
        1
    }
    fn len(&self) -> usize {
        3
    }
    fn key(&self, i: usize) -> usize {
        i
    }
    fn row(&self, i: usize) -> Row<'_> {
        let name = ["id", "inside", "a much longer name"][i];
        Row::new(name).detail("41 rows")
    }
}

/// The rows' levels: the second inside the first.
struct Levels;

impl crate::list_view::source::Shape for Levels {
    fn stamp(&self) -> u64 {
        1
    }
    fn len(&self) -> usize {
        3
    }
    fn source(&self, n: usize) -> usize {
        n
    }
    fn depth(&self, n: usize) -> usize {
        usize::from(n == 1)
    }
    fn folder(&self, n: usize) -> Option<bool> {
        (n != 1).then_some(n == 0)
    }
}

/// A row opened keeps its detail in its siblings' column: the rows inside it don't part it
/// from them.
#[test]
fn an_opened_row_s_detail_stays_in_its_siblings_column() {
    let look = ListLook { aligned_details: true, ..Default::default() };
    let mut list = ListView::<usize>::new(look);
    let palette = Palette::dark();
    let ctx = crate::ds::Ctx::new(&palette, 1.0);
    let icons = icons::Icons::builtin();
    let (mut text, mut scene) = (TextSystem::new(), render_api::Scene::default());
    let mut pen =
        crate::ds::ScenePen { scene: &mut scene, text: &mut text, icons: &icons, ds: &ctx };
    list.paint_in(&mut pen, (Rect::new((0.0, 0.0), (400.0, 140.0)), &Opened, &Levels));
    let (opened, beside) = (list.detail_column(0), list.detail_column(2));
    assert_eq!(opened, beside, "one column");
    assert!(list.detail_column(1) < beside, "the row inside: its own");
}

/// Tables, the one with the longest name far below the others.
struct FarLongest(Vec<String>);

impl ListSource for FarLongest {
    type Key = usize;
    fn generation(&self) -> u64 {
        1
    }
    fn len(&self) -> usize {
        self.0.len()
    }
    fn key(&self, i: usize) -> usize {
        i
    }
    fn row(&self, i: usize) -> Row<'_> {
        Row::new(&self.0[i]).detail("41 rows")
    }
}

/// The details' column is the whole list's: it's where the longest name asks from the start,
/// and scrolling to that name moves nothing.
#[test]
fn the_details_column_stays_while_the_list_scrolls() {
    let mut names: Vec<String> = (0..200).map(|i| format!("item_{i}")).collect();
    names[150] = "a_much_longer_name_than_the_rest".into();
    let source = FarLongest(names);
    let look = ListLook { aligned_details: true, ..Default::default() };
    let mut list = ListView::<usize>::new(look);
    paint(&mut list, &source);
    assert!(list.drawn().iter().all(|(_, n)| *n < 150), "the longest isn't in view");
    let before = list.detail_column(0);
    list.key(ViewerKey::End, &source);
    paint(&mut list, &source);
    let first = list.drawn()[0].1;
    assert!(first > 0, "scrolled");
    assert_eq!(list.detail_column(first), before, "the same column");
    let font = crate::ds::Ctx::new(&Palette::dark(), 1.0).ui_font(0.0);
    let longest = TextSystem::new().shape_line(&source.0[150], &font).width;
    assert_eq!(before, Some(longest), "after the longest name");
}

/// A drag its owner takes elsewhere (a row let go over a text) is given up: the release that
/// follows drops nothing.
#[test]
fn a_drag_given_up_drops_nothing() {
    let source = Names(vec!["alpha", "beta", "gamma"]);
    let mut list = ListView::<usize>::default();
    tall(&mut list, &source);
    let accepts = |_: &usize, _: &DropInto<usize>| true;
    list.press(Point::new(100.0, 14.0), &source);
    list.drag(Point::new(100.0, 45.0), &source, &accepts);
    assert_eq!(list.dragged(), Some(&0));
    assert_eq!(list.cancel_drag(), Some(0));
    assert_eq!(list.dragged(), None);
    assert_eq!(list.release(&source).event, None);
}

/// Rows appearing one after another ask for their own frames while they do; then none.
#[test]
fn appearing_rows_ask_for_their_own_frames() {
    let clock = kernel::time::TestClock::stopped();
    let source = Names(vec!["alpha", "beta", "gamma"]);
    let mut list = ListView::<usize>::default();
    let palette = Palette::dark();
    let ctx = crate::ds::Ctx::new(&palette, 1.0);
    let icons = icons::Icons::builtin();
    let mut text = TextSystem::new();
    let mut painted = |list: &mut ListView<usize>| {
        let mut scene = render_api::Scene::default();
        let mut pen =
            crate::ds::ScenePen { scene: &mut scene, text: &mut text, icons: &icons, ds: &ctx };
        list.paint(&mut pen, (Rect::new((0.0, 0.0), (300.0, 84.0)), &source));
        scene.frame_wish()
    };
    assert_eq!(painted(&mut list).due(), None, "still: nothing");
    list.appear_rows(clock.now());
    let wish = painted(&mut list);
    assert_eq!(wish.wished().collect::<Vec<_>>(), [("list-rows", clock.now())]);
    clock.advance(std::time::Duration::from_secs(5));
    assert_eq!(painted(&mut list).due(), None, "in place");
}

/// Why a name is refused stands in a tip under its field, over the rows, wherever the mouse
/// is; the field is red even in a theme whose danger color is a black; fine again: neither.
#[test]
fn a_refused_name_is_red_and_says_why_under_its_field() {
    let source = Names(vec!["a", "b", "c", "d"]);
    let mut list = ListView::<usize>::new(ListLook::default());
    let palette = Palette {
        danger: kernel::Rgba::BLACK,
        accent: kernel::Rgba::BLACK,
        input_background: kernel::Rgba::WHITE,
        ..Palette::dark()
    };
    let icons = icons::Icons::builtin();
    let ctx = crate::ds::Ctx::new(&palette, 1.0);
    let mut text = text_layout::TextSystem::new();
    let mut drawn = |list: &mut ListView<usize>| {
        let mut scene = render_api::Scene::default();
        let mut pen =
            crate::ds::ScenePen { scene: &mut scene, text: &mut text, icons: &icons, ds: &ctx };
        list.paint(&mut pen, (Rect::new((0.0, 0.0), (300.0, 200.0)), &source));
        scene
    };
    list.begin_edit(0, "b");
    let red = |scene: &render_api::Scene| {
        let quads: Vec<_> = scene.layers().iter().flat_map(|l| &l.quads).collect();
        quads.iter().any(|q| q.border_color == palette.alarm())
    };
    let fine = drawn(&mut list);
    assert!(!red(&fine));
    let layers = fine.layers().len();
    list.set_edit_error(Some("b already exists".into()));
    let refused = drawn(&mut list);
    assert!(palette.alarm().to_hsl().1 > 0.5, "a red, not the theme's black");
    assert!(red(&refused));
    assert_eq!(refused.layers().len(), layers + 1, "the tip, over the rows");
    let tip = refused.layers().last().unwrap();
    let field = list.editing_at().unwrap();
    assert!(!tip.glyphs.is_empty(), "why");
    assert!(tip.glyphs.iter().all(|g| g.origin.y > field.max_y()), "under the field");
    assert!(list.is_editing(), "the writing goes on");
    list.set_edit_error(None);
    assert_eq!(drawn(&mut list).layers().len(), layers);
}
