//! The status bar, and its items' windows (the file's details).

mod popover;
mod resources;
use super::files::locking::LockState;
use super::overlays::stack::{OverlayKind, OverlaySlot};
use super::*;
use render_api::Scene;
use std::collections::VecDeque;
use ui_workbench::Painter;
use ui_workbench::charts::spark::{Plot, Reduce, Samples, Series};
use ui_workbench::status_popover::{PopoverHit, PopoverRow};

/// The item standing for the file's details (its window lists them).
pub(super) const FILE_DETAILS: &str = "status.file_details";
/// The item standing for what the app costs (its window graphs it).
pub(super) const RESOURCES: &str = "status.resources";
/// The items with a window of their own.
const POPOVER_ITEMS: [&str; 2] = [FILE_DETAILS, RESOURCES];
/// The padlock of a file that can't be written (of the muted color).
const PADLOCK_INK: f32 = 0.35;

/// The prefix of the `…` list's rows for the items with a window (they aren't commands:
/// chosen, the window opens over the `…`).
pub const STATUS_MENU: &str = "status-menu:";

/// A status bar item's window, floating: only the mouse on it reaches it.
pub(super) struct StatusPopoverSlot;

impl OverlaySlot for StatusPopoverSlot {
    fn kind(&self, _wb: &Workbench) -> OverlayKind {
        OverlayKind::Popover
    }

    fn is_open(&self, wb: &Workbench) -> bool {
        wb.status_area.popover.is_open()
    }

    fn covers_home(&self, _wb: &Workbench) -> bool {
        false
    }

    fn floats(&self, _wb: &Workbench) -> bool {
        true
    }

    fn holds(&self, wb: &Workbench, p: Point) -> bool {
        wb.status_area.popover.contains(p)
    }

    fn area(&self, wb: &Workbench) -> Option<Rect> {
        wb.status_area.popover.bounds()
    }

    /// A row with a command runs it (an unpinned window closes); the pin pins or unpins.
    fn click(&self, wb: &mut Workbench, _: &mut TextSystem, (p, _): (Point, u32)) -> MouseResult {
        match wb.status_area.popover.hit(p) {
            Some(PopoverHit::Run(command)) => {
                wb.status_area.popover.close();
                MouseResult::Command(command)
            }
            // The resources pinned: they go to the editor's corner, as pills.
            Some(PopoverHit::Pin) => {
                wb.status_area.popover.close();
                wb.pin_resources(true);
                MouseResult::Redraw
            }
            Some(PopoverHit::Inside) | None => MouseResult::None,
        }
    }

    /// The mouse anywhere: away from it, its item and the way between, an unpinned one
    /// closes.
    fn hover(&self, wb: &mut Workbench, p: Point) -> (bool, CursorIcon) {
        if !wb.status_area.popover.keeps(p) {
            wb.status_area.popover.close();
            return (true, CursorIcon::Default);
        }
        let changed = wb.status_area.popover.hover(p);
        let icon = if wb.status_area.popover.over_button() {
            CursorIcon::Pointer
        } else {
            CursorIcon::Default
        };
        (changed, icon)
    }

    fn scroll(&self, _wb: &mut Workbench, _dx: f32, _dy: f32) -> Option<bool> {
        Some(false)
    }

    /// Its pin's: what a click does.
    fn tooltip_at(&self, wb: &Workbench, p: Point) -> Option<ui_workbench::Tip> {
        // A graph's value under the mouse (the tip follows it along the graph).
        if let Some((graph, said)) = wb.status_area.popover.reading_tip(p) {
            return Some(ui_workbench::Tip::new(
                Rect::new((p.x - 1.0, graph.min_y()), (2.0, graph.size.height)),
                said,
            ));
        }
        let at = wb.status_area.popover.pin_at(p)?;
        Some(ui_workbench::Tip::new(at, tr!("status.pin")))
    }

    fn paint(&self, wb: &mut Workbench, text: &mut TextSystem, scene: &mut Scene) {
        wb.paint_status_popover(text, scene);
    }
}

/// The resources pinned: pills in the editor's corner, under everything; their pin unpins
/// them.
pub(super) struct ResourcePillsSlot;

impl OverlaySlot for ResourcePillsSlot {
    fn kind(&self, _wb: &Workbench) -> OverlayKind {
        OverlayKind::Popover
    }

    fn is_open(&self, wb: &Workbench) -> bool {
        wb.resources.pills.is_open()
    }

    fn covers_home(&self, _wb: &Workbench) -> bool {
        false
    }

    fn floats(&self, _wb: &Workbench) -> bool {
        true
    }

    fn holds(&self, wb: &Workbench, p: Point) -> bool {
        wb.resources.pills.contains(p)
    }

    fn area(&self, wb: &Workbench) -> Option<Rect> {
        wb.resources.pills.bounds()
    }

    fn click(&self, wb: &mut Workbench, _: &mut TextSystem, (p, _): (Point, u32)) -> MouseResult {
        match wb.resources.pills.hit(p) {
            Some(PopoverHit::Pin) => {
                wb.resources.pills.close();
                wb.pin_resources(false);
                MouseResult::Redraw
            }
            _ => MouseResult::None,
        }
    }

    /// Pinned, they stay wherever the mouse goes.
    fn hover(&self, wb: &mut Workbench, p: Point) -> (bool, CursorIcon) {
        let changed = wb.resources.pills.hover(p);
        let icon = if wb.resources.pills.over_button() {
            CursorIcon::Pointer
        } else {
            CursorIcon::Default
        };
        (changed, icon)
    }

    fn scroll(&self, _wb: &mut Workbench, _dx: f32, _dy: f32) -> Option<bool> {
        Some(false)
    }

    fn tooltip_at(&self, wb: &Workbench, p: Point) -> Option<ui_workbench::Tip> {
        let at = wb.resources.pills.pin_at(p)?;
        Some(ui_workbench::Tip::new(at, tr!("status.unpin")))
    }

    fn paint(&self, wb: &mut Workbench, text: &mut TextSystem, scene: &mut Scene) {
        wb.paint_resource_pills(text, scene);
    }
}

impl Workbench {
    /// What the modules' signs say now.
    fn indicators(&self) -> Vec<workbench_model::Indicator> {
        self.support.status_indicators.iter().filter_map(|i| i.indicator()).collect()
    }

    /// The sign the modules show outside the windows now (the first there is).
    pub fn system_sign(&self) -> Option<workbench_model::SystemSign> {
        self.support.system_indicators.iter().find_map(|i| i.sign())
    }

    /// A sign changed since the bar was drawn (told from a module's thread: the app woke).
    /// `true`: drawn again.
    pub(super) fn poll_indicators(&self) -> bool {
        self.indicators() != self.status_area.indicators
    }

    pub(super) fn paint_status(&mut self, text: &mut TextSystem, scene: &mut Scene) {
        let mut left: Vec<StatusItem> = Vec::new();
        let mut right: Vec<StatusItem> = Vec::new();
        if let Some(tab) = self.tabs.get(self.active) {
            let file = tab.doc.path().filter(|p| !is_virtual(p)).map(|path| {
                let name = path.file_name().map(|n| n.to_string_lossy()).unwrap_or_default();
                let (support, icons, palette) = (&self.support, &self.look.icons, &self.palette);
                self.look.file_icons.get(support, (icons, palette, self.theming.generation), &name)
            });
            self.push_tab_items(tab, file, (&mut left, &mut right));
        }
        self.push_work_items(&mut right);
        self.push_zoom_items(&mut right);
        self.push_resource_items(&mut right);
        // The padlock last, in the corner, quick to reach, always there (nothing moves when a
        // file opens).
        right.push(self.padlock_item().essential());
        self.status_area.bar.set_still(!self.window_focused());
        self.status_area.bar.paint(
            &left,
            &right,
            Painter { text, scene, palette: &self.palette, icons: &self.look.icons },
        );
        self.follow_pinned_resources();
    }

    /// The right side's work going on (a paste…: a click stops it), the indexing, and before
    /// them the modules' signs (the computer kept awake), kept to tell when they change.
    fn push_work_items(&mut self, right: &mut Vec<StatusItem>) {
        for (_, progress) in self.status_area.progress.iter().rev() {
            let item = StatusItem::named(&self.look.icons, progress.icon, progress.label.clone())
                .essential();
            let item = match progress.stop {
                Some(stop) => item.clickable(stop.0),
                None => item,
            };
            right.insert(0, item);
        }
        if self.indexing() {
            right.insert(0, StatusItem::named(&self.look.icons, "search", tr!("status.indexing")));
        }
        // The modules' signs (the computer kept awake): before the work going on.
        let indicators = self.indicators();
        for indicator in indicators.iter().rev() {
            let item = StatusItem::named(&self.look.icons, indicator.icon, indicator.label.clone())
                .with_tooltip(indicator.tooltip.clone());
            let item = match indicator.command {
                Some(command) => item.clickable(command.0),
                None => item,
            };
            right.insert(0, item);
        }
        self.status_area.indicators = indicators;
    }

    /// Zoom: − 100% + (a click on the percentage: back to 100%); the first to go when the bar
    /// is narrow, the three together. None without a tab.
    fn push_zoom_items(&self, right: &mut Vec<StatusItem>) {
        if self.tabs.is_empty() {
            return;
        }
        use crate::commands::{ZOOM_IN, ZOOM_OUT, ZOOM_RESET, label};
        let pct = format!("{}%", (self.zoom_level() * 100.0).round());
        right.push(
            StatusItem::text("−".to_owned())
                .clickable(ZOOM_OUT.0)
                .grouped()
                .spare()
                .menu_label(label(ZOOM_OUT)),
        );
        right.push(
            StatusItem::text(pct.clone())
                .reserved("000%")
                .clickable(ZOOM_RESET.0)
                .spare()
                .joined()
                .menu_label(format!("{} · {pct}", label(ZOOM_RESET))),
        );
        right.push(
            StatusItem::text("+".to_owned())
                .clickable(ZOOM_IN.0)
                .spare()
                .joined()
                .menu_label(label(ZOOM_IN)),
        );
    }

    /// The padlock: open while writable, closed while locked, a click toggles it; faint and
    /// doing nothing when no tab can be locked.
    fn padlock_item(&self) -> StatusItem {
        let toggle = crate::commands::TOGGLE_READ_ONLY;
        match self.active_lock() {
            Some(lock) => {
                let (name, color) = match lock {
                    LockState::Writable => ("lock-open", self.palette.text_muted),
                    LockState::Locked => ("lock", self.palette.text),
                    LockState::ReadOnlyOnDisk => ("lock", self.palette.warning),
                };
                StatusItem::named(&self.look.icons, name, String::new())
                    .colored(color)
                    .clickable(toggle.0)
            }
            None => StatusItem::named(&self.look.icons, "lock-open", String::new())
                .colored(self.palette.text_muted.with_alpha(PADLOCK_INK))
                .with_tooltip(crate::commands::label(toggle)),
        }
    }

    /// The resources pinned: their pills in the editor's corner, whether the bar has room for
    /// their item or not.
    fn follow_pinned_resources(&mut self) {
        let pills = self.resources_pinned() && self.resources.sample.is_some();
        if pills && !self.resources.pills.is_open() {
            self.resources.pills.open(RESOURCES, Rect::default());
            self.resources.pills.set_pinned(true);
        } else if !pills && self.resources.pills.is_open() {
            self.resources.pills.close();
        }
    }

    /// The active tab's items: its file (left), its marks, its viewer's state, the
    /// occurrences, the cursor's position, the language level and the file's details.
    /// `file_icon`: its file's icon and color (`None`: not a file).
    fn push_tab_items(
        &self,
        tab: &Tab,
        file_icon: Option<(IconId, Rgba)>,
        (left, right): (&mut Vec<StatusItem>, &mut Vec<StatusItem>),
    ) {
        let doc = &tab.doc;
        // The canvas isn't a file: it shows its own state (on the right).
        if let Some(path) = doc.path().filter(|p| !is_virtual(p))
            && let Some((id, color)) = file_icon
        {
            let shown = self
                .project
                .as_ref()
                .and_then(|p| path.strip_prefix(p.root_path()).ok())
                .unwrap_or(path);
            left.push(
                StatusItem::with_icon(Some(id), home_relative(shown)).colored(color).as_path(),
            );
        }
        let (line, position) = self.cursor_position_shown(doc);
        self.push_mark_items(tab, line, (left, right));
        if let Some(status) = tab.viewer.as_ref().and_then(|v| v.viewer.status()) {
            right.push(StatusItem::text(status));
        }
        let image =
            tab.viewer.as_ref().is_some_and(|v| v.kind == ui_workbench::ViewerKind::Replace);
        if !tab.occurrences.is_empty() {
            let count = tab.occurrences.len();
            right.push(StatusItem::text(tr!("status.occurrences", count = count)).spare());
        }
        if !image {
            right.push(StatusItem::text(position).reserved("0000:000").essential());
        }
        if let Some((language, level)) = self.level_at_cursor().filter(|_| !image) {
            let name = self.support.languages.get(&language).map_or("", |l| l.name);
            let key =
                if self.has_file_level(&language) { "status.level_file" } else { "status.level" };
            right.push(
                StatusItem::text(tr!(key, name = name, level = level.as_str()))
                    .clickable("project.language_level")
                    .spare(),
            );
        }
        // Word wrap: for a file's text, and for a view whose text follows it (a comparison,
        // a diff, a response).
        let wraps = tab.viewer.as_ref().is_some_and(|v| v.viewer.follows_text_options());
        if !image || wraps {
            right.push(self.word_wrap_item(crate::text_options::current().word_wrap));
        }
        if !image {
            // The file's details in one item (its language's icon, in its color): its window
            // tells them all (and switches the engine, where there's a choice).
            let indent = match doc.indent() {
                Indent::Spaces(n) => tr!("status.spaces_short", count = n),
                Indent::Tabs => tr!("status.tab_short"),
            };
            let details = format!(
                "{} · {} · {} · {indent}",
                self.language_label(tab),
                doc.encoding().label(),
                doc.line_ending().label()
            );
            let item = match file_icon {
                Some((id, color)) => StatusItem::with_icon(Some(id), details).colored(color),
                None => StatusItem::named(&self.look.icons, "braces", details),
            };
            right.push(
                StatusItem { menu_icon: Some("braces"), ..item }
                    .clickable(FILE_DETAILS)
                    .grouped()
                    .menu_label(tr!("status.file_details")),
            );
        }
    }

    /// Word wrap's item (`on`: it's on): its label always, on as a switch (a soft accent
    /// pill, label and icon in the accent), muted while off, its tooltip saying which; a
    /// click runs the View menu's command.
    pub(super) fn word_wrap_item(&self, on: bool) -> StatusItem {
        let tip = if on { tr!("status.wrap_on_detail") } else { tr!("status.wrap_off_detail") };
        // The switch colors it (the accent on, muted off).
        StatusItem::named(&self.look.icons, "text-wrap", tr!("status.wrap"))
            .switched(on)
            .clickable(crate::commands::WORD_WRAP.0)
            .with_tooltip(tip)
            .menu_label(tr!("command.view_word_wrap"))
            .spare()
    }

    /// The file's details as its window's rows: the language, what answers it (a row that
    /// switches it, where there's a choice), the encoding, the line endings, the indentation.
    pub(super) fn file_detail_rows(&self) -> Vec<PopoverRow> {
        let Some(tab) = self.tabs.get(self.active) else { return Vec::new() };
        let doc = &tab.doc;
        use crate::commands::{
            CHOOSE_ENCODING, CHOOSE_INDENT, CHOOSE_LANGUAGE, CHOOSE_LINE_ENDING,
        };
        // Each row chooses its value (a viewer's tab without text: only shown).
        let text = tab.holds_text();
        let value =
            |label: &str, value: String, command: command_model::CommandId| PopoverRow::Value {
                label: tr!(label),
                value,
                action: text.then_some(command.0),
                icon: None,
            };
        let mut rows = vec![value("status.language", self.language_label(tab), CHOOSE_LANGUAGE)];
        if let Some(engine) = self.engine_label(tab) {
            let choose = workbench_model::CHOOSE_ENGINE;
            rows.push(PopoverRow::Value {
                label: tr!("status.engine"),
                value: engine,
                action: workbench_model::presence::command(choose).then_some(choose.0),
                icon: None,
            });
        }
        rows.push(value("status.encoding", doc.encoding().label().to_owned(), CHOOSE_ENCODING));
        rows.push(value(
            "status.line_endings",
            doc.line_ending().label().to_owned(),
            CHOOSE_LINE_ENDING,
        ));
        let indent = match doc.indent() {
            Indent::Spaces(n) => tr!("status.spaces", count = n),
            Indent::Tabs => tr!("status.tab"),
        };
        rows.push(value("status.indentation", indent, CHOOSE_INDENT));
        rows
    }

    /// Errors and warnings: their counts (right) and the message of the one on the cursor
    /// line (`line`, left).
    fn push_mark_items(
        &self,
        tab: &Tab,
        line: usize,
        (left, right): (&mut Vec<StatusItem>, &mut Vec<StatusItem>),
    ) {
        let errors = tab.diagnostics.marks.iter().filter(|m| !m.warning).count();
        if errors > 0 {
            let label = tr!("status.errors", count = errors);
            right.push(
                StatusItem::named(&self.look.icons, "x", label)
                    .colored(self.palette.danger)
                    .essential(),
            );
        }
        let warnings = tab.diagnostics.marks.iter().filter(|m| m.warning && !m.weak).count();
        if warnings > 0 {
            let label = tr!("status.warnings", count = warnings);
            right.push(
                StatusItem::named(&self.look.icons, "alert", label)
                    .colored(self.palette.warning)
                    .essential(),
            );
        }
        if tab.diagnostics.marks.is_empty() {
            return;
        }
        // The message of the first mark on the cursor line (errors before warnings): the
        // marks are sorted by their start, those past the text's end count on its last line.
        let buffer = tab.doc.buffer();
        let from = buffer.line_start(line);
        let to =
            if line + 1 < buffer.line_count() { buffer.line_start(line + 1) } else { usize::MAX };
        let first = tab.diagnostics.marks.partition_point(|m| m.range.start < from);
        let end = tab.diagnostics.marks.partition_point(|m| m.range.start < to);
        let here = tab.diagnostics.marks[first..end.max(first)]
            .iter()
            .min_by_key(|m| (m.warning, m.weak))
            .map(|m| (&m.message, &m.code));
        if let Some((message, code)) = here {
            // On one line: the status bar shapes a single line (a code may span several).
            let one_line = kernel::text::one_line;
            let text = match code {
                Some(code) => format!("{}: {}", one_line(message), one_line(code)),
                None => one_line(message).into_owned(),
            };
            left.push(StatusItem::text(text));
        }
    }
}

/// The values a meter's bar stands for: how many the trail keeps (a minute, one a second).
pub(super) const TRAIL: usize = 60;

/// What the app cost over the last minute (one sample a second): the CPU (percent of a
/// core), the memory and the GPU's (bytes).
/// Kept by time, not by how often the app wakes (a terminal's output, indexing): a value told
/// again within its second replaces that second's, a value held for seconds (the monitor
/// tells only changes) fills them.
#[derive(Debug, Default)]
pub(super) struct ResourceTrail {
    cpu: VecDeque<f32>,
    ram: VecDeque<f32>,
    gpu: VecDeque<f32>,
    /// When the last second began.
    second: Option<std::time::Instant>,
}

impl ResourceTrail {
    pub(super) fn push(
        &mut self,
        at: std::time::Instant,
        (cpu, ram, gpu): (f32, f32, Option<f32>),
    ) {
        let seconds = self.second.map_or(1, |s| at.saturating_duration_since(s).as_secs());
        let seconds = usize::try_from(seconds).unwrap_or(TRAIL).min(TRAIL);
        if seconds > 0 {
            let began =
                self.second.map_or(at, |s| s + std::time::Duration::from_secs(seconds as u64));
            self.second = Some(began);
        }
        let add = |ring: &mut VecDeque<f32>, v: f32| {
            if seconds == 0 {
                ring.pop_back();
            }
            // The seconds between held the value before (the newest of them: this one).
            let held = ring.back().copied().unwrap_or(v);
            for i in 0..seconds.max(1) {
                if ring.len() == TRAIL {
                    ring.pop_front();
                }
                ring.push_back(if i + 1 == seconds.max(1) { v } else { held });
            }
        };
        add(&mut self.cpu, cpu);
        add(&mut self.ram, ram);
        if let Some(gpu) = gpu {
            add(&mut self.gpu, gpu);
        }
    }
}

/// A level's bar (0–1): `value` against the minute's peak (with room above it), so a change
/// shows.
fn level(value: f32, trail: &VecDeque<f32>) -> f32 {
    let peak = trail.iter().copied().fold(value, f32::max);
    if peak <= 0.0 { 0.0 } else { (value / (peak * 1.25)).clamp(0.0, 1.0) }
}

/// The CPU, the memory and the GPU's as the bar writes them.
fn resource_texts(
    sample: &Sample,
    gpu: Option<&render_api::GpuMemory>,
) -> (String, String, String) {
    let cpu = format!("{:.1}%", sample.cpu).replace('.', ",");
    (
        cpu,
        memory_text(sample.ram_bytes),
        gpu.map_or_else(|| "—".to_owned(), |g| memory_text(g.total())),
    )
}

/// A share of the CPU as the resources say it (`3,4%`).
fn percent_text(v: f32) -> String {
    format!("{v:.1}%").replace('.', ",")
}

/// Bytes as the resources say them (see [`memory_text`]).
fn bytes_text(v: f32) -> String {
    memory_text(v.max(0.0) as u64)
}

/// An amount of memory as the resources say it: whole MB under a GB (`250 MB`), GB with
/// one decimal from there on (`1,2 GB`), the comma as the CPU's.
pub(super) fn memory_text(bytes: u64) -> String {
    const MB: f64 = 1024.0 * 1024.0;
    let mb = (bytes as f64 / MB).round();
    if mb < 1024.0 {
        format!("{mb} MB")
    } else {
        format!("{:.1} GB", bytes as f64 / (MB * 1024.0)).replace('.', ",")
    }
}

impl Workbench {
    /// [`cursor_position`], kept while the document, its cursors and its tab width stay the
    /// same (the status bar is drawn on every frame; counting a large selection isn't free).
    fn cursor_position_shown(&self, doc: &Document) -> (usize, String) {
        let selections = doc.selections();
        let primary = selections.primary();
        let key = (
            doc.id(),
            doc.version(),
            primary.head,
            primary.anchor,
            selections.len(),
            doc.tab_width(),
        );
        self.status_area.cursor.borrow_mut().get_or_update(key, || cursor_position(doc)).clone()
    }
}

/// The cursor's line and its position as shown ("12:5"), with the number of cursors or
/// of selected characters.
fn cursor_position(doc: &Document) -> (usize, String) {
    let head = doc.selections().primary().head;
    let buffer = doc.buffer();
    let line = buffer.line_of(head);
    // Far into a long line (a minified file's): counted without copying it (`visual_column`).
    let column = document::visual_column(buffer, head, doc.tab_width()) + 1;
    let mut position = format!("{}:{}", line + 1, column);
    let selected: usize = doc.selections().iter().map(|s| s.range().len()).sum();
    if doc.selections().len() > 1 {
        let cursors = tr!("status.cursors", count = doc.selections().len());
        position.push_str(&format!("  ({cursors})"));
    } else if selected > 0 {
        let chars = buffer.char_count(doc.selections().primary().range());
        position.push_str(&format!("  ({})", tr!("status.selected", count = chars)));
    }
    (line, position)
}

#[cfg(test)]
#[path = "../../tests/unit/workbench/status.rs"]
mod tests;
