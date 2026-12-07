//! What a view asks of the app (`ViewerAction`): a request to another module, a job with the host, a view opened, the app's own requests, what's given back to a view made again.

use super::*;

/// What was requested by a click in the viewer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ViewerAction {
    /// A link: an external URL or a path relative to the file.
    OpenLink(String),
    /// Opens a file (absolute path) in the editor, at the given line (0-based).
    OpenAt { path: std::path::PathBuf, line: u32 },
    /// Opens a file (absolute path) at a line and column as written (1-based), when given
    /// (a `file:line:column` link).
    OpenFile { path: std::path::PathBuf, line: Option<u32>, column: Option<u32> },
    /// Opens a file as asked: browsed (its group's provisional tab) or kept, at its place.
    Open(workbench_model::FileOpening),
    /// Replaces lines `lines` (0-based, end inclusive) of file `path` with
    /// `text` (e.g. a declaration edited on the canvas).
    Replace { path: std::path::PathBuf, lines: std::ops::RangeInclusive<u32>, text: String },
    /// A request for the app (what only it can do: themes, the screen).
    Request(AppRequest),
    /// Apply a refactoring's chosen changes (the view's tab closes when it's done).
    ApplyRefactoring(refactor::Plan),
    /// Close the view's tab (Esc in a view that is a step, like a refactoring's preview).
    Close,
    /// Run a command (by id), as from its menu (e.g. a view's Pull / Push buttons).
    RunCommand(String),
    /// Replace file `path`'s whole text (its tab, opened if needed; unsaved, one undo step).
    SetText { path: std::path::PathBuf, text: String },
    /// Write `text` to file `path` as a save from its tab (opened if needed): the tab shows
    /// it and the save is announced like any other (the local history, a remote upload).
    SaveText { path: std::path::PathBuf, text: String },
    /// Open a comparison in a tab named by the second field.
    Compare(Box<diff::CompareInput>, String),
    /// Show a comparison beside the view (in the editor group on its right, split off if
    /// there's none), in place of the one shown there before; the view keeps the focus.
    CompareBeside(Box<diff::CompareInput>, String),
    /// A request to whoever answers it (another module); the answer isn't waited for.
    Ask(Asked),
    /// Open another view in a tab (as `WorkbenchHost::open_view`): the viewer contributed
    /// for its extension, given its data (e.g. a conflicted file's merge).
    OpenView(OpenView),
    /// Work only the host can start (a question to confirm), once the action reaches it.
    WithHost(WithHost),
}

/// Work a view hands to the host through its action (it has no host itself): done once.
/// Compared by identity.
#[derive(Clone)]
pub struct WithHost(WithHostSlot);

type WithHostJob = Box<dyn FnOnce(&mut dyn workbench_model::WorkbenchHost) + Send>;
type WithHostSlot = std::sync::Arc<std::sync::Mutex<Option<WithHostJob>>>;

impl WithHost {
    pub fn once(
        job: impl FnOnce(&mut dyn workbench_model::WorkbenchHost) + Send + 'static,
    ) -> Self {
        Self(std::sync::Arc::new(std::sync::Mutex::new(Some(Box::new(job)))))
    }

    /// Does the work, the first time it's asked.
    pub fn run(&self, host: &mut dyn workbench_model::WorkbenchHost) {
        let job = self.0.locked().take();
        if let Some(job) = job {
            job(host);
        }
    }
}

impl std::fmt::Debug for WithHost {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("WithHost")
    }
}

impl PartialEq for WithHost {
    fn eq(&self, other: &Self) -> bool {
        std::sync::Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for WithHost {}

/// Sends a request made by a view, once it reaches a host.
type AskIt = std::sync::Arc<dyn Fn(&mut dyn workbench_model::WorkbenchHost) + Send + Sync>;

/// A request a view makes through its action (it has no host). Compared by what it asks.
#[derive(Clone)]
pub struct Asked {
    request: std::sync::Arc<dyn std::any::Any + Send + Sync>,
    text: String,
    run: AskIt,
}

impl Asked {
    pub fn new<R>(request: R) -> Self
    where
        R: kernel::Request + Clone + Sync + std::fmt::Debug,
    {
        let text = format!("{request:?}");
        let asked = request.clone();
        let run = move |host: &mut dyn workbench_model::WorkbenchHost| {
            let _ = host.ask(asked.clone());
        };
        Self { request: std::sync::Arc::new(request), text, run: std::sync::Arc::new(run) }
    }

    /// Sent to whoever answers it.
    pub fn send(&self, host: &mut dyn workbench_model::WorkbenchHost) {
        (self.run)(host);
    }

    /// The request, if it's an `R` (what a view's tests look at).
    pub fn request<R: 'static>(&self) -> Option<&R> {
        self.request.downcast_ref()
    }
}

impl std::fmt::Debug for Asked {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.text)
    }
}

impl PartialEq for Asked {
    fn eq(&self, other: &Self) -> bool {
        self.text == other.text
    }
}

impl Eq for Asked {}

/// A view to open in a tab: its title, the extension its viewer is found by, what it's
/// given. Compared by identity (its data is any module's).
#[derive(Clone)]
pub struct OpenView {
    pub title: String,
    pub extension: &'static str,
    pub data: std::sync::Arc<dyn std::any::Any + Send + Sync>,
    /// In a modal over everything instead of a tab.
    pub modal: bool,
    /// Told when no viewer takes it (its module turned off).
    pub unavailable: Option<String>,
}

impl OpenView {
    pub fn new(
        title: impl Into<String>,
        extension: &'static str,
        data: impl std::any::Any + Send + Sync,
    ) -> Self {
        Self::shared(title, extension, std::sync::Arc::new(data))
    }

    /// The same, for data already shared.
    pub fn shared(
        title: impl Into<String>,
        extension: &'static str,
        data: std::sync::Arc<dyn std::any::Any + Send + Sync>,
    ) -> Self {
        Self { title: title.into(), extension, data, modal: false, unavailable: None }
    }

    /// `message` told when no viewer takes it.
    #[must_use]
    pub fn or_tell(mut self, message: impl Into<String>) -> Self {
        self.unavailable = Some(message.into());
        self
    }

    /// The same, in a modal over everything.
    pub fn modal(
        title: impl Into<String>,
        extension: &'static str,
        data: impl std::any::Any + Send + Sync,
    ) -> Self {
        Self { modal: true, ..Self::new(title, extension, data) }
    }
}

impl std::fmt::Debug for OpenView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OpenView")
            .field("title", &self.title)
            .field("extension", &self.extension)
            .finish_non_exhaustive()
    }
}

impl PartialEq for OpenView {
    fn eq(&self, other: &Self) -> bool {
        self.title == other.title
            && self.extension == other.extension
            && self.modal == other.modal
            && std::sync::Arc::ptr_eq(&self.data, &other.data)
    }
}

impl Eq for OpenView {}

/// What a viewer can ask the app for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppRequest {
    /// The eyedropper: a color picked from the screen comes back to the viewer.
    SampleScreen,
    /// The theme being built (its TOML), shown in this window only, not saved.
    PreviewTheme(String),
    /// The configurator closes without saving: the previous theme comes back.
    CancelTheme,
    /// Save the theme (its TOML) for every project, or for the open one.
    SaveTheme { source: String, global: bool },
    /// Show the file in the system's file manager (Finder, Explorer).
    Reveal(std::path::PathBuf),
    /// Open this page (an `.html` file the view wrote) in the system's browser.
    OpenInBrowser(std::path::PathBuf),
    /// Open the project at this folder (asking where, if this window has one).
    OpenProject(std::path::PathBuf),
    /// The system's folder picker (opened at this folder): the chosen one comes back to the
    /// viewer as the command `picked-folder:<path>`.
    PickFolder(Option<std::path::PathBuf>),
    /// The system's file picker (opened at this folder): the chosen file comes back as the
    /// command `picked-file:<path>` — to the side panel that takes it, else to the viewer
    /// (nothing when it's dismissed).
    PickFile(Option<std::path::PathBuf>),
    /// The system's "Save As" dialog, opened at folder `start` with `name` filled in: the
    /// path chosen comes back to the viewer as the command `picked-save:<path>` (nothing
    /// when it's dismissed).
    PickSavePath { start: Option<std::path::PathBuf>, name: String },
    /// Replace `range` of the active file's text with `text`, selected after (one undo step;
    /// the editor gets the keyboard back): e.g. a color picked for a literal.
    ReplaceInActive { range: std::ops::Range<usize>, text: String },
    /// Show this folder in the project tree, expanded.
    ShowFolder(std::path::PathBuf),
    /// Open the settings at this page (its id).
    OpenSettings(String),
    /// Bring this window's project to the front (another of the app's windows).
    FocusProject(u64),
    /// The window takes the whole screen while this bare view is open; left again when it
    /// closes (if it wasn't full screen before).
    FullScreenWhileOpen,
    /// Put this text on the system's clipboard (a grid's rows copied as JSON, from its menu).
    CopyText(String),
    /// The clipboard's text pasted as Paste pastes it (⌘V), into what has the keyboard: the
    /// view asking, its menu having given it the keys (a terminal's Paste row).
    Paste,
    /// Put this picture on the system's clipboard (a diagram copied as an image): its
    /// width, height and straight-alpha RGBA pixels.
    CopyImage { width: usize, height: usize, rgba: std::sync::Arc<Vec<u8>> },
    /// The language version chosen in the level picker (for the project or the file).
    SetLevel(crate::LevelPick),
    /// The answer to "still running — close anyway?" (the closing's question, a module's
    /// modal): the closing waiting on it goes on, waits or stops.
    RunningAnswer(workbench_model::CloseAnswer),
    /// Quit as Quit does (asking what it asks), then put the update staged in this folder
    /// in the app's place and start it again.
    RestartToUpdate(std::path::PathBuf),
    /// The modules chosen in the settings applied now, without leaving the process: the
    /// windows closed as Quit closes them (asking what it asks), then made again from a new
    /// load, each reopening its project.
    ReloadModules,
}

/// Given to a view made again from a saved session ([`Viewer::set_data`]): the project
/// it's in.
#[derive(Clone, Default)]
pub struct Restored {
    pub project: Option<std::path::PathBuf>,
    /// The project's identity (what a view keeps per project, it keeps by this).
    pub id: Option<kernel::ProjectId>,
    /// What it said it needs to be made again ([`Viewer::memento`]).
    pub memento: Option<String>,
    /// The project's queries (a bottom window's view: the files' icons by language).
    pub queries: Option<std::sync::Arc<dyn workbench_model::ProjectQueries>>,
}

impl std::fmt::Debug for Restored {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Restored")
            .field("project", &self.project)
            .field("id", &self.id)
            .field("memento", &self.memento)
            .finish_non_exhaustive()
    }
}
