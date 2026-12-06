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
    list.set_edit_error(true);
    paint(&mut list, &source);
    assert!(list.edit_error());
    assert_eq!(list.new_item().map(|i| i.hint.as_str()), Some("New file"));
    list.cancel_edit();
    assert!(!list.edit_error(), "gone with the edit");
    list.begin_edit_with(1, ui_kit::TextInput::new("b"));
    assert_eq!(list.edited(), Some(&1));
    assert_eq!(list.field().map(|f| f.text().to_owned()).as_deref(), Some("b"));
    assert!(list.set_drop_target(Some(0)));
    assert!(!list.set_drop_target(Some(0)), "the same: nothing changed");
    assert_eq!(list.drop_target(), Some(&0));
}
