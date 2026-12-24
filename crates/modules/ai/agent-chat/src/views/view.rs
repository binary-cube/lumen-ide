//! A session as a conversation, in a tab of the editor: what was said (the user's messages on
//! a bubble, the agent's plain, its thinking quieter), the tools it uses (their status, the
//! files they change — a click compares the change), its plan; at the foot, the permission it
//! waits for (its choices as buttons), the field to write in (↵ sends, Esc stops the turn) and
//! a line saying who's there and how it stands, with "Terminal" to take the same session to
//! a terminal instead.
//!
//! The agent is started on a worker (`acp-start`: found, then started) and read on its own
//! threads; what it says arrives by a poll. The lines are laid out per item, again only for
//! what changed or another width; only those in view are drawn.

mod paint;
#[cfg(feature = "snapshot")]
mod sample;
mod tab;
mod typing;
use std::path::PathBuf;
use std::sync::Arc;
use ui_components::ds::Pen;

use acp::Item;
use agents::AgentSession;
use contracts::terminal::{RunInTerminal, TerminalPlace};
use i18n::t;
use kernel::{Point, Rect};
use reactive::Store;
use render_api::Quad;
use ui_components::control::{Control, Controls, Thumb};
use ui_components::ds::{self, ButtonKind, ButtonSpec, Ctx, button_size, radius};
use ui_components::{
    Asked, EdgeScrollbar, KeyReach, Viewer, ViewerAction, ViewerCursor, ViewerKey, ViewerPaint,
};
use ui_kit::{TextInput, draw_text};

#[cfg(feature = "snapshot")]
pub use sample::{Sample, snapshot};

pub use crate::application::chat::ChatStart;
use crate::application::chat::{Begin, Chat, ChatMessage, Phase};
use crate::views::field::ChatField;
use crate::views::layout::{self, Laid, Link};

/// What a click is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hit {
    Send,
    Stop,
    Choice(usize),
    Link(Link),
    Install,
    Terminal,
}

/// The conversation's column at most this wide, the field's height, a line's height as a
/// share of the font's size (logical pixels where not said).
const COLUMN: f32 = 820.0;
const FIELD_H: f32 = 44.0;
/// The room between the chat field's edge and its text.
const FIELD_PADDING: f32 = 14.0;
/// The room between the chat field's text and its send button.
const SEND_GAP: f32 = 8.0;
const LINE: f32 = 1.55;

/// The places of the conversation's scrollbar and of the field among its controls (see
/// [`ChatView::with_controls`]).
const BAR: usize = 0;
const FIELD: usize = 1;

pub struct ChatView {
    start: Option<ChatStart>,
    /// The load's agents (the app gives them as it makes the view): its own found there.
    agents: Vec<Arc<dyn agents::AgentProvider>>,
    /// How its agent is started (the module's infrastructure, the domain's port).
    starter: Arc<dyn acp::AgentStarter>,
    /// How the agent stands, the session, the conversation, what went wrong ([`Chat`]).
    chat: Store<Chat>,
    input: TextInput,
    waker: Option<Arc<dyn Fn() + Send + Sync>>,
    /// The items laid out (each for its revision), at a width and for a version.
    laid: Vec<Laid>,
    laid_for: Option<(u64, u32)>,
    scroll: f32,
    max_scroll: f32,
    /// Following the end while it grows (scrolled up: left where it is).
    following: bool,
    bar: EdgeScrollbar,
    /// Its controls' state of use (see [`ChatView::with_controls`]).
    controls: Controls,
    area: Rect,
    hits: Vec<(Rect, Hit)>,
    hover: Option<Hit>,
    field: Rect,
    action: Option<ViewerAction>,
    /// Its agent's icon (its tab's), found once.
    icon: Option<&'static str>,
    /// A made-up conversation, no agent (snapshots).
    #[cfg(feature = "snapshot")]
    sample: bool,
}

impl Default for ChatView {
    fn default() -> Self {
        Self {
            start: None,
            agents: Vec::new(),
            starter: Arc::new(acp::agent::Unwired),
            chat: Store::default(),
            input: TextInput::default(),
            waker: None,
            laid: Vec::new(),
            laid_for: None,
            scroll: 0.0,
            max_scroll: 0.0,
            following: true,
            bar: EdgeScrollbar::default(),
            // A press beside the field leaves it the keys (and its selection the copy's).
            controls: Controls::sticky(),
            area: Rect::default(),
            hits: Vec::new(),
            hover: None,
            field: Rect::default(),
            action: None,
            icon: None,
            #[cfg(feature = "snapshot")]
            sample: false,
        }
    }
}

impl std::fmt::Debug for ChatView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChatView")
            .field("items", &self.chat.model().conversation.get().items.len())
            .finish_non_exhaustive()
    }
}

impl ChatView {
    /// A tab starting its agent through `starter` (the module's infrastructure).
    pub fn new(starter: Arc<dyn acp::AgentStarter>) -> Self {
        Self { starter, ..Self::default() }
    }

    /// Its controls (the conversation's scrollbar, the field to write in), the topmost
    /// first. The field is its only one with keys: given them the first time, it keeps them
    /// whatever is pressed (sticky).
    fn with_controls<R>(
        &mut self,
        f: impl FnOnce(&mut Controls, &mut [&mut dyn Control]) -> R,
    ) -> R {
        let mut conversation = Thumb { bar: &mut self.bar, offset: &mut self.scroll };
        let mut field = ChatField { input: &mut self.input, area: self.field, buttons: &self.hits };
        let mut parts: [&mut dyn Control; 2] = [&mut conversation, &mut field];
        if self.controls.focused().is_none() {
            self.controls.focus(&mut parts, Some(FIELD));
        }
        f(&mut self.controls, &mut parts)
    }

    fn agent(&self) -> Option<Arc<dyn agents::AgentProvider>> {
        let id = self.start.as_ref()?.agent;
        self.agents.iter().find(|a| a.id() == id).cloned()
    }

    /// `message` to the model, applied now.
    fn tell(&mut self, message: ChatMessage) {
        self.chat.send(message);
        self.chat.drain();
    }

    /// The agent found and started on a worker (once).
    fn begin(&mut self) {
        let (Some(start), Some(agent)) = (self.start.clone(), self.agent()) else { return };
        let wake = self.waker.clone().unwrap_or_else(|| Arc::new(|| {}));
        self.chat.set_waker(&self.waker);
        let starter = Arc::clone(&self.starter);
        self.tell(ChatMessage::Begin(Begin { start, starter, agent, wake }));
    }

    /// What the agent said since, taken in: `true` if anything changed.
    fn take(&mut self) -> bool {
        self.chat.send(ChatMessage::Heard);
        self.chat.drain().changed
    }

    /// What's written, sent (while the session is open and no turn runs).
    fn send(&mut self) -> bool {
        let text = self.input.text().trim().to_owned();
        let before = self.chat.model().conversation.stamp();
        self.tell(ChatMessage::Send(text));
        if self.chat.model().conversation.stamp() == before {
            return false;
        }
        self.input = TextInput::default();
        self.following = true;
        true
    }

    fn stop(&mut self) -> bool {
        let running = self.chat.model().process().is_some() && self.conversation().running;
        self.tell(ChatMessage::Stop);
        running
    }

    /// Permission choice `i`, answered.
    fn choose(&mut self, i: usize) {
        self.tell(ChatMessage::Choose(i));
    }

    /// The conversation changed as a test says.
    #[cfg(test)]
    fn converse(&mut self, change: impl FnOnce(&mut acp::Conversation) + Send + 'static) {
        self.tell(ChatMessage::Converse(Box::new(change)));
    }

    fn conversation(&self) -> &acp::Conversation {
        self.chat.model().conversation.get()
    }

    fn phase(&self) -> &Phase {
        self.chat.model().phase.get()
    }

    /// Change `diff` of tool `item`, compared: as it was, as the agent makes it.
    fn compare(&mut self, item: usize, diff: usize) {
        let Some(Item::Tool(tool)) = self.conversation().items.get(item) else { return };
        let Some(change) = tool.diffs.get(diff) else { return };
        let path = PathBuf::from(&change.path);
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let input = diff::CompareInput {
            left: (path.clone(), change.old.clone().unwrap_or_default()),
            right: (path, change.new.clone()),
            labels: [Some(t("chat.before")), Some(t("chat.proposed"))],
            read_only: [true, true],
        };
        self.action = Some(ViewerAction::Compare(
            Box::new(input),
            format!("{name} · {}", t("chat.proposed")),
        ));
    }

    /// The same session taken to a terminal: this tab's agent stopped first (one process a
    /// session), the terminal asked to take it up again.
    fn move_to_terminal(&mut self) {
        let (Some(start), Some(agent)) = (self.start.clone(), self.agent()) else { return };
        let session = self.chat.model().session.get().clone();
        let launch = match session.clone().or(start.session.clone()) {
            Some(id) => agent.resume(&AgentSession {
                agent: start.agent,
                id,
                title: start.title.clone(),
                folder: start.folder.clone(),
                started: None,
                active: 0,
                file: None,
            }),
            None => agent.new_session(&start.folder),
        };
        let key = match session.or(start.session.clone()) {
            Some(id) => format!("{}-{id}", start.agent),
            None => format!("{}-new-{:x}", start.agent, kernel::id::new_uuid()),
        };
        let run = RunInTerminal {
            launch,
            key,
            title: start.title,
            icon: Some(agent.icon()),
            place: TerminalPlace::Editor,
        };
        self.tell(ChatMessage::Moved);
        self.action = Some(ViewerAction::Ask(Asked::new(run)));
    }

    /// Its adapter installed, in a terminal at the bottom (the user sees what runs).
    fn install(&mut self) {
        let Phase::Missing(Some(launch)) = self.phase() else { return };
        let run = RunInTerminal {
            launch: launch.clone(),
            key: "acp-install".into(),
            title: t("chat.install_tab"),
            icon: None,
            place: TerminalPlace::Bottom,
        };
        self.action = Some(ViewerAction::Ask(Asked::new(run)));
        // Looked for again when shown next.
        self.tell(ChatMessage::Again);
    }

    fn hit_at(&self, p: Point) -> Option<Hit> {
        self.hits.iter().rev().find(|(r, _)| r.contains(p)).map(|(_, h)| *h)
    }

    /// The items laid out again where they changed (by their revision: what they hold is
    /// never read for it), or all at another width.
    fn lay_out(
        &mut self,
        text: &mut text_layout::TextSystem,
        font: &text_layout::Font,
        width: f32,
    ) {
        let stamp = (self.conversation().version(), width.to_bits());
        if self.laid_for == Some(stamp) {
            return;
        }
        if self.laid_for.is_some_and(|(_, w)| w != stamp.1) {
            self.laid.clear();
        }
        let conversation = self.chat.model().conversation.get();
        self.laid.truncate(conversation.items.len());
        for (i, item) in conversation.items.iter().enumerate() {
            let revision = conversation.revision(i);
            if self.laid.get(i).is_some_and(|l| l.revision == revision) {
                continue;
            }
            let at = (i, revision);
            if let Some(kept) = self.laid.get_mut(i) {
                let old = std::mem::take(kept);
                *kept = layout::lay_on((old, item, at), (text, font, width));
            } else {
                self.laid.push(layout::lay((item, at), (text, font, width)));
            }
        }
        self.laid_for = Some(stamp);
    }
}

/// The height of the foot's labelled buttons (Terminal, a permission's choices, Install),
/// logical pixels.
const TEXT_BUTTON_H: f32 = button_size::LARGE;

/// The send / stop button's icon in its circle (logical pixels).
const SEND_ICON: f32 = 14.0;

/// The shared button with `label`, from `x` (its middle at `mid`), sized to it: the main
/// kind when `primary` (a permission's "allow", Install), else beside it. Returns its area.
fn text_button(
    (layer, (text, icons), ds): (
        &mut render_api::Layer,
        (&mut text_layout::TextSystem, &icons::Icons),
        &Ctx<'_>,
    ),
    ((x, mid), label): ((f32, f32), &str),
    (hovered, primary): (bool, bool),
) -> Rect {
    let kind = if primary { ButtonKind::Primary } else { ButtonKind::Secondary };
    let spec = ButtonSpec::new(kind).label(label).hovered(hovered);
    let h = ds.px(TEXT_BUTTON_H);
    let w = ds::button_width((text, ds), &spec, h);
    let r = Rect::new((x.round(), (mid - h / 2.0).round()), (w, h));
    ds::button(&mut Pen { layer, text, icons, ds }, r, spec);
    r
}

impl Viewer for ChatView {
    fn text_editing(&self) -> Option<&dyn ui_components::TextEditing> {
        Some(self)
    }

    fn text_editing_mut(&mut self) -> Option<&mut dyn ui_components::TextEditing> {
        Some(self)
    }

    fn in_tab(&self) -> Option<&dyn ui_components::InTab> {
        Some(self)
    }

    fn set_data(&mut self, data: &dyn std::any::Any) {
        let given = ui_components::Given::of(data);
        #[cfg(feature = "snapshot")]
        let given = given.on(|_: &Sample| self.show_sample());
        given
            .on(|workbench_model::LoadedData(loaded): &workbench_model::LoadedData| {
                self.agents = agents::by_id(loaded.all());
                self.icon = self.agent().map(|a| a.icon());
            })
            .on(|start: &ChatStart| {
                if self.start.is_none() {
                    self.start = Some(start.clone());
                    self.icon = self.agent().map(|a| a.icon());
                }
            });
    }

    fn poll(&mut self) -> bool {
        self.take()
    }

    fn paint(&mut self, mut ctx: ViewerPaint<'_>) {
        self.paint_view(ctx.lend());
        self.frames().ask(ctx.scene, "agent-chat");
    }

    fn scroll(&mut self, _dx: f32, dy: f32) -> bool {
        let before = self.scroll;
        self.scroll = (self.scroll + dy).clamp(0.0, self.max_scroll);
        self.following = self.scroll >= self.max_scroll - 1.0;
        self.scroll != before
    }

    fn click(&mut self, p: Point) -> Option<ViewerAction> {
        match self.with_controls(|c, parts| c.press(parts, p, 1)) {
            // The scrollbar's thumb held (or jumped to): no longer following the end.
            Some((BAR, _)) => {
                self.following = false;
                return None;
            }
            // The field: its caret put there.
            Some(_) => return self.action.take(),
            None => {}
        }
        match self.hit_at(p) {
            Some(Hit::Send) => {
                self.send();
            }
            Some(Hit::Stop) => {
                self.stop();
            }
            Some(Hit::Choice(i)) => self.choose(i),
            Some(Hit::Link(Link::Diff { item, diff })) => self.compare(item, diff),
            Some(Hit::Install) => self.install(),
            Some(Hit::Terminal) => self.move_to_terminal(),
            None => {}
        }
        self.action.take()
    }

    fn drag(&mut self, p: Point) -> bool {
        if self.with_controls(|c, parts| c.drag(parts, p)).is_none() {
            return false;
        }
        self.following = self.scroll >= self.max_scroll - 1.0;
        true
    }

    fn release(&mut self) -> bool {
        self.with_controls(|c, parts| c.release(parts)).is_some_and(|(_, changed)| changed)
    }

    fn hover(&mut self, p: Point) -> bool {
        let mut changed = self.with_controls(|c, parts| c.hover(parts, Some(p)));
        let hit = self.hit_at(p);
        changed |= hit != self.hover;
        self.hover = hit;
        changed
    }

    fn command(&mut self, id: &str) -> bool {
        self.with_controls(|c, parts| c.command(parts, id)).is_some()
    }

    fn take_action(&mut self) -> Option<ViewerAction> {
        self.action.take()
    }

    fn in_tab_mut(&mut self) -> Option<&mut dyn ui_components::InTab> {
        Some(self)
    }

    fn upkeep(&self) -> Option<&dyn ui_components::Upkeep> {
        Some(self)
    }

    fn upkeep_mut(&mut self) -> Option<&mut dyn ui_components::Upkeep> {
        Some(self)
    }

    fn selecting(&self) -> Option<&dyn ui_components::Selecting> {
        Some(self)
    }

    fn selecting_mut(&mut self) -> Option<&mut dyn ui_components::Selecting> {
        Some(self)
    }

    fn pointing(&self) -> Option<&dyn ui_components::Pointing> {
        Some(self)
    }

    fn pointing_mut(&mut self) -> Option<&mut dyn ui_components::Pointing> {
        Some(self)
    }
}

mod capabilities;
#[cfg(test)]
#[path = "../../tests/unit/views/view.rs"]
mod tests;
