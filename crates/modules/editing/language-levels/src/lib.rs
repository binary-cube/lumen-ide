//! The language version picker, as this module's popover: the app opens it above the status
//! bar's version item (with the versions, the project's and the file's), and gets the choice
//! back as a request ([`AppRequest::SetLevel`]); Esc or a click outside closes it.

mod views;
use std::path::Path;
use std::sync::Arc;

use extensions::{Module, ModuleContext, ModuleError, ModuleId, ModuleManifest};
use kernel::Point;
use ui_components::{
    KeyReach, LEVEL_PICKER_EXTENSION, Viewer, ViewerCursor, ViewerKey, ViewerKind, ViewerProvider,
};

static MANIFEST: ModuleManifest = ModuleManifest {
    id: ModuleId::new_static("editor.language-levels"),
    name: "Language versions",
    description: "The version picker in the status bar: for the project or only for the file",
    depends_on: &[],
    info: extensions::ModuleInfo { icon: "layers", ..extensions::ModuleInfo::BUILT_IN },
};

#[derive(Debug, Default)]
pub struct LanguageLevelsModule;

impl Module for LanguageLevelsModule {
    fn manifest(&self) -> &ModuleManifest {
        &MANIFEST
    }

    fn activate(&self, ctx: &mut ModuleContext<'_>) -> Result<(), ModuleError> {
        ctx.contribute::<Arc<dyn ViewerProvider>>(Arc::new(PickerProvider));
        Ok(())
    }
}

#[derive(Debug)]
struct PickerProvider;

use views::picker::PickerView;

impl ViewerProvider for PickerProvider {
    fn id(&self) -> &'static str {
        "levels.picker"
    }

    fn kind(&self, path: &Path) -> Option<ViewerKind> {
        path.extension().is_some_and(|e| e == LEVEL_PICKER_EXTENSION).then_some(ViewerKind::Replace)
    }

    fn open(&self, _path: &Path) -> std::io::Result<Box<dyn Viewer>> {
        Ok(Box::new(PickerView::default()))
    }
}

#[cfg(test)]
#[path = "../tests/unit/lib.rs"]
mod tests;
