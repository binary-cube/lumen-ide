use super::*;
use kernel::Rect;
use ui_components::TextEditing;

/// Opened on a folder with nothing kept: measured, shown, kept; opened again: what's kept
/// shown at once. A folder clicked is gone into; the path above goes back.
#[test]
fn a_folder_is_measured_kept_and_gone_into() {
    let root = std::env::temp_dir()
        .join(format!("folder-sizes-view-{}", kernel::id::uuid_text(kernel::id::new_uuid())));
    std::fs::create_dir_all(&root).unwrap();
    let storage = root.join(".data");
    std::fs::create_dir_all(root.join("big")).unwrap();
    std::fs::write(root.join("big/a.bin"), vec![0u8; 4000]).unwrap();
    std::fs::write(root.join("b.txt"), vec![0u8; 10]).unwrap();
    let data = SizesData { folder: root.clone(), storage: Some(storage.clone()) };
    let mut view = SizesView::new(std::sync::Arc::new(folder_sizes_infra::LocalDisk));
    view.set_data(&data);
    wait(&mut view);
    let measured = view.report().cloned().expect("measured");
    assert!(measured.root.size >= 4010);
    assert!(
        folder_sizes_domain::SizesDisk::load(&folder_sizes_infra::LocalDisk, &storage, &root)
            .is_some(),
        "kept"
    );
    let big = view.node().unwrap().children.iter().position(|c| c.name == "big").unwrap();
    assert!(view.enter(big));
    assert_eq!(view.crumb_names().last().map(String::as_str), Some("big"));
    assert!(view.edit_key(ViewerKey::Backspace));
    assert!(view.sizes.model().trail.get().is_empty());
    let mut again = SizesView::new(std::sync::Arc::new(folder_sizes_infra::LocalDisk));
    again.set_data(&data);
    wait(&mut again);
    assert_eq!(again.report().map(|r| r.at), Some(measured.at), "the kept one");
    kernel::scratch::remove_all(&root);
}

fn wait(view: &mut SizesView) {
    kernel::eventually::until(std::time::Duration::from_secs(10), || {
        if !(view.sizes.model().busy()) {
            return true;
        }
        view.poll();
        false
    });
}

/// A row's menu is on its file or folder: the other modules' menus for it follow (plan 108);
/// before any menu, nothing.
#[test]
fn a_rows_menu_is_on_its_file_or_folder() {
    let mut view = SizesView::new(std::sync::Arc::new(folder_sizes_infra::LocalDisk));
    assert!(view.menu_targets().is_empty());
    view.menu_on = Some(("/p/big".into(), true));
    let folder = view.menu_targets().remove(0);
    assert_eq!(
        (folder.path.as_path(), folder.kind),
        (std::path::Path::new("/p/big"), workbench_model::kinds::FOLDER)
    );
    view.menu_on = Some(("/p/b.txt".into(), false));
    assert_eq!(view.menu_targets()[0].kind, workbench_model::kinds::FILE);
}

/// A file analyzed alone: its one row is the file itself (Open, Locate, Reveal reach it),
/// and nothing is kept in the project's data for it.
#[test]
fn a_file_is_shown_alone_and_its_row_is_the_file() {
    let root = std::env::temp_dir()
        .join(format!("folder-sizes-file-{}", kernel::id::uuid_text(kernel::id::new_uuid())));
    std::fs::create_dir_all(&root).unwrap();
    let file = root.join("a.env");
    std::fs::write(&file, vec![0u8; 64]).unwrap();
    std::fs::write(root.join("other.bin"), vec![0u8; 4000]).unwrap();
    let storage = root.join(".data");
    let data = SizesData { folder: file.clone(), storage: Some(storage.clone()) };
    let mut view = SizesView::new(std::sync::Arc::new(folder_sizes_infra::LocalDisk));
    view.set_data(&data);
    wait(&mut view);
    assert_eq!(view.report().map(|r| r.root.size), Some(64));
    assert_eq!(view.path_of(0), Some((file, false)));
    assert!(!storage.exists(), "nothing kept for a file");
    kernel::scratch::remove_all(&root);
}

/// A view measuring a folder of `entries` folders (`dir-NN`, each with a file, the first the
/// biggest), painted once; its scratch folder kept beside it.
fn measured(entries: usize) -> (SizesView, kernel::Scratch) {
    let scratch = kernel::Scratch::new("folder-sizes-list");
    let root = scratch.path().join("root");
    for i in 0..entries {
        let dir = root.join(format!("dir-{i:02}"));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.bin"), vec![0u8; 100 * (entries - i)]).unwrap();
    }
    std::fs::write(root.join("note.txt"), b"x").unwrap();
    let data = SizesData { folder: root, storage: Some(scratch.path().join(".data")) };
    let mut view = SizesView::new(std::sync::Arc::new(folder_sizes_infra::LocalDisk));
    view.set_data(&data);
    wait(&mut view);
    painted(&mut view);
    (view, scratch)
}

/// The view drawn at 1200×700.
fn painted(view: &mut SizesView) {
    let mut text = text_layout::TextSystem::new();
    let palette = ui_components::Palette::dark();
    let icons = icons::Icons::builtin();
    view.paint(ViewerPaint {
        bounds: Rect::new((0.0, 0.0), (1200.0, 700.0)),
        scale: 1.0,
        text: &mut text,
        scene: &mut render_api::Scene::default(),
        palette: &palette,
        icons: &icons,
        focused: true,
        waker: None,
    });
}

/// The middle of row `n` as drawn last.
fn on_row(view: &SizesView, n: usize) -> Point {
    let (r, _) = view.list.0.drawn().iter().find(|(_, m)| *m == n).expect("drawn");
    Point::new(r.min_x() + 60.0, r.min_y() + r.size.height / 2.0)
}

/// The shared list draws the entries: a bar of each one's part in one column, its swatch
/// before its icon; ↓ ↵ go into a folder, ⌫ back up; a click on a file browses it.
#[test]
fn the_entries_are_the_shared_list_and_answer_the_keys() {
    let (mut view, scratch) = measured(3);
    let bars: Vec<Rect> = view
        .list
        .0
        .decorations_drawn()
        .iter()
        .filter(|(_, _, k)| *k == 2)
        .map(|(r, ..)| *r)
        .collect();
    assert_eq!(bars.len(), 4, "a bar on every entry");
    assert!(bars.iter().all(|b| b.min_x() == bars[0].min_x()), "in one column");
    assert!(view.edit_key(ViewerKey::Down));
    assert_eq!(view.list.0.chosen(), Some(&0));
    assert!(view.edit_key(ViewerKey::Enter));
    assert_eq!(view.crumb_names().last().map(String::as_str), Some("dir-00"));
    painted(&mut view);
    assert!(view.edit_key(ViewerKey::Backspace));
    assert!(view.sizes.model().trail.get().is_empty());
    painted(&mut view);
    let note = view.node().unwrap().children.iter().position(|c| c.name == "note.txt").unwrap();
    let action = view.click(on_row(&view, note));
    let browsed =
        workbench_model::FileOpening::of(scratch.path().join("root/note.txt")).provisional();
    assert_eq!(action, Some(ViewerAction::Open(browsed)), "a click browses it");
    let kept = workbench_model::FileOpening::of(scratch.path().join("root/note.txt"));
    // As its tab hands it a double click.
    let mods = ui_components::PressMods::default();
    let at = on_row(&view, note);
    let pointing = ui_components::Viewer::pointing_mut(&mut view).unwrap();
    let action = pointing.pointer_down(at, 2, mods);
    assert_eq!(action, Some(ViewerAction::Open(kept)), "two keep it");
}

/// A letter typed on the rows chooses the next entry whose name starts with it; one that
/// matches none is taken all the same (never typed into the tab's hidden document).
#[test]
fn a_letter_chooses_the_entry_by_its_name() {
    let (mut view, _scratch) = measured(3);
    let note = view.node().unwrap().children.iter().position(|c| c.name == "note.txt").unwrap();
    assert!(view.key('n'));
    assert_eq!(view.list.0.chosen(), Some(&note));
    assert!(view.key('z'), "no entry starts with it: taken");
    assert!(!view.key('\u{8}'), "a control isn't a letter");
}

/// The row under the mouse shows its button to the project's tree; a click on it selects
/// the entry there, not going into it.
#[test]
fn a_rows_button_selects_it_in_the_project_tree() {
    let (mut view, _scratch) = measured(2);
    let p = on_row(&view, 0);
    view.hover(p);
    painted(&mut view);
    let at = view
        .list
        .0
        .decorations_drawn()
        .iter()
        .find(|(_, n, k)| *n == 0 && *k == super::rows::LOCATE)
        .map(|(r, ..)| *r)
        .expect("its button");
    let button = Point::new(at.min_x() + at.size.width / 2.0, at.min_y() + at.size.height / 2.0);
    view.hover(button);
    assert!(view.under.on_locate);
    assert!(view.click(button).is_none());
    assert!(matches!(view.take_action(), Some(ViewerAction::WithHost(_))), "to the project's tree");
    assert!(view.sizes.model().trail.get().is_empty(), "not gone into");
}

/// Many entries scroll with the wheel and with the list's thumb dragged.
#[test]
fn the_entries_scroll_by_the_wheel_and_the_thumb() {
    let (mut view, _scratch) = measured(40);
    assert!(view.scroll(0.0, 60.0), "the wheel");
    painted(&mut view);
    view.list.0.scroll_to(0.0);
    painted(&mut view);
    let list = view.list_at;
    let edge = (0..30)
        .map(|d| list.max_x() - d as f32)
        .find(|x| view.list.0.on_bar(Point::new(*x, list.min_y() + 6.0)))
        .expect("the bar");
    let thumb = Point::new(edge, list.min_y() + 6.0);
    view.hover(thumb);
    assert!(view.click(thumb).is_none(), "the thumb takes the press");
    assert!(view.drag(Point::new(edge, list.min_y() + 120.0)), "the list follows");
    assert!(view.list.0.offset() > 0.0);
    view.release();
}
