//! The tests needing a module of their own (plan 109): the app with that module, apart from
//! the app's own tests (which name none).

use super::*;

/// Views opened below the editor (the refactorings' previews, Find Usages) share one group
/// split under it; the code they open goes to the group above.
#[test]
fn views_below_share_a_group_under_the_editor() {
    let (support, _) = crate::modules::load(&extensions::ModuleSelection::default());
    let mut wb = Workbench::new(Arc::new(support), Ports::local());
    wb.forget_projects();
    let scratch = kernel::Scratch::new("views-below");
    let dir = scratch.to_path_buf();
    wb.keep(scratch);
    let dir = crate::workbench::canonical(&dir);
    std::fs::write(dir.join("a.php"), "<?php\n").unwrap();
    wb.open_project(&dir).unwrap();
    wb.open_file(&dir.join("a.php")).unwrap();
    assert!(wb.open_view_below("First", diagrams::EXTENSION, &()));
    assert_eq!((wb.group_count(), wb.editors.current), (2, 1));
    // The next one joins it, from whichever group.
    wb.focus_group(0);
    assert!(wb.open_view_below("Second", diagrams::EXTENSION, &()));
    assert_eq!((wb.group_count(), wb.editors.current, wb.tabs.len()), (2, 1, 2));
    wb.focus_code_group();
    assert_eq!(wb.editors.current, 0, "its code opens above");
    kernel::scratch::remove_all(&dir);
}

/// A project with a SQLite file as its source, a console of it open.
pub(crate) fn console(name: &str) -> Console {
    let scratch = kernel::Scratch::new(&format!("bar-{name}"));
    let dir = scratch.to_path_buf();
    let dir = crate::workbench::canonical(&dir);
    std::fs::write(dir.join("plain.sql"), "SELECT 1;\n").unwrap();
    let (support, _) = crate::modules::load(&extensions::ModuleSelection::default());
    let mut wb = Workbench::new(Arc::new(support), Ports::local());
    wb.keep(scratch);
    wb.forget_projects();
    wb.resize(PhysicalSize::new(1200, 800), 1.0);
    wb.open_project(&dir).unwrap();
    let id = workbench_model::WorkbenchHost::project_id(&wb).unwrap();
    let sessions = database_explorer::sessions(id).unwrap();
    let catalog = sessions.catalog();
    catalog.set_store(Arc::new(database::NoStore));
    catalog.ensure_loaded();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while catalog.list(database::Scope::Project) == database_explorer::catalog::Listed::Loading
        && std::time::Instant::now() < deadline
    {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let mut shop = database::DataSource::new("shop", "sqlite", database::Scope::Project);
    shop.file = Some(dir.join("shop.db"));
    shop.secrets = database::SecretPolicy::Never;
    let source = shop.id;
    catalog.add(shop).unwrap();
    let consoles = database_console::consoles::consoles(id).unwrap();
    consoles.set_store(Arc::new(database::console::NoConsoles));
    let spec = consoles.create(source, "SELECT 1;\nSELECT 2;\n").unwrap();
    let path = spec.path(&dir);
    wb.open_file(&path).unwrap();
    Console { wb, dir, path }
}

/// The bottom dock opens, never dragged in the project, at ~45% of the window (a result
/// shows 8–10 rows), the editor keeping at least 30% — whatever the window's height.
#[test]
fn the_bottom_dock_starts_at_almost_half_the_window() {
    let (support, _) = crate::modules::load(&extensions::ModuleSelection::default());
    let mut wb = Workbench::new(Arc::new(support), Ports::local());
    wb.forget_projects();
    for (height, scale) in [(900, 1.0), (1400, 2.0), (600, 1.0)] {
        wb.resize(PhysicalSize::new(1400, height), scale);
        if !wb.bottom_shows(services_panel::TOOL) {
            assert!(wb.toggle_tool(services_panel::TOOL));
        }
        let bottom = wb.tools.bottom_bounds;
        let available = bottom.max_y() - wb.card.min_y();
        let share = bottom.size.height / available;
        assert!((0.40..=0.46).contains(&share), "{height}: {share}");
        assert!(wb.card.size.height >= available * 0.30, "{height}: the editor keeps 30%");
        // In a usual window, taller than the 280 px it used to open at (one row of a result).
        if height as f32 / scale >= 850.0 {
            assert!(bottom.size.height / scale > 330.0, "{height}");
        }
    }
    assert_eq!(wb.data.sizes.get(workbench_model::sizes::DOCK_BOTTOM), None);
}

/// One size per dock: every tool window shown there takes it (switching between them never
/// makes the area jump); dragged with one, the others follow.
#[test]
fn switching_tool_windows_in_a_dock_keeps_its_size() {
    let (support, _) = crate::modules::load(&extensions::ModuleSelection::default());
    let mut wb = Workbench::new(Arc::new(support), Ports::local());
    wb.forget_projects();
    wb.resize(PhysicalSize::new(1400, 900), 1.0);
    let mut text = TextSystem::new();
    // The bottom: Services, then the terminal, then Services again.
    assert!(wb.toggle_tool(services_panel::TOOL));
    let services = wb.tools.bottom_bounds;
    assert!(wb.toggle_tool("terminal") && wb.bottom_shows("terminal"));
    assert_eq!(wb.tools.bottom_bounds, services, "the terminal takes Services' height");
    let at = wb.tools.terminal_splitter.bounds();
    drag_splitter(&mut wb, &mut text, at, 0.0, -90.0);
    let dragged = wb.tools.bottom_bounds;
    assert!(dragged.size.height > services.size.height + 60.0);
    assert!(wb.toggle_tool(services_panel::TOOL) && wb.bottom_shows(services_panel::TOOL));
    assert_eq!(wb.tools.bottom_bounds, dragged, "Services takes the terminal's");
    assert_eq!(wb.tools.bottom_panel().map(|s| s.bounds), Some(dragged));
    // The right: each panel registered there as wide as the first.
    let right: Vec<&'static str> =
        wb.docked(ui_workbench::Dock::Right).iter().map(|t| t.id()).collect();
    let mut widths = Vec::new();
    for id in right.iter().copied() {
        if wb.show_side_panel(id)
            && let Some(side) = wb.tools.side_on(ui_workbench::Dock::Right)
        {
            widths.push((id, side.bounds));
        }
    }
    assert!(widths.len() >= 2, "{right:?}");
    assert!(widths.iter().all(|(_, b)| *b == widths[0].1), "{widths:?}");
    // Dragged with the last one, the first takes it too.
    let at = wb.tools.side_splitter.bounds();
    drag_splitter(&mut wb, &mut text, at, -70.0, 0.0);
    let wide = wb.tools.side_on(ui_workbench::Dock::Right).unwrap().bounds;
    assert!(wide.size.width > widths[0].1.size.width + 50.0);
    assert!(wb.show_side_panel(widths[0].0));
    assert_eq!(wb.tools.side_on(ui_workbench::Dock::Right).unwrap().bounds, wide);
}

/// The docks' sizes are the project's: dragged, then the project opened again (another
/// window, as at the next start), they're as they were; another project keeps its own;
/// a double click on a separator gives its default back.
#[test]
fn dock_sizes_come_back_with_the_project_and_each_project_has_its_own() {
    let (support, _) = crate::modules::load(&extensions::ModuleSelection::default());
    let support = Arc::new(support);
    let scratch = kernel::Scratch::new("dock-sizes");
    let root = scratch.to_path_buf();
    let (a, b) = (root.join("a"), root.join("b"));
    std::fs::create_dir_all(&a).unwrap();
    std::fs::create_dir_all(&b).unwrap();
    let mut text = TextSystem::new();
    let mut scene = Scene::default();
    let window = |support: &Arc<crate::modules::LanguageSupport>| {
        let mut wb = Workbench::new(Arc::clone(support), Ports::local());
        wb.forget_projects();
        wb.resize(PhysicalSize::new(1400, 900), 1.0);
        wb
    };
    let right = |wb: &Workbench| wb.docked(ui_workbench::Dock::Right)[0].id();
    let (bottom_a, right_a, left_a);
    {
        let mut wb = window(&support);
        wb.open_project(&a).unwrap();
        assert!(wb.toggle_tool(services_panel::TOOL));
        let id = right(&wb);
        assert!(wb.show_side_panel(id));
        wb.paint(&mut text, &mut scene);
        let at = wb.tools.terminal_splitter.bounds();
        drag_splitter(&mut wb, &mut text, at, 0.0, 120.0);
        let at = wb.tools.side_splitter.bounds();
        drag_splitter(&mut wb, &mut text, at, -60.0, 0.0);
        let at = wb.tools.splitter.bounds();
        drag_splitter(&mut wb, &mut text, at, 50.0, 0.0);
        bottom_a = wb.tools.bottom_bounds;
        right_a = wb.tools.side_on(ui_workbench::Dock::Right).unwrap().bounds;
        left_a = wb.left_dock_width();
        assert!(wb.data.sizes.get(workbench_model::sizes::DOCK_BOTTOM).is_some());
        assert!(left_a > TREE_WIDTH);
        wb.freeze_session();
    }
    {
        // Project b: its own (the defaults: never dragged there), then dragged its way.
        let mut wb = window(&support);
        wb.open_project(&b).unwrap();
        assert!(wb.toggle_tool(services_panel::TOOL));
        assert_ne!(wb.tools.bottom_bounds, bottom_a);
        assert_eq!(wb.left_dock_width(), TREE_WIDTH);
        let at = wb.tools.terminal_splitter.bounds();
        drag_splitter(&mut wb, &mut text, at, 0.0, -100.0);
        wb.freeze_session();
    }
    let mut wb = window(&support);
    wb.open_project(&a).unwrap();
    assert!(wb.restore_session());
    assert!(wb.bottom_shows(services_panel::TOOL));
    assert_eq!(wb.tools.bottom_bounds, bottom_a);
    assert_eq!(wb.left_dock_width(), left_a);
    let id = right(&wb);
    assert!(wb.show_side_panel(id));
    assert_eq!(wb.tools.side_on(ui_workbench::Dock::Right).unwrap().bounds, right_a);
    // The same window opening b: b's, nothing of a's.
    wb.freeze_session();
    wb.open_project(&b).unwrap();
    assert_eq!(wb.left_dock_width(), TREE_WIDTH);
    assert!(wb.restore_session());
    assert!(wb.bottom_shows(services_panel::TOOL));
    let bottom_b = wb.tools.bottom_bounds;
    assert!(bottom_b.size.height > bottom_a.size.height + 150.0, "{bottom_b:?} {bottom_a:?}");
    // A double click on its separator: the default again (and saved so).
    let at = wb.tools.terminal_splitter.bounds();
    let center = Point::new(at.min_x() + at.size.width / 2.0, at.min_y() + at.size.height / 2.0);
    wb.mouse_down(&mut text, (center, 2), (false, false, false));
    wb.mouse_up(&mut text);
    assert_eq!(wb.data.sizes.get(workbench_model::sizes::DOCK_BOTTOM), None);
    kernel::scratch::remove_all(&root);
}

/// Every card's bottom corners stay rounded whatever its content paints (user images 394
/// vs 395: the Database window's list background, filled to its square edges, cut them):
/// after a panel's content, a layer clipped to the card covers what's past its outline
/// and draws its border again — the side panels on both sides, the bottom window and the
/// editor's card, in both themes.
#[test]
fn every_card_s_corners_are_cut_back_over_what_its_content_draws() {
    let (support, _) = crate::modules::load(&extensions::ModuleSelection::default());
    let mut wb = Workbench::new(Arc::new(support), Ports::local());
    wb.forget_projects();
    let scratch = kernel::Scratch::new("card-corners");
    let dir = scratch.to_path_buf();
    wb.keep(scratch);
    std::fs::write(dir.join("a.php"), "<?php\n").unwrap();
    wb.open_project(&dir).unwrap();
    wb.open_file(&dir.join("a.php")).unwrap();
    wb.resize(PhysicalSize::new(1400, 900), 2.0);
    assert!(wb.show_side_panel("database"));
    assert!(wb.toggle_tool(services_panel::TOOL));
    let mut text = TextSystem::new();
    for id in ["default-dark", "default-light"] {
        let mut registry = theming::ThemeRegistry::default();
        for theme in crate::themes::loaded_themes() {
            registry.register(theme);
        }
        wb.set_theme(registry.resolve(&theming::ThemeId::parse(id)).unwrap());
        let mut scene = Scene::default();
        wb.paint(&mut text, &mut scene);
        let cards = wb.tools.sides.iter().map(|s| s.bounds).chain([wb.card]);
        for card in cards {
            let mask = corner_mask(&wb, &scene, card).unwrap_or_else(|| panic!("{card:?}"));
            // Drawn after everything filled in the card's bottom-left corner.
            let corner = Point::new(card.min_x() + 1.0, card.max_y() - 1.0);
            let last_fill = scene.layers().iter().rposition(|l| {
                l.clip.is_none_or(|c| c.contains(corner))
                    && l.quads.iter().any(|q| q.color.a > 0.0 && q.bounds.contains(corner))
            });
            assert!(last_fill.is_some_and(|f| f < mask), "{card:?}: {last_fill:?} {mask}");
            // The border again, over the content.
            let border = &scene.layers()[mask].quads[1];
            assert_eq!((border.bounds, border.border_color), (card, wb.palette.card_border));
        }
    }
    kernel::scratch::remove_all(&dir);
}

/// Renaming a PHP class's file renames the class (the refactoring's preview opens with
/// the new name); another file is just renamed.
#[test]
fn renaming_a_class_file_renames_the_class() {
    let (support, _) = crate::modules::load(&extensions::ModuleSelection::default());
    let mut wb = Workbench::new(Arc::new(support), Ports::local());
    wb.forget_projects();
    let scratch = kernel::Scratch::new("class-file");
    let dir = scratch.to_path_buf();
    wb.keep(scratch);
    let dir = crate::workbench::canonical(&dir);
    std::fs::write(dir.join("User.php"), "<?php\nclass User {}\n").unwrap();
    std::fs::write(dir.join("helpers.php"), "<?php\nfunction help() {}\n").unwrap();
    wb.open_project(&dir).unwrap();
    wb.open_file(&dir.join("helpers.php")).unwrap();
    let helpers = wb.active;
    assert!(!wb.rename_file(helpers, "tools.php"), "no class named after it");
    wb.open_file(&dir.join("User.php")).unwrap();
    let user = wb.active;
    assert!(!wb.rename_file(user, "User.txt"), "not a PHP class name");
    assert!(wb.rename_file(user, "Customer.php"));
    let view = wb.tabs[wb.active].doc.path().unwrap().to_path_buf();
    assert!(view.extension().is_some_and(|e| e == ::refactoring::EXTENSION));
    kernel::scratch::remove_all(&dir);
}
