//! Image module: PNG, JPEG, GIF, WebP, BMP, ICO and SVG files open as
//! images (not as text). The image is a GPU texture: fitted to the panel (or at its
//! real size, if smaller), with zoom, panning, rotation and flipping.
//!
//! Toolbar (top): zoom − / percent / zoom +, fit, 1:1, rotate left /
//! right, flip horizontal / vertical, background (checkerboard / dark / light),
//! save. Keys: `+` `-` `0` (fit) `1` (1:1) `r` / `R` (rotate) `h` `v`
//! (flip) `b` (background); ⌘S saves the transformed image at the original resolution.

mod application;
mod toolbar;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use command_model::{CommandId, CommandSpec};
use extensions::{Module, ModuleContext, ModuleError, ModuleId, ModuleManifest};
use image_decode::Transform;
use kernel::{Point, Rect, Rgba};
use languages::IconSvg;
use render_api::{ImageData, Quad};
use text_layout::Font;
use ui_components::{Painter, Viewer, ViewerAction, ViewerKind, ViewerPaint, ViewerProvider};
use ui_kit::{centered_baseline, draw_text};
use workbench_model::{CommandContribution, ViewAction};

use crate::toolbar::{Tool, Toolbar};
use application::image_file::{ImageFile, ImageMessage, SaveFailure};
use reactive::{Handoff, Seen, Store};
use viewer_image_infra::{ImageDisk, LocalImages};

/// The pool the images are decoded and saved on.
pub(crate) const DECODE_POOL: &str = "image-decode";
/// Its threads: two at a time (many opened at once don't start a thread each).
const DECODE_THREADS: usize = 2;

/// The image files read (the Task Manager's disk column).
static DISK: workbench_model::DiskIo = workbench_model::DiskIo::new();

static MANIFEST: ModuleManifest = ModuleManifest {
    id: ModuleId::new_static("viewer.image"),
    name: "Images",
    description: "Opens images (PNG, JPEG, GIF, WebP, BMP, ICO, SVG) as images, with zoom, rotation, flipping and saving",
    depends_on: &[],
    info: extensions::ModuleInfo { icon: "image", ..extensions::ModuleInfo::BUILT_IN },
};

/// The dark ground under an image (its transparency seen against it).
const DARK_GROUND: Rgba = Rgba::rgb(0x1e1f22);

const ICONS: &[IconSvg] = &[
    IconSvg { name: "img-zoom-in", svg: include_str!("../svg/img-zoom-in.svg") },
    IconSvg { name: "img-zoom-out", svg: include_str!("../svg/img-zoom-out.svg") },
    IconSvg { name: "img-fit", svg: include_str!("../svg/img-fit.svg") },
    IconSvg { name: "img-actual", svg: include_str!("../svg/img-actual.svg") },
    IconSvg { name: "img-rotate-ccw", svg: include_str!("../svg/img-rotate-ccw.svg") },
    IconSvg { name: "img-rotate-cw", svg: include_str!("../svg/img-rotate-cw.svg") },
    IconSvg { name: "img-flip-h", svg: include_str!("../svg/img-flip-h.svg") },
    IconSvg { name: "img-flip-v", svg: include_str!("../svg/img-flip-v.svg") },
    IconSvg { name: "img-background", svg: include_str!("../svg/img-background.svg") },
    IconSvg { name: "img-save", svg: include_str!("../svg/img-save.svg") },
];

#[derive(Debug, Default)]
pub struct ImageViewerModule;

impl Module for ImageViewerModule {
    fn manifest(&self) -> &ModuleManifest {
        &MANIFEST
    }

    fn activate(&self, ctx: &mut ModuleContext<'_>) -> Result<(), ModuleError> {
        kernel::work::limit(DECODE_POOL, DECODE_THREADS);
        // Its threads: their CPU counts on its row in the Task Manager.
        ctx.contribute(workbench_model::ModuleThreads(&["image-decode"]));
        ctx.contribute(workbench_model::ModuleCounters { disk: Some(&DISK), traffic: None });
        for icon in ICONS {
            ctx.contribute(*icon);
        }
        ctx.contribute::<Arc<dyn ViewerProvider>>(Arc::new(ImageProvider));
        for (id, label, shortcuts, action) in ACTIONS {
            ctx.contribute(CommandContribution {
                spec: CommandSpec { id, label, menu: None, shortcuts },
                icon: None,
                handler: Arc::new(ViewAction { view: VIEW, action }),
            });
        }
        Ok(())
    }
}

/// The image's viewer (where its actions' keys work).
const VIEW: &str = "image";

/// The image's actions (remappable; the keys they always had): the command, its label, its
/// keys, what the view is sent.
pub const ACTIONS: [(CommandId, &str, &[&str], &str); 9] = [
    (CommandId("image.zoom_in"), "Zoom In (Image)", &["=", "Shift+="], "zoom_in"),
    (CommandId("image.zoom_out"), "Zoom Out (Image)", &["-", "Shift+-"], "zoom_out"),
    (CommandId("image.fit"), "Fit (Image)", &["0"], "fit"),
    (CommandId("image.actual"), "Actual Size (Image)", &["1"], "actual"),
    (CommandId("image.rotate_right"), "Rotate Right", &["r"], "rotate_right"),
    (CommandId("image.rotate_left"), "Rotate Left", &["Shift+R"], "rotate_left"),
    (CommandId("image.flip_horizontal"), "Flip Horizontally", &["h"], "flip_horizontal"),
    (CommandId("image.flip_vertical"), "Flip Vertically", &["v"], "flip_vertical"),
    (CommandId("image.background"), "Background (Image)", &["b"], "background"),
];

#[derive(Debug)]
struct ImageProvider;

impl ViewerProvider for ImageProvider {
    fn id(&self) -> &'static str {
        VIEW
    }

    fn kind(&self, path: &Path) -> Option<ViewerKind> {
        image_decode::is_image(path).then_some(ViewerKind::Replace)
    }

    /// Only the header is read here: the pixels are decoded when the image is shown.
    fn open(&self, path: &Path) -> std::io::Result<Box<dyn Viewer>> {
        Ok(Box::new(ImageViewer::open(path)?))
    }
}

// Its texts: `locales/{ro,en}.toml`.
i18n::module_texts!();

#[cfg(test)]
#[path = "../tests/unit/lib.rs"]
mod tests;
mod view;
pub(crate) use view::*;
