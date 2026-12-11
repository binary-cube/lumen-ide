use super::*;
use crate::list_view::{Decoration, Decorations, DropInto, EditKey, NewItem, Row, RowIcon};
use crate::palette::Palette;
use crate::tools::panel::KeyReach;
use text_layout::TextSystem;

/// A tree for the tests: (key, depth, folder, name) in pre-order.
struct Nodes(Vec<(u32, usize, bool, String)>);

impl ListSource for Nodes {
    type Key = u32;
    fn generation(&self) -> u64 {
        self.0.len() as u64
    }
    fn len(&self) -> usize {
        self.0.len()
    }
    fn key(&self, i: usize) -> u32 {
        self.0[i].0
    }
    fn row(&self, i: usize) -> Row<'_> {
        const PROD: [Decoration<'static>; 2] = [
            Decoration::Count(2),
            Decoration::Badge { text: "PROD", tone: crate::ds::Tone::Danger },
        ];
        let row = Row::new(&self.0[i].3);
        if self.0[i].2 { row.decorations(&PROD) } else { row }
    }
}

impl TreeSource for Nodes {
    fn depth(&self, i: usize) -> usize {
        self.0[i].1
    }
    fn is_folder(&self, i: usize) -> bool {
        self.0[i].2
    }
}

/// src/ { lib.rs, bin/ { main.rs } }, README.md
fn nodes() -> Nodes {
    Nodes(vec![
        (1, 0, true, "src".into()),
        (2, 1, true, "bin".into()),
        (3, 2, false, "main.rs".into()),
        (4, 1, false, "lib.rs".into()),
        (5, 0, false, "README.md".into()),
    ])
}

/// Draws it; what it wished while drawn (the frames it asks for itself).
fn paint(tree: &mut TreeView<u32>, source: &Nodes, height: f32) -> render_api::FrameWish {
    let palette = Palette::dark();
    let ctx = crate::ds::Ctx::new(&palette, 1.0);
    let icons = icons::Icons::builtin();
    let mut text = TextSystem::new();
    let mut scene = render_api::Scene::default();
    let mut pen = ScenePen { scene: &mut scene, text: &mut text, icons: &icons, ds: &ctx };
    tree.paint(&mut pen, (Rect::new((0.0, 0.0), (300.0, height)), source));
    scene.frame_wish()
}

/// It asked for a frame now, by its name, while drawn.
fn asks_now(wish: &render_api::FrameWish) -> bool {
    let now = kernel::time::now();
    wish.wished().any(|(by, at)| by == "list" && at <= now)
}

/// A closed folder's insides aren't shown, nested ones too; opened, they are again.
#[test]
fn a_closed_folder_hides_what_it_holds() {
    let source = nodes();
    let mut tree = TreeView::<u32>::default();
    assert_eq!(tree.shown_len(&source), 5);
    tree.set_folded(2, true);
    assert_eq!(tree.shown_len(&source), 4, "bin's main.rs hidden");
    tree.set_folded(1, true);
    assert_eq!(tree.shown_len(&source), 2, "src and README.md");
    tree.toggle(1);
    assert_eq!(tree.shown_len(&source), 4, "bin still closed inside");
    tree.unfold_all();
    assert_eq!(tree.shown_len(&source), 5);
}

/// The keys as every tree: ↑ ↓ through every row (a parent isn't skipped), ← up to the
/// folder then closing it, → opening it then going in, ↵ on a leaf opening it.
#[test]
fn the_keys_move_fold_and_open() {
    let source = nodes();
    let mut tree = TreeView::<u32>::default();
    paint(&mut tree, &source, 400.0);
    let key = |tree: &mut TreeView<u32>, k| tree.key(k, &source);
    assert_eq!(key(&mut tree, ViewerKey::Down), Some(ListEvent::Chosen(1)));
    assert_eq!(key(&mut tree, ViewerKey::Down), Some(ListEvent::Chosen(2)));
    assert_eq!(key(&mut tree, ViewerKey::Down), Some(ListEvent::Chosen(3)));
    assert_eq!(
        key(&mut tree, ViewerKey::Up),
        Some(ListEvent::Chosen(2)),
        "the parent isn't skipped"
    );
    assert_eq!(key(&mut tree, ViewerKey::Down), Some(ListEvent::Chosen(3)));
    assert_eq!(
        key(&mut tree, ViewerKey::Left),
        Some(ListEvent::Chosen(2)),
        "← from a leaf: its folder"
    );
    assert_eq!(key(&mut tree, ViewerKey::Left), Some(ListEvent::Toggled(2)), "← on an open folder");
    assert!(tree.is_folded(&2));
    assert_eq!(tree.shown_len(&source), 4);
    assert_eq!(key(&mut tree, ViewerKey::Right), Some(ListEvent::Toggled(2)), "→ opens it");
    assert!(!tree.is_folded(&2));
    assert_eq!(key(&mut tree, ViewerKey::Right), Some(ListEvent::Chosen(3)), "→ again: in");
    assert_eq!(key(&mut tree, ViewerKey::Enter), Some(ListEvent::Opened(3)), "↵ on a leaf");
    assert!(!tree.list_mut().keeps_keyboard(), "what it opened takes the keys");
    assert_eq!(key(&mut tree, ViewerKey::End), Some(ListEvent::Chosen(5)));
    assert_eq!(key(&mut tree, ViewerKey::Down), None, "at the end: nothing");
    assert_eq!(tree.typed("l", &source), Some(ListEvent::Chosen(4)), "letters: lib.rs");
}

/// A click on a folder folds it (and chooses it), on a leaf opens it; the row under the
/// mouse is found as drawn.
#[test]
fn a_click_folds_a_folder_and_opens_a_leaf() {
    let source = nodes();
    let mut tree = TreeView::<u32>::default();
    paint(&mut tree, &source, 400.0);
    let row = |n: f32| Point::new(100.0, n * 28.0 + 14.0);
    assert_eq!(tree.key_at(row(1.0), &source), Some(2));
    assert_eq!(tree.click(row(1.0), &source), Some(ListEvent::Toggled(2)));
    assert!(tree.is_folded(&2));
    assert_eq!(tree.list().chosen(), Some(&2));
    // The rows slide up into place.
    kernel::eventually::Wait::up_to(std::time::Duration::from_secs(2))
        .saying(|| "the fold never settled".into())
        .surely(|| {
            paint(&mut tree, &source, 400.0);
            !tree.moving()
        });
    assert_eq!(tree.key_at(row(2.0), &source), Some(4), "main.rs hidden: lib.rs moved up");
    assert_eq!(tree.click(row(2.0), &source), Some(ListEvent::Opened(4)));
    assert_eq!(tree.click(Point::new(100.0, 390.0), &source), None, "below the rows");
}

/// A very large tree: only the rows in view are laid out and drawn, wherever it's scrolled;
/// the rows shown are worked out once for a generation and its folds.
#[test]
fn only_the_rows_in_view_are_drawn() {
    let source = Nodes(
        (0..100_000)
            .map(|i| (i, usize::from(i % 3 != 0), i % 3 == 0, format!("node {i}")))
            .collect(),
    );
    let mut tree = TreeView::<u32>::default();
    paint(&mut tree, &source, 280.0);
    assert!(tree.list().drawn().len() <= 11, "{} drawn", tree.list().drawn().len());
    assert!(tree.list_mut().scroll(28.0 * 50_000.0));
    paint(&mut tree, &source, 280.0);
    assert!(tree.list().drawn().len() <= 11);
    let first = tree.list().drawn().first().map(|(_, n)| *n).unwrap_or_default();
    assert!(first >= 50_000, "scrolled there: row {first}");
    // Worked out once: the same generation and folds, nothing again.
    let built = tree.built;
    paint(&mut tree, &source, 280.0);
    assert_eq!(tree.built, built);
}

/// The chosen row's folder's guide is the stronger one, over the rows that folder holds
/// (found once for the rows shown and the choice); a top-level row has none.
#[test]
fn the_chosen_rows_folder_has_the_stronger_guide() {
    let source = nodes();
    let mut tree = TreeView::<u32>::default();
    paint(&mut tree, &source, 400.0);
    let (list, shape) = tree.parts(&source);
    list.choose(3);
    let active = list.active_guide((&source, &shape)).expect("main.rs is in bin/");
    assert_eq!(active.level, 1, "bin's level (src's children have none)");
    assert!(active.holds(2) && !active.holds(1) && !active.holds(3), "only bin's rows");
    list.choose(4);
    assert!(list.active_guide((&source, &shape)).is_none(), "lib.rs: src's, no guide");
}

/// "Show the current item" opens every folder on its way and chooses it; "collapse all"
/// closes every folder.
#[test]
fn reveal_opens_the_way_and_fold_all_closes_everything() {
    let source = nodes();
    let mut tree = TreeView::<u32>::default();
    tree.fold_all(&source);
    assert_eq!(tree.shown_len(&source), 2, "src and README.md");
    assert!(tree.reveal(3, &source));
    assert!(!tree.is_folded(&1) && !tree.is_folded(&2), "src and bin opened");
    assert_eq!(tree.list().chosen(), Some(&3));
    assert_eq!(tree.shown_len(&source), 5);
    assert!(!tree.reveal(99, &source), "no such node");
}

/// A row dragged onto a folder goes into it; onto a leaf, into the leaf's folder; below the
/// rows, to the top; where its owner refuses, nowhere. A press released without moving is a
/// click.
#[test]
fn a_row_dragged_drops_into_a_folder() {
    let source = nodes();
    let mut tree = TreeView::<u32>::default();
    paint(&mut tree, &source, 400.0);
    let row = |n: f32| Point::new(100.0, n * 28.0 + 14.0);
    // Not into its own folder.
    let accepts = |from: &u32, into: &DropInto<u32>| match into {
        DropInto::Folder(f) => *f != 2 || *from != 3,
        DropInto::Top => true,
        DropInto::Before(_) | DropInto::After(_) => false,
    };
    assert!(tree.press(row(2.0), &source), "main.rs pressed");
    assert!(!tree.drag(Point::new(101.0, 2.0 * 28.0 + 15.0), &source, &accepts), "not yet");
    assert!(tree.drag(row(0.0), &source, &accepts));
    assert!(tree.list().is_dragging());
    paint(&mut tree, &source, 400.0);
    assert!(tree.drag(row(3.0), &source, &accepts), "onto lib.rs: into src");
    assert!(tree.drag(row(1.0), &source, &accepts), "onto bin: its own, refused");
    let released = tree.release(&source);
    assert!(released.held);
    assert_eq!(released.event, None, "refused: nowhere");
    tree.press(row(2.0), &source);
    tree.drag(Point::new(100.0, 380.0), &source, &accepts);
    let dropped = Some(ListEvent::Dropped { from: 3, into: DropInto::Top });
    assert_eq!(tree.release(&source).event, dropped, "below the rows: the top");
    tree.press(row(1.0), &source);
    assert_eq!(tree.release(&source).event, Some(ListEvent::Toggled(2)), "a click folds");
    assert!(tree.is_folded(&2));
}

/// A label edited in its place: typing replaces it, ↵ gives the name, Esc gives it up; the
/// field is drawn where the label was.
#[test]
fn a_label_is_renamed_in_its_place() {
    let source = nodes();
    let mut tree = TreeView::<u32>::default();
    tree.list_mut().begin_edit(4, "lib.rs");
    paint(&mut tree, &source, 400.0);
    assert!(tree.list().editing_at().is_some(), "its field drawn");
    assert!(tree.list_mut().edit_text("core.rs\nmore"));
    assert_eq!(tree.list_mut().edit_key(ViewerKey::Left), EditKey::Taken);
    let renamed = ListEvent::Renamed { key: 4, name: "core.rs".into() };
    assert_eq!(tree.list_mut().edit_key(ViewerKey::Enter), EditKey::Done(renamed));
    assert!(!tree.list().is_editing());
    tree.list_mut().begin_edit(4, "lib.rs");
    assert_eq!(tree.list_mut().edit_key(ViewerKey::Escape), EditKey::Taken);
    assert!(!tree.list().is_editing(), "given up");
    assert_eq!(tree.list_mut().edit_key(ViewerKey::Enter), EditKey::Ignored);
}

/// A filter keeps the nodes whose names hold it (case aside) and the folders on their way,
/// open even when folded; cleared, the folds are back.
#[test]
fn a_filter_keeps_matches_and_their_folders() {
    let source = nodes();
    let mut tree = TreeView::<u32>::default();
    tree.set_folded(1, true);
    tree.set_filter("MAIN");
    assert_eq!(tree.filter(), "main");
    assert_eq!(tree.shown_len(&source), 3, "src, bin, main.rs");
    paint(&mut tree, &source, 400.0);
    let row = |n: f32| Point::new(100.0, n * 28.0 + 14.0);
    assert_eq!(tree.click(row(0.0), &source), Some(ListEvent::Toggled(1)));
    assert_eq!(tree.shown_len(&source), 3, "filtered: a click doesn't fold");
    tree.set_filter("nothing");
    assert_eq!(tree.shown_len(&source), 0);
    tree.set_filter("");
    assert_eq!(tree.shown_len(&source), 2, "src still folded");
}

/// A folder opened or closed slides its rows (frames wanted while it moves); a filter or a new
/// listing doesn't.
#[test]
fn a_fold_slides() {
    let source = nodes();
    let mut tree = TreeView::<u32>::default();
    paint(&mut tree, &source, 400.0);
    assert!(!tree.moving());
    tree.toggle(2);
    let sliding = paint(&mut tree, &source, 400.0);
    assert!(tree.moving(), "bin closing slides");
    assert!(asks_now(&sliding), "it asks for its own frames while it slides, whoever holds it");
    tree.set_filter("lib");
    let filtered = paint(&mut tree, &source, 400.0);
    assert!(!tree.moving(), "a filter doesn't slide");
    assert!(!asks_now(&filtered), "nothing asked then");
}

/// A drag held near the bottom scrolls the rows by itself (frames wanted), and stops at the end.
#[test]
fn a_drag_near_the_edge_scrolls() {
    let source = Nodes((0..200).map(|i| (i, 0, false, format!("node {i}"))).collect());
    let mut tree = TreeView::<u32>::default();
    paint(&mut tree, &source, 280.0);
    let accepts = |_: &u32, _: &DropInto<u32>| true;
    tree.press(Point::new(100.0, 14.0), &source);
    tree.drag(Point::new(100.0, 275.0), &source, &accepts);
    assert!(tree.moving(), "near the bottom: it scrolls");
    assert!(asks_now(&paint(&mut tree, &source, 280.0)), "it asks for the frames it scrolls in");
    kernel::eventually::Wait::up_to(std::time::Duration::from_secs(2))
        .saying(|| "the rows never scrolled".into())
        .surely(|| {
            paint(&mut tree, &source, 280.0);
            tree.list().offset() > 0.0
        });
    tree.release(&source);
    assert!(!tree.moving());
}

/// A tree with its own filter field: letters typed on the rows go into it and filter them,
/// Tab goes between it and the rows, a key it doesn't use (↓) goes on to the rows, Esc
/// empties it and gives the keys back; the chosen row is edged while the rows have the keys.
#[test]
fn its_filter_field_takes_the_letters_and_gives_the_rows_back() {
    let source = nodes();
    let filter = Filter { letters: Letters::Filter, ..Filter::default() };
    let mut tree = TreeView::<u32>::default().with_filter(filter);
    tree.follow_focus(true);
    paint(&mut tree, &source, 400.0);
    assert!(tree.text_on_rows("li", &source));
    assert!(tree.typing(), "the field has the keys");
    assert_eq!(tree.filter(), "li");
    assert_eq!(tree.shown_len(&source), 2, "src and lib.rs");
    assert!(!tree.field_key(ViewerKey::Down, KeyReach::default()), "↓: the rows'");
    assert!(!tree.typing());
    assert_eq!(tree.key(ViewerKey::Down, &source), Some(ListEvent::Chosen(1)));
    assert!(tree.list().cursor().keyed(), "the rows have the keys");
    assert!(!tree.list().look().keys_edge, "no edge unless its owner asks for it");
    assert!(tree.field_key(ViewerKey::Tab, KeyReach::default()), "Tab: to the field");
    assert!(tree.typing() && !tree.list().cursor().keyed());
    assert!(tree.field_key(ViewerKey::Escape, KeyReach::default()));
    assert_eq!(tree.filter(), "", "emptied");
    assert!(!tree.typing());
    assert_eq!(tree.shown_len(&source), 5);
    // Letters that jump (and without a field): to a name.
    let mut plain = TreeView::<u32>::default().with_filter(Filter::default());
    paint(&mut plain, &source, 400.0);
    assert!(plain.text_on_rows("r", &source));
    assert_eq!(plain.list().chosen(), Some(&5), "README.md");
}

/// A closed folder held under a drag opens by itself once its time is up (frames asked for
/// then), only where its owner turned it on; let go before, it stays closed.
#[test]
fn a_folder_held_under_a_drag_opens() {
    let source = nodes();
    let wait = std::time::Duration::from_millis(20);
    let look = ListLook { spring_open: Some(wait), ..ListLook::default() };
    let mut tree = TreeView::<u32>::new(look);
    tree.toggle(1);
    paint(&mut tree, &source, 400.0);
    let accepts = |_: &u32, _: &DropInto<u32>| true;
    // src (closed), README.md: README.md dragged onto src.
    tree.press(Point::new(100.0, 42.0), &source);
    tree.drag(Point::new(100.0, 14.0), &source, &accepts);
    assert!(tree.next_frame().is_some(), "a frame asked for when it's due");
    kernel::eventually::Wait::up_to(std::time::Duration::from_secs(2))
        .saying(|| "src never opened".into())
        .surely(|| {
            paint(&mut tree, &source, 400.0);
            !tree.is_folded(&1)
        });
    assert_eq!(tree.next_frame(), None, "opened once: nothing more to wait for");
    tree.release(&source);
    // Off by default.
    let mut tree = TreeView::<u32>::default();
    tree.toggle(1);
    paint(&mut tree, &source, 400.0);
    tree.press(Point::new(100.0, 42.0), &source);
    tree.drag(Point::new(100.0, 14.0), &source, &accepts);
    assert_eq!(tree.next_frame(), None);
    std::thread::sleep(wait);
    paint(&mut tree, &source, 400.0);
    assert!(tree.is_folded(&1), "not asked for: it stays closed");
}

/// A new node is named in its place: its folder opened at once (no slide), an empty row with
/// the field under it, the rows after it a row lower; ↵ gives the name, its folder, its kind.
#[test]
fn a_new_node_is_named_under_its_folder() {
    let source = nodes();
    let mut tree = TreeView::<u32>::default();
    tree.toggle(2);
    paint(&mut tree, &source, 400.0);
    let item = NewItem { under: Some(2), folder: true, icon: RowIcon::None, hint: String::new() };
    tree.begin_new(item.clone());
    paint(&mut tree, &source, 400.0);
    assert!(!tree.is_folded(&2), "bin opened");
    assert!(!tree.moving(), "at once");
    assert_eq!(tree.list().new_item(), Some(&item));
    // src, bin, [new], main.rs, lib.rs, README.md
    let field = tree.list().editing_at().expect("its field drawn");
    assert!(field.min_y() >= 56.0 && field.max_y() <= 84.0, "under bin: {field:?}");
    let main = tree.list().drawn().iter().find(|(_, n)| *n == 2).map(|(r, _)| r.min_y());
    assert_eq!(main, Some(84.0), "main.rs a row lower");
    assert!(tree.list_mut().edit_text("docs"));
    let created = ListEvent::Created { under: Some(2), name: "docs".into(), folder: true };
    assert_eq!(tree.list_mut().edit_key(ViewerKey::Enter), EditKey::Done(created));
    paint(&mut tree, &source, 400.0);
    let main = tree.list().drawn().iter().find(|(_, n)| *n == 2).map(|(r, _)| r.min_y());
    assert_eq!(main, Some(56.0), "the row gone, main.rs back");
}

/// A name being typed is kept as ↵ would keep it when it's left — a click on another row, a
/// press on the filter field, the keyboard going elsewhere — for its owner to take; an empty
/// one is given up, and Esc still gives it up.
#[test]
fn a_name_left_by_a_click_elsewhere_is_kept() {
    let source = nodes();
    let mut tree = TreeView::<u32>::default().with_filter(Filter::default());
    paint(&mut tree, &source, 400.0);
    let row = |n: f32| Point::new(100.0, 52.0 + n * 28.0);
    // A click on another row.
    let item = NewItem { under: None, folder: true, icon: RowIcon::None, hint: String::new() };
    tree.begin_new(item.clone());
    assert!(tree.list_mut().edit_text("docs"));
    paint(&mut tree, &source, 400.0);
    tree.press(row(5.0), &source);
    tree.release(&source);
    assert!(!tree.list().is_editing());
    let created = ListEvent::Created { under: None, name: "docs".into(), folder: true };
    assert_eq!(tree.list_mut().take_left_edit(), Some(created), "kept as ↵");
    assert_eq!(tree.list_mut().take_left_edit(), None, "taken once");
    // A press on the filter field.
    tree.list_mut().begin_edit(4, "lib.rs");
    assert!(tree.list_mut().edit_text("core.rs"));
    tree.press(Point::new(100.0, 20.0), &source);
    assert!(tree.typing(), "the field has the keys");
    let renamed = ListEvent::Renamed { key: 4, name: "core.rs".into() };
    assert_eq!(tree.list_mut().take_left_edit(), Some(renamed));
    // The keyboard gone elsewhere, the name empty: given up.
    tree.begin_new(item.clone());
    tree.list_mut().focus_lost();
    assert!(!tree.list().is_editing());
    assert_eq!(tree.list_mut().take_left_edit(), None, "nothing typed: nothing made");
    // Esc: given up.
    tree.begin_new(item);
    assert!(tree.list_mut().edit_text("docs"));
    assert_eq!(tree.list_mut().edit_key(ViewerKey::Escape), EditKey::Taken);
    tree.list_mut().focus_lost();
    assert_eq!(tree.list_mut().take_left_edit(), None);
}

/// One caret only: a row's name begun while the filter field had the keys takes them from
/// it, so the field neither shows its caret nor takes letters, keys or commands.
#[test]
fn a_name_typed_takes_the_keys_from_the_filter() {
    let source = nodes();
    let filter = Filter { letters: Letters::Filter, ..Filter::default() };
    let mut tree = TreeView::<u32>::default().with_filter(filter);
    tree.follow_focus(true);
    paint(&mut tree, &source, 400.0);
    assert!(tree.text_on_rows("s", &source));
    assert!(tree.typing());
    tree.begin_new(NewItem {
        under: None,
        folder: false,
        icon: RowIcon::None,
        hint: String::new(),
    });
    assert!(!tree.typing(), "the name has the keys");
    assert!(!tree.text_input("x"), "letters: the name's");
    assert!(!tree.field_key(ViewerKey::Left, KeyReach::default()));
    assert!(!tree.field_command("select_all"));
    assert_eq!(tree.filter(), "s", "the search unchanged");
    // A rename begun from the list: the same.
    tree.list_mut().cancel_edit();
    assert!(tree.text_on_rows("r", &source));
    tree.list_mut().begin_edit(5, "README.md");
    assert!(!tree.typing());
    tree.follow_focus(true);
    tree.list_mut().cancel_edit();
    assert!(!tree.typing(), "the rows have the keys after it");
}

/// Two lists under their titles, the second with a note: (key, depth, kind) — the first
/// list's folder (1, holding 2) and a leaf (3), the second's note. The folds are the
/// source's: folder 1 is open while `open`.
struct Titled {
    open: bool,
}

impl Titled {
    fn rows(&self) -> Vec<(u32, usize, &'static str)> {
        let mut rows = vec![(10, 0, "PROJECT"), (1, 0, "prod")];
        if self.open {
            rows.push((2, 1, "shop"));
        }
        rows.extend([(3, 0, "db"), (20, 0, "GLOBAL"), (21, 0, "nothing")]);
        rows
    }
}

impl ListSource for Titled {
    type Key = u32;
    fn generation(&self) -> u64 {
        u64::from(self.open)
    }
    fn len(&self) -> usize {
        self.rows().len()
    }
    fn key(&self, i: usize) -> u32 {
        self.rows()[i].0
    }
    fn row(&self, i: usize) -> Row<'_> {
        let (key, _, label) = self.rows()[i];
        match key {
            10 | 20 => Row::new(label).header(),
            21 => Row::new(label).note(),
            3 => Row::new(label).mark(Some(kernel::Rgba::BLACK)).flag(Some(kernel::Rgba::BLACK)),
            _ => Row::new(label),
        }
    }
}

impl TreeSource for Titled {
    fn depth(&self, i: usize) -> usize {
        self.rows()[i].1
    }
    fn is_folder(&self, i: usize) -> bool {
        self.rows()[i].0 == 1
    }
    fn open(&self, i: usize) -> Option<bool> {
        self.is_folder(i).then_some(self.open)
    }
}

fn paint_titled(tree: &mut TreeView<u32>, source: &Titled) {
    let palette = Palette::dark();
    let ctx = crate::ds::Ctx::new(&palette, 1.0);
    let icons = icons::Icons::builtin();
    let mut text = TextSystem::new();
    let mut scene = render_api::Scene::default();
    let mut pen = ScenePen { scene: &mut scene, text: &mut text, icons: &icons, ds: &ctx };
    tree.paint(&mut pen, (Rect::new((0.0, 0.0), (300.0, 400.0)), source));
}

/// A title holds the top-level rows under it: a row dropped on it, on its note or beside a
/// top-level leaf goes into it (lit); the keys pass over titles and notes.
#[test]
fn a_title_holds_its_rows_and_notes_are_passed_over() {
    let source = Titled { open: true };
    let mut tree = TreeView::<u32>::default();
    paint_titled(&mut tree, &source);
    let row = |n: f32| Point::new(150.0, n * 28.0 + 14.0);
    let accepts = |_: &u32, _: &DropInto<u32>| true;
    // PROJECT, prod, shop, db, GLOBAL, nothing
    tree.press(row(2.0), &source);
    tree.drag(row(4.0), &source, &accepts);
    assert_eq!(tree.list().drop_target(), Some(&20), "onto GLOBAL: lit");
    tree.drag(row(5.0), &source, &accepts);
    assert_eq!(tree.list().drop_target(), Some(&20), "onto its note: GLOBAL");
    tree.drag(row(3.0), &source, &accepts);
    let dropped = Some(ListEvent::Dropped { from: 2, into: DropInto::Folder(10) });
    assert_eq!(tree.release(&source).event, dropped, "beside db: PROJECT");
    assert_eq!(tree.key(ViewerKey::Home, &source), Some(ListEvent::Chosen(1)), "past the title");
    assert_eq!(tree.key(ViewerKey::End, &source), Some(ListEvent::Chosen(3)), "not the note");
    tree.press(row(5.0), &source);
    assert_eq!(tree.release(&source).event, None, "a note isn't chosen");
}

/// Folded by its chevron only (where its owner asks): a click on the folder's row chooses it,
/// on its chevron folds it. A source keeping its own folds says which folders are open, and
/// the tree hides nothing itself.
#[test]
fn a_folder_folds_by_its_chevron_and_a_source_keeps_its_folds() {
    // Time stands still: the fold is still sliding when asked, however slow the run.
    let _clock = kernel::time::TestClock::stopped();
    let mut source = Titled { open: true };
    let look = ListLook { fold_by_chevron: true, ..ListLook::default() };
    let mut tree = TreeView::<u32>::new(look);
    paint_titled(&mut tree, &source);
    let folder = 28.0 + 14.0;
    tree.press(Point::new(150.0, folder), &source);
    assert_eq!(tree.release(&source).event, Some(ListEvent::Chosen(1)), "its row: chosen");
    tree.press(Point::new(20.0, folder), &source);
    assert_eq!(tree.release(&source).event, Some(ListEvent::Toggled(1)), "its chevron: folded");
    assert_eq!(tree.shown_len(&source), 6, "the source folds, not the tree");
    source.open = false;
    assert_eq!(tree.shown_len(&source), 5);
    assert_eq!(tree.list().chosen(), Some(&1));
    paint_titled(&mut tree, &source);
    assert_eq!(tree.key(ViewerKey::Right, &source), Some(ListEvent::Toggled(1)), "closed: →");
    // The source opens it and lists its rows again: the fold slides all the same.
    source.open = true;
    paint_titled(&mut tree, &source);
    assert!(tree.moving(), "its fold slides");
}

/// A source keeping its folds, its last folder (`prod`, nothing under it) holding two more.
struct Last {
    open: bool,
    /// Times it was listed again without a fold (a read, a letter typed), a row more each.
    relisted: u64,
}

impl Last {
    fn rows(&self) -> Vec<(u32, usize, &'static str)> {
        let mut rows = vec![(1, 0, "team"), (2, 1, "dev"), (3, 2, "dev db"), (4, 1, "prod")];
        if self.open {
            rows.extend([(5, 2, "shop"), (6, 3, "shop db"), (7, 2, "site")]);
        }
        let more = (0..self.relisted).map(|n| (8 + n as u32, 0, "more"));
        rows.extend(more);
        rows
    }
}

impl ListSource for Last {
    type Key = u32;
    fn generation(&self) -> u64 {
        u64::from(self.open) + 2 * self.relisted
    }
    fn len(&self) -> usize {
        self.rows().len()
    }
    fn key(&self, i: usize) -> u32 {
        self.rows()[i].0
    }
    fn row(&self, i: usize) -> Row<'_> {
        Row::new(self.rows()[i].2)
    }
}

impl TreeSource for Last {
    fn depth(&self, i: usize) -> usize {
        self.rows()[i].1
    }
    fn is_folder(&self, i: usize) -> bool {
        matches!(self.rows()[i].0, 1 | 2 | 4 | 5)
    }
    fn open(&self, i: usize) -> Option<bool> {
        let key = self.rows()[i].0;
        self.is_folder(i).then_some(key != 4 || self.open)
    }
}

fn paint_last(tree: &mut TreeView<u32>, source: &Last) {
    let palette = Palette::dark();
    let ctx = crate::ds::Ctx::new(&palette, 1.0);
    let icons = icons::Icons::builtin();
    let mut text = TextSystem::new();
    let mut scene = render_api::Scene::default();
    let mut pen = ScenePen { scene: &mut scene, text: &mut text, icons: &icons, ds: &ctx };
    tree.paint(&mut pen, (Rect::new((0.0, 0.0), (300.0, 400.0)), source));
}

/// The last folder (nothing under it) slides too: its rows come out from under it opening and
/// go back under it closing, drawn while they move.
#[test]
fn the_last_folder_slides_both_ways() {
    let mut source = Last { open: true, relisted: 0 };
    let mut tree = TreeView::<u32>::default();
    paint_last(&mut tree, &source);
    let prod = Point::new(150.0, 3.0 * 28.0 + 14.0);
    assert_eq!(tree.click(prod, &source), Some(ListEvent::Toggled(4)));
    source.open = false;
    assert_eq!(tree.shown_len(&source), 4);
    assert!(tree.moving(), "closing slides");
    let gone: Vec<u32> = tree.list().ghosts().iter().map(|g| g.key).collect();
    assert_eq!(gone, [5, 6, 7], "its rows kept, to slide back under it");
    paint_last(&mut tree, &source);
    kernel::eventually::Wait::up_to(std::time::Duration::from_secs(2))
        .saying(|| "the fold never settled".into())
        .surely(|| {
            paint_last(&mut tree, &source);
            !tree.moving()
        });
    // Let go at the paint after it settled (it may settle between a paint and the check).
    paint_last(&mut tree, &source);
    assert!(tree.list().ghosts().is_empty(), "let go once settled");
    assert_eq!(tree.click(prod, &source), Some(ListEvent::Toggled(4)));
    source.open = true;
    assert_eq!(tree.shown_len(&source), 7);
    assert!(tree.moving(), "opening slides");
}

/// A fold its owner declines (the folder stays as it was) leaves nothing behind: the rows
/// listed again later don't slide, and no row it held passes by.
#[test]
fn a_fold_its_owner_declines_never_slides_later() {
    let mut source = Last { open: true, relisted: 0 };
    let mut tree = TreeView::<u32>::default();
    paint_last(&mut tree, &source);
    let prod = Point::new(150.0, 3.0 * 28.0 + 14.0);
    assert_eq!(tree.click(prod, &source), Some(ListEvent::Toggled(4)));
    // Declined: the folder stays open; something else lists the rows again.
    source.relisted += 1;
    assert_eq!(tree.shown_len(&source), 8);
    assert!(!tree.moving(), "nothing folded: nothing slides");
    assert!(tree.list().ghosts().is_empty(), "no row passes by");
    source.relisted += 1;
    assert_eq!(tree.shown_len(&source), 9);
    assert!(!tree.moving(), "nor at the next listing");
}

/// A section whose title folds it (open while `open`), with an action on the title.
struct Section {
    open: bool,
}

impl Section {
    fn rows(&self) -> Vec<u32> {
        if self.open { vec![10, 1, 2] } else { vec![10] }
    }
}

impl ListSource for Section {
    type Key = u32;
    fn generation(&self) -> u64 {
        u64::from(self.open)
    }
    fn len(&self) -> usize {
        self.rows().len()
    }
    fn key(&self, i: usize) -> u32 {
        self.rows()[i]
    }
    fn row(&self, i: usize) -> Row<'_> {
        match self.rows()[i] {
            10 => {
                let add = Decoration::Button {
                    text: "New group",
                    tone: crate::ds::Tone::Neutral,
                    hovered: false,
                };
                Row::new("ALL PROJECTS").header().decorations(Decorations::of(&[add]))
            }
            1 => Row::new("one"),
            _ => Row::new("two"),
        }
    }
}

impl TreeSource for Section {
    fn depth(&self, _: usize) -> usize {
        0
    }
    fn is_folder(&self, i: usize) -> bool {
        self.rows()[i] == 10
    }
    fn open(&self, i: usize) -> Option<bool> {
        self.is_folder(i).then_some(self.open)
    }
}

/// Titles chosen (`HeaderLook::chosen`): the keys stop on a title that folds and ↵ folds it,
/// a click folds it; its action is found where it's drawn. By default the keys pass over it.
#[test]
fn a_section_s_title_is_chosen_folds_and_holds_an_action() {
    let paint = |tree: &mut TreeView<u32>, source: &Section| {
        let palette = Palette::dark();
        let ctx = crate::ds::Ctx::new(&palette, 1.0);
        let icons = icons::Icons::builtin();
        let mut text = TextSystem::new();
        let mut scene = render_api::Scene::default();
        let mut pen = ScenePen { scene: &mut scene, text: &mut text, icons: &icons, ds: &ctx };
        tree.paint(&mut pen, (Rect::new((0.0, 0.0), (300.0, 400.0)), source));
    };
    let source = Section { open: true };
    let mut plain = TreeView::<u32>::default();
    paint(&mut plain, &source);
    assert_eq!(plain.key(ViewerKey::Home, &source), Some(ListEvent::Chosen(1)), "passed over");
    let headers = crate::list_view::HeaderLook {
        chosen: true,
        chevron_always: true,
        text_top: 8.0,
        ..Default::default()
    };
    let mut tree = TreeView::<u32>::new(ListLook { headers, ..ListLook::default() });
    paint(&mut tree, &source);
    assert_eq!(tree.key(ViewerKey::Home, &source), Some(ListEvent::Chosen(10)), "the title");
    assert_eq!(tree.key(ViewerKey::Enter, &source), Some(ListEvent::Toggled(10)), "↵ folds it");
    // Drawn again (the app paints between two inputs): a click reads the rows it drew.
    paint(&mut tree, &source);
    let title = Point::new(60.0, 14.0);
    assert_eq!(tree.click(title, &source), Some(ListEvent::Toggled(10)), "a click folds it");
    let (button, n, k) = tree.list().decorations_drawn()[0];
    assert_eq!((n, k), (0, 0), "the title's action");
    let on = tree.list().decoration_at(button.center()).map(|(n, k, _)| (n, k));
    assert_eq!(on, Some((0, 0)));
    // A click on the action is its owner's: the title isn't folded, nor chosen anew.
    tree.key(ViewerKey::Down, &source);
    let chosen = tree.list().chosen().copied();
    assert_eq!(tree.click(button.center(), &source), None, "the action: not folded");
    assert_eq!(tree.list().chosen().copied(), chosen, "nor chosen");
}

/// A tree listed anew with fewer rows between a paint and the mouse: the rows it drew last
/// name nothing until it's drawn again (never a row past the source's end).
#[test]
fn a_tree_listed_anew_before_a_paint_reads_no_old_place() {
    let mut source = Last { open: true, relisted: 0 };
    let mut tree = TreeView::<u32>::default();
    paint_last(&mut tree, &source);
    let on_last = Point::new(150.0, 6.0 * 28.0 + 14.0);
    assert_eq!(tree.key_at(on_last, &source), Some(7));
    assert_eq!(tree.node_at(on_last, &source), Some(6));
    source.open = false;
    assert_eq!(tree.key_at(on_last, &source), None);
    assert_eq!(tree.node_at(on_last, &source), None);
    assert_eq!(tree.click(on_last, &source), None);
    paint_last(&mut tree, &source);
    assert_eq!(tree.key_at(on_last, &source), None, "past its rows");
}
