use super::*;
use icons::Icons;
use render_api::Scene;
use std::path::PathBuf;
use text_layout::TextSystem;
use workspace::DirEntry;

/// Paints `view` over `tree` into a fresh scene (the files' icons plain).
fn painted(view: &mut ProjectTreeView, tree: &mut FileTree) -> Scene {
    let (mut text, mut scene, icons) = (TextSystem::new(), Scene::default(), Icons::builtin());
    let file_icon = |_: &str| (icons.id_or_file("file"), Rgba::WHITE);
    view.paint(tree, (&mut text, &mut scene), ((&icons, &file_icon), &|_| None));
    scene
}

fn setup() -> (ProjectTreeView, FileTree) {
    let mut tree = FileTree::new(PathBuf::from("/p"));
    tree.set_children(
        tree.root(),
        vec![DirEntry::new("app", NodeKind::Directory), DirEntry::new("index.php", NodeKind::File)],
    );
    let mut view =
        ProjectTreeView::new(ProjectTreeStyle { row_height: 20.0, ..Default::default() });
    view.set_bounds(Rect::new((0.0, 0.0), (200.0, 100.0)), 1.0);
    (view, tree)
}

/// Rows are found where they were drawn: after 6px of padding, 20px each.
#[test]
fn click_maps_rows_to_actions() {
    let (mut view, mut tree) = setup();
    let app = tree.visible_rows()[1].id;
    let index = tree.visible_rows()[2].id;
    painted(&mut view, &mut tree);
    assert_eq!(view.click(Point::new(10.0, 51.0), &mut tree), Some(TreeAction::Open(index)));
    assert_eq!(view.selected(), Some(index));
    assert_eq!(view.click(Point::new(10.0, 31.0), &mut tree), Some(TreeAction::Toggle(app)));
    assert_eq!(view.click(Point::new(10.0, 95.0), &mut tree), None);
    assert_eq!(view.click(Point::new(300.0, 31.0), &mut tree), None);
}

#[test]
fn scroll_is_limited_to_content() {
    let (mut view, mut tree) = setup();
    painted(&mut view, &mut tree);
    // 3 rows x 20px = 60px < 88px: nothing to scroll.
    assert!(!view.scroll_by_pixels(50.0, &mut tree));
}

#[test]
fn a_panel_grown_after_scrolling_shows_the_rows_above_again() {
    let (mut view, mut tree) = setup();
    let names: Vec<DirEntry> =
        (0..10).map(|i| DirEntry::new(format!("f{i}.php"), NodeKind::File)).collect();
    tree.set_children(tree.root(), names);
    painted(&mut view, &mut tree);
    assert!(view.scroll_by_pixels(10_000.0, &mut tree));
    // 220px of rows in 388px: nothing left to scroll, the root back at the top.
    view.set_bounds(Rect::new((0.0, 0.0), (200.0, 400.0)), 1.0);
    painted(&mut view, &mut tree);
    let root = tree.root();
    assert_eq!(view.click(Point::new(10.0, 11.0), &mut tree), Some(TreeAction::Toggle(root)));
}

#[test]
fn a_new_entrys_row_at_the_end_can_be_scrolled_to() {
    let (mut view, mut tree) = setup();
    let names: Vec<DirEntry> =
        (0..11).map(|i| DirEntry::new(format!("d{i:02}"), NodeKind::Directory)).collect();
    tree.set_children(tree.root(), names);
    let last = tree.visible_rows().last().unwrap().id;
    tree.set_children(last, Vec::new());
    tree.set_expanded(last, true);
    painted(&mut view, &mut tree);
    view.begin_new(last, false, &mut tree);
    painted(&mut view, &mut tree);
    view.scroll_by_pixels(10_000.0, &mut tree);
    painted(&mut view, &mut tree);
    // 12 rows and the input row under the last (260px in 88px): the last folder's row
    // just above the input row, both whole above the padding below.
    assert_eq!(view.click(Point::new(10.0, 64.0), &mut tree), Some(TreeAction::Toggle(last)));
    assert_eq!(view.click(Point::new(10.0, 84.0), &mut tree), None, "the input row");
}

#[test]
fn at_the_end_the_last_row_shows_whole() {
    let (mut view, mut tree) = setup();
    let names: Vec<DirEntry> =
        (0..10).map(|i| DirEntry::new(format!("f{i}.php"), NodeKind::File)).collect();
    tree.set_children(tree.root(), names);
    // 11 rows x 20px in 88px (6px of padding above and below).
    painted(&mut view, &mut tree);
    view.scroll_by_pixels(10_000.0, &mut tree);
    painted(&mut view, &mut tree);
    let last = tree.visible_rows().last().unwrap().id;
    // The last row's middle (its bottom 6px above the edge) is clickable.
    assert_eq!(view.click(Point::new(10.0, 84.0), &mut tree), Some(TreeAction::Open(last)));
    assert_eq!(view.click(Point::new(10.0, 97.0), &mut tree), None, "the padding below");
}

/// A long name is cut in its middle (its extension kept), never scrolled sideways, shown
/// whole on hover; the icon after a remote copy's name is found for its tooltip.
#[test]
fn long_names_are_cut_short_never_scrolled_and_shown_whole_on_hover() {
    let (mut view, mut tree) = setup();
    let long = format!("{}.php", "un_nume_foarte_lung_".repeat(4));
    let entry = DirEntry::absent(long.clone(), NodeKind::File);
    tree.set_children(tree.root(), vec![entry]);
    painted(&mut view, &mut tree);
    assert!(!view.scroll_by(40.0, 0.0, &mut tree), "no horizontal scroll");
    let at = Point::new(120.0, 36.0);
    let (_, id) = view.cut_name_at(at, &tree).expect("the name is cut short");
    assert_eq!(tree.name(id), long);
    let cloud = (0..200).find_map(|x| view.mark_at(Point::new(x as f32, 36.0), &tree));
    let (cloud, marked) = cloud.expect("the cloud after the name");
    assert_eq!(marked, id);
    assert!(cloud.min_x() > 120.0, "after the name: {cloud:?}");
}

#[test]
fn a_marked_entry_and_what_it_holds_know_their_mark() {
    use workspace::marks::{PathMark, PathMarks};
    let (view, mut tree) = setup();
    tree.set_children(tree.root(), vec![DirEntry::new("var".to_owned(), NodeKind::Directory)]);
    let ids: Vec<NodeId> = tree.visible_rows().iter().map(|r| r.id).collect();
    let var = ids.into_iter().find(|id| tree.name(*id) == "var").unwrap();
    tree.set_children(var, vec![DirEntry::new("a.php".to_owned(), NodeKind::File)]);
    let mut marks = PathMarks::default();
    marks.set("var", Some(PathMark::Excluded));
    view.set_path_marks(Some(std::sync::Arc::new(marks)));
    assert_eq!(view.path_mark(&tree, var), Some((PathMark::Excluded, true, false)));
}

/// A dependency folder nobody marked (a module's name, a folder a manager's file names): a
/// library found, said so on it, its tint on what it holds; a mark of the user's goes first.
#[test]
fn a_dependency_folder_is_shown_as_a_library_found() {
    use workspace::marks::{PathMark, PathMarks};
    kernel::paths::register(kernel::ProjectDirs {
        dependencies: &["node_modules"],
        ..Default::default()
    });
    let (view, mut tree) = setup();
    let folder = |name: &str| DirEntry::new(name.to_owned(), NodeKind::Directory);
    tree.set_children(tree.root(), vec![folder("node_modules"), folder("libs"), folder("src")]);
    let id = |tree: &mut FileTree, name: &str| {
        let rows: Vec<NodeId> = tree.visible_rows().iter().map(|r| r.id).collect();
        rows.into_iter().find(|id| tree.name(*id) == name).unwrap()
    };
    let modules = id(&mut tree, "node_modules");
    tree.set_children(modules, vec![folder("left-pad")]);
    tree.set_expanded(modules, true);
    let pad = id(&mut tree, "left-pad");
    let (libs, src) = (id(&mut tree, "libs"), id(&mut tree, "src"));
    kernel::paths::set_found(tree.root_path(), vec!["libs".into()]);
    assert_eq!(view.path_mark(&tree, modules), Some((PathMark::Library, true, true)));
    assert_eq!(view.path_mark(&tree, pad), Some((PathMark::Library, false, true)), "in it");
    assert_eq!(view.path_mark(&tree, libs), Some((PathMark::Library, true, true)));
    assert_eq!(view.path_mark(&tree, src), None);
    let mut marks = PathMarks::default();
    marks.set("node_modules", Some(PathMark::Normal));
    view.set_path_marks(Some(std::sync::Arc::new(marks)));
    assert_eq!(view.path_mark(&tree, modules), Some((PathMark::Normal, true, false)), "the user's");
    // Kept between frames, yet what changes is seen: the same marks again change nothing,
    // a folder found later is a library at once.
    let same = view.marking.path_marks.borrow().clone();
    view.set_path_marks(same);
    assert_eq!(view.path_mark(&tree, modules), Some((PathMark::Normal, true, false)));
    kernel::paths::set_found(tree.root_path(), vec!["libs".into(), "src".into()]);
    assert_eq!(view.path_mark(&tree, src), Some((PathMark::Library, true, true)), "found later");
    kernel::paths::set_found(tree.root_path(), Vec::new());
    assert_eq!(view.path_mark(&tree, src), None, "forgotten");
}

#[test]
fn more_rows_are_selected_with_cmd_and_shift() {
    let (mut view, mut tree) = setup();
    let names: Vec<DirEntry> =
        (0..4).map(|i| DirEntry::new(format!("f{i}.php"), NodeKind::File)).collect();
    tree.set_children(tree.root(), names);
    let ids: Vec<NodeId> = tree.visible_rows().iter().map(|r| r.id).collect();
    view.set_bounds(Rect::new((0.0, 0.0), (200.0, 200.0)), 1.0);
    painted(&mut view, &mut tree);
    // Rows of 20px after 6px of padding: row i's middle at 16 + 20 i.
    let row = |i: usize| Point::new(10.0, 16.0 + 20.0 * i as f32);
    view.click(row(1), &mut tree);
    // ⌘: one more, then one out again.
    assert!(view.select_more(row(3), &mut tree, true));
    assert_eq!(view.selection(&tree), vec![ids[1], ids[3]]);
    assert!(view.select_more(row(1), &mut tree, true));
    assert_eq!(view.selection(&tree), vec![ids[3]]);
    // ⇧: the rows from the last one clicked (row 1) to it.
    assert!(view.select_more(row(3), &mut tree, false));
    assert_eq!(view.selection(&tree), vec![ids[1], ids[2], ids[3]]);
    assert!(view.is_selected(ids[2]) && !view.is_selected(ids[4]));
    // A plain click: only it.
    view.click(row(4), &mut tree);
    assert_eq!(view.selection(&tree), vec![ids[4]]);
    assert!(!view.select_more(Point::new(10.0, 500.0), &mut tree, true), "no row there");
}

/// The folder a drag would drop into: the shared drop target, outlined in the accent.
#[test]
fn a_drop_target_is_the_shared_highlight_outlined() {
    let (mut view, mut tree) = setup();
    let app = tree.visible_rows()[1].id;
    assert!(view.set_drop_target(Some(app)));
    assert!(!view.set_drop_target(Some(app)), "the same: nothing changed");
    let scene = painted(&mut view, &mut tree);
    let accent = Palette::dark().accent;
    let outlined = scene
        .layers()
        .iter()
        .flat_map(|l| l.quads.iter())
        .find(|q| q.border_width > 0.0)
        .expect("the drop target's outline");
    let rgb = |c: Rgba| (c.r, c.g, c.b);
    assert_eq!(rgb(outlined.border_color), rgb(accent));
}

/// A rename's field is the shared field (its frame in the accent, the danger color while
/// the name can't be used), its text typed and edited as before.
#[test]
fn a_rename_s_field_is_the_shared_field() {
    let (mut view, mut tree) = setup();
    let index = tree.visible_rows()[2].id;
    assert!(view.begin_rename(index, &mut tree));
    let frame = |view: &mut ProjectTreeView, tree: &mut FileTree| {
        let scene = painted(view, tree);
        scene
            .layers()
            .iter()
            .flat_map(|l| l.quads.iter())
            .find(|q| q.border_width > 0.0)
            .map(|q| (q.color, q.border_color))
            .expect("the field's frame")
    };
    let palette = Palette::dark();
    assert_eq!(frame(&mut view, &mut tree), (palette.input_background, palette.accent));
    let input = view.input_mut().unwrap();
    assert_eq!(input.text(), "index.php");
    assert_eq!(input.selected_text(), "index", "the stem selected");
    input.select_all();
    input.insert("main.php");
    assert_eq!(view.input().unwrap().text(), "main.php");
    view.pending_mut().unwrap().error = Some("Taken".into());
    assert_eq!(frame(&mut view, &mut tree).1, palette.danger);
    assert!(view.cancel_new().is_some());
}

/// A folder opened: the rows below it start where they were and slide down, its new rows come
/// out from under it (drawn only below its row); at rest, all in place, no frames. The first
/// paint never slides.
#[test]
fn a_folder_opening_slides_its_rows_in() {
    let clock = kernel::time::TestClock::stopped();
    let (mut view, mut tree) = setup();
    let glyph_tops = |scene: &Scene| -> Vec<f32> {
        scene.layers().iter().flat_map(|l| l.glyphs.iter().map(|g| g.origin.y)).collect()
    };
    // The frames it asked for itself while drawn (a fold sliding: now).
    let asks = |scene: &Scene| scene.frame_wish().wished().any(|(by, _)| by == "list");
    let first = painted(&mut view, &mut tree);
    assert!(!asks(&first), "the first paint: no slide");
    let app = tree.visible_rows()[1].id;
    assert_eq!(view.click(Point::new(10.0, 31.0), &mut tree), Some(TreeAction::Toggle(app)));
    tree.set_children(app, vec![DirEntry::new("Kernel.php", NodeKind::File)]);
    tree.set_expanded(app, true);
    let opening = painted(&mut view, &mut tree);
    assert!(asks(&opening), "sliding: frames");
    let clipped = opening.layers().iter().filter(|l| l.clip.is_some_and(|c| c.min_y() > 30.0));
    assert!(clipped.count() >= 1, "the new row drawn only below its folder");
    clock.advance(kernel::anim::look::STANDARD.time);
    let rest = painted(&mut view, &mut tree);
    assert!(!asks(&rest), "at rest: no frames");
    let lowest = |s: &Scene| glyph_tops(s).into_iter().fold(f32::MIN, f32::max);
    assert!(lowest(&opening) < lowest(&rest), "the rows below moved down to their place");
}
