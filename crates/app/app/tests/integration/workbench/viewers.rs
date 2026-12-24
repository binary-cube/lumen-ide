//! The tests needing a module of their own (plan 109): the app with that module, apart from
//! the app's own tests (which name none).

use super::*;

fn is_task_manager(tab: &Tab) -> bool {
    tab.doc.path().and_then(Path::extension).is_some_and(|e| e == task_manager::EXTENSION)
}

fn hub(wb: &Workbench) -> Option<task_manager::HubInfo> {
    task_manager::Hub::info(&source(wb))
}

/// The command opens one tab per window: again, it brings that one to the front — in
/// whichever group it is. It's never kept in the session.
#[test]
fn the_task_manager_opens_once_and_comes_to_the_front_in_any_group() {
    let (mut wb, dir) = with_project("tasks-once");
    assert_eq!(wb.run_command(task_manager::OPEN), Some(true));
    assert_eq!(wb.run_command(task_manager::OPEN), Some(true));
    assert_eq!(task_managers(&wb), 1, "one tab");
    assert!(active_is_task_manager(&wb));
    // Moved to a group of its own, the file's group current again.
    wb.open_file(&dir.join("a.txt")).unwrap();
    let at = wb.tabs.iter().position(is_task_manager).unwrap();
    assert!(wb.split_tab(at, Split::Right, true));
    let its_group = wb.editors.current;
    let other = 1 - its_group;
    assert!(wb.focus_group(other));
    assert!(!active_is_task_manager(&wb));
    assert_eq!(wb.run_command(task_manager::OPEN), Some(true));
    assert_eq!(wb.editors.current, its_group, "its group made current");
    assert!(active_is_task_manager(&wb));
    assert_eq!(task_managers(&wb), 1, "still one");
    // Not remembered: the session has only the file.
    let session = wb.current_session().unwrap();
    let saved: Vec<PathBuf> =
        session.groups.iter().flat_map(|g| g.tabs.iter().map(|t| t.path.clone())).collect();
    assert_eq!(saved, [PathBuf::from("a.txt")]);
    kernel::scratch::remove_all(&dir);
}

/// The status bar's CPU / memory / GPU and the right strip's button open it.
#[test]
fn the_status_bar_pins_its_resources_and_the_button_opens_the_task_manager() {
    let (mut wb, dir) = with_project("tasks-open");
    wb.set_resources(
        crate::resources::Sample { cpu: 3.0, ram_bytes: 1 << 28, ..Default::default() },
        Some(render_api::GpuMemory { shared: 0, window: 1024 }),
    );
    paint(&mut wb);
    let mut text = TextSystem::new();
    let find = |wb: &Workbench, hit: &dyn Fn(&Workbench, Point) -> bool| {
        let (w, h) = (wb.size.width as f32, wb.size.height as f32);
        (0..(h as i32 / 2))
            .flat_map(|y| {
                (0..(w as i32 / 2)).map(move |x| Point::new(x as f32 * 2.0, y as f32 * 2.0))
            })
            .find(|&p| hit(wb, p))
    };
    // The resources' meter: its click pins them (the pills in the corner), another unpins.
    let cpu =
        find(&wb, &|wb, p| wb.status_area.bar.hit(p) == Some(crate::workbench::status::RESOURCES))
            .expect("the status bar's resources");
    let was = wb.resources_pinned();
    click(&mut wb, &mut text, cpu);
    paint(&mut wb);
    assert_eq!(wb.resources_pinned(), !was);
    assert_eq!(wb.resources.pills.is_open(), !was);
    click(&mut wb, &mut text, cpu);
    paint(&mut wb);
    assert_eq!(wb.resources_pinned(), was);
    assert_eq!(wb.resources.pills.is_open(), was);
    assert_eq!(task_managers(&wb), 0, "no Task Manager from the meter");
    let button = find(&wb, &|wb, p| wb.tools.right_strip.hit(p) == Some(task_manager::TOOL))
        .expect("its button on the right");
    // At the right strip's bottom (the window's bottom right corner), below the others
    // (plan 55: its provider asks for the strip's end).
    let strip = wb.tools.right_strip.bounds();
    let (rect, _) = wb.tools.right_strip.hit_rect(button).unwrap();
    assert!(rect.max_y() > strip.max_y() - 60.0, "{rect:?} in {strip:?}");
    let others =
        find(&wb, &|wb, p| wb.tools.right_strip.hit(p).is_some_and(|id| id != task_manager::TOOL))
            .expect("the strip's top group");
    assert!(others.y < rect.min_y());
    click(&mut wb, &mut text, button);
    assert_eq!(task_managers(&wb), 1);
    assert!(active_is_task_manager(&wb));
    kernel::scratch::remove_all(&dir);
}

/// Split to the right: two views, one collector (one hub, one thread) for both.
#[test]
fn a_split_task_manager_has_two_views_and_one_collector() {
    let (mut wb, dir) = with_project("tasks-split");
    wb.run_command(task_manager::OPEN);
    paint(&mut wb);
    let at = wb.active;
    assert!(wb.split_tab(at, Split::Right, false));
    paint(&mut wb);
    assert_eq!(task_managers(&wb), 2, "a mirror in the new group");
    let info = hub(&wb).expect("its hub");
    assert_eq!((info.views, info.shown, info.thread), (2, 2, true), "{info:?}");
    // Both get the window's tables.
    assert!(wait(|| hub(&wb).is_some_and(|h| h.looks >= 1)));
    kernel::scratch::remove_all(&dir);
}

/// Its actions from the palette (remappable, its keys only in its tab) reach the view that
/// has the keys — never its mirror in the other group; what one copies reaches the app.
#[test]
fn the_task_managers_actions_reach_the_active_view_only() {
    let (mut wb, dir) = with_project("tasks-actions");
    wb.run_command(task_manager::OPEN);
    paint(&mut wb);
    let at = wb.active;
    assert!(wb.split_tab(at, Split::Right, false));
    paint(&mut wb);
    let paused = |wb: &Workbench| -> Vec<bool> {
        all_tabs(&wb.tabs, &wb.editors.groups)
            .filter(|t| is_task_manager(t))
            .map(|t| t.viewer.as_ref().unwrap().viewer.status().is_some())
            .collect()
    };
    assert_eq!(paused(&wb), [false, false]);
    assert_eq!(wb.key_place(), Some(command_model::When::View("task-manager")));
    assert_eq!(wb.run_command(command_model::CommandId("tasks.pause")), Some(true));
    let now = paused(&wb);
    assert_eq!(now.iter().filter(|p| **p).count(), 1, "one view paused: {now:?}");
    let active = wb.tabs[wb.active].viewer.as_ref().unwrap().viewer.status().is_some();
    assert!(active, "the one with the keys");
    assert_eq!(wb.run_command(command_model::CommandId("tasks.pause")), Some(true));
    assert_eq!(paused(&wb), [false, false], "resumed");
    // Copy the row: the text reaches the app (its clipboard).
    let copied = wait(|| {
        // Its first look (the window's parts), then ↓ to the first part.
        wb.poll_viewers();
        paint(&mut wb);
        wb.edit_key(&mut TextSystem::new(), EditKey::Move { motion: Motion::Down, extend: false });
        wb.run_command(command_model::CommandId("tasks.copy_row")) == Some(true)
    });
    assert!(copied);
    assert!(matches!(
        wb.take_request(),
        Some(MouseResult::ViewerRequest(ui_workbench::AppRequest::CopyText(row))) if row.contains('\t')
    ));
    kernel::scratch::remove_all(&dir);
}

/// Behind another tab, its collector sleeps and the window isn't watched; in front again,
/// both come back; closed, the thread ends and the picture is let go.
#[test]
fn a_hidden_task_manager_keeps_nothing_running() {
    let (mut wb, dir) = with_project("tasks-hidden");
    assert_eq!(held(&wb), 0, "closed: nobody");
    wb.run_command(task_manager::OPEN);
    paint(&mut wb);
    assert!(held(&wb) > 0, "shown: its source is held");
    assert!(wb.task.data.watched());
    // Another tab in front of it.
    wb.open_file(&dir.join("a.txt")).unwrap();
    paint(&mut wb);
    assert_eq!(hub(&wb).map(|h| (h.shown, h.thread)), Some((0, true)), "asleep");
    // Nobody holds it: not watched for it (another test's view of every project, running
    // meanwhile, may still make every window watched for a few seconds).
    assert!(wait(|| held(&wb) == 0), "hidden: let go");
    // In front again.
    wb.run_command(task_manager::OPEN);
    paint(&mut wb);
    assert_eq!(hub(&wb).map(|h| h.shown), Some(1));
    assert!(held(&wb) > 0);
    // Closed: the thread ends, nothing holds the picture.
    let at = wb.active;
    wb.close_tab(at);
    paint(&mut wb);
    assert!(wait(|| hub(&wb).is_none_or(|h| !h.thread)), "the thread ended");
    assert!(wait(|| held(&wb) == 0));
    kernel::scratch::remove_all(&dir);
}

/// The window hidden: its Task Manager pauses; shown again, it goes on.
#[test]
fn a_hidden_window_pauses_its_task_manager() {
    let (mut wb, dir) = with_project("tasks-occluded");
    wb.run_command(task_manager::OPEN);
    paint(&mut wb);
    assert_eq!(hub(&wb).map(|h| h.shown), Some(1));
    wb.set_occluded(true);
    assert_eq!(hub(&wb).map(|h| (h.shown, h.holds)), Some((0, false)));
    wb.set_occluded(false);
    assert_eq!(hub(&wb).map(|h| (h.shown, h.holds)), Some((1, true)));
    kernel::scratch::remove_all(&dir);
}

/// Two windows: each its own collector, looking at its own project.
#[test]
fn each_window_has_its_own_task_manager() {
    let (mut first, a) = with_project("tasks-first");
    let (mut second, b) = with_project("tasks-second");
    first.run_command(task_manager::OPEN);
    second.run_command(task_manager::OPEN);
    paint(&mut first);
    paint(&mut second);
    let (one, two) = (hub(&first).unwrap(), hub(&second).unwrap());
    assert_eq!((one.views, two.views), (1, 1), "a hub each");
    use workbench_model::ResourceSource;
    first.refresh_task_data();
    second.refresh_task_data();
    let own = first.task.data.snapshot();
    assert!(own.parts.iter().all(|p| p.project.is_none() || p.project == Some(first.data.id)));
    assert!(own.parts.iter().all(|p| p.project != Some(second.data.id)));
    drop((first, second));
    kernel::scratch::remove_all(&a);
    kernel::scratch::remove_all(&b);
}

/// A view in the text's place (the Task Manager) has no text caret for the system: its
/// input source's popup (macOS: "US") never shows over the view.
#[test]
fn a_view_in_the_text_s_place_tells_no_caret() {
    let (mut wb, dir) = with_project("tasks-caret");
    wb.run_command(task_manager::OPEN);
    paint(&mut wb);
    assert!(is_task_manager(&wb.tabs[wb.active]));
    assert_eq!(wb.caret_rect(&mut TextSystem::new()), None);
    kernel::scratch::remove_all(&dir);
}

/// File `name`'s local history opened (as its command does), from the current group.
fn open_history(wb: &mut Workbench, dir: &Path, name: &str) {
    let data =
        local_history::HistoryData::on_disk(dir.join(".history"), name.to_owned(), dir.join(name));
    let title = format!("{name} history");
    assert!(workbench_model::ViewHost::open_view(wb, &title, local_history::EXTENSION, &data));
}

fn histories_in(tabs: &[Tab]) -> usize {
    tabs.iter().filter(|t| is_view_of(t, local_history::EXTENSION)).count()
}

/// "Show Local History" opens the file's history in the bottom window, a tab for each file
/// (asked again: the same tab); a version clicked there compares in the editor above,
/// which isn't split for it.
#[test]
fn local_histories_are_tabs_of_the_bottom_window() {
    let (mut wb, dir) = with_project("history-window");
    std::fs::write(dir.join("b.txt"), "b").unwrap();
    for name in ["a.txt", "b.txt", "a.txt"] {
        wb.open_file(&dir.join(name)).unwrap();
        assert_eq!(wb.run_command(local_history::SHOW_HISTORY), Some(true), "{name}");
    }
    assert!(wb.bottom_shows(local_history::TOOL));
    let window = wb.tools.window().expect("its window");
    let titles: Vec<&str> = window.views().map(|v| v.title.as_str()).collect();
    assert_eq!(titles.len(), 2, "a tab a file: {titles:?}");
    assert_eq!(wb.editors.groups.len(), 1, "nothing split in the editor");
    let input = diff::CompareInput::files(
        (dir.join("a.txt.old"), "old".into()),
        (dir.join("a.txt"), "a".into()),
    );
    let mut text = TextSystem::new();
    wb.panel_action(
        &mut text,
        ui_workbench::ViewerAction::CompareBeside(Box::new(input), "a · old".into()),
    );
    assert_eq!(wb.editors.groups.len(), 1, "compared in the editor, not a new zone");
    assert!(
        wb.tabs[wb.active]
            .doc
            .path()
            .is_some_and(|p| p.extension().is_some_and(|e| e == diff::COMPARE_VIEW))
    );
    kernel::scratch::remove_all(&dir);
}

/// A program another module asks the terminal to run (an agent's session) opens as an
/// editor tab with the icon asked for; it takes the keyboard whole there (keys, text,
/// selection: as the bottom terminal), is never reopened as a shell at the next start, and
/// asked again comes to the front instead of starting twice.
#[test]
fn a_program_runs_in_a_terminal_tab_of_the_editor() {
    use contracts::terminal::{RunInTerminal, TerminalPlace};
    let (mut wb, dir) = with_project("agent-tab");
    assert!(workbench_model::presence::request::<RunInTerminal>(), "the terminal answers it");
    let run = || RunInTerminal {
        launch: agents::Launch::new("/bin/cat", &[], None),
        key: "claude-1/../x".into(),
        title: "fix src/Auth/Login.php".into(),
        icon: Some("terminal"),
        place: TerminalPlace::Editor,
    };
    let host: &mut dyn workbench_model::WorkbenchHost = &mut wb;
    assert_eq!(host.ask(run()), Some(true));
    let terminal = |t: &Tab| {
        t.doc.path().and_then(Path::extension).is_some_and(|e| e == terminal_panel::EXTENSION)
    };
    assert!(wb.tabs.get(wb.active).is_some_and(terminal), "an editor tab");
    let viewer = &wb.tabs[wb.active].viewer.as_ref().unwrap().viewer;
    assert_eq!(viewer.tab_icon(), Some("terminal"));
    assert!(!viewer.restorable(), "its module takes it up again, not the terminal");
    assert!(wb.view_takes_keyboard(), "the keyboard is its, whole");
    let tab = &wb.tabs[wb.active];
    assert_eq!(tab.title(), "fix src/Auth/Login.php", "shown by its title");
    let name = tab.doc.path().and_then(Path::file_stem).unwrap().to_string_lossy().into_owned();
    assert_eq!(name, "claude-1----x", "known by its key, never a path");
    assert_eq!(wb.keyed_view_kind(), Some(terminal_panel::VIEWER), "its own keys (⌘K)");
    // Sleeping idle sessions is off: the terminal's hint tells it could be on (asked by the
    // sleeping at the window's next poll).
    wb.poll_viewers();
    assert_eq!(wb.hint_shown(), Some(terminal_panel::SLEEP_HINT));
    // Nobody knows how it resumes (no agent follows this key): no "Put to Sleep" on its tab,
    // the command off; a row asked anyway refused, saying why (never silently nothing).
    assert!(wb.tab_view_menu(wb.active).is_empty());
    let doc = wb.tab_id(wb.active).get();
    let mut text = TextSystem::new();
    assert!(wb.run_tab_view_menu(&mut text, &format!("{doc}:sleep-now")));
    paint(&mut wb);
    assert_eq!(wb.last_notification(), Some(i18n::t("terminal.cant_sleep")), "told why");
    assert!(!wb.run_tab_view_menu(&mut text, "not-a-doc:sleep-now"));
    let host: &dyn workbench_model::WorkbenchHost = &wb;
    let sleep = wb.support.commands.iter().find(|c| c.spec.id == sleep_timer::SLEEP_NOW);
    assert!(sleep.is_some_and(|c| !c.handler.enabled(host)), "off: it can't sleep now");
    let host: &mut dyn workbench_model::WorkbenchHost = &mut wb;
    assert_eq!(host.ask(run()), Some(true));
    assert_eq!(wb.tabs.iter().filter(|t| terminal(t)).count(), 1, "not started twice");
    kernel::scratch::remove_all(&dir);
}

/// The MCP server turned on in the settings: an agent's call over the loopback (with the
/// token) is queued, run by the window at its next poll on its own thread, and answered —
/// the open files said; without the token, refused.
#[test]
fn an_agent_s_call_is_run_by_the_window() {
    let (mut wb, dir) = with_project("mcp-call");
    // The server is the process's: no other test's window applies its settings (which have
    // it off) meanwhile.
    let _alone = crate::modules::hold_process();
    // The window worked in (the calls without a file are its).
    wb.set_decorations_window(true, true, false);
    // The token in memory (never the user's keychain).
    mcp_server::secret::use_secrets(std::sync::Arc::new(MemorySecret::default()));
    wb.open_file(&dir.join("a.txt")).unwrap();
    wb.settings_choose("mcp-server", "enabled", 1);
    // Started on a worker: listening soon; its port saved at the window's next poll.
    kernel::eventually::until(std::time::Duration::from_secs(10), || mcp_server_url().is_some());
    let url = mcp_server_url().expect("listening");
    let token = mcp_server::listening().map(|(_, t)| t).unwrap();
    assert!(
        crate::config::settings().get(&mcp_server::settings::TOKEN).is_empty(),
        "not in the file"
    );
    // (Its port saved in the settings: the module's own test — here the settings are each
    // test thread's while the server is the process's, so any test's window may save it.)
    let call = |tool: &str| {
        format!(
            r#"{{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{{"name":"{tool}","arguments":{{}}}}}}"#
        )
    };
    let post = move |auth: Option<String>, body: String| {
        let addr = url.trim_start_matches("http://").trim_end_matches("/mcp").to_owned();
        let auth = auth.map(|t| format!("Authorization: Bearer {t}\r\n")).unwrap_or_default();
        let raw = format!(
            "POST /mcp HTTP/1.1\r\nHost: {addr}\r\n{auth}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let mut stream = std::net::TcpStream::connect(&addr).unwrap();
        std::io::Write::write_all(&mut stream, raw.as_bytes()).unwrap();
        let mut answer = String::new();
        std::io::Read::read_to_string(&mut stream, &mut answer).unwrap();
        answer
    };
    let refused = post(None, call("get_open_files"));
    assert!(refused.starts_with("HTTP/1.1 401"), "{refused}");
    let mut ask = |body: String| {
        let (post, token) = (post.clone(), token.clone());
        let asking = std::thread::spawn(move || post(Some(token), body));
        // The window's polls (the app's loop) until the call is answered.
        kernel::eventually::until(std::time::Duration::from_secs(10), || {
            if asking.is_finished() {
                return true;
            }
            wb.poll_viewers();
            false
        });
        asking.join().unwrap()
    };
    let answer = ask(call("get_open_files"));
    assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
    assert!(answer.contains("a.txt"), "{answer}");
    // A module's tool (Git's), found through the registry; read on a worker.
    let answer = ask(call("git_status"));
    assert!(
        answer.contains("isn't in a git repository") && answer.contains("\"isError\":true"),
        "{answer}"
    );
    wb.settings_choose("mcp-server", "enabled", 0);
    assert!(mcp_server_url().is_none(), "stopped");
    kernel::scratch::remove_all(&dir);
}

fn mcp_server_url() -> Option<String> {
    mcp_server::listening().map(|(url, _)| url)
}

/// How many Task Manager tabs the window has, in every group.
fn task_managers(wb: &Workbench) -> usize {
    all_tabs(&wb.tabs, &wb.editors.groups).filter(|t| is_task_manager(t)).count()
}

fn active_is_task_manager(wb: &Workbench) -> bool {
    wb.tabs.get(wb.active).is_some_and(is_task_manager)
}

/// A version clicked in a history compares above it (its group split once); another file's
/// history, asked for from the editor above, joins the first one's tabs below — no new
/// split for each — and its versions compare in the same group above.
#[test]
fn another_file_s_history_opens_beside_the_first() {
    let (mut wb, dir) = with_project("history-beside");
    std::fs::write(dir.join("b.txt"), "b").unwrap();
    wb.open_file(&dir.join("a.txt")).unwrap();
    open_history(&mut wb, &dir, "a.txt");
    let version = |name: &str| {
        diff::CompareInput::files(
            (dir.join(format!("{name}.old")), "old".into()),
            (dir.join(name), "new".into()),
        )
    };
    wb.compare_beside(version("a.txt"), "a.txt · old");
    assert_eq!(wb.editors.groups.len(), 2);
    let below = wb.editors.current;
    // Back in the editor above (where the comparison is), another file's history.
    assert!(wb.focus_group(1 - below));
    wb.open_file(&dir.join("b.txt")).unwrap();
    open_history(&mut wb, &dir, "b.txt");
    assert_eq!(wb.editors.current, below, "beside the first one");
    assert_eq!(histories_in(&wb.tabs), 2);
    wb.compare_beside(version("b.txt"), "b.txt · old");
    assert_eq!(wb.editors.groups.len(), 2, "no new split");
    assert_eq!(wb.editors.current, below);
    // Asked again for the first file (from above): its tab comes to the front below.
    assert!(wb.focus_group(1 - below));
    open_history(&mut wb, &dir, "a.txt");
    assert_eq!(wb.editors.current, below);
    assert_eq!(histories_in(&wb.tabs), 2, "not opened twice");
    kernel::scratch::remove_all(&dir);
}

/// The keys in a side panel (a name typed in its search): a view's own keys of the tab
/// beside it (an image's `b`, its background) aren't where they are.
#[test]
fn a_view_s_keys_stay_out_of_a_side_panel_having_the_keys() {
    let scratch = kernel::Scratch::new("keys-beside");
    let dir = crate::workbench::canonical(&scratch);
    let picture = dir.join("a.png");
    std::fs::write(&picture, image_png()).unwrap();
    let (support, _) = crate::modules::load(&extensions::ModuleSelection::default());
    let mut wb = Workbench::new(Arc::new(support), Ports::local());
    wb.keep(scratch);
    wb.forget_projects();
    wb.resize(PhysicalSize::new(1200, 800), 1.0);
    wb.open_project(&dir).unwrap();
    wb.open_file(&picture).unwrap();
    let image = command_model::When::View("image");
    assert!(wb.key_places().contains(&image), "the image's keys while it has them");
    assert!(wb.show_side_panel("notes"));
    wb.move_focus(Focus::Side(ui_workbench::Dock::Left));
    assert!(!wb.key_places().contains(&image), "the panel's, never the image's");
    assert!(!wb.typing_in_field(), "its rows: no field");
    // A field having the keys, wherever: what's typed is text there.
    let page = dir.join("page.txt");
    std::fs::write(&page, "hello\n").unwrap();
    wb.open_file(&page).unwrap();
    wb.move_focus(Focus::Editor);
    assert!(!wb.typing_in_field(), "the code's own text isn't a field");
    let mut text = TextSystem::new();
    assert!(wb.open_find(&mut text, false));
    assert!(wb.typing_in_field(), "the find bar's field");
}

/// A 1×1 PNG.
fn image_png() -> Vec<u8> {
    vec![
        0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 0x0d, 0x49, 0x48, 0x44, 0x52, 0,
        0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0, 0x1f, 0x15, 0xc4, 0x89, 0, 0, 0, 0x0d, 0x49, 0x44,
        0x41, 0x54, 0x78, 0x9c, 0x63, 0xf8, 0xcf, 0xc0, 0xf0, 0x1f, 0, 0x05, 0, 0x01, 0xff, 0x89,
        0x99, 0x3d, 0x1d, 0, 0, 0, 0, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
    ]
}
