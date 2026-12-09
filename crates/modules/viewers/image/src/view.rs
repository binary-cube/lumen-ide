//! The image's view: its decoding off the UI thread, its zoom, rotation and background, saving what was turned, what it answers as a viewer.

use super::*;
use ui_components::FileView;
use ui_components::Zoomable;
mod capabilities;
mod paint;

impl ImageViewer {
    /// The viewer of `path`, from its header (its size and format).
    pub(crate) fn open(path: &Path) -> std::io::Result<Self> {
        let disk: Arc<dyn ImageDisk> = Arc::new(LocalImages);
        let bytes = disk.size(path);
        let (original, format) = image_decode::probe(path)?;
        let svg = image_decode::is_svg(path);
        Ok(ImageViewer {
            path: path.to_path_buf(),
            svg,
            file: Store::new(ImageFile::new(disk, path.to_path_buf(), svg)),
            decoded_seen: Seen::new(),
            saved_seen: Seen::new(),
            shown: None,
            thumb: None,
            thumb_shown: None,
            waker: None,
            failed: false,
            original,
            format,
            bytes,
            transform: Transform::default(),
            zoom: None,
            pan: Point::new(0.0, 0.0),
            bounds: Rect::default(),
            scale: 1.0,
            background: Background::Checker,
            toolbar: Toolbar::default(),
            note: ui_components::ds::PassingNote::default(),
            pill: ui_components::ds::PillMotion::default(),
        })
    }
}

/// Its view closed (its tab, the window, the app quitting) while it's written: the save
/// finishes first (never a quit cutting it short), at most [`SAVE_WAIT`].
impl Drop for ImageViewer {
    fn drop(&mut self) {
        if let Some((_, done)) = &self.file.model().saving {
            done.wait(SAVE_WAIT);
        }
    }
}

/// The longest a closing view waits for its save.
pub(crate) const SAVE_WAIT: std::time::Duration = std::time::Duration::from_secs(10);

/// What is visible beneath the image (for transparent areas).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Background {
    Checker,
    Dark,
    Light,
}

/// The image as drawn: decoded at `side` (long side, ≤ the original), with `transform`.
/// Its pixels live only on the GPU (`ImageData::gpu_only`).
pub(crate) struct Shown {
    pub(crate) image: ImageData,
    pub(crate) side: u32,
    pub(crate) transform: Transform,
}

/// The long side of the small copy kept in memory (drawn while the image is decoded).
pub(crate) const THUMB_SIDE: u32 = 160;
/// Below this, an image is never decoded smaller (it's cheap anyway).
pub(crate) const MIN_SIDE: u32 = 512;

/// An SVG is drawn in steps of this many pixels (its long side).
pub(crate) const SVG_STEP: u32 = 64;

/// What a decode needs and asks for: the long side under which the image is blurry, and
/// the one decoded (with room, so zooming in by little doesn't decode again).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Target {
    pub(crate) need: u32,
    pub(crate) ask: u32,
}

pub(crate) struct ImageViewer {
    pub(crate) path: PathBuf,
    /// An SVG: drawn again, as sharp as it's shown, at any zoom.
    pub(crate) svg: bool,
    /// The file: its decodes and saves (its model).
    pub(crate) file: Store<ImageFile>,
    /// What was decoded and how a save ended, taken once each.
    pub(crate) decoded_seen: Seen,
    pub(crate) saved_seen: Seen,
    pub(crate) shown: Option<Shown>,
    /// A small untransformed copy, kept in memory.
    pub(crate) thumb: Option<ImageData>,
    /// The small copy with the current transform.
    pub(crate) thumb_shown: Option<(Transform, ImageData)>,
    /// Wakes the app when a save is done (the paint's).
    pub(crate) waker: Option<Arc<dyn Fn() + Send + Sync>>,
    /// The file couldn't be decoded (not retried on every frame).
    pub(crate) failed: bool,
    pub(crate) original: (u32, u32),
    pub(crate) format: &'static str,
    pub(crate) bytes: u64,
    pub(crate) transform: Transform,
    /// Physical pixels per image pixel; `None` = auto-fit to the panel.
    pub(crate) zoom: Option<f32>,
    /// Offset from the center (physical pixels), when the image is larger than the panel.
    pub(crate) pan: Point,
    pub(crate) bounds: Rect,
    pub(crate) scale: f32,
    pub(crate) background: Background,
    pub(crate) toolbar: Toolbar,
    /// A note over the bottom pill: the save's passes, a failure stays (it should be read).
    pub(crate) note: ui_components::ds::PassingNote,
    /// How the bottom pill moves from one text to the next (its width gliding).
    pub(crate) pill: ui_components::ds::PillMotion,
}

impl ImageViewer {
    /// Original size, after rotation.
    pub(crate) fn size(&self) -> (f32, f32) {
        let (w, h) = self.transform.size(self.original.0.max(1), self.original.1.max(1));
        (w as f32, h as f32)
    }

    /// Automatic zoom: fits the panel, but no larger than the real size (in logical
    /// pixels, so that on Retina screens it does not look half as large).
    pub(crate) fn fit(&self) -> f32 {
        // Room for the toolbar (top) and the info badge (bottom).
        let (mx, my) = (96.0 * self.scale, 150.0 * self.scale);
        let (w, h) = self.size();
        let fit =
            ((self.bounds.size.width - mx) / w).min((self.bounds.size.height - my) / h).max(0.01);
        fit.min(self.scale)
    }

    pub(crate) fn current_zoom(&self) -> f32 {
        self.zoom.unwrap_or_else(|| self.fit())
    }

    /// Where the image is drawn.
    pub(crate) fn rect(&self) -> Rect {
        let z = self.current_zoom();
        let (w, h) = self.size();
        let (w, h) = (w * z, h * z);
        let b = self.bounds;
        let x = b.min_x() + (b.size.width - w) / 2.0 + self.pan.x;
        let y = b.min_y() + (b.size.height - h) / 2.0 + self.pan.y;
        Rect::new((x.round(), y.round()), (w.round(), h.round()))
    }

    /// The offset stays within bounds: the image cannot escape the panel.
    pub(crate) fn clamp_pan(&mut self) {
        let z = self.current_zoom();
        let (w, h) = self.size();
        let max_x = ((w * z - self.bounds.size.width) / 2.0 + 24.0 * self.scale).max(0.0);
        let max_y = ((h * z - self.bounds.size.height) / 2.0 + 24.0 * self.scale).max(0.0);
        self.pan = Point::new(self.pan.x.clamp(-max_x, max_x), self.pan.y.clamp(-max_y, max_y));
    }

    pub(crate) fn center(&self) -> Point {
        Point::new(
            self.bounds.min_x() + self.bounds.size.width / 2.0,
            self.bounds.min_y() + self.bounds.size.height / 2.0,
        )
    }

    /// Changes the transform and recomputes the displayed pixels (only once, not every
    /// frame; the old texture is freed from the GPU on its own).
    pub(crate) fn set_transform(&mut self, transform: Transform) {
        // The pixels are on the GPU only: the transformed image is decoded again (in the
        // background, at the shown size); the small copy is drawn meanwhile.
        self.transform = transform;
        self.pan = Point::new(0.0, 0.0);
        self.note.clear();
    }

    /// The long side to decode at so that the image is sharp at the current zoom. A raster
    /// image: the original halved while that still covers the shown size (so zooming in
    /// decodes again only past each step). An SVG: drawn at the shown size in physical
    /// pixels (a Retina screen's too), a quarter more in steps of [`SVG_STEP`], and drawn
    /// again only once it's shown larger than that. Never more than the decoder's limit.
    pub(crate) fn target_side(&self, rect: Rect) -> Target {
        let max = image_decode::MAX_SIDE;
        let needed = rect.size.width.max(rect.size.height).ceil().max(1.0) as u32;
        if self.svg {
            let ask =
                (needed.saturating_add(needed / 4)).div_ceil(SVG_STEP).saturating_mul(SVG_STEP);
            return Target { need: needed.min(max), ask: ask.clamp(SVG_STEP, max) };
        }
        let full = self.original.0.max(self.original.1).clamp(1, max);
        let mut side = full;
        while side / 2 >= needed && side / 2 >= MIN_SIDE {
            side /= 2;
        }
        Target { need: side, ask: side }
    }

    /// Takes a finished decode, starts the one needed for `rect`, and returns what to draw:
    /// the image, or the small copy while it's decoded (`None`: nothing yet).
    pub(crate) fn image_for(
        &mut self,
        rect: Rect,
        waker: Option<&Arc<dyn Fn() + Send + Sync>>,
    ) -> Option<ImageData> {
        self.file.drain();
        let arrived = if self.decoded_seen.changed(self.file.model().decoded.stamp()) {
            self.file.model().decoded.get().as_ref().and_then(Handoff::take)
        } else {
            None
        };
        if let Some((side, result)) = arrived {
            match result {
                Ok(decoded) => {
                    if self.thumb.is_none() {
                        let (w, h, small) = image_decode::shrink(
                            (decoded.width, decoded.height),
                            &decoded.pixels,
                            THUMB_SIDE,
                        );
                        self.thumb = Some(ImageData::new(w, h, small));
                    }
                    let (w, h, pixels) =
                        self.transform.apply_owned(decoded.width, decoded.height, decoded.pixels);
                    let image = ImageData::gpu_only(w, h, pixels);
                    self.shown = Some(Shown { image, side, transform: self.transform });
                }
                Err(e) => {
                    self.failed = true;
                    self.note.stay(i18n::tr!("image.unreadable", error = e));
                }
            }
            // The decoder's full-size buffers are gone: their pages go back to the system.
            kernel::memory::release_free();
        }
        let target = self.target_side(rect);
        let usable = self
            .shown
            .as_ref()
            .filter(|s| s.transform == self.transform && !s.image.is_lost())
            .map(|s| (s.image.clone(), s.side));
        let sharp = usable.as_ref().is_some_and(|(_, side)| *side >= target.need);
        let asked_enough = self.file.model().decoding.is_some_and(|side| side >= target.need);
        if !sharp && !self.failed && !asked_enough {
            self.decode(target.ask, waker.cloned());
        }
        if let Some((image, _)) = usable {
            return Some(image);
        }
        // The small copy, with the transform (built once per transform).
        if self.thumb_shown.as_ref().is_none_or(|(t, _)| *t != self.transform) {
            let thumb = self.thumb.as_ref()?;
            let (w, h, pixels) =
                thumb.with_pixels(|p| self.transform.apply(thumb.width, thumb.height, p))?;
            self.thumb_shown = Some((self.transform, ImageData::new(w, h, pixels)));
        }
        self.thumb_shown.as_ref().map(|(_, image)| image.clone())
    }

    /// Decodes the image with a long side of `side`, on a background thread; one asked
    /// before it and still queued is let go.
    pub(crate) fn decode(&mut self, side: u32, waker: Option<Arc<dyn Fn() + Send + Sync>>) {
        self.file.set_waker(&waker);
        self.file.send(ImageMessage::Decode(side));
        self.file.drain();
    }

    /// `transform` written to the file (`bytes` long now): the file is the new base, decoded
    /// again from it (a decode of the old one still on its way let go).
    pub(crate) fn saved(&mut self, transform: Transform, bytes: u64) {
        self.original = transform.size(self.original.0, self.original.1);
        self.shown = None;
        self.thumb = None;
        self.thumb_shown = None;
        self.failed = false;
        self.transform = Transform::default();
        self.bytes = bytes;
        self.note.pass(i18n::t("image.saved"), kernel::time::now());
    }

    /// A save that failed, said (an animation or an icon of several sizes: in the user's
    /// language); the turn stays, unsaved.
    pub(crate) fn save_failed(&mut self, failure: &SaveFailure) {
        self.note.stay(if failure.unsupported {
            i18n::t("image.save_several")
        } else {
            i18n::tr!("image.save_failed", error = failure.error.as_str())
        });
    }

    pub(crate) fn run(&mut self, tool: Tool) -> bool {
        match tool {
            Tool::ZoomIn => self.zoom(1.25, self.center()),
            Tool::ZoomOut => self.zoom(0.8, self.center()),
            Tool::Fit => {
                self.zoom = None;
                self.pan = Point::new(0.0, 0.0);
                true
            }
            Tool::Actual => {
                // 1:1 in logical pixels (like the real size on screen).
                let factor = self.scale / self.current_zoom();
                self.zoom(factor, self.center())
            }
            // While a save is written, the image stays as it's being saved.
            Tool::RotateLeft | Tool::RotateRight | Tool::FlipHorizontal | Tool::FlipVertical
                if self.file.model().saving.is_some() =>
            {
                false
            }
            Tool::RotateLeft => {
                self.set_transform(self.transform.rotate(false));
                true
            }
            Tool::RotateRight => {
                self.set_transform(self.transform.rotate(true));
                true
            }
            Tool::FlipHorizontal => {
                self.set_transform(self.transform.flip_horizontal());
                true
            }
            Tool::FlipVertical => {
                self.set_transform(self.transform.flip_vertical());
                true
            }
            Tool::Background => {
                self.background = match self.background {
                    Background::Checker => Background::Dark,
                    Background::Dark => Background::Light,
                    Background::Light => Background::Checker,
                };
                true
            }
            Tool::Save => {
                let _ = self.save();
                true
            }
        }
    }
}

impl Viewer for ImageViewer {
    fn paint(&mut self, mut ctx: ViewerPaint<'_>) {
        self.paint_view(ctx.lend());
        ui_components::Frames {
            moving: self.note.animating(kernel::time::now()),
            at: self.note.next_frame(kernel::time::now()),
            ..Default::default()
        }
        .ask(ctx.scene, "image");
    }

    fn poll(&mut self) -> bool {
        // A save written: the file is the image's new base (or it wasn't: said).
        self.file.drain();
        if self.saved_seen.changed(self.file.model().saved.stamp())
            && let Some((transform, result)) = self.file.model().saved.get().clone()
        {
            match result {
                Ok(bytes) => self.saved(transform, bytes),
                Err(failure) => self.save_failed(&failure),
            }
            return true;
        }
        // A decode in progress woke the app (or will): drawing takes its result.
        self.file.model().decoding.is_some()
    }

    fn scroll(&mut self, dx: f32, dy: f32) -> bool {
        let before = self.pan;
        self.pan = Point::new(self.pan.x - dx, self.pan.y - dy);
        self.clamp_pan();
        self.pan != before
    }

    fn click(&mut self, p: Point) -> Option<ViewerAction> {
        if let Some(tool) = self.toolbar.hit(p) {
            self.run(tool);
        }
        None
    }

    fn hover(&mut self, p: Point) -> bool {
        self.toolbar.hover(p)
    }

    /// Its actions ([`ACTIONS`]).
    fn command(&mut self, id: &str) -> bool {
        let tool = match id {
            "zoom_in" => Tool::ZoomIn,
            "zoom_out" => Tool::ZoomOut,
            "fit" => Tool::Fit,
            "actual" => Tool::Actual,
            "rotate_right" => Tool::RotateRight,
            "rotate_left" => Tool::RotateLeft,
            "flip_horizontal" => Tool::FlipHorizontal,
            "flip_vertical" => Tool::FlipVertical,
            "background" => Tool::Background,
            _ => return false,
        };
        self.run(tool)
    }

    fn file_view(&self) -> Option<&dyn ui_components::FileView> {
        Some(self)
    }

    fn file_view_mut(&mut self) -> Option<&mut dyn ui_components::FileView> {
        Some(self)
    }

    fn upkeep(&self) -> Option<&dyn ui_components::Upkeep> {
        Some(self)
    }

    fn upkeep_mut(&mut self) -> Option<&mut dyn ui_components::Upkeep> {
        Some(self)
    }

    fn zoomable(&self) -> Option<&dyn ui_components::Zoomable> {
        Some(self)
    }

    fn zoomable_mut(&mut self) -> Option<&mut dyn ui_components::Zoomable> {
        Some(self)
    }

    fn pointing(&self) -> Option<&dyn ui_components::Pointing> {
        Some(self)
    }

    fn pointing_mut(&mut self) -> Option<&mut dyn ui_components::Pointing> {
        Some(self)
    }

    fn in_tab(&self) -> Option<&dyn ui_components::InTab> {
        Some(self)
    }
}
