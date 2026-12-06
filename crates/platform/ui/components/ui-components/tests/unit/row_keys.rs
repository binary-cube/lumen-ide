use super::*;

/// A small tree: (depth, folder open?, name).
struct Tree(Vec<(usize, Option<bool>, &'static str)>);

impl Rows for Tree {
    fn len(&self) -> usize {
        self.0.len()
    }
    fn depth(&self, i: usize) -> usize {
        self.0[i].0
    }
    fn folder(&self, i: usize) -> Option<bool> {
        self.0[i].1
    }
    fn name(&self, i: usize) -> &str {
        self.0[i].2
    }
}

fn tree() -> Tree {
    Tree(vec![
        (0, Some(true), "src"),    // 0
        (1, Some(false), "bin"),   // 1
        (1, None, "lib.rs"),       // 2
        (1, None, "main.rs"),      // 3
        (0, Some(false), "tests"), // 4
        (0, None, "Cargo.toml"),   // 5
        (0, None, "README.md"),    // 6
    ])
}

fn at(i: usize) -> At {
    At { current: Some(i), page: 3 }
}

/// ↑ ↓ Home End Page Up / Down move the choice, stopping at the ends.
#[test]
fn the_arrows_and_the_ends_move_the_choice() {
    let t = tree();
    assert_eq!(step(ViewerKey::Down, at(2), &t), Some(Step::Select(3)));
    assert_eq!(step(ViewerKey::Up, at(2), &t), Some(Step::Select(1)));
    assert_eq!(step(ViewerKey::Up, at(0), &t), None, "at the top: nothing");
    assert_eq!(step(ViewerKey::Down, at(6), &t), None, "at the bottom: nothing");
    assert_eq!(step(ViewerKey::Home, at(4), &t), Some(Step::Select(0)));
    assert_eq!(step(ViewerKey::End, at(4), &t), Some(Step::Select(6)));
    assert_eq!(step(ViewerKey::PageDown, at(1), &t), Some(Step::Select(4)));
    assert_eq!(step(ViewerKey::PageDown, at(5), &t), Some(Step::Select(6)));
    assert_eq!(step(ViewerKey::PageUp, at(2), &t), Some(Step::Select(0)));
    let huge = At { current: Some(3), page: usize::MAX };
    assert_eq!(step(ViewerKey::PageDown, huge, &t), Some(Step::Select(6)), "no overflow");
    // Nothing chosen yet: a key that moves chooses the first row, End the last.
    let none = At { current: None, page: 3 };
    assert_eq!(step(ViewerKey::Down, none, &t), Some(Step::Select(0)));
    assert_eq!(step(ViewerKey::Up, none, &t), Some(Step::Select(0)));
    assert_eq!(step(ViewerKey::PageUp, none, &t), Some(Step::Select(0)));
    assert_eq!(step(ViewerKey::End, none, &t), Some(Step::Select(6)));
    assert!(is_row_key(ViewerKey::Down) && is_row_key(ViewerKey::Left));
    assert!(!is_row_key(ViewerKey::Enter) && !is_row_key(ViewerKey::Escape));
    assert_eq!(step(ViewerKey::Enter, none, &t), None);
    assert_eq!(step(ViewerKey::Down, at(0), &Tree(Vec::new())), None, "no rows");
}

/// → opens a closed folder, goes into an open one; ← closes an open folder, else goes up to
/// the parent; ↵ opens the row.
#[test]
fn left_and_right_fold_and_climb() {
    let t = tree();
    assert_eq!(step(ViewerKey::Right, at(1), &t), Some(Step::Unfold(1)));
    assert_eq!(step(ViewerKey::Right, at(0), &t), Some(Step::Select(1)), "into its first child");
    assert_eq!(step(ViewerKey::Right, at(2), &t), None, "a file: nothing");
    assert_eq!(step(ViewerKey::Left, at(0), &t), Some(Step::Fold(0)));
    assert_eq!(step(ViewerKey::Left, at(3), &t), Some(Step::Select(0)), "up to its folder");
    assert_eq!(step(ViewerKey::Left, at(1), &t), Some(Step::Select(0)), "a closed one too");
    assert_eq!(step(ViewerKey::Left, at(5), &t), None, "top level: nothing above");
    assert_eq!(step(ViewerKey::Enter, at(2), &t), Some(Step::Open(2)));
    // An open folder shown with nothing inside: → does nothing.
    let empty = Tree(vec![(0, Some(true), "empty"), (0, None, "a")]);
    assert_eq!(step(ViewerKey::Right, at(0), &empty), None);
}

/// Letters jump to the next row starting with them (case aside); typed together they make a
/// name; the same letter again goes on; a pause starts over.
#[test]
fn letters_jump_to_a_name() {
    let t = tree();
    let mut ahead = TypeAhead::default();
    let now = Instant::now();
    assert_eq!(ahead.typed("m", (Some(0), now), &t), Some(3));
    let mut ahead = TypeAhead::default();
    assert_eq!(ahead.typed("r", (Some(0), now), &t), Some(6), "README.md, case aside");
    let mut ahead = TypeAhead::default();
    assert_eq!(ahead.typed("c", (None, now), &t), Some(5));
    assert_eq!(ahead.typed("a", (Some(5), now), &t), Some(5), "\"ca\": still Cargo.toml");
    let mut ahead = TypeAhead::default();
    assert_eq!(ahead.typed("t", (Some(0), now), &t), Some(4));
    let later = now + TYPE_AHEAD_PAUSE * 2;
    assert_eq!(ahead.typed("l", (Some(4), later), &t), Some(2), "a pause: a new name");
    // The same letter again: on to the next row with it.
    let two = Tree(vec![(0, None, "alpha"), (0, None, "beta"), (0, None, "another")]);
    let mut ahead = TypeAhead::default();
    assert_eq!(ahead.typed("a", (Some(0), now), &two), Some(2));
    assert_eq!(ahead.typed("a", (Some(2), now), &two), Some(0), "around to the first");
    assert_eq!(ahead.typed("z", (Some(0), now + TYPE_AHEAD_PAUSE * 2), &two), None);
    assert_eq!(ahead.typed("\u{8}", (Some(0), now), &two), None, "a control: nothing");
    // A space after a pause starts nothing; the letters after it still find their name.
    let mut ahead = TypeAhead::default();
    assert_eq!(ahead.typed("m", (Some(0), now), &t), Some(3));
    let later = now + TYPE_AHEAD_PAUSE * 2;
    assert_eq!(ahead.typed(" ", (Some(3), later), &t), None);
    assert_eq!(ahead.typed("r", (Some(3), later), &t), Some(6), "README.md");
}

/// A cursor: a click chooses and gives the keys, the keys choose; the keyboard gone, the row
/// stays chosen in grey; the keyboard handed on once after an opening; the chosen row's
/// highlight only.
#[test]
fn a_cursor_keeps_the_row_and_the_keys() {
    let mut cursor = Cursor::<usize>::default();
    assert!(!cursor.keyed() && cursor.chosen().is_none());
    cursor.click(2);
    assert!(cursor.keyed() && cursor.chosen() == Some(&2));
    cursor.choose(4);
    assert_eq!(cursor.chosen(), Some(&4));
    let lit = cursor.highlight(&4).expect("chosen: lit");
    assert!(lit.selected && !lit.inactive);
    assert!(cursor.highlight(&2).is_none());
    cursor.focus_lost();
    assert!(!cursor.keyed());
    cursor.take_keys();
    assert!(cursor.keyed(), "given by Tab");
    cursor.focus_lost();
    assert!(cursor.highlight(&4).is_some_and(|h| h.inactive), "grey without the keys");
    assert!(cursor.keeps_keyboard());
    cursor.hand_over();
    assert!(!cursor.keeps_keyboard(), "handed on once");
    assert!(cursor.keeps_keyboard());
}

/// A row is shown whole moving the least: above the view, its top at the view's; below, its
/// bottom at the view's; in view, nothing moves; never past the ends.
#[test]
fn a_row_is_scrolled_to() {
    assert_eq!(scrolled_to((40.0, 20.0), (100.0, 200.0, 1000.0)), 40.0, "above: up to it");
    assert_eq!(scrolled_to((400.0, 20.0), (100.0, 200.0, 1000.0)), 220.0, "below: down to it");
    assert_eq!(scrolled_to((150.0, 20.0), (100.0, 200.0, 1000.0)), 100.0, "in view");
    assert_eq!(scrolled_to((990.0, 20.0), (0.0, 200.0, 500.0)), 500.0, "at most the end");
    assert_eq!(scrolled_to((0.0, 20.0), (10.0, 200.0, -5.0)), 0.0);
}

/// Tab in an area with a field above its rows: to the field from the rows, back from it.
#[test]
fn tab_goes_between_the_field_and_the_rows() {
    assert_eq!(tab_between(ViewerKey::Tab, false), Some(true), "rows: to the field");
    assert_eq!(tab_between(ViewerKey::Tab, true), Some(false), "field: to the rows");
    assert_eq!(tab_between(ViewerKey::Down, true), None, "not Tab");
}

/// Rows with titles among them (0 and 3 are titles): no key lands on a title.
struct Titled;

impl Rows for Titled {
    fn len(&self) -> usize {
        6
    }
    fn depth(&self, _: usize) -> usize {
        0
    }
    fn folder(&self, _: usize) -> Option<bool> {
        None
    }
    fn name(&self, i: usize) -> &str {
        ["", "a", "b", "", "c", "d"][i]
    }
    fn selectable(&self, i: usize) -> bool {
        i != 0 && i != 3
    }
}

/// The keys pass over titles: the first key chooses the first row that isn't one, ↓ and ↑
/// jump over them, Home and End stop short of them, a page lands on a row.
#[test]
fn the_keys_pass_over_titles() {
    let at = |current| At { current, page: 3 };
    assert_eq!(step(ViewerKey::Down, at(None), &Titled), Some(Step::Select(1)));
    assert_eq!(step(ViewerKey::Down, at(Some(2)), &Titled), Some(Step::Select(4)));
    assert_eq!(step(ViewerKey::Up, at(Some(4)), &Titled), Some(Step::Select(2)));
    assert_eq!(step(ViewerKey::Up, at(Some(1)), &Titled), None, "nothing above but a title");
    assert_eq!(step(ViewerKey::Home, at(Some(5)), &Titled), Some(Step::Select(1)));
    assert_eq!(step(ViewerKey::End, at(Some(1)), &Titled), Some(Step::Select(5)));
    assert_eq!(step(ViewerKey::PageDown, at(Some(1)), &Titled), Some(Step::Select(4)));
}
