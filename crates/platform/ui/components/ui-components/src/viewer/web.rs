//! The pages the system's web engine shows over part of a view, and what they tell it.

use super::*;

/// A page the system's web engine shows over part of a view ([`WebView::web_page`]): the
/// app places it at `area` while the view is seen and nothing is open over it, hides it
/// otherwise, and lets it go when the view closes.
#[derive(Debug, Clone, PartialEq)]
pub struct WebPage {
    /// Which page it is (a new id: another page in its place).
    pub id: u128,
    pub source: WebSource,
    /// Where it goes (physical pixels, in the window): set as the view paints.
    pub area: Rect,
    /// Its picture as it is now is wanted (its view falls asleep): told once, by
    /// [`WebEvent::Picture`].
    pub freeze: bool,
    /// Which engine shows it. Another engine for the same view is another page (a new id).
    pub engine: WebEngine,
}

/// The engine a page asks for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum WebEngine {
    /// The app's own while it's there, else the system's (every page that doesn't choose).
    #[default]
    Any,
    /// The app's own only: without it the page isn't made ([`WebEvent::Failed`]).
    Own,
    /// The system's only (even while the app's own is there): without one, not made.
    System,
}

/// What a [`WebPage`] shows.
#[derive(Debug, Clone, PartialEq)]
pub enum WebSource {
    /// HTML given (a response's): shown as it is, no script runs, no link is followed.
    Html(std::sync::Arc<str>),
    /// A trusted app on this computer: the files of `root` (nothing outside it), its scripts
    /// running, no network. `entry`: the page opened first, relative to `root`, with its
    /// query (`index.html?embed=1`). It talks to its view by messages
    /// ([`WebView::web_event`], [`WebView::take_web_sends`]); another root or entry is another
    /// page.
    App { root: std::sync::Arc<std::path::Path>, entry: std::sync::Arc<str> },
    /// A user's page on this computer (a project's file previewed): the files of `root` (none
    /// outside it), what it links to on the network loaded as a browser would, its scripts
    /// running while `scripts`. A link leaving the folder isn't followed: told by
    /// [`WebEvent::OpenLink`]. Another root, entry or `scripts` is another page.
    File { root: std::sync::Arc<std::path::Path>, entry: std::sync::Arc<str>, scripts: bool },
}

/// What an app's page tells its view ([`WebView::web_event`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WebEvent {
    /// A message it sent (`window.ipc.postMessage(text)`).
    Message(String),
    /// A link it wanted opened in a new window: never opened by the engine; the view
    /// decides (a request to open it in the browser, or nothing).
    OpenLink(String),
    /// Its content is drawn (loaded): what the view painted under it while it loaded (a
    /// loader) is covered now, and can stop turning.
    Shown,
    /// It can't be made (no web engine here, none started): it never shows, and the view
    /// says so in its place instead of a loader.
    Failed,
    /// Its picture as it was when asked ([`WebPage::freeze`]), at its own size in pixels —
    /// kept on the GPU until the view releases it; `None`: none could be taken (its page
    /// already gone, or a system's page that can't).
    Picture(Option<render_api::ImageData>),
}
