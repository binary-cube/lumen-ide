//! The layout built off the UI thread: a ~500 KB document takes ~55 ms to lay out again
//! after an edit (~160 ms the first time, release build), too long for a frame. The build
//! runs on a pool of the module's own with a text system of its own (the system's fonts
//! and the app's locale, as the UI's: the same widths), shared by every preview and let go
//! with the last; the layout's caches go with it and come back with the layout. The view
//! keeps drawing the layout it has meanwhile, and the line at its top stays there when the
//! new one is put in place. One build at a time per view: what changed meanwhile is built
//! next, from the latest text.

use kernel::sync::Locked;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, Weak};

use text_layout::TextSystem;
use ui_components::Palette;

use crate::layout::{Caches, Layout, Page};

/// The threads building layouts.
pub const LAYOUT_THREAD: &str = "markdown-layout";

/// A document this small is laid out right away when there's nothing to show yet (no
/// empty frame on opening; ~2 ms).
pub const FIRST_INLINE: usize = 16 * 1024;

/// The text system layouts are shaped with on the workers.
// shared with workers: one text system (its fonts listed once) for every build, each taking
// it whole while it lays out.
pub type LayoutText = Arc<Mutex<TextSystem>>;

/// The layouts' text system: the one alive, or made (the system's fonts listed once per
/// process) if none is.
fn layout_text() -> LayoutText {
    // process-wide: one text system for the layouts, the system's fonts listed once.
    static SHARED: Mutex<Weak<Mutex<TextSystem>>> = Mutex::new(Weak::new());
    let mut shared = SHARED.locked();
    if let Some(text) = shared.upgrade() {
        return text;
    }
    let text = Arc::new(Mutex::new(TextSystem::with_locale(&i18n::locale())));
    *shared = Arc::downgrade(&text);
    text
}

/// The layouts built at once: two (a preview's builds go one at a time; two previews don't
/// wait for each other).
pub const LAYOUT_THREADS: usize = 2;

/// What a layout is built for: the text's version, the width, the scale, how code wraps,
/// the colors.
#[derive(Clone, PartialEq)]
pub struct Want {
    pub version: u64,
    pub width: f32,
    pub scale: f32,
    pub wrap: bool,
    pub palette: Palette,
}

/// A layout built, with the caches it took and the text system it was shaped with.
pub struct Built {
    pub layout: Layout,
    pub caches: Caches,
    pub text: Option<LayoutText>,
}

/// What a build reads: the text, the folder its images are relative to, the folds turned.
pub struct Input {
    pub source: String,
    pub dir: PathBuf,
    pub toggled: HashSet<usize>,
}

/// `input` laid out for `want` with `caches` (given back with the layout), shaped with
/// `text` (or the layouts' own): on the pool, through the preview's model.
pub fn run((want, input): (&Want, &Input), mut caches: Caches, text: Option<LayoutText>) -> Built {
    let text = text.unwrap_or_else(layout_text);
    let layout = {
        let mut system = text.locked();
        let page = Page {
            source: &input.source,
            version: want.version,
            width: want.width,
            scale: want.scale,
            dir: &input.dir,
            toggled: &input.toggled,
        };
        Layout::build(page, &mut caches, (&mut system, &want.palette))
    };
    Built { layout, caches, text: Some(text) }
}
