//! A console renamed or deleted from the UI ("Database Consoles", plan 39i: the consoles'
//! popover, the Services window). Renaming asks the new name in a small modal of the
//! module's own (`view-console-rename`: closed only by ×, Esc or its buttons; the name
//! checked as it's typed — empty, a character a file can't have, a name its source's other
//! consoles have); the file is renamed and the rename announced on the project's bus, so it
//! goes the way a rename from the tab or the tree does ([`crate::Consoles::rename`]): the
//! same console — its id, settings, runner — under the new name, its tabs following.
//! Deleting asks first (`host.confirm`), then removes the file and says so on the bus (its
//! saved tab closes, a transaction left open is rolled back and said).

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use database::console::ConsoleId;
use i18n::t;
use kernel::{Point, ProjectId, Rect};
use ui_components::control::{Control, Controls};
use ui_components::ds::{self, Ctx};
use ui_components::{
    KeyReach, Viewer, ViewerAction, ViewerCursor, ViewerKey, ViewerKind, ViewerPaint,
    ViewerProvider,
};
use ui_kit::{TextInput, TextInputStyle, draw_icon, draw_text};
use workbench_model::{Notification, Question, WorkbenchHost};

use crate::views::field::KeyField;

/// The modal's virtual extension (its view's kind).
pub const EXTENSION: &str = "view-console-rename";

/// What the modal shows: the console, its source, the names its source's others have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenameRequest {
    /// Set by [`ask_name`]: a name is only taken for the question it was given to.
    pub id: u64,
    pub project: ProjectId,
    pub console: ConsoleId,
    pub name: String,
    pub source_name: String,
    pub taken: Vec<String>,
}

// process-wide: ids unique within the process.
static NEXT: AtomicU64 = AtomicU64::new(1);

/// Console `id`'s new name asked in the modal. `false`: no such console (said), or no modals.
pub fn ask_name(host: &mut dyn WorkbenchHost, id: ConsoleId) -> bool {
    let Some(project) = host.project_id() else { return false };
    let Some(consoles) = crate::consoles::consoles(project) else { return false };
    let Some(spec) = consoles.spec(id) else {
        host.notify(Notification::warning(t("console.gone")));
        return false;
    };
    let source_name =
        consoles.access().and_then(|a| a.source(spec.source)).map(|b| b.name).unwrap_or_default();
    // The names taken as on disk, looked at in the background; the modal opens with them.
    host.spawn(Box::new(move || {
        let taken: Vec<String> = consoles
            .consoles_of(spec.source)
            .into_iter()
            .filter(|s| s.id != id)
            .map(|s| s.name)
            .collect();
        Box::new(move |host: &mut dyn WorkbenchHost| {
            let request = RenameRequest {
                id: NEXT.fetch_add(1, Ordering::Relaxed),
                project,
                console: id,
                name: spec.name,
                source_name,
                taken,
            };
            host.open_modal(&t("console.rename_title"), EXTENSION, &request);
        }) as workbench_model::Completion
    }));
    true
}

/// Console `id` renamed `name` (its file, then everything following it). `true` if it was.
pub fn apply(host: &mut dyn WorkbenchHost, id: ConsoleId, name: &str) -> bool {
    let Some(consoles) = host.project_id().and_then(crate::consoles::consoles) else {
        return false;
    };
    match consoles.rename(id, name) {
        Ok(_) => true,
        Err(e) => {
            host.notify(Notification::warning(e.text()));
            false
        }
    }
}

/// Console `id` deleted once the user said so: its file removed (a transaction left open
/// rolled back, said).
pub fn confirm_delete(host: &mut dyn WorkbenchHost, id: ConsoleId) -> bool {
    let Some(consoles) = host.project_id().and_then(crate::consoles::consoles) else {
        return false;
    };
    let Some(spec) = consoles.spec(id) else {
        host.notify(Notification::warning(t("console.gone")));
        return false;
    };
    let open = consoles.runner_of(id).is_some_and(|r| r.in_transaction());
    let mut message = i18n::tr!("console.delete_message", name = spec.name.as_str());
    if open {
        message.push(' ');
        message.push_str(&t("console.delete_tx"));
    }
    let question = Question {
        title: i18n::tr!("console.delete_title", name = spec.name.as_str()),
        message,
        icon: "trash",
        yes: t("console.delete"),
        danger: true,
        list: Vec::new(),
    };
    host.confirm(
        question,
        Box::new(move |host| {
            let Some(consoles) = host.project_id().and_then(crate::consoles::consoles) else {
                return;
            };
            if let Err(e) = consoles.delete(id) {
                host.notify(Notification::warning(e.text()));
            }
        }),
    )
}

/// The modal's provider (its virtual extension).
#[derive(Debug, Default)]
pub struct RenameProvider;

impl ViewerProvider for RenameProvider {
    fn id(&self) -> &'static str {
        EXTENSION
    }

    fn kind(&self, path: &Path) -> Option<ViewerKind> {
        (path.extension().and_then(|e| e.to_str()) == Some(EXTENSION))
            .then_some(ViewerKind::Replace)
    }

    fn open(&self, _path: &Path) -> std::io::Result<Box<dyn Viewer>> {
        Ok(Box::new(RenameView::default()))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hit {
    Go,
    Cancel,
}

/// The modal's view.
#[derive(Debug, Default)]
pub struct RenameView {
    request: Option<RenameRequest>,
    input: TextInput,
    /// Where the name's field was drawn last.
    field: Rect,
    hits: Vec<(Rect, Hit)>,
    hover: Option<Hit>,
    action: Option<ViewerAction>,
    done: bool,
    /// Its parts' state of use (see [`Self::with_controls`]).
    controls: Controls,
}

/// The name's field's place among the modal's parts.
const FIELD: usize = 0;

/// The modal's content (logical pixels).
const HEIGHT: f32 = 150.0;

impl RenameView {
    /// Why the name typed can't be given (`None`: it can, or it's the same).
    pub fn problem(&self) -> Option<String> {
        let r = self.request.as_ref()?;
        database::console::check_name(self.input.text(), r.taken.iter().map(String::as_str))
            .err()
            .map(|e| crate::consoles::RenameError::Name(e).text())
    }

    pub fn set_name(&mut self, name: &str) {
        self.input.set_text(name);
    }

    /// The name given (when it can be): the window closes, the console is renamed.
    pub fn give(&mut self) -> bool {
        if self.problem().is_some() {
            return false;
        }
        let Some(r) = &self.request else { return false };
        let (console, name) = (r.console, self.input.text().trim().to_owned());
        self.done = true;
        self.action = Some(ViewerAction::WithHost(ui_components::WithHost::once(move |host| {
            apply(host, console, &name);
        })));
        true
    }

    fn hit(&self, p: Point) -> Option<Hit> {
        self.hits.iter().rev().find(|(r, _)| r.contains(p)).map(|(_, h)| *h)
    }

    /// Its parts (the name's field, which has the keys the whole time it's open), with their
    /// state of use.
    fn with_controls<R>(
        &mut self,
        f: impl FnOnce(&mut Controls, &mut [&mut dyn Control]) -> R,
    ) -> R {
        let mut edited = false;
        let mut name = KeyField {
            input: &mut self.input,
            area: self.field,
            selects: true,
            edited: &mut edited,
        };
        let mut parts: [&mut dyn Control; 1] = [&mut name];
        self.controls.focus(&mut parts, Some(FIELD));
        f(&mut self.controls, &mut parts)
    }
}

impl Viewer for RenameView {
    fn text_editing(&self) -> Option<&dyn ui_components::TextEditing> {
        Some(self)
    }

    fn text_editing_mut(&mut self) -> Option<&mut dyn ui_components::TextEditing> {
        Some(self)
    }

    fn modal(&self) -> Option<&dyn ui_components::ModalView> {
        Some(self)
    }

    fn set_data(&mut self, data: &dyn std::any::Any) {
        if let Some(request) = data.downcast_ref::<RenameRequest>() {
            self.input = TextInput::new(&request.name);
            self.input.select_all();
            self.request = Some(request.clone());
            // The name's field has the keys from now (its selection the copy's).
            self.controls = Controls::sticky();
            self.with_controls(|_, _| ());
        }
    }

    fn paint(&mut self, ctx: ViewerPaint<'_>) {
        self.paint_view(ctx);
    }

    fn click(&mut self, p: Point) -> Option<ViewerAction> {
        // The field: its caret put, a drag selecting.
        if self.with_controls(|c, parts| c.press(parts, p, 1)).is_some() {
            return None;
        }
        match self.hit(p) {
            Some(Hit::Go) => {
                self.give();
            }
            Some(Hit::Cancel) => self.action = Some(ViewerAction::Close),
            None => {}
        }
        self.action.take()
    }

    fn drag(&mut self, p: Point) -> bool {
        self.with_controls(|c, parts| c.drag(parts, p)).is_some_and(|(_, moved)| moved)
    }

    fn release(&mut self) -> bool {
        self.with_controls(|c, parts| c.release(parts)).is_some_and(|(_, changed)| changed)
    }

    fn hover(&mut self, p: Point) -> bool {
        let hover = self.hit(p);
        let changed = hover != self.hover;
        self.hover = hover;
        changed | self.with_controls(|c, parts| c.hover(parts, Some(p)))
    }

    fn command(&mut self, id: &str) -> bool {
        match id {
            "go" => self.give(),
            id if id.starts_with("name:") => {
                self.set_name(&id["name:".len()..]);
                true
            }
            // The field's edit commands (⌘A, ⌘Z, ⇧⌘Z, ⌘X).
            id => self.with_controls(|c, parts| c.command(parts, id)).is_some(),
        }
    }

    fn take_action(&mut self) -> Option<ViewerAction> {
        self.action.take()
    }

    fn in_tab(&self) -> Option<&dyn ui_components::InTab> {
        Some(self)
    }

    fn in_tab_mut(&mut self) -> Option<&mut dyn ui_components::InTab> {
        Some(self)
    }

    fn modal_mut(&mut self) -> Option<&mut dyn ui_components::ModalView> {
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
mod paint;
#[cfg(test)]
#[path = "../../tests/unit/views/rename.rs"]
mod tests;
