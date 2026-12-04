//! The data view on a real CSV file (the driver registered as the app does), its source
//! opened on the shared pool: the table listed, its rows read, the file's source shared
//! and closed with the last view, a change on disk read again — never our own commit.

use std::sync::Mutex;
use std::time::{Duration, Instant};
use ui_components::TextEditing;

use database::TableRef;
use ui_components::data_grid::{GridFilter, GridQuery, GridSource, RowState};

use super::*;
use kernel::sync::RwLocked;
use ui_components::FileView;
use ui_components::InTab;
use ui_components::Pointing;
use ui_components::Selecting;

fn csv_files() -> DataFiles {
    DataFiles::new(("csv", db_csv::EXTENSIONS), (db_csv::HEAD, db_csv::is_text), true)
}

/// A CSV file holding `text` in a folder of its own (gone with the guard), and its path.
fn temp_csv(name: &str, text: &str) -> (PathBuf, kernel::Scratch) {
    let dir = kernel::Scratch::new(&format!("data-view-{name}"));
    let path = dir.join("people.csv");
    std::fs::write(&path, text).unwrap();
    (path, dir)
}

/// Whether `view` lists its tables again within a while (the disk's stamp read in the
/// background first).
fn read_again(view: &mut DataView) -> bool {
    until_for(view, Duration::from_millis(300), |v| v.tables_loading())
}

/// Polls `view` until `done` or `wait`.
fn until_for(
    view: &mut DataView,
    wait: Duration,
    mut done: impl FnMut(&mut DataView) -> bool,
) -> bool {
    kernel::eventually::until(wait, || {
        view.poll();
        done(view)
    })
}

/// Polls `view` until `done` or 5 s.
fn until(view: &mut DataView, mut done: impl FnMut(&mut DataView) -> bool) -> bool {
    kernel::eventually::until(Duration::from_secs(5), || {
        view.poll();
        done(view)
    })
}

fn opened(path: &Path) -> DataView {
    let mut view = data_view(path.to_path_buf(), csv_files());
    view.start();
    assert!(until(&mut view, |v| !v.tables_loading()), "the table listed");
    view
}

#[test]
fn a_csv_file_is_one_table_whose_rows_are_read_in_the_background() {
    let (path, _dir) = temp_csv("rows", "id,name\n1,Ana\n2,Dan\n3,Ion\n");
    let mut view = opened(&path);
    assert!(view.is_text() && view.opens_alone() && view.reads_file());
    assert_eq!(view.data.model().tables.get().len(), 1);
    assert_eq!(view.table().map(|t| t.table.name.as_str()), Some("people"));
    let grid = view.grid.as_mut().unwrap();
    assert!(until_grid(grid));
    grid.source_mut().request(&GridQuery::default(), 0..10);
    assert!(until(&mut view, |v| {
        v.grid.as_ref().is_some_and(|g| g.source().row_state(2) == RowState::Ready)
    }));
    let source = view.grid.as_ref().unwrap().source();
    assert_eq!(source.cell(1, 1), CellRefOwned::text("Dan"));
    assert!(view.status().unwrap().starts_with("people"));
}

/// The grid's columns came.
fn until_grid(grid: &mut DataGrid<TableSource>) -> bool {
    kernel::eventually::until(Duration::from_secs(5), || {
        grid.poll();
        !grid.source().columns().is_empty()
    })
}

/// A cell's expected text.
struct CellRefOwned;

impl CellRefOwned {
    fn text(t: &'static str) -> ui_components::data_grid::CellRef<'static> {
        ui_components::data_grid::CellRef::Text(t)
    }
}

#[test]
fn views_of_a_file_share_its_source_closed_with_the_last() {
    let (path, _dir) = temp_csv("share", "a\n1\n");
    let mut first = opened(&path);
    let sessions = Arc::clone(&first.data.model().opened().unwrap().sessions);
    assert_eq!(sessions.file_users(&path), 1);
    // A second view of a file in the same project's sessions shares the source.
    let (worker, lease) = sessions.open_file(&path, "csv", &[]).unwrap();
    assert_eq!(worker.source().id, first.data.model().opened().unwrap().worker.source().id);
    assert_eq!(sessions.file_users(&path), 2);
    drop(lease);
    first.data.send(TableMessage::Close);
    first.data.drain();
    assert_eq!(sessions.file_users(&path), 0);
    assert!(sessions.is_empty(), "the source closed with the last view");
}

#[test]
fn a_change_on_disk_is_read_again_but_not_our_own_commit() {
    let (path, _dir) = temp_csv("disk", "a\n1\n");
    let mut view = opened(&path);
    let bus = view.data.model().opened().unwrap().sessions.events().clone();
    let written = workspace::events::FilesWritten { paths: vec![path.clone()] };
    // Our commit left the file so (its stamp read in the background): nothing to read.
    view.note_own();
    assert!(until(&mut view, |v| v.data.model().own_known()), "our stamp noted");
    bus.publish(&written);
    kernel::eventually::Wait::up_to(Duration::from_millis(200)).holds(
        "our own commit isn't read again",
        || {
            view.poll();
            !view.tables_loading()
        },
    );
    // Another program wrote it.
    std::fs::write(&path, "a\n1\n2\n").unwrap();
    bus.publish(&written);
    assert!(until(&mut view, |v| v.tables_loading()), "listed again");
}

/// Its file renamed (the tab follows and tells it): the view is the new file's — its
/// title, its rows read from there, the disk's changes of the new file heard.
#[test]
fn a_renamed_file_s_view_follows_it() {
    let (path, _dir) = temp_csv("renamed", "id,name\n1,Ana\n");
    let mut view = opened(&path);
    let bus = view.data.model().opened().unwrap().sessions.events().clone();
    let to = path.with_file_name("clients.csv");
    std::fs::rename(&path, &to).unwrap();
    // As the app does: said on the bus (the sessions follow), then the view told.
    bus.publish(&workspace::events::FileRenamed { from: path.clone(), to: to.clone() });
    view.moved(&to);
    assert_eq!(view.path(), to.as_path());
    assert_eq!(view.title(), "clients.csv");
    assert!(until(&mut view, |v| !v.tables_loading()), "listed again from the new file");
    assert!(view.error().is_none(), "{:?}", view.error());
    let grid = view.grid.as_mut().unwrap();
    assert!(until_grid(grid));
    grid.source_mut().request(&GridQuery::default(), 0..10);
    assert!(until(&mut view, |v| {
        v.grid.as_ref().is_some_and(|g| g.source().row_state(0) == RowState::Ready)
    }));
    assert_eq!(view.grid.as_ref().unwrap().source().cell(0, 1), CellRefOwned::text("Ana"));
    // Another program writes the new file: read again; the old path is nobody's.
    std::fs::write(&to, "id,name\n1,Ana\n2,Dan\n").unwrap();
    bus.publish(&workspace::events::FilesWritten { paths: vec![path] });
    assert!(!read_again(&mut view), "the old path is nobody's");
    bus.publish(&workspace::events::FilesWritten { paths: vec![to.clone()] });
    assert!(read_again(&mut view));
    kernel::scratch::remove_all(to.parent().unwrap());
}

#[test]
fn a_journal_beside_a_database_is_its_change_too() {
    let file = Path::new("/data/shop.db");
    assert!(touches(Path::new("/data/shop.db"), file));
    assert!(touches(Path::new("/data/shop.db-wal"), file));
    assert!(touches(Path::new("/data/shop.db-journal"), file));
    assert!(!touches(Path::new("/data/shop.db2"), file));
    assert!(!touches(Path::new("/other/shop.db-wal"), file));
}

#[test]
fn a_missing_file_says_why() {
    let mut view = data_view(PathBuf::from("/nonexistent/x.csv"), csv_files());
    view.start();
    assert!(until(&mut view, |v| v.error().is_some()));
}

#[test]
fn a_cell_edited_is_previewed_then_written_to_the_file() {
    let (path, _dir) = temp_csv("edit", "id,name\n1,Ana\n2,Dan\n");
    let mut view = opened(&path);
    let grid = view.grid.as_mut().unwrap();
    assert!(until_grid(grid));
    grid.source_mut().request(&GridQuery::default(), 0..10);
    assert!(until(&mut view, |v| {
        v.grid.as_ref().is_some_and(|g| g.source().row_state(1) == RowState::Ready)
    }));
    // Unsaved text: the data can't be edited.
    view.set_unsaved(true);
    view.poll();
    assert!(!view.grid.as_ref().unwrap().can_edit());
    view.set_unsaved(false);
    view.poll();
    let grid = view.grid.as_mut().unwrap();
    assert!(grid.can_edit());
    grid.source_mut().set(1, 1, ui_components::data_grid::CellValue::Text("Dana".into())).unwrap();
    // Submit: the preview is asked for (a line per change: a CSV writes no SQL).
    assert!(view.command("submit"));
    let Some(ViewerAction::OpenView(open)) = view.take_action() else { panic!("the modal") };
    let request = open.data.downcast_ref::<crate::views::preview::PreviewRequest>().unwrap();
    assert!(!request.sql && request.lines.len() == 1, "{:?}", request.lines);
    request.answer.put(true);
    assert!(until(&mut view, |v| !v.told.is_empty()));
    let told = view.take_notifications();
    assert_eq!(told.len(), 1);
    assert_eq!(told[0].kind, workbench_model::NotificationKind::Success, "{told:?}");
    assert!(view.take_notifications().is_empty(), "taken once");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "id,name\n1,Ana\n2,Dana\n");
    assert_eq!(view.grid.as_ref().unwrap().source().pending(), 0);
    // The disk reports our own write: not read again.
    let bus = view.data.model().opened().unwrap().sessions.events().clone();
    bus.publish(&workspace::events::FilesWritten { paths: vec![path] });
    assert!(!read_again(&mut view), "our own write");
}

#[test]
fn a_column_added_from_the_structure_shows_in_the_grid() {
    let (path, _dir) = temp_csv("schema", "id,name\n1,Ana\n2,Dan\n");
    let mut view = opened(&path);
    assert!(until(&mut view, |v| v
        .grid
        .as_ref()
        .is_some_and(|g| g.source().structure().is_some())));
    // A CSV file: its columns added, renamed, moved and dropped; no table nor index.
    let can = view.schema_changes();
    assert!(can.columns && can.renames && can.reorder && !can.tables && !can.indexes);
    assert!(view.list_menu(None).is_none(), "a file is one table");
    let menu = view.row_menu(structure::Part::Columns, 1).unwrap();
    let ids: Vec<String> = menu
        .iter()
        .filter_map(|e| match e {
            ViewMenuEntry::Item { id, .. } => Some(id.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(
        ids,
        ["schema:alter-column:name", "schema:move-column:name", "schema:drop-column:name"]
    );
    assert!(view.command("schema:add-column"));
    let Some(ViewerAction::OpenView(open)) = view.take_action() else { panic!("the modal") };
    assert!(open.modal);
    let request = open.data.downcast_ref::<crate::schema::SchemaRequest>().unwrap();
    assert_eq!(request.kind, crate::schema::Kind::AddColumn);
    // The modal, as the app opens it, run.
    let mut modal = crate::schema::SchemaView::open(request.clone(), None);
    modal.form_mut().unwrap().columns[0].name.set_text("city");
    let deadline = Instant::now() + Duration::from_secs(5);
    kernel::eventually::surely(
        "planned in time",
        deadline.saturating_duration_since(std::time::Instant::now()),
        || {
            if modal.submit() {
                return true;
            }
            modal.poll();
            false
        },
    );
    kernel::eventually::surely(
        "ran in time",
        deadline.saturating_duration_since(std::time::Instant::now()),
        || {
            if modal.take_action().is_some() {
                return true;
            }
            modal.poll();
            false
        },
    );
    // The view: told, the grid made again with the new column.
    assert!(until(&mut view, |v| {
        v.grid.as_ref().and_then(|g| g.source().structure()).is_some_and(|s| s.columns.len() == 3)
    }));
    assert!(
        view.take_notifications()
            .iter()
            .any(|n| n.kind == workbench_model::NotificationKind::Success),
        "told, as a notification"
    );
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "id,name,city\n1,Ana,\n2,Dan,\n");
}

#[test]
fn a_configured_source_opens_by_its_id_and_table() {
    use crate::fake::{FakeDb, FakeDriver, Manual};
    let manual = Manual::new();
    let project = ProjectId::new();
    let sessions =
        Sessions::new((project, Path::new("/p")), (EventBus::new(), manual.runtime()), None);
    let mut db = FakeDb::users(3);
    let mut orders = db.tables[0].clone();
    orders.structure.table = database::TableRef::new("orders");
    db.tables.push(orders);
    let driver = FakeDriver::new(db, true);
    let d = driver.clone();
    sessions.set_drivers(Arc::new(move |id| {
        (id == "fake").then(|| Arc::new(d.clone()) as Arc<dyn database::Driver>)
    }));
    let _guard = crate::sessions::register(Arc::clone(&sessions));
    sessions.catalog().ensure_loaded();
    manual.run_all();
    let source = database::DataSource::new("shop db", "fake", database::Scope::Project);
    sessions.catalog().add(source.clone()).unwrap();
    let mut view = DataView::for_source();
    view.set_data(&OpenSource {
        project,
        source: source.id,
        name: "shop db".into(),
        table: Some(database::TableRef::new("users")),
        structure: true,
        column: None,
        filter: None,
    });
    view.start();
    for _ in 0..20 {
        manual.run_all();
        view.poll();
    }
    assert_eq!(view.source_id(), Some(source.id));
    assert_eq!(view.title(), "shop db");
    assert_eq!(view.data.model().tables.get().len(), 2);
    assert_eq!(view.table().map(|t| t.table.name.as_str()), Some("users"), "the one asked");
    assert_eq!(view.tab, Tab::Structure);
    assert_eq!(sessions.len(), 1, "through the source's own worker");
    assert_eq!(driver.opened(), 2, "its session and its counting one (the grid's total)");
    // Asked again for another table (the tab exists): shown there.
    view.set_data(&OpenSource {
        project,
        source: source.id,
        name: "shop db".into(),
        table: Some(database::TableRef::new("orders")),
        structure: false,
        column: None,
        filter: None,
    });
    assert_eq!(view.table().map(|t| t.table.name.as_str()), Some("orders"));
    assert_eq!(view.tab, Tab::Data);
}

fn structure_of(table: &str, column: Option<&str>) -> FileTable {
    FileTable {
        table: database::TableRef::new(table),
        structure: true,
        column: column.map(str::to_owned),
        filter: None,
    }
}

#[test]
fn a_column_asked_for_is_pointed_at_in_the_structure() {
    let (path, _dir) = temp_csv("column", "a,b\n1,2\n");
    let mut view = opened(&path);
    view.set_data(&structure_of("people", Some("b")));
    assert!(until(&mut view, |v| v.tab == Tab::Structure));
    assert_eq!(view.pointed_column(), Some("b"));
    // Another table shown: nothing pointed at.
    view.show_table(database::TableRef::new("other"));
    assert_eq!(view.pointed_column(), None);
}

#[test]
fn a_file_view_shows_the_table_the_window_asked_for() {
    let (path, _dir) = temp_csv("wanted", "a\n1\n");
    let mut view = opened(&path);
    view.set_data(&structure_of("people", None));
    assert!(until(&mut view, |v| v.tab == Tab::Structure));
    assert_eq!(view.table().map(|t| t.table.name.as_str()), Some("people"));
}

/// A SQLite file: users, orders pointing to them by a key, reviews only naming them.
fn temp_store(name: &str) -> (PathBuf, kernel::Scratch) {
    let dir = kernel::Scratch::new(&format!("data-view-{name}"));
    let path = dir.join("store.sqlite");
    let factory = db_sqlite::factory();
    let mut target =
        database::Target { database: path.to_string_lossy().into_owned(), ..Default::default() };
    target.options.insert("create".into(), "true".into());
    let mut session = (factory.create)().connect(&target, &database::Secret::new("")).unwrap();
    for sql in [
        "CREATE TABLE users (id INTEGER PRIMARY KEY, name TEXT)",
        "CREATE TABLE orders (id INTEGER PRIMARY KEY, user_id INTEGER REFERENCES users(id))",
        "CREATE TABLE reviews (id INTEGER PRIMARY KEY, user_id INTEGER)",
        "INSERT INTO users VALUES (1, 'Ana'), (2, 'Dan')",
        "INSERT INTO orders VALUES (10, 2)",
        "INSERT INTO reviews VALUES (20, 1)",
    ] {
        session
            .execute(sql, &mut database::Collect::default(), &database::Cancel::default())
            .unwrap();
    }
    (path, dir)
}

fn sqlite_files() -> DataFiles {
    DataFiles::new(
        ("sqlite", &["sqlite"]),
        (db_sqlite::HEADER.len(), db_sqlite::is_database),
        false,
    )
}

/// Table `name` shown, its first row read.
fn show(view: &mut DataView, name: &str) {
    assert!(view.command(&format!("table:{name}")));
    let grid = view.grid.as_mut().unwrap();
    assert!(until_grid(grid));
    grid.source_mut().request(&GridQuery::default(), 0..10);
    assert!(until(view, |v| {
        v.grid.as_ref().is_some_and(|g| g.source().row_state(0) == RowState::Ready)
    }));
}

#[test]
fn a_keys_cell_goes_to_the_row_it_points_to_by_a_real_or_a_virtual_key() {
    let (path, _dir) = temp_store("goto");
    let mut view = data_view(path.clone(), sqlite_files());
    view.start();
    assert!(until(&mut view, |v| !v.tables_loading()), "the tables listed");
    show(&mut view, "orders");
    // Not a key's column: nothing.
    assert!(view.command("grid:select:0,0"));
    assert_eq!(view.reference(), None);
    assert!(view.command("grid:select:0,1"));
    assert_eq!(view.reference(), Some((TableRef::new("users"), "id".into(), "2".into())));
    assert!(view.command("goto-ref"));
    assert_eq!(view.table().map(|t| t.table.name.as_str()), Some("users"));
    assert!(until(&mut view, |v| v.grid.as_ref().is_some_and(|g| g.query().filter.is_some())));
    let filter = view.grid.as_ref().unwrap().query().filter.clone();
    assert!(
        matches!(&filter, Some(GridFilter::Compare { column, .. }) if column == "id"),
        "{filter:?}"
    );
    // A column only naming the table: a key once accepted (kept with the file's source).
    show(&mut view, "reviews");
    assert!(view.command("grid:select:0,1"));
    assert_eq!(view.reference(), None);
    let open = view.data.model().opened().unwrap();
    let mut source = database::DataSource::new("store", "sqlite", database::Scope::Project);
    source.id = open.worker.source().id;
    source.file = Some(path);
    source.relations.accept(database::relations::VirtualKey {
        table: TableRef::new("reviews"),
        columns: vec!["user_id".into()],
        target: TableRef::new("users"),
        references: vec!["id".into()],
    });
    open.sessions.catalog().ensure_loaded();
    assert!(until(&mut view, |v| {
        v.data.model().opened().unwrap().sessions.catalog().list(database::Scope::Project)
            != crate::catalog::Listed::Loading
    }));
    let open = view.data.model().opened().unwrap();
    open.sessions.catalog().add(source).unwrap();
    assert_eq!(view.reference(), Some((TableRef::new("users"), "id".into(), "1".into())));
}

#[test]
fn the_tab_carries_its_sources_color_and_follows_it() {
    let (path, _dir) = temp_store("accent");
    let mut view = data_view(path.clone(), sqlite_files());
    view.start();
    assert!(until(&mut view, |v| !v.tables_loading()), "the tables listed");
    let palette = ui_components::Palette::dark();
    assert_eq!(view.accent(&palette), None, "a file shown by itself: no color");
    let open = view.data.model().opened().unwrap();
    open.sessions.catalog().ensure_loaded();
    assert!(until(&mut view, |v| {
        v.data.model().opened().unwrap().sessions.catalog().list(database::Scope::Project)
            != crate::catalog::Listed::Loading
    }));
    let catalog = view.data.model().opened().unwrap().sessions.catalog();
    let mut prod = database::SourceFolder::new("prod", database::Scope::Project);
    prod.color = Some(database::SourceColor::Red);
    catalog.put_folder(prod.clone()).unwrap();
    let mut source = database::DataSource::new("store", "sqlite", database::Scope::Project);
    source.file = Some(path);
    source.folder = Some(prod.id);
    catalog.add(source).unwrap();
    let red = ui_components::tag_colors::named("red", &palette);
    assert_eq!(view.accent(&palette), red, "its folder's");
    prod.color = Some(database::SourceColor::Green);
    catalog.put_folder(prod).unwrap();
    assert_eq!(view.accent(&palette), ui_components::tag_colors::named("green", &palette));
}

/// `view` painted `width` wide at scale 1, its scene given back.
fn paint_at(view: &mut DataView, width: f32) -> render_api::Scene {
    let mut text = text_layout::TextSystem::new();
    let mut scene = render_api::Scene::default();
    let palette = ui_components::Palette::dark();
    let icons = icons::Icons::builtin();
    view.paint(ViewerPaint {
        bounds: kernel::Rect::new((0.0, 0.0), (width, 700.0)),
        scale: 1.0,
        text: &mut text,
        scene: &mut scene,
        palette: &palette,
        icons: &icons,
        focused: true,
        waker: None,
    });
    scene
}

fn mid(r: kernel::Rect) -> kernel::Point {
    kernel::Point::new(r.min_x() + r.size.width / 2.0, r.min_y() + r.size.height / 2.0)
}

fn keys(id: &str) -> Option<String> {
    (id == "database.refresh").then(|| "F5".to_owned())
}

#[test]
fn a_narrow_view_keeps_its_header_and_toolbar_apart_and_says_what_each_button_does() {
    ui_components::shortcuts::set_reader(keys);
    let (path, _dir) = temp_store("narrow");
    let mut view = data_view(path, sqlite_files());
    view.start();
    assert!(until(&mut view, |v| !v.tables_loading()));
    show(&mut view, "reviews");
    // Wide: the whole toolbar, nothing in "…".
    paint_at(&mut view, 1400.0);
    assert!(view.grid.as_ref().unwrap().collapsed_tools().is_empty());
    // Narrow (the Database window open beside it): the rest in "…", every button named.
    paint_at(&mut view, 460.0);
    let grid = view.grid.as_ref().unwrap();
    assert!(!grid.collapsed_tools().is_empty());
    let more = grid.tool_area(Tool::More).expect("the … shown");
    // The grid's tooltip is where the mouse is.
    view.hover(mid(more));
    let tip = view.tooltip_at(mid(more)).expect("its tooltip");
    assert!(!tip.label.is_empty());
    // The header: Data / Structure and the list's tables have theirs.
    let tabs: Vec<_> = view.hits.iter().filter(|(_, h)| matches!(h, Hit::Tab(_))).collect();
    assert_eq!(tabs.len(), 2);
    for (r, _) in &tabs {
        assert!(view.tooltip_at(mid(*r)).is_some_and(|t| !t.label.is_empty()));
    }
    let (row, _) = view.hits.iter().find(|(_, h)| *h == Hit::Table(0)).unwrap();
    let label = view.tooltip_at(mid(*row)).unwrap().label;
    assert!(
        label.contains(&view.data.model().tables.get()[0].table.name) && label.contains(" · "),
        "{label}"
    );
    // A long name is cut before Data / Structure (its whole name in its tooltip).
    let left_of_tabs = tabs.iter().map(|(r, _)| r.min_x()).fold(f32::MAX, f32::min);
    for (r, _) in &view.tips {
        if r.max_y() <= 52.0 {
            assert!(r.max_x() <= left_of_tabs, "{r:?} reaches {left_of_tabs}");
        }
    }
    // "…" is the app's menu, the view handing on what its grid asked (Refresh with its keys).
    assert!(view.grid.as_mut().unwrap().open_more());
    let (anchor, rows) = view.take_menu().expect("the grid's menu, through the view");
    assert_eq!(anchor, more);
    let refresh = rows.iter().find_map(|e| match e {
        ViewMenuEntry::Item { id, shortcut, .. } if id == "grid:tool:refresh" => Some(shortcut),
        _ => None,
    });
    if let Some(shortcut) = refresh {
        assert_eq!(shortcut.as_deref(), Some("F5"));
    }
    assert!(view.take_menu().is_none(), "taken once");
    paint_at(&mut view, 460.0);
    if let Some(r) = view.grid.as_ref().unwrap().tool_area(Tool::Refresh) {
        assert_eq!(view.tooltip_at(mid(r)).unwrap().shortcut.as_deref(), Some("F5"));
    }
    // The structure, narrower still: the sections' + buttons only their icon, named (the
    // widths are the Romanian labels': longer than English's).
    assert!(view.command("structure"));
    let _alone = crate::fake::LOCALE.write_locked();
    i18n::set_locale("ro");
    paint_at(&mut view, 330.0);
    let compact: Vec<_> =
        view.hits.iter().filter(|(r, h)| matches!(h, Hit::Add(_)) && r.size.width < 40.0).collect();
    assert!(!compact.is_empty(), "{:?}", view.hits);
    for (r, _) in compact {
        let tip = view.tooltip_at(mid(*r));
        assert!(tip.is_some_and(|t| !t.label.is_empty()), "{r:?}");
    }
    i18n::set_locale("en");
}

#[test]
fn the_list_s_lines_meet_the_data_s_across_the_splitter_and_its_handle_is_over_both() {
    let (path, _dir) = temp_store("lines");
    let mut view = data_view(path, sqlite_files());
    view.start();
    assert!(until(&mut view, |v| !v.tables_loading()));
    show(&mut view, "reviews");
    let scene = paint_at(&mut view, 1200.0);
    let list = view.list_area;
    // The thin full-width lines of the list and of the panes right of it.
    let lines = |left: bool| -> Vec<f32> {
        let mut ys: Vec<f32> = scene
            .layers()
            .iter()
            .flat_map(|l| &l.quads)
            .filter(|q| q.bounds.size.height == 1.0 && q.bounds.size.width > 100.0)
            .filter(|q| {
                if left {
                    q.bounds.min_x() == list.min_x() && q.bounds.max_x() == list.max_x()
                } else {
                    q.bounds.min_x() == list.max_x()
                }
            })
            .map(|q| q.bounds.min_y())
            .collect();
        ys.sort_by(f32::total_cmp);
        ys
    };
    let (left, right) = (lines(true), lines(false));
    assert_eq!(left.len(), 1, "the list's header line: {left:?}");
    assert!(right.len() >= 2, "the header's and the toolbar's: {right:?}");
    assert_eq!(left[0], right[0], "one line across the splitter");
    // The selected first row centered in the band of the grid's toolbar.
    let row = view.hits.iter().find(|(_, h)| *h == Hit::Table(0)).unwrap().0;
    let band = (right[0] + 1.0, right[1]);
    assert_eq!(row.min_y() - band.0, band.1 - row.max_y(), "{row:?} in {band:?}");
    assert!(view.splitter.is_on_top(&scene));
}

#[test]
fn a_file_view_shows_the_rows_a_console_asked_for_filtered() {
    // A folder of its own (the CSV test's is "rows").
    let (path, _dir) = temp_store("rows-wanted");
    let mut view = data_view(path, sqlite_files());
    view.set_data(&rows_of(TableRef::new("users"), Some("id = 2".into())));
    view.start();
    assert!(until(&mut view, |v| !v.tables_loading()), "the tables listed");
    assert!(until(&mut view, |v| v.grid.as_ref().is_some_and(|g| g.query().filter.is_some())));
    assert_eq!(view.table().map(|t| t.table.name.as_str()), Some("users"));
    assert_eq!(view.tab, Tab::Data);
    let filter = view.grid.as_ref().unwrap().query().filter.clone();
    assert!(
        matches!(&filter, Some(GridFilter::Compare { column, .. }) if column == "id"),
        "{filter:?}"
    );
}

/// A source of 1000 tables whose counts take as long as the test wants (held until it lets
/// them go), its jobs on threads of their own: the first page arrives while the grid's
/// total and the counts asked by the mouse are still held; the list shows the estimates,
/// marked `~`, then the counts once they're let go. Closing the view lets go what's asked.
#[test]
fn the_first_page_never_waits_for_the_counts() {
    use crate::fake::{FakeDb, FakeDriver};
    use std::sync::Condvar;
    // Each job on a thread of its own: the counts block on the gate as long as the test
    // wants, and a bounded pool would hold the page read behind them.
    #[allow(clippy::disallowed_methods)]
    let runtime = Runtime::new(|job| drop(std::thread::spawn(job)), Instant::now);
    let project = ProjectId::new();
    let sessions = Sessions::new((project, Path::new("/p")), (EventBus::new(), runtime), None);
    let mut db = FakeDb::users(40);
    let first = db.tables[0].clone();
    db.tables = (0..1000)
        .map(|i| {
            let mut t = first.clone();
            t.structure.table = TableRef::new(format!("t{i:04}"));
            t
        })
        .collect();
    // Every count waits for the gate.
    let gate = Arc::new((Mutex::new(false), Condvar::new()));
    let held = Arc::clone(&gate);
    db.on_count = Some(Arc::new(move || {
        let (open, cv) = &*held;
        let mut open = open.lock().unwrap();
        while !*open {
            open = cv.wait(open).unwrap();
        }
    }));
    let driver = FakeDriver::new(db, true);
    let d = driver.clone();
    sessions.set_drivers(Arc::new(move |id| {
        (id == "fake").then(|| Arc::new(d.clone()) as Arc<dyn database::Driver>)
    }));
    let _guard = crate::sessions::register(Arc::clone(&sessions));
    sessions.catalog().ensure_loaded();
    let source = database::DataSource::new("big db", "fake", database::Scope::Project);
    // The catalog is read in the background first.
    kernel::eventually::surely("the catalog read", Duration::from_secs(5), || {
        !(sessions.catalog().add(source.clone()).is_err())
    });
    let mut view = DataView::for_source();
    view.set_data(&OpenSource {
        project,
        source: source.id,
        name: "big db".into(),
        table: None,
        structure: false,
        column: None,
        filter: None,
    });
    view.start();
    assert!(until(&mut view, |v| !v.tables_loading()), "the tables listed");
    assert_eq!(view.data.model().tables.get().len(), 1000);
    assert_eq!(
        view.data.model().counts.get().get(0).map(|c| c.label.as_str()),
        Some("~40"),
        "its estimate"
    );
    // The mouse over a few rows: their counts asked (held, like the grid's total).
    paint_at(&mut view, 1200.0);
    for i in 0..5 {
        let (row, _) = *view.hits.iter().find(|(_, h)| *h == Hit::Table(i)).unwrap();
        view.hover(mid(row));
    }
    view.grid.as_mut().unwrap().source_mut().request(&GridQuery::default(), 0..20);
    assert!(
        until(&mut view, |v| {
            v.grid.as_mut().unwrap().source_mut().request(&GridQuery::default(), 0..20);
            v.grid.as_ref().is_some_and(|g| g.source().row_state(0) == RowState::Ready)
        }),
        "the first page came while every count is held"
    );
    let counting = driver.db.lock().unwrap().counts;
    assert!(counting >= 1, "a count is held while the rows came: {counting}");
    assert!(!*gate.0.lock().unwrap());
    assert!(view.data.model().counts.get().get(1).is_some_and(|c| !c.exact), "still the estimate");
    // Let go: the counts come, the shown table's from its grid.
    *gate.0.lock().unwrap() = true;
    gate.1.notify_all();
    assert!(until(&mut view, |v| (0..5).all(|i| v
        .data
        .model()
        .counts
        .get()
        .get(i)
        .is_some_and(|c| c.exact))));
    assert_eq!(view.data.model().counts.get().get(1).map(|c| c.label.as_str()), Some("40"));
    assert!(
        view.data.model().counts.get().get(10).is_some_and(|c| !c.exact),
        "not asked: its estimate"
    );
    drop(view);
}

/// A small SQLite file: every table counted exactly (cheap), on a session of its own, the
/// labels without `~`; a CSV file's one table takes its grid's total.
#[test]
fn a_small_files_tables_are_all_counted_exactly() {
    let (path, _dir) = temp_store("counts");
    let mut view = data_view(path, sqlite_files());
    view.start();
    assert!(until(&mut view, |v| !v.tables_loading()), "the tables listed");
    assert!(until(&mut view, |v| (0..3).all(|i| v
        .data
        .model()
        .counts
        .get()
        .get(i)
        .is_some_and(|c| c.exact))));
    let labels: Vec<&str> =
        (0..3).map(|i| view.data.model().counts.get().get(i).unwrap().label.as_str()).collect();
    // orders, reviews, users (by name).
    assert_eq!(labels, ["1", "1", "2"]);
    assert!(view.data.model().opened().unwrap().worker.counting_connected());

    let (csv, _dir) = temp_csv("count", "id,name\n1,Ana\n2,Dan\n3,Ion\n");
    let mut view = opened(&csv);
    let grid = view.grid.as_mut().unwrap();
    assert!(until_grid(grid));
    grid.source_mut().request(&GridQuery::default(), 0..10);
    assert!(until(&mut view, |v| v.data.model().counts.get().get(0).is_some_and(|c| c.exact)));
    assert_eq!(view.data.model().counts.get().get(0).unwrap().label, "3");
    assert!(!view.data.model().opened().unwrap().worker.counting_connected(), "one session");
}

/// The tables list's width is the project's: dragged, it's kept in its sizes; the next data
/// view of the project (or of its next session) is as wide.
#[test]
fn the_list_s_width_is_kept_in_the_project_s_sizes() {
    let (path, _dir) = temp_store("list-width");
    let sizes = workbench_model::LayoutSizes::new();
    let mut view = data_view(path.clone(), sqlite_files());
    view.set_data(&sizes);
    view.start();
    assert!(until(&mut view, |v| !v.tables_loading()));
    show(&mut view, "reviews");
    paint_at(&mut view, 1200.0);
    let handle = view.splitter.handle();
    let at = Point::new(handle.min_x() + handle.size.width / 2.0, handle.min_y() + 10.0);
    view.pointer_down(at, 1, PressMods::default());
    assert!(view.drag(Point::new(at.x + 80.0, at.y)));
    view.release();
    let kept = sizes.get(LIST_SIZE).expect("kept in the project");
    assert_eq!(kept, view.list_width);
    assert!(kept > 300.0, "{kept}");
    let mut next = data_view(path, sqlite_files());
    assert_eq!(next.list_width, 240.0);
    next.set_data(&sizes);
    assert_eq!(next.list_width, kept);
}

/// The file's size is seen when its tables come (and after our own writes, read in the
/// background), not when a table is clicked: a click reads nothing from the disk.
#[test]
fn a_file_s_size_is_known_before_a_table_is_clicked() {
    let (path, _dir) = temp_csv("size", "id,name\n1,Ana\n");
    let mut view = opened(&path);
    let len = std::fs::metadata(&path).unwrap().len();
    // Read in the background once the tables came.
    assert!(until(&mut view, |v| *v.data.model().file_bytes.get() == Some(len)), "seen");
    // Grown by another program, not yet seen: a click uses what was seen.
    std::fs::write(&path, "id,name\n1,Ana\n2,Dan\n3,Ion\n").unwrap();
    view.select(0);
    assert_eq!(*view.data.model().file_bytes.get(), Some(len));
    let _ = std::fs::remove_file(&path);
}

/// A store with many tables, the first of them with many columns (both lists scroll).
fn tall_store(name: &str) -> (PathBuf, kernel::Scratch) {
    let (path, dir) = temp_store(name);
    let factory = db_sqlite::factory();
    let target =
        database::Target { database: path.to_string_lossy().into_owned(), ..Default::default() };
    let mut session = (factory.create)().connect(&target, &database::Secret::new("")).unwrap();
    let columns: Vec<String> = (0..60).map(|i| format!("c{i} TEXT")).collect();
    let mut sqls =
        vec![format!("CREATE TABLE aaa_wide (id INTEGER PRIMARY KEY, {})", columns.join(", "))];
    sqls.extend((0..60).map(|i| format!("CREATE TABLE t{i:02} (id INTEGER PRIMARY KEY)")));
    sqls.push("INSERT INTO aaa_wide (id) VALUES (1)".into());
    for sql in sqls {
        session
            .execute(&sql, &mut database::Collect::default(), &database::Cancel::default())
            .unwrap();
    }
    (path, dir)
}

/// The topmost point of `bar` in `area`.
fn bar_in(area: kernel::Rect, bar: &ui_components::EdgeScrollbar) -> Option<Point> {
    (area.min_y() as u32..area.max_y() as u32)
        .flat_map(|y| (area.min_x() as u32..area.max_x() as u32 + 1).map(move |x| (x, y)))
        .map(|(x, y)| Point::new(x as f32, y as f32))
        .find(|p| bar.contains(*p))
}

/// The tables' list and the structure scroll by their thumbs: shown by a scroll, pressed
/// and dragged down, each moves (no table chosen, nothing else moved).
#[test]
fn the_list_s_and_the_structure_s_thumbs_are_dragged() {
    let (path, _dir) = tall_store("thumbs");
    let mut view = data_view(path, sqlite_files());
    view.start();
    assert!(until(&mut view, |v| !v.tables_loading()));
    show(&mut view, "aaa_wide");
    paint_at(&mut view, 1200.0);
    // The list: a scroll shows its bar (hidden at rest).
    let list = view.list_area;
    view.hover(mid(list));
    assert!(view.scroll(0.0, 1.0));
    paint_at(&mut view, 1200.0);
    let selected = view.selected;
    let on = bar_in(list, &view.list_bar).expect("the list's bar");
    let at = Point::new(on.x + 1.0, on.y + 2.0);
    assert_eq!(view.pointer_down(at, 1, PressMods::default()), None);
    let pressed = view.list_scroll;
    assert!(view.drag(Point::new(at.x, at.y + 60.0)));
    assert!(view.list_scroll > pressed, "the list moved");
    assert!(view.release());
    assert_eq!(view.selected, selected, "no table chosen");
    // The structure: its tab, a scroll over it shows its bar.
    view.tab = Tab::Structure;
    paint_at(&mut view, 1200.0);
    let area = view.structure_area;
    view.hover(mid(area));
    assert!(view.scroll(0.0, 1.0));
    paint_at(&mut view, 1200.0);
    let on = bar_in(area, &view.structure_bar).expect("the structure's bar");
    let at = Point::new(on.x + 1.0, on.y + 2.0);
    let list_scroll = view.list_scroll;
    assert_eq!(view.pointer_down(at, 1, PressMods::default()), None);
    let pressed = view.structure_scroll;
    assert!(view.drag(Point::new(at.x, at.y + 60.0)));
    assert!(view.structure_scroll > pressed, "the structure moved");
    assert!(view.release());
    assert_eq!(view.list_scroll, list_scroll);
}

/// The view's parts take the pointer through its controls: the wheel over the tables'
/// list moves it (over the grid it doesn't), a press on the grid's cells reaches the grid
/// with its modifiers (⇧ extends the choice), and on the Structure tab the grid takes none.
#[test]
fn the_list_and_the_grid_take_the_pointer_through_the_controls() {
    let (path, _dir) = temp_store("controls");
    let mut view = data_view(path, sqlite_files());
    view.start();
    assert!(until(&mut view, |v| !v.tables_loading()));
    show(&mut view, "users");
    paint_at(&mut view, 1400.0);
    let list = view.list_area;
    // Three tables fit: never past the list's end.
    view.hover(mid(list));
    view.scroll(0.0, 30.0);
    assert_eq!(view.list_scroll, 0.0, "nothing to scroll");
    // As with many tables: the list has room to scroll.
    view.list_max = 100.0;
    assert!(view.scroll(0.0, 30.0));
    assert_eq!(view.list_scroll, 30.0);
    let grid = ui_components::control::Control::area(view.grid.as_ref().unwrap()).unwrap();
    view.hover(mid(grid));
    view.scroll(0.0, 30.0);
    assert_eq!(view.list_scroll, 30.0, "the grid's wheel, not the list's");
    // A cell (under the grid's tools and header), then ⇧ on the row under it.
    let x = grid.min_x() + 120.0;
    let first = (0..400)
        .map(|dy| kernel::Point::new(x, grid.min_y() + dy as f32))
        .find(|p| {
            view.pointer_down(*p, 1, PressMods::default());
            view.release();
            view.grid.as_ref().unwrap().selection().count() == 1
        })
        .expect("a cell of the grid");
    let below = kernel::Point::new(x, first.y + 40.0);
    let shift = PressMods { shift: true, ..PressMods::default() };
    view.pointer_down(below, 1, shift);
    view.release();
    assert!(view.grid.as_ref().unwrap().selection().count() > 1, "⇧ extends the choice");
    // The structure shown: the grid's place takes no press.
    assert!(view.command("structure"));
    view.pointer_down(first, 1, PressMods::default());
    view.release();
    assert!(view.grid.as_ref().unwrap().selection().count() > 1, "the grid untouched");
}

/// The grid has the keys without a press, through the view's controls: ↓ moves its
/// choice, what it has chosen is the copy's (none while the structure is shown); the wheel
/// over the tables' list is the list's even at its top, never the grid's under it.
#[test]
fn the_grid_has_the_keys_and_the_list_keeps_its_wheel_through_the_controls() {
    let (path, _dir) = temp_store("keys");
    let mut view = data_view(path, sqlite_files());
    view.start();
    assert!(until(&mut view, |v| !v.tables_loading()));
    show(&mut view, "users");
    paint_at(&mut view, 1400.0);
    let list = view.list_area;
    view.hover(mid(list));
    assert!(view.scroll(0.0, -30.0), "at its top, the wheel is still the list's");
    assert_eq!(view.list_scroll, 0.0);
    let grid = ui_components::control::Control::area(view.grid.as_ref().unwrap()).unwrap();
    let x = grid.min_x() + 120.0;
    (0..400)
        .map(|dy| kernel::Point::new(x, grid.min_y() + dy as f32))
        .find(|p| {
            view.pointer_down(*p, 1, PressMods::default());
            view.release();
            view.grid.as_ref().unwrap().selection().count() == 1
        })
        .expect("a cell of the grid");
    let first = view.selected_text();
    assert!(first.is_some(), "the chosen cell is the copy's");
    assert!(view.edit_key(ViewerKey::Down), "↓ moves in the grid");
    assert_ne!(view.selected_text(), first, "another cell chosen");
    assert!(view.command("structure"));
    assert!(view.selected_text().is_none(), "the structure shown: nothing of the grid's");
    assert!(!view.edit_key(ViewerKey::Down));
}

/// A data view of `path` (opened by `files`), given the load's drivers as the app gives them.
fn data_view(path: PathBuf, files: database::DataFiles) -> DataView {
    let mut view = DataView::new(path, files);
    view.drivers = database::Drivers::default().with(db_csv::factory()).with(db_sqlite::factory());
    view
}
