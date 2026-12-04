use super::*;

/// It offers its view, its command and its row in a folder's menu (only there).
#[test]
fn contributes_its_view_and_a_folder_s_menu_row() {
    let mut registry = extensions::ModuleRegistry::default();
    registry.register(Box::new(FolderSizesModule));
    let (mut contributions, reports) = registry.activate(&Default::default());
    assert!(reports.iter().all(|r| r.state == extensions::ModuleState::Active));
    assert_eq!(contributions.take::<Arc<dyn ViewerProvider>>().len(), 1);
    let commands = contributions.take::<CommandContribution>();
    assert_eq!(commands.iter().map(|c| c.spec.id).collect::<Vec<_>>(), [ANALYZE]);
    let rows = contributions.take::<ContextMenuItem>();
    assert_eq!(rows.len(), 1);
    assert!(Provider.kind(Path::new("x.view-folder-sizes")).is_some());
}

/// What's measured: a folder right-clicked; a file of the tree, the file alone; from the
/// palette (the editor's context, a file open), the whole project.
#[test]
fn what_is_measured_follows_where_it_was_asked() {
    use workbench_model::{ActionContext, MenuPlace, Target};
    let root = Some(std::path::PathBuf::from("/p"));
    let on =
        |place, path: &str, dir| ActionContext::new(place, vec![Target::new(path.into(), dir)]);
    let folder = on(MenuPlace::TreeFolder, "/p/src", true);
    assert_eq!(measured_in(&folder, root.clone()), Some("/p/src".into()));
    let file = on(MenuPlace::TreeFile, "/p/src/a.php", false);
    assert_eq!(measured_in(&file, root.clone()), Some("/p/src/a.php".into()));
    let editor = on(MenuPlace::Editor, "/p/src/a.php", false);
    assert_eq!(measured_in(&editor, root.clone()), root);
}
