//! The tool windows at the bottom, registered by modules like any other
//! (the terminal, Git, Remote): they share the area under the editor, one shown at a time —
//! a click on its icon in the tool strip shows / hides it, another one switches.
//!
//! A window holds its module's views (`WorkbenchHost::show_in_panel`) as small tabs: pinned
//! ones first (no ×), renamed with a double click or the tab's menu, reordered by dragging;
//! a view may be fixed (`Viewer::closable`: Git's Log and Changes): no close ever takes it.
//! Like the editor, a window splits into groups (its tab's menu: Split Right / Down…), each
//! with its own tabs and its active view shown, laid out by a split tree with the same
//! separators ([`super::super::splits`]); the current group has the keyboard and gets the new
//! views. Modules know nothing of it: they only give their views. A hidden window isn't
//! painted; after [`RELEASE_AFTER`] hidden its views let their data go (`Viewer::purge`) and
//! read it again when shown; a view that ended on its own (a shell's `exit`) closes, shown
//! or not. The terminal's shells keep running when hidden.

mod layout;
mod views;
use super::super::splits::SplitHandles;
use super::super::*;
use ui_workbench::ds::{self, radius};
use workbench_model::split_tree::SplitTree;

mod keyboard;
mod paint;
mod pointer;
mod saved;
mod tab_drag;

/// What the pieces of a group's header share: the drawing context, the group's area, the
/// header's height and middle, what's under the mouse.
struct ToolHeader<'a> {
    ctx: ds::Ctx<'a>,
    bounds: Rect,
    height: f32,
    mid: f32,
    hover: Option<ToolHit>,
}

/// How long a hidden window keeps its views' data.
const RELEASE_AFTER: std::time::Duration = std::time::Duration::from_secs(5 * 60);

/// A view's identity in its window (a UUID v4: it never repeats, whatever the view is
/// called).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(in crate::workbench) struct ViewId(uuid::Uuid);

impl ViewId {
    fn next() -> Self {
        Self(uuid::Uuid::new_v4())
    }
}

/// A view in a tool window, as its module opened it.
pub(in crate::workbench) struct PanelView {
    pub(in crate::workbench) id: ViewId,
    /// The name its module opened it by (it finds it again by this, even renamed).
    pub(in crate::workbench) key: String,
    /// Its tab's title (the key, or the user's name for it).
    pub(in crate::workbench) title: String,
    /// Its viewer's virtual extension (to make it again from a saved session).
    pub(in crate::workbench) extension: String,
    /// Kept first, without ×.
    pub(in crate::workbench) pinned: bool,
    /// Its viewer's id (where its actions' keys work).
    pub(in crate::workbench) provider: &'static str,
    pub(in crate::workbench) viewer: Box<dyn ui_workbench::Viewer>,
    /// The text options' generation its viewer was last told (0: never).
    pub(in crate::workbench) text_told: u64,
    /// Whether its viewer was last told it's shown ([`ui_workbench::Viewer::set_shown`]).
    pub(in crate::workbench) shown: bool,
    /// Whether its viewer was last told its tab is the active one of the window at the
    /// bottom ([`ui_workbench::Viewer::set_active`]).
    pub(in crate::workbench) active: bool,
}

impl PanelView {
    /// Its viewer's id and what it holds (the Task Manager).
    pub(in crate::workbench) fn memory(&self) -> (&'static str, ui_workbench::ViewMemory) {
        (self.provider, self.viewer.memory())
    }

    /// Its viewer.
    pub(in crate::workbench) fn viewer_mut(&mut self) -> &mut Box<dyn ui_workbench::Viewer> {
        &mut self.viewer
    }

    /// Its tab can be closed (a fixed one can't: [`ui_workbench::Viewer::closable`]).
    pub(in crate::workbench) fn closable(&self) -> bool {
        self.viewer.closable()
    }

    /// One of its fields takes the keys.
    fn wants_text(&self) -> bool {
        self.viewer.wants_text()
    }
}

/// A group of a tool window (one unless split): its tabs and the one shown.
#[derive(Default)]
pub(in crate::workbench) struct ToolGroup {
    pub(in crate::workbench) views: Vec<PanelView>,
    pub(in crate::workbench) active: usize,
    /// Its area in the window's card: its header on top, its view below.
    pub(in crate::workbench) bounds: Rect,
}

impl ToolGroup {
    pub(in crate::workbench) fn active_view(&self) -> Option<&PanelView> {
        self.views.get(self.active)
    }

    fn active_view_mut(&mut self) -> Option<&mut PanelView> {
        self.views.get_mut(self.active)
    }

    /// Removes view `i`; the active one stays itself (or its neighbour, if it was `i`).
    fn remove(&mut self, i: usize) -> Option<PanelView> {
        if i >= self.views.len() {
            return None;
        }
        let view = self.views.remove(i);
        if self.active > i {
            self.active -= 1;
        }
        self.active = self.active.min(self.views.len().saturating_sub(1));
        Some(view)
    }
}

/// A module's tool window at the bottom: its groups (split like the editor's), the current
/// one (the keyboard's, where new views go) and how they're laid out.
pub(in crate::workbench) struct ToolWindow {
    pub(in crate::workbench) id: String,
    pub(in crate::workbench) groups: Vec<ToolGroup>,
    pub(in crate::workbench) current: usize,
    pub(in crate::workbench) tree: SplitTree,
    pub(in crate::workbench) split: SplitHandles,
    /// Since when it's hidden (its views' data is let go after a while); `None`: shown.
    hidden_since: Option<std::time::Instant>,
    purged: bool,
}

impl std::fmt::Debug for ToolWindow {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ToolWindow")
            .field("id", &self.id)
            .field("groups", &self.groups.iter().map(|g| g.views.len()).collect::<Vec<_>>())
            .finish()
    }
}

impl Purge for ToolWindow {
    /// Its views let go of what they can rebuild.
    fn purge(&mut self) {
        for view in self.groups.iter_mut().flat_map(|g| &mut g.views) {
            view.viewer.purge();
        }
    }
}

impl ToolWindow {
    fn new(id: &str) -> Self {
        Self {
            id: id.to_owned(),
            groups: vec![ToolGroup::default()],
            current: 0,
            tree: SplitTree::default(),
            split: SplitHandles::default(),
            hidden_since: None,
            purged: false,
        }
    }

    /// The current group.
    pub(in crate::workbench) fn group(&self) -> &ToolGroup {
        &self.groups[self.current]
    }

    pub(in crate::workbench) fn group_mut(&mut self) -> &mut ToolGroup {
        &mut self.groups[self.current]
    }

    /// Every view, group after group.
    pub(in crate::workbench) fn views(&self) -> impl Iterator<Item = &PanelView> {
        self.groups.iter().flat_map(|g| &g.views)
    }

    pub(in crate::workbench) fn is_empty(&self) -> bool {
        self.groups.iter().all(|g| g.views.is_empty())
    }

    /// The group and place of the view `pick` chooses.
    fn find(&self, pick: impl Fn(&PanelView) -> bool) -> Option<(usize, usize)> {
        self.groups
            .iter()
            .enumerate()
            .find_map(|(g, group)| Some((g, group.views.iter().position(&pick)?)))
    }

    /// The groups left empty go (one is always kept): their space to a neighbour, the
    /// current one staying itself or becoming the one next to it. `true` if one went.
    pub(in crate::workbench) fn prune(&mut self) -> bool {
        let mut pruned = false;
        for g in (0..self.groups.len()).rev() {
            if self.groups.len() > 1 && self.groups[g].views.is_empty() {
                self.groups.remove(g);
                self.tree.remove(g);
                if self.current > g || self.current >= self.groups.len() {
                    self.current = self.current.saturating_sub(1);
                }
                pruned = true;
            }
        }
        pruned
    }

    /// The current group split (`dir`): a new, empty group after it becomes current.
    pub(in crate::workbench) fn split_current(&mut self, dir: Split) -> usize {
        let at = self.current + 1;
        self.tree.split(self.current, dir);
        self.groups.insert(at, ToolGroup::default());
        self.current = at;
        at
    }
}

/// What the tool window's header has under the mouse: a group's tab (group, index), its
/// ×, its "+", or the window's hide.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::workbench) enum ToolHit {
    View(usize, usize),
    CloseView(usize, usize),
    /// "+" after a group's tabs: another view there (the window's `new` command).
    New(usize),
    /// Half the height, all of it (pressed again: back to its own size), hidden.
    Half,
    Full,
    /// The window's options ("⋮": its module's rows, then the app's).
    More,
    Hide,
}

/// How tall the bottom area is: its own size (the project's, dragged), half the room, or all
/// of it (the editor and the side panels out of the way). The size it keeps isn't touched, so
/// leaving half or all of it goes back to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(in crate::workbench) enum BottomSize {
    #[default]
    Kept,
    Half,
    Full,
}

/// Where a press on a tab of the shown window is: pressed (a click so far), dragged (its
/// tab follows the pointer, the others make room), or given up with Esc (until release).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::workbench) enum TabDragState {
    Pressed,
    Moving,
    Cancelled,
}

/// A press on one of the shown window's tabs, which can become a drag reordering them.
/// The tabs' widths are taken from the strip as painted when pressed (titles don't change
/// meanwhile); the views move as the tab crosses its neighbours, so the active one stays
/// itself and Esc puts it back where it was.
#[derive(Debug, Clone)]
pub(in crate::workbench) struct ToolTabDrag {
    view: ViewId,
    /// Its group, and where it was in it when pressed (Esc puts it back there).
    group: usize,
    origin: usize,
    press: Point,
    /// The pointer's distance from the tab's left edge.
    grab: f32,
    /// The tab's left edge now, as the pointer puts it (not kept within the strip).
    left: f32,
    /// The first tab's left edge and the space between tabs.
    start: f32,
    gap: f32,
    /// The tabs' widths, in the views' order (moved along with them).
    widths: Vec<f32>,
    pub(in crate::workbench) state: TabDragState,
    /// The pointer, and whether it's over the tab's own strip (the tab follows it there);
    /// elsewhere, where a drop would put it (none: back where it was).
    at: Point,
    in_strip: bool,
    target: Option<ToolDrop>,
}

/// A side of a group's view a tab can be dropped on: a new group there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::workbench) enum DropSide {
    Left,
    Right,
    Top,
    Bottom,
}

impl DropSide {
    /// The split it makes, and whether the new group comes before the one dropped on.
    fn split(self) -> (Split, bool) {
        match self {
            Self::Left => (Split::Right, true),
            Self::Right => (Split::Right, false),
            Self::Top => (Split::Down, true),
            Self::Bottom => (Split::Down, false),
        }
    }
}

/// Where a tab dragged out of its strip would go: another group's tabs (at `index`, the
/// insertion line `marker`), into another group (the middle of its view), or a new group on
/// a side of a group's view (`zone`: the part it would take).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::workbench) enum ToolDrop {
    Strip { group: usize, index: usize, marker: Rect },
    Into { group: usize, zone: Rect },
    Edge { group: usize, side: DropSide, zone: Rect },
}

/// How close to a side of a view (a share of its size) a drop makes a group there.
const EDGE_SHARE: f32 = 0.25;

/// The side of `view` the point `p` is near (within [`EDGE_SHARE`]), and the half it would
/// take; `None`: its middle.
fn drop_side(view: Rect, p: Point) -> Option<(DropSide, Rect)> {
    let (w, h) = (view.size.width.max(1.0), view.size.height.max(1.0));
    let fx = (p.x - view.min_x()) / w;
    let fy = (p.y - view.min_y()) / h;
    let sides = [
        (fx, DropSide::Left),
        (1.0 - fx, DropSide::Right),
        (fy, DropSide::Top),
        (1.0 - fy, DropSide::Bottom),
    ];
    let (near, side) = sides.into_iter().min_by(|a, b| a.0.total_cmp(&b.0))?;
    (near < EDGE_SHARE).then(|| {
        let zone = match side {
            DropSide::Left => Rect::new((view.min_x(), view.min_y()), (w / 2.0, h)),
            DropSide::Right => Rect::new((view.min_x() + w / 2.0, view.min_y()), (w / 2.0, h)),
            DropSide::Top => Rect::new((view.min_x(), view.min_y()), (w, h / 2.0)),
            DropSide::Bottom => Rect::new((view.min_x(), view.min_y() + h / 2.0), (w, h / 2.0)),
        };
        (side, zone)
    })
}

impl ToolTabDrag {
    /// Where the dragged tab is drawn: under the pointer, kept within the tabs' span (never
    /// over the window's name before them or the "+" after them).
    fn floating_left(&self, at: usize) -> f32 {
        let width = self.widths.get(at).copied().unwrap_or(0.0);
        let span =
            self.widths.iter().sum::<f32>() + self.gap * self.widths.len().saturating_sub(1) as f32;
        self.left.clamp(self.start, (self.start + span - width).max(self.start))
    }
}

/// The place among the tabs for the one at `at` (of `widths`, laid out from `start` with
/// `gap` between), its left edge at `left`: before the first other one whose middle it
/// hasn't passed, kept within `range` (the pinned ones stay first).
fn tab_drop_index(
    (widths, at): (&[f32], usize),
    (left, start, gap): (f32, f32, f32),
    range: std::ops::RangeInclusive<usize>,
) -> usize {
    let dragged = widths[at];
    let center = left + dragged / 2.0;
    let mut x = start;
    let mut index = 0;
    for (_, &other) in widths.iter().enumerate().filter(|(j, _)| *j != at) {
        // Before this one or after it: whichever puts the dragged tab's middle closer.
        if center < x + (dragged + other + gap) / 2.0 {
            break;
        }
        x += other + gap;
        index += 1;
    }
    index.clamp(*range.start(), *range.end())
}

impl Workbench {
    /// What the bottom area shows becomes window `id` (`None`: nothing): a module's window
    /// of views, or a panel docked there. The window leaving lets go of its views' data after
    /// a while, a panel leaving is set aside as it is; the keyboard leaves it.
    pub(in crate::workbench) fn set_bottom(&mut self, id: Option<&str>) {
        if self.tools.bottom.as_deref() == id {
            return;
        }
        if let Some(window) = self.tools.window_mut() {
            window.hidden_since = Some(kernel::time::now());
        }
        if self.focus == Focus::Panel {
            self.move_focus(Focus::Editor);
        }
        // A panel shown at the bottom (Services) is set aside for what comes in its place.
        if let Some(panel) =
            self.tools.side_on(ui_workbench::Dock::Bottom).map(|s| s.id).filter(|p| Some(*p) != id)
        {
            self.close_side_panel(panel);
        }
        // Hidden: shown again at its own size.
        if id.is_none() {
            self.tools.bottom_size = BottomSize::Kept;
        }
        self.tools.bottom = id.map(ToOwned::to_owned);
        if let Some(window) = self.tools.window_mut() {
            window.hidden_since = None;
            window.purged = false;
        }
    }

    /// Half or all the height (`size`); pressed again, back to its own size.
    /// The tooltip's key of the button giving the bottom area `size`: back to its size when
    /// it has it, else what it does.
    pub(in crate::workbench) fn bottom_size_tooltip(&self, size: BottomSize) -> &'static str {
        match size {
            _ if self.tools.bottom_size == size => "tooltip.bottom_restore",
            BottomSize::Full => "tooltip.bottom_full",
            _ => "tooltip.bottom_half",
        }
    }

    pub(in crate::workbench) fn toggle_bottom_size(&mut self, size: BottomSize) {
        let now = self.tools.bottom_size;
        self.tools.bottom_size = if now == size { BottomSize::Kept } else { size };
        self.layout();
    }

    #[cfg(feature = "snapshot")]
    /// The bottom window half the height or all of it (snapshots).
    pub fn bottom_size_for_snapshot(&mut self, full: bool) {
        self.toggle_bottom_size(if full { BottomSize::Full } else { BottomSize::Half });
    }

    /// The bottom area shows window `id`.
    pub(in crate::workbench) fn bottom_shows(&self, id: &str) -> bool {
        self.tools.bottom.as_deref() == Some(id)
    }

    /// The bottom area shows a module's window (not the terminal).
    pub(in crate::workbench) fn tool_window_shown(&self) -> bool {
        self.tools.window().is_some()
    }

    /// Shows tool window `id` at the bottom (instead of whatever was there).
    fn show_tool_window(&mut self, id: &str) {
        self.set_bottom(Some(id));
        self.move_focus(Focus::Panel);
        self.layout();
    }

    /// The tool strip's button for window `id`: shows it, or hides it if it's shown.
    /// `false` if it has no views yet (its module opens one).
    pub(in crate::workbench) fn toggle_tool_window(&mut self, id: &str) -> bool {
        if self.bottom_shows(id) {
            self.set_bottom(None);
            self.layout();
            return true;
        }
        if !self.tools.windows.iter().any(|w| w.id == id && !w.is_empty()) {
            return false;
        }
        self.show_tool_window(id);
        true
    }

    /// The windows' views' background work (a page read, details), and their data let go
    /// after a while hidden. `true` if a redraw is needed.
    pub(in crate::workbench) fn poll_tool_windows(&mut self) -> bool {
        let mut busy = false;
        let shown = self.tools.bottom.clone();
        // Views that ended on their own (a shell's `exit`) close, shown or not; a group left
        // empty goes.
        let mut emptied = false;
        let mut relayout = false;
        for window in &mut self.tools.windows {
            let here = shown.as_deref() == Some(window.id.as_str());
            let mut closed = false;
            for group in &mut window.groups {
                let active = group.active_view().map(|v| v.id);
                let before = group.views.len();
                group.views.retain(|v| !v.viewer.closed());
                if group.views.len() != before {
                    closed = true;
                    group.active = active
                        .and_then(|id| group.views.iter().position(|v| v.id == id))
                        .unwrap_or(group.active)
                        .min(group.views.len().saturating_sub(1));
                }
            }
            if closed {
                relayout |= window.prune() && here;
                busy |= here;
                emptied |= here && window.is_empty();
            }
        }
        if emptied {
            self.set_bottom(None);
        }
        if emptied || relayout {
            self.layout();
        }
        for window in &mut self.tools.windows {
            let here = shown.as_deref() == Some(window.id.as_str());
            // The unseen views with something to take now (an order from elsewhere) polled
            // too: nothing waits for them to be shown.
            for group in &mut window.groups {
                let current = group.active;
                for (i, view) in group.views.iter_mut().enumerate() {
                    let seen = here && i == current;
                    if !seen && view.viewer.wants_poll() {
                        view.viewer.poll();
                        self.panel_actions.extend(view.viewer.take_action());
                    }
                }
            }
            if here {
                for group in &mut window.groups {
                    if let Some(view) = group.active_view_mut() {
                        busy |= view.viewer.poll();
                        // What its background work prepared: done at the wake's next step.
                        self.panel_actions.extend(view.viewer.take_action());
                    }
                }
            } else if !window.purged
                && window.hidden_since.is_some_and(|t| kernel::time::since(t) > RELEASE_AFTER)
            {
                window.purge();
                window.purged = true;
            }
        }
        // The side panels hidden as long: their data goes too (made again when shown).
        for side in &mut self.tools.parked {
            if side.parked_since.is_some_and(|t| kernel::time::since(t) > RELEASE_AFTER) {
                side.panel.purge();
                side.parked_since = None;
            }
        }
        busy
    }

    /// Group `g` of the shown window becomes current (its view gets the keyboard).
    pub(in crate::workbench) fn focus_tool_group(&mut self, g: usize) {
        if let Some(window) = self.tools.window_mut()
            && g < window.groups.len()
        {
            window.current = g;
        }
    }

    /// Next Group / Previous Group: the keyboard to the bottom window's next (previous)
    /// group when it has it, else to the editor's. `false` if there's no other one.
    pub fn cycle_group(&mut self, forward: bool) -> bool {
        if self.focus == Focus::Panel
            && let Some(window) = self.tools.window_mut()
        {
            let n = window.groups.len();
            if n < 2 {
                return false;
            }
            window.current =
                if forward { (window.current + 1) % n } else { (window.current + n - 1) % n };
            return true;
        }
        let n = self.editors.groups.len();
        n > 1 && {
            let current = self.editors.current;
            self.focus_group(if forward { (current + 1) % n } else { (current + n - 1) % n })
        }
    }

    /// Close Group: the bottom window's current group with its views (the bottom window has
    /// the keyboard), its space to a neighbour; the window hides with its last one. Its fixed
    /// views move to the neighbour (alone, they stay). `false` if the bottom window doesn't
    /// have the keyboard.
    pub fn close_group(&mut self) -> bool {
        if self.focus != Focus::Panel || !self.tool_window_shown() {
            return false;
        }
        let g = self.tools.window().map_or(0, |w| w.current);
        if let Some(window) = self.tools.window_mut()
            && window.groups.len() > 1
            && let Some(group) = window.groups.get_mut(g)
        {
            let (fixed, rest): (Vec<PanelView>, Vec<PanelView>) =
                std::mem::take(&mut group.views).into_iter().partition(|v| !v.closable());
            group.views = rest;
            let to = if g > 0 { g - 1 } else { 1 };
            window.groups[to].views.extend(fixed);
        }
        self.close_tool_views(g, |_, _| true);
        true
    }

    /// The tool window toggled by command `id` (its registered toggle).
    pub fn tool_toggled_by(&self, id: command_model::CommandId) -> Option<&'static str> {
        self.support.tools.iter().find(|t| t.toggle_command() == Some(id.0)).map(|t| t.id())
    }

    /// Shows / hides tool window `id`: a panel on its side, a window at the bottom (its
    /// first view made by its command when it has none), or its command run.
    pub fn toggle_tool(&mut self, id: &str) -> bool {
        let Some(tool) = self.tool(id).cloned() else { return false };
        match tool.content() {
            // Toggled by an app's own command (the project panel: without a project, one is
            // opened): that command decides.
            ui_workbench::ToolContent::Panel => match tool
                .toggle_command()
                .filter(|&c| !self.support.commands.iter().any(|m| m.spec.id.0 == c))
            {
                Some(command) => {
                    self.run_tool_command(command_model::CommandId(command));
                    true
                }
                None => self.toggle_side_panel(id),
            },
            ui_workbench::ToolContent::Views { command, .. } => {
                if !self.toggle_tool_window(id) {
                    self.run_tool_command(command_model::CommandId(command));
                }
                true
            }
            ui_workbench::ToolContent::Command { command, .. } => {
                self.run_tool_command(command_model::CommandId(command));
                true
            }
        }
    }

    /// When a view next wants a frame at its own pace (a scrollbar fading): the shown
    /// bottom window's, the side panels', the tabs'.
    pub fn views_deadline(&self) -> Option<std::time::Instant> {
        let bottom =
            self.tools.window().into_iter().flat_map(|w| {
                w.groups.iter().filter_map(|g| g.active_view()?.viewer.frame_deadline())
            });
        let sides = self.tools.sides.iter().filter_map(|s| s.panel.frame_deadline());
        // The tabs on screen only: one behind another has nothing to show at its time.
        let tabs = self.shown_tabs().filter_map(|t| t.viewer.as_ref()?.viewer.frame_deadline());
        // The code editors' scrollbars fading.
        let editors = self.shown_tabs().filter_map(|t| t.view.scrollbar_deadline());
        bottom.chain(sides).chain(tabs).chain(editors).min()
    }

    /// For a profile recording only (`kernel::probe`): each part that asks for the next frame
    /// told by its name — moving (an animation: counted now, it draws this frame), or a time
    /// of its own (`asked`: counted once by the frame that comes for it). Nothing is looked at
    /// unless one records.
    pub fn probe_frame_askers(&self, asked: &mut Vec<(&'static str, std::time::Instant)>) {
        use kernel::probe::{Cause, trigger};
        if !kernel::probe::recording() {
            return;
        }
        let _ = self.each_frame_asker(|a| {
            if a.moving {
                trigger(a.name, Cause::Animation);
            }
            if let Some(at) = a.due {
                asked.push((a.name, at));
            }
            std::ops::ControlFlow::Continue(())
        });
    }

    /// The bottom area's view shows a loader (work going on).
    pub(in crate::workbench) fn tool_window_loading(&self) -> bool {
        self.tools.window().is_some_and(|w| {
            w.groups.iter().any(|g| g.active_view().is_some_and(|v| v.viewer.is_loading()))
        })
    }

    // ─── Layout ───

    // ─── Painting ───

    // ─── Input ───
}

/// What of window `w` is saved: its views that ask (the terminal's shells), in their
/// groups; the groups left without any go (from its tree too). `None` if none is saved.
fn saved_tool_window(w: &ToolWindow) -> Option<workbench_model::SavedToolWindow> {
    let mut tree = w.tree.clone();
    let mut views = Vec::new();
    let mut actives = Vec::new();
    let mut current = 0;
    let mut kept_groups = 0;
    for (g, group) in w.groups.iter().enumerate() {
        let kept: Vec<(usize, &PanelView)> =
            group.views.iter().enumerate().filter(|(_, v)| v.viewer.restorable()).collect();
        if kept.is_empty() {
            // Its leaf goes (the ones after it renumbered, as `kept_groups` counts).
            tree.remove(kept_groups);
            continue;
        }
        // The current group, or the last kept one before it.
        if g <= w.current {
            current = kept_groups;
        }
        actives.push(kept.iter().position(|(i, _)| *i == group.active).unwrap_or(0));
        views.extend(kept.into_iter().map(|(_, v)| workbench_model::SavedView {
            title: v.title.clone(),
            extension: v.extension.clone(),
            pinned: v.pinned,
            group: kept_groups,
            key: (v.key != v.title).then(|| v.key.clone()),
            memento: v.viewer.memento(),
        }));
        kept_groups += 1;
    }
    if views.is_empty() {
        return None;
    }
    let split = if kept_groups > 1 { tree.to_spec() } else { String::new() };
    let active = actives.get(current).copied().unwrap_or(0);
    let (group, actives) = if kept_groups > 1 { (current, actives) } else { (0, Vec::new()) };
    Some(workbench_model::SavedToolWindow {
        id: w.id.clone(),
        views,
        active,
        split,
        group,
        actives,
    })
}

/// The prefix of the bottom window's view's menu rows among the app's menu commands.
pub const TOOL_VIEW_MENU: &str = "tool-view-menu:";

#[cfg(test)]
#[path = "../../../tests/unit/workbench/tools/windows.rs"]
mod tests;
