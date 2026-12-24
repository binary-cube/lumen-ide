//! The bar above a `.http` file's editor: Run All (every request, in
//! order), Stop, "Run with:" its environment (the files beside it listed; one added to the
//! public or the private file); each request's ▶ in the gutter (its latest run's state after
//! it ran: running, done, failed), the request at the cursor marked beside its lines.

use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use ui_components::ds::Pen;
use ui_components::ds::space;
use ui_components::ds::type_scale;

use crate::application::bar_file::{BarFile, BarMessage, Parsed};

use i18n::t;
use kernel::{Point, Rect};
use text_layout::Font;
use ui_components::ds::{self, ButtonKind, ButtonSpec, Ctx, Tone, button_size};
use ui_components::editor_toolbar::{
    EditorState, EditorToolbar, StatementMark, ToolbarAction, ToolbarPaint,
};
use ui_components::picker::PickerItem;
use ui_components::{Tip, ViewerAction, ViewerCursor, WithHost};
use ui_kit::draw_text;

use crate::runs::Runs;

/// The bar's height (logical pixels).
const HEIGHT: f32 = 34.0;
/// The bar (logical pixels): between its buttons, the divider after them (its place, half its
/// height, the room after it); the environment's chip (its height, its room besides the
/// value).
const BUTTON_GAP: f32 = 2.0;
const DIVIDER_X: f32 = 6.0;
const DIVIDER_HALF: f32 = 9.0;
const AFTER_DIVIDER: f32 = 14.0;
const CHIP_H: f32 = 26.0;
const CHIP_ROOM: f32 = 44.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tool {
    RunAll,
    Stop,
    Environment,
    Graph,
}

/// A text up to this size is read on the UI thread at each edit (microseconds); a bigger one
/// (a body of megabytes written inline) on a worker.
const PARSED_HERE: usize = 128 * 1024;

pub struct HttpBar {
    runs: Arc<Runs>,
    file: PathBuf,
    root: Option<PathBuf>,
    wake: Arc<dyn Fn() + Send + Sync>,
    editor: Option<EditorState>,
    /// The editor's text read (once per version: a cursor moved reads nothing again), the
    /// text and version it was read from (a big file's is read on a worker: the one before
    /// serves meanwhile).
    /// Its file's work (its model): the text read, the environments' names.
    work: reactive::Store<BarFile>,
    marks: Vec<StatementMark>,
    /// What [`Self::marks`] were made for: the runs' generation, the text's version.
    marks_for: (u64, u64),
    marks_generation: u64,
    current: Option<Range<usize>>,
    hits: Vec<(Rect, Tool)>,
    hover: Option<Tool>,
    action: Option<ToolbarAction>,
}

impl std::fmt::Debug for HttpBar {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HttpBar").field("file", &self.file).finish_non_exhaustive()
    }
}

impl HttpBar {
    pub fn new(
        runs: Arc<Runs>,
        (file, root): (&Path, Option<&Path>),
        wake: Arc<dyn Fn() + Send + Sync>,
    ) -> Self {
        runs.follow(&wake);
        let mut bar = Self {
            runs,
            file: file.to_path_buf(),
            root: root.map(Path::to_path_buf),
            wake,
            editor: None,
            work: reactive::Store::new(BarFile::new(
                file.to_path_buf(),
                root.map(Path::to_path_buf),
            )),
            marks: Vec::new(),
            marks_for: (u64::MAX, u64::MAX),
            marks_generation: 0,
            current: None,
            hits: Vec::new(),
            hover: None,
            action: None,
        };
        bar.read_names();
        bar
    }

    /// The environments' names read again, in the background (the app woken when they're
    /// here; taken at the poll).
    fn read_names(&mut self) {
        self.work.set_waker(&Some(Arc::clone(&self.wake)));
        self.work.send(BarMessage::ReadNames);
        self.work.drain();
    }

    /// The text read last: its requests, the text, its version.
    fn parsed(&self) -> &Parsed {
        self.work.model().parsed.get()
    }

    /// The request at the editor's cursor, from what was read (of its text, or of the one
    /// before while a big file's is read: never cut where the text doesn't have it).
    fn find_current(&mut self) {
        let Some(state) = &self.editor else { return };
        self.current = self.parsed().2.request_at(state.cursor).and_then(|r| {
            let start = r.line_range.start;
            let body = state.text.get(start..r.range.end.min(state.text.len()))?;
            Some(start..start + body.trim_end().len())
        });
    }

    fn text(&self) -> Option<Arc<str>> {
        self.editor.as_ref().map(|e| Arc::clone(&e.text))
    }

    /// The marks made again when the runs or the text changed.
    fn refresh_marks(&mut self) -> bool {
        if self.editor.is_none() {
            return false;
        }
        // Made from the text that was read (a big file's newer text: once it's read).
        let key = (self.runs.with_shown(|s| s.generation()), self.parsed().0);
        if key == self.marks_for {
            return false;
        }
        self.marks_for = key;
        let (file, (_, text, parsed)) = (&self.file, self.work.model().parsed.get());
        let marks = self.runs.with_shown(|s| {
            crate::application::runs_query::marks(s.runs.get(), file, (parsed, text))
        });
        if marks == self.marks {
            return false;
        }
        self.marks = marks;
        self.marks_generation += 1;
        true
    }

    /// A run started: the Services window shows it.
    fn started(&mut self) {
        self.action = Some(ToolbarAction::View(ViewerAction::WithHost(WithHost::once(|host| {
            if workbench_model::presence::command(workbench_model::TOGGLE_SERVICES) {
                host.show_side_panel(workbench_model::SERVICES_TOOL);
            }
        }))));
        self.refresh_marks();
    }

    fn run_at(&mut self, offset: usize) -> bool {
        let Some(text) = self.text() else { return false };
        let ran = crate::job::run_at(&self.runs, (&self.file, &text), offset);
        if ran {
            self.started();
        }
        ran
    }

    fn run_all(&mut self) -> bool {
        let Some(text) = self.text() else { return false };
        let ran = crate::job::run_all(&self.runs, &self.file, &text);
        if ran {
            self.started();
        }
        ran
    }

    fn environment_label(&self) -> String {
        let file = &self.file;
        self.runs.with_shown(|s| s.environment(file)).unwrap_or_else(|| t("http.no_environment"))
    }

    /// The environments' list (the shared dropdown list): none, each environment, then
    /// adding one and editing them; each row's command, the chosen one's place.
    fn environment_list(&self) -> (Vec<(String, PickerItem)>, Option<usize>) {
        let file = &self.file;
        let chosen = self.runs.with_shown(|s| s.environment(file));
        let row = |label: String, icon: Option<&'static str>| PickerItem {
            label,
            icon,
            ..PickerItem::default()
        };
        let mut rows = vec![("env:".to_owned(), row(t("http.no_environment"), None))];
        let names = self.work.model().names.get().clone();
        let mut at = chosen.is_none().then_some(0);
        for name in names {
            if chosen.as_deref() == Some(name.as_str()) {
                at = Some(rows.len());
            }
            rows.push((format!("env:{name}"), row(name, Some("globe"))));
        }
        rows.push(("env-add:public".to_owned(), row(t("http.add_public_env"), Some("plus"))));
        rows.push(("env-add:private".to_owned(), row(t("http.add_private_env"), Some("plus"))));
        rows.push(("env-edit".to_owned(), row(t("http.edit_environments"), Some("file-json"))));
        (rows, at)
    }

    /// The environment file opened in the editor (made with an example first if it isn't
    /// there).
    fn add_environment(&mut self, private: bool) {
        let name = if private { http_requests::env::PRIVATE } else { http_requests::env::PUBLIC };
        let wake = Arc::clone(&self.wake);
        let (file, root) = (self.file.clone(), self.root.clone());
        self.action =
            Some(ToolbarAction::View(ViewerAction::WithHost(WithHost::once(move |host| {
                host.spawn(Box::new(move || {
                    // Where it goes is looked for here, in the background (it reads the disk).
                    let folder = http_environments::folder_for(&file, root.as_deref());
                    let made = folder.join(name);
                    let opened = made.clone();
                    if !crate::files().exists(&made) {
                        let example = if private {
                            "{\n  \"dev\": {\n    \"token\": \"\"\n  }\n}\n"
                        } else {
                            "{\n  \"dev\": {\n    \"host\": \"localhost\"\n  }\n}\n"
                        };
                        let _ = crate::files().write(&made, example.as_bytes());
                    }
                    // The user's own file never committed.
                    let ignored = private
                        && root.as_deref().is_some_and(|root| crate::files().ignore_private(root));
                    wake();
                    Box::new(move |host: &mut dyn workbench_model::WorkbenchHost| {
                        host.open_file(&opened);
                        if ignored {
                            host.notify(workbench_model::Notification::info(t("http.ignored")));
                        }
                    })
                }));
            }))));
    }

    fn press(&mut self, tool: Tool, anchor: Rect) -> Option<ToolbarAction> {
        match tool {
            Tool::RunAll => {
                self.run_all();
            }
            Tool::Stop => {
                self.runs.stop(&self.file);
            }
            Tool::Environment => {
                self.read_names();
                let (rows, chosen) = self.environment_list();
                return Some(ToolbarAction::List { anchor, rows, chosen });
            }
            Tool::Graph => self.show_graph(),
        }
        self.action.take()
    }

    /// The file's requests as a graph, in a tab.
    fn show_graph(&mut self) {
        let Some(text) = self.text() else { return };
        let data = crate::views::chain_view::ChainData {
            runs: Arc::clone(&self.runs),
            file: self.file.clone(),
            text,
        };
        let name =
            self.file.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        self.action =
            Some(ToolbarAction::View(ViewerAction::WithHost(WithHost::once(move |host| {
                let title = i18n::tr!("http.chain_title", file = name.as_str());
                host.open_view(&title, crate::views::chain_view::EXTENSION, &data);
            }))));
    }

    fn enabled(&self, tool: Tool) -> bool {
        match tool {
            Tool::Stop => {
                let file = &self.file;
                self.runs
                    .with_shown(|s| crate::application::runs_query::running(s.runs.get(), file))
            }
            _ => true,
        }
    }
}

impl EditorToolbar for HttpBar {
    fn height(&self) -> f32 {
        HEIGHT
    }

    fn paint(&mut self, ctx: ToolbarPaint<'_>) {
        let ToolbarPaint { bounds: b, scale, text, scene, palette: p, icons } = ctx;
        let ds = Ctx::new(p, scale);
        let px = |v: f32| ds.px(v);
        let layer = scene.push_layer(Some(b));
        ds::Divider::across((b.min_x(), b.max_x()), b.max_y() - ds.line()).paint((layer, &ds));
        self.hits.clear();
        let mid = b.min_y() + b.size.height / 2.0;
        let size = button_size::MEDIUM;
        let mut x = b.min_x() + px(space::SM);
        for (tool, icon, tone) in
            [(Tool::RunAll, "play", Tone::Success), (Tool::Stop, "square", Tone::Danger)]
        {
            let r = ds::square_button(&ds, (x, mid), size);
            let spec = ButtonSpec::new(ButtonKind::Ghost)
                .icon(icon)
                .tone(tone)
                .enabled(self.enabled(tool))
                .hovered(self.hover == Some(tool));
            ds::button(&mut Pen { layer, text, icons, ds: &ds }, r, spec);
            self.hits.push((r, tool));
            x = r.max_x() + px(BUTTON_GAP);
        }
        ds::Divider::down(
            (x + px(DIVIDER_X)).round(),
            (mid - px(DIVIDER_HALF), mid + px(DIVIDER_HALF)),
        )
        .paint((layer, &ds));
        x += px(AFTER_DIVIDER);
        let font = ds.ui_font(type_scale::SECONDARY);
        let label = text.shape_line(&t("http.run_with"), &font);
        draw_text(
            layer,
            (
                &label,
                (x.round(), ds::optical_baseline(b.min_y(), b.size.height, &font)),
                p.text_muted,
            ),
        );
        x += label.width + px(space::SM);
        let value = self.environment_label();
        let value_w = text.shape_line(&value, &font.clone().with_weight(Font::NORMAL)).width;
        let field = Rect::new(
            (x, (mid - px(CHIP_H / 2.0)).round()),
            ((value_w + px(CHIP_ROOM)).ceil(), px(CHIP_H)),
        );
        let spec = ds::DropdownSpec {
            value: &value,
            open: false,
            hovered: self.hover == Some(Tool::Environment),
            enabled: true,
            note: None,
            placeholder: None,
        };
        ds::dropdown(&mut Pen { layer, text, icons, ds: &ds }, field, spec);
        self.hits.push((field, Tool::Environment));
        // The chain as a graph, at the bar's right end.
        let graph = ds::square_button(&ds, (b.max_x() - px(space::SM) - px(size), mid), size);
        let spec = ButtonSpec::new(ButtonKind::Ghost)
            .icon("graph")
            .hovered(self.hover == Some(Tool::Graph));
        ds::button(&mut Pen { layer, text, icons, ds: &ds }, graph, spec);
        self.hits.push((graph, Tool::Graph));
    }

    fn pointer_down(&mut self, p: Point) -> Option<ToolbarAction> {
        let (rect, tool) = self.hits.iter().find(|(r, _)| r.contains(p)).copied()?;
        if !self.enabled(tool) {
            return None;
        }
        self.press(tool, rect)
    }

    fn hover(&mut self, p: Option<Point>) -> bool {
        let tool = p.and_then(|p| self.hits.iter().find(|(r, _)| r.contains(p)).map(|(_, t)| *t));
        let changed = tool != self.hover;
        self.hover = tool;
        changed
    }

    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        let tool = self.hits.iter().find(|(r, _)| r.contains(p)).map(|(_, t)| *t)?;
        self.enabled(tool).then_some(ViewerCursor::Pointer)
    }

    fn tooltip_at(&self, p: Point) -> Option<Tip> {
        let (rect, tool) = self.hits.iter().find(|(r, _)| r.contains(p))?;
        let label = match tool {
            Tool::RunAll => t("http.run_all"),
            Tool::Stop => t("http.stop"),
            Tool::Environment => t("http.environment_tip"),
            Tool::Graph => t("http.show_graph"),
        };
        Some(Tip::new(*rect, label))
    }

    fn poll(&mut self) -> bool {
        // A big file's text read on its worker.
        let mut changed = false;
        let names = self.work.model().names.stamp();
        let version = self.parsed().0;
        self.work.drain();
        changed |= self.work.model().names.stamp() != names;
        if self.parsed().0 != version {
            let before = self.current.clone();
            self.find_current();
            changed |= self.current != before;
        }
        self.refresh_marks() | changed
    }

    fn icon(&self) -> Option<&'static str> {
        Some(crate::services::ICON)
    }

    fn command(&mut self, id: &str) -> bool {
        if let Some(name) = id.strip_prefix("env:") {
            let chosen = (!name.is_empty()).then(|| name.to_owned());
            self.runs.choose_environment(&self.file, chosen);
            return true;
        }
        match id {
            "env-add:public" => self.add_environment(false),
            "env-add:private" => self.add_environment(true),
            "env-edit" => {
                let data = crate::views::env_view::EnvData {
                    file: self.file.clone(),
                    root: self.root.clone(),
                };
                self.action = Some(ToolbarAction::View(ViewerAction::OpenView(
                    ui_components::OpenView::new(
                        t("http.edit_environments"),
                        crate::views::env_view::EXTENSION,
                        data,
                    ),
                )));
            }
            "run" => {
                let at = self.editor.as_ref().map_or(0, |e| e.cursor);
                return self.run_at(at);
            }
            "run-all" => return self.run_all(),
            "stop" => return self.runs.stop(&self.file),
            "graph" => self.show_graph(),
            _ => return false,
        }
        true
    }

    fn take_action(&mut self) -> Option<ToolbarAction> {
        // An OAuth sign-in's page, asked for by a run.
        if let Some(asked) = self.runs.take_asked() {
            return Some(ToolbarAction::View(asked));
        }
        self.action.take()
    }

    fn follows_editor(&self) -> bool {
        // The request at the cursor is marked beside its lines; the marks follow the text.
        true
    }

    fn sync_editor(&mut self, state: &EditorState) {
        if self.editor.as_ref().is_none_or(|e| e.version != state.version) {
            let (version, text) = (state.version, Arc::clone(&state.text));
            if text.len() <= PARSED_HERE {
                let parsed = Arc::new(http_requests::parse(&text));
                self.work.send(BarMessage::Parsed(None, (version, text, parsed)));
            } else {
                self.work.set_waker(&Some(Arc::clone(&self.wake)));
                self.work.send(BarMessage::Parse(version, text));
            }
            self.work.drain();
        }
        self.editor = Some(state.clone());
        self.find_current();
        self.refresh_marks();
    }

    fn marks(&self) -> (&[StatementMark], u64) {
        (&self.marks, self.marks_generation)
    }

    fn mark_clicked(&mut self, at: usize) -> bool {
        self.run_at(at)
    }

    fn current(&self) -> Option<Range<usize>> {
        self.current.clone()
    }
}

#[cfg(test)]
#[path = "../../tests/unit/views/bar.rs"]
mod tests;
