//! Binary files module: a file that isn't text (a video, an archive, an executable…) or is
//! too large to edit opens as a tab saying so — its size, why, and a button to reveal it in
//! the file manager — instead of being read whole into the editor (gigabytes of memory for
//! a video). Only the file's first bytes are read to decide.

use std::path::Path;
use std::sync::Arc;

use document::{TextCheck, probe_text};
use extensions::{Module, ModuleContext, ModuleError, ModuleId, ModuleManifest};
use fs_local::LocalFileSystem;
use ui_components::{Viewer, ViewerKind, ViewerPriority, ViewerProvider};

static MANIFEST: ModuleManifest = ModuleManifest {
    id: ModuleId::new_static("viewer.binary"),
    name: "Binary Files",
    description: "Files that aren't text (videos, archives…) or are too large open as a notice, not in the editor",
    depends_on: &[],
    info: extensions::ModuleInfo { icon: "hash", ..extensions::ModuleInfo::BUILT_IN },
};

#[derive(Debug, Default)]
pub struct BinaryFilesModule;

impl Module for BinaryFilesModule {
    fn manifest(&self) -> &ModuleManifest {
        &MANIFEST
    }

    fn activate(&self, ctx: &mut ModuleContext<'_>) -> Result<(), ModuleError> {
        ctx.contribute::<Arc<dyn ViewerProvider>>(Arc::new(Provider));
        Ok(())
    }
}

#[derive(Debug)]
struct Provider;

impl ViewerProvider for Provider {
    fn id(&self) -> &'static str {
        "binary"
    }

    /// Asked after every other viewer (the images, Markdown, data files): what no one else
    /// shows.
    fn priority(&self) -> ViewerPriority {
        ViewerPriority::Fallback
    }

    /// Reads only the file's start.
    fn kind(&self, path: &Path) -> Option<ViewerKind> {
        match probe_text(path, &LocalFileSystem) {
            Ok(TextCheck::Binary | TextCheck::TooLarge) => Some(ViewerKind::Replace),
            _ => None,
        }
    }

    fn open(&self, path: &Path) -> std::io::Result<Box<dyn Viewer>> {
        let check = probe_text(path, &LocalFileSystem)?;
        let size = workspace::FileSystem::stamp(&LocalFileSystem, path).map_or(0, |(len, _)| len);
        Ok(Box::new(BinaryView::new(path.to_path_buf(), check, size)))
    }
}

// Its texts: `locales/{ro,en}.toml`.
i18n::module_texts!();

mod views;
pub use views::binary_view::BinaryView;

#[cfg(test)]
#[path = "../tests/unit/lib.rs"]
mod tests;
