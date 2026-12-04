use super::*;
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
