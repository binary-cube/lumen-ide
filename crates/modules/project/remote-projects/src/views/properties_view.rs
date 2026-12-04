//! "Properties…" of files and folders on the server (the module's modal, closed only by ×,
//! Esc or its button), as WinSCP shows them: the icon and the name (several: how many), the
//! location on the server, the size (a folder's: "Unknown" and **Calculate** — measured in
//! the background, a Task Manager operation, stopped by its button, from there or when the
//! dialog closes), the date; the **owner** and the **group** (lists of the server's users and
//! groups, `name [id]`); the permissions as a grid (owner / group / others × read / write /
//! execute, set-UID, set-GID, sticky) and as **octal** (`0755`), each following the other.
//!
//! Several chosen: what they share is shown, what they don't is mixed (a box with a dash, no
//! octal) and stays as each has it unless set.
//!
//! What it shows and waits for is its model ([`PropertiesEdit`]): what the server says is read
//! when the dialog opens (one session from the project's pool), the measure and the change
//! run as the model's work.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use i18n::{t, tr};
use kernel::{Point, Rect};
use reactive::Store;
use remote::properties::{Access, Algo, Bit, Class, Principal, Properties, Special, Tri, shared};
use text_layout::Font;
use ui_components::control::{Control, Controls};
use ui_components::ds::{self, Check, Ctx};
use ui_components::picker::{Picker, PickerColumn, PickerEvent, PickerItem, TableRows};
use ui_components::{
    KeyReach, ModalButton, ModalStatus, Viewer, ViewerAction, ViewerCursor, ViewerKey, ViewerKind,
    ViewerPaint, ViewerProvider,
};
use ui_kit::{TextInput, draw_text};

use crate::application::properties::{Choice, Phase, PropertiesEdit, PropertiesMessage};
#[cfg(feature = "snapshot")]
use crate::application::properties::{Loaded, Place};
#[cfg(feature = "snapshot")]
use remote::application::Measured;
#[cfg(feature = "snapshot")]
use remote::properties::{Accounts, Capabilities};

mod applying;
mod lists;
mod octal;
mod paint;
mod viewer;

pub(crate) mod checksum;

use paint::{HEIGHT, LABEL_W, ROW_H, WIDTH};

/// The extension of the dialog's view.
pub const EXTENSION: &str = "view-remote-properties";

/// What the dialog is opened with: the remote project, what's chosen (relative to its root,
/// `""`: the root), its queries (the files' icons).
#[derive(Clone)]
pub struct PropertiesData {
    pub project: kernel::ProjectId,
    pub paths: Vec<String>,
    pub queries: Option<Arc<dyn workbench_model::ProjectQueries>>,
}

/// The window opened on `paths` of `project`.
pub(crate) fn open(
    host: &mut dyn workbench_model::WorkbenchHost,
    project: kernel::ProjectId,
    paths: Vec<String>,
) -> bool {
    let data = PropertiesData { project, paths, queries: host.queries() };
    host.open_modal(&i18n::t("remote.props_title"), EXTENSION, &data)
}

/// What a view of the module does for "Properties…" on `paths` (its rows).
pub(crate) fn action(project: kernel::ProjectId, paths: Vec<String>) -> ViewerAction {
    ViewerAction::WithHost(ui_components::WithHost::once(move |host| {
        open(host, project, paths);
    }))
}

#[derive(Debug)]
pub(crate) struct PropertiesProvider;

impl ViewerProvider for PropertiesProvider {
    fn id(&self) -> &'static str {
        "remote.properties"
    }

    fn kind(&self, path: &Path) -> Option<ViewerKind> {
        path.extension().is_some_and(|e| e == EXTENSION).then_some(ViewerKind::Replace)
    }

    fn open(&self, _path: &Path) -> std::io::Result<Box<dyn Viewer>> {
        Ok(Box::new(PropertiesView::default()))
    }
}

/// What a list opened from a field chooses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Pick {
    Account(Choice),
    Algo,
}

/// The dialog's tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Tab {
    #[default]
    General,
    Checksum,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hit {
    Tab(Tab),
    Choice(Choice),
    /// The Checksum tab's algorithm field, its button, a row's copy.
    Algo,
    Calculate,
    Copy(usize),
    Bit(Bit),
    Octal,
    Measure,
    Recursive,
    XOnFolders,
    /// Cancel (Close once it's done).
    Close,
    Ok,
    /// From the confirmation back to the edits.
    Back,
    /// Applying stopped.
    Stop,
}

/// The footer's buttons' ids (their clicks come back as commands) and what each does.
const FOOTER: [(&str, Hit); 4] = [
    ("remote.props.ok", Hit::Ok),
    ("remote.props.back", Hit::Back),
    ("remote.props.stop", Hit::Stop),
    ("remote.props.close", Hit::Close),
];

/// The places of its parts (see [`PropertiesView::with_controls`]).
const LIST: usize = 0;
const OCTAL: usize = 1;

#[derive(Default)]
pub struct PropertiesView {
    data: Option<PropertiesData>,
    /// What's chosen, what the server said, the edits, the measure, the change ([`PropertiesEdit`]).
    model: Store<PropertiesEdit>,
    /// The model's edits and what it read, as the octal field and the checksums last took
    /// them; what it told, as last taken.
    seen: (reactive::Generation, reactive::Generation, reactive::Generation),
    octal: TextInput,
    /// Where the octal field was drawn (while it can be edited), from the last paint.
    octal_area: Option<Rect>,
    /// The list open (which), and where its fields are.
    picking: Option<Pick>,
    picker: Picker,
    /// Its controls' state of use (see [`PropertiesView::with_controls`]).
    controls: Controls,
    anchors: Vec<(Pick, Rect)>,
    tab: Tab,
    /// Where the footer starts (the last paint): the tabs' content ends above it.
    footer_top: f32,
    /// The Checksum tab (the chosen files').
    sums: checksum::Checksums,
    notes: Vec<workbench_model::Notification>,
    hits: Vec<(Rect, Hit)>,
    hover: Option<Hit>,
    action: Option<ViewerAction>,
}

impl std::fmt::Debug for PropertiesView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PropertiesView")
            .field("paths", &self.data.as_ref().map(|d| d.paths.len()))
            .finish_non_exhaustive()
    }
}

impl PropertiesView {
    /// The dialog's state.
    fn model(&self) -> &PropertiesEdit {
        self.model.model()
    }

    fn phase(&self) -> &Phase {
        self.model().phase.get()
    }

    /// `message` to the model, applied now; what it gives back taken.
    fn tell(&mut self, message: PropertiesMessage) {
        self.model.send(message);
        self.model.drain();
        self.take_model();
    }

    /// What the model gives back, once each: its edits shown in the octal field, what it
    /// read in the checksums' rows, what it told (the dialog then closes).
    fn take_model(&mut self) {
        let m = self.model.model();
        let (edit, loaded, told) = (m.edit.stamp(), m.loaded.stamp(), m.told.stamp());
        if std::mem::replace(&mut self.seen.0, edit) != edit {
            self.sync_octal();
        }
        if std::mem::replace(&mut self.seen.1, loaded) != loaded {
            let files = self.props().iter().filter(|p| !p.is_dir).map(|p| p.path.clone());
            self.sums = checksum::Checksums::for_files(files);
        }
        if std::mem::replace(&mut self.seen.2, told) != told
            && let Some(note) = self.model().told.get().clone()
        {
            self.notes.push(note);
            self.action = Some(ViewerAction::Close);
        }
    }
    /// Its controls, the topmost first, with their state of use: an open list, the octal
    /// field (its text typed: the boxes follow it).
    fn with_controls<R>(
        &mut self,
        f: impl FnOnce(&mut Controls, &mut [&mut dyn Control]) -> R,
    ) -> R {
        let mut typed = false;
        let answer = {
            let mut octal = octal::OctalField {
                input: &mut self.octal,
                area: self.octal_area,
                editable: matches!(
                    self.model.model().phase.get(),
                    Phase::Editing | Phase::Failed(_)
                ),
                has_mode: self.model.model().edit.get().is_some(),
                typed: &mut typed,
            };
            let mut parts: [&mut dyn Control; 2] = [&mut self.picker, &mut octal];
            f(&mut self.controls, &mut parts)
        };
        if typed {
            self.octal_typed();
        }
        answer
    }

    /// The octal field has the keys.
    fn typing(&self) -> bool {
        self.controls.focused() == Some(OCTAL)
    }

    /// A list opened: it has the keys (its search, its rows).
    fn focus_list(&mut self) {
        self.with_controls(|c, parts| c.focus(parts, Some(LIST)));
    }

    /// What the open list said: done, and the keys go nowhere once it closed.
    fn list_answered(&mut self) {
        let event = self.picker.take_event();
        self.picked(event);
        if !self.picker.is_open() && self.controls.focused() == Some(LIST) {
            self.with_controls(|c, parts| c.focus(parts, None));
        }
    }

    #[cfg(test)]
    pub(crate) fn edit(&self) -> Option<&remote::properties::ModeEdit> {
        self.model().edit.get().as_ref()
    }

    /// The octal field shows the boxes (empty while one is mixed).
    fn sync_octal(&mut self) {
        let edit = self.model().edit.get();
        let text = edit.as_ref().and_then(remote::properties::ModeEdit::octal).unwrap_or_default();
        if self.octal.text() != text {
            self.octal = TextInput::new(&text);
        }
    }

    /// A box clicked.
    pub(crate) fn toggle(&mut self, bit: Bit) {
        self.tell(PropertiesMessage::Toggle(bit));
    }

    /// Octal typed: the boxes follow once it's a mode (the field keeps what's typed).
    pub(crate) fn octal_typed(&mut self) {
        let text = self.octal.text().to_owned();
        self.model.send(PropertiesMessage::Octal(text));
        self.model.drain();
        self.seen.0 = self.model().edit.stamp();
    }

    /// The typed octal isn't a mode (the field marked).
    fn octal_invalid(&self) -> bool {
        PropertiesEdit::octal_invalid(self.octal.text())
    }

    fn props(&self) -> &[Properties] {
        self.model().props()
    }

    /// A row's digest on the clipboard.
    fn copy(&mut self, i: usize) {
        let Some((_, checksum::Sum::Done { sum, .. })) = self.sums.rows().get(i) else { return };
        let request = ui_components::AppRequest::CopyText(sum.hex.clone());
        self.action = Some(ViewerAction::Request(request));
        let note = tr!("remote.props_copied", algo = sum.algo.label());
        self.notes.push(workbench_model::Notification::info(note));
    }

    fn hit(&self, p: Point) -> Option<Hit> {
        self.hits.iter().rev().find(|(r, _)| r.contains(p)).map(|(_, h)| *h)
    }

    /// The title's subject: the one chosen's name (the project's for its root), else how many.
    fn subject(&self) -> String {
        match self.model().paths.get().as_slice() {
            [one] if one.is_empty() => self.model().place.get().name.clone(),
            [one] => one.rsplit('/').next().unwrap_or(one).to_owned(),
            many => tr!("remote.props_items", count = many.len()),
        }
    }

    /// Where the chosen are on the server: their folder (several: theirs, if they share it).
    fn location(&self) -> String {
        let root = self.model().place.get().root.trim_end_matches('/');
        let parents = self.model().paths.get().iter().map(|p| match p.rsplit_once('/') {
            Some((dir, _)) => format!("{root}/{dir}"),
            None if p.is_empty() => root
                .rsplit_once('/')
                .map_or("/".into(), |(d, _)| if d.is_empty() { "/".into() } else { d.to_owned() }),
            None => {
                if root.is_empty() {
                    "/".into()
                } else {
                    root.to_owned()
                }
            }
        });
        shared(parents).unwrap_or_else(|| t("remote.props_mixed"))
    }

    /// The size said: a file's, the files' together, the folders' once measured.
    fn size_text(&self) -> String {
        let props = self.props();
        let files: u64 = props.iter().filter(|p| !p.is_dir).map(|p| p.size).sum();
        let has_files = props.iter().any(|p| !p.is_dir);
        let has_folders = props.iter().any(|p| p.is_dir);
        if *self.model().measuring.get() {
            let so_far = self.model().so_far.lock().map(|m| *m).unwrap_or_default();
            return tr!(
                "remote.props_measuring",
                size = i18n::bytes(files + so_far.bytes),
                files = so_far.files
            );
        }
        match self.model().measured.get() {
            Some(Ok(m)) => tr!(
                "remote.props_measured",
                size = i18n::bytes(files + m.bytes),
                files = m.files + props.iter().filter(|p| !p.is_dir).count() as u64,
                folders = m.folders
            ),
            Some(Err(why)) => tr!("remote.props_measure_failed", why = why.as_str()),
            None if has_folders && has_files => {
                tr!("remote.props_size_and_folders", size = i18n::bytes(files))
            }
            None if has_folders => t("remote.props_size_unknown"),
            None => i18n::bytes(files),
        }
    }

    /// The date said: the one all have, else the newest.
    fn modified_text(&self) -> String {
        let props = self.props();
        let Some(newest) = props.iter().map(|p| p.modified).max() else { return "—".into() };
        if newest <= 0 {
            return "—".into();
        }
        let when = crate::local_time::stamp(newest);
        match shared(props.iter().map(|p| p.modified)) {
            Some(_) => when,
            None => tr!("remote.props_newest", when = when.as_str()),
        }
    }

    /// The header's icon: a folder's, a file's by its language, several's.
    fn icon(&self) -> &'static str {
        match self.props() {
            [one] if one.is_dir => "folder",
            [one] => self.data.as_ref().and_then(|d| d.queries.as_ref()).map_or("file", |q| {
                q.file_icon(one.path.rsplit('/').next().unwrap_or(&one.path)).0
            }),
            _ => "layers",
        }
    }
}

/// The app's `--snapshot` (`REMOTE_PROPS`): the dialog over made-up files (no server).
#[cfg(feature = "snapshot")]
const SAMPLE: &str = "\u{0}sample:";

/// Opens the dialog over a sample: `file` (one), `several` (mixed), `folder` (measured),
/// `list` (the groups' list open), `confirm` (a recursive change asked), `failed` (what the
/// server refused), `checksum` (the Checksum tab, two files computed), `algos` (its
/// algorithms' list open).
#[cfg(feature = "snapshot")]
pub fn snapshot(host: &mut dyn workbench_model::WorkbenchHost, which: &str) -> bool {
    let data = PropertiesData {
        project: kernel::ProjectId::new(),
        paths: vec![format!("{SAMPLE}{which}")],
        queries: host.queries(),
    };
    host.open_modal(&t("remote.props_title"), EXTENSION, &data)
}

#[cfg(feature = "snapshot")]
impl PropertiesView {
    /// The dialog over sample `which` (no server).
    fn sample(&mut self, which: &str) {
        let place = Place {
            root: "/var/www/shop".into(),
            name: "Shop".into(),
            address: "deploy@shop.example.com/var/www/shop".into(),
        };
        let (paths, loaded) = (sample::paths(which), sample::loaded(which));
        self.tell(PropertiesMessage::Sample { place, paths, loaded });
        if which == "list" {
            self.open_list(Choice::Group);
        }
        if matches!(which, "folder" | "confirm" | "failed") {
            let measured = Measured { bytes: 52_428_800, files: 1240, folders: 86 };
            self.tell(PropertiesMessage::Seed(Box::new(move |m, w| {
                m.measured.set(w, Some(Ok(measured)))
            })));
        }
        if which == "confirm" {
            self.tell(PropertiesMessage::Recursive);
            self.tell(PropertiesMessage::XOnFolders);
            self.toggle(Bit::Access(Class::Others, Access::Read));
            self.ok();
        }
        if which == "failed" {
            let refused =
                |p: &str| (p.to_owned(), "the server refused: operation not permitted".to_owned());
            let failed = vec![refused("storage/logs/app.log"), refused("storage/cache")];
            self.tell(PropertiesMessage::Seed(Box::new(move |m, w| {
                m.phase.set(w, Phase::Failed(failed))
            })));
        }
        if which == "algos" {
            self.tab = Tab::Checksum;
            self.open_algos();
        }
        if which == "checksum" {
            use checksum::{Local, Sum};
            self.tab = Tab::Checksum;
            self.sums.choose(Algo::Sha256);
            let done = |hex: &str, on_server, local| Sum::Done {
                sum: remote::properties::Checksum {
                    algo: Algo::Sha256,
                    hex: hex.into(),
                    on_server,
                },
                local,
            };
            self.sums.set(
                0,
                done(
                    "3908c567feda72bc0dbdb2dff040fe0d3470dcd51b942374378a476930dbf6b3",
                    true,
                    Local::Same,
                ),
            );
            self.sums.set(
                1,
                done(
                    "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
                    false,
                    Local::Different,
                ),
            );
        }
    }
}

#[cfg(feature = "snapshot")]
mod sample {
    use super::*;
    use remote::properties::Mode;

    pub fn paths(which: &str) -> Vec<String> {
        match which {
            "several" | "checksum" | "algos" => {
                vec!["public/index.php".into(), "public/app.js".into(), "public/img".into()]
            }
            "folder" | "confirm" | "failed" => vec!["storage".into()],
            _ => vec!["public/index.php".into()],
        }
    }

    pub fn loaded(which: &str) -> Loaded {
        let www = Principal::named("www-data", Some(33));
        let deploy = Principal::named("deploy", Some(1000));
        let props = paths(which)
            .into_iter()
            .enumerate()
            .map(|(i, path)| {
                let is_dir = !path.contains('.');
                Properties {
                    is_dir,
                    size: if is_dir { 4096 } else { 18_432 * (i as u64 + 1) },
                    modified: 1_762_425_000 - i as i64 * 3600,
                    mode: Some(Mode::new(match (is_dir, i) {
                        (true, _) => 0o2775,
                        (false, 0) => 0o644,
                        _ => 0o664,
                    })),
                    owner: Some(if i == 2 { www.clone() } else { deploy.clone() }),
                    group: Some(www.clone()),
                    path,
                }
            })
            .collect();
        Loaded {
            props,
            accounts: Accounts {
                users: vec![deploy, Principal::named("root", Some(0)), www.clone()],
                groups: ["adm", "audio", "backup", "cdrom", "crontab", "deploy", "staff", "sudo"]
                    .iter()
                    .zip([4, 29, 34, 24, 112, 1000, 50, 27])
                    .map(|(n, id)| Principal::named(*n, Some(id)))
                    .chain([www])
                    .collect(),
            },
            caps: Capabilities {
                chmod: true,
                chown: false,
                chgrp: true,
                server_hashes: Vec::new(),
            },
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/views/properties_view.rs"]
mod tests;
