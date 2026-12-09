//! Declarative description of a frame.

use kernel::sync::Locked;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use kernel::{Point, Rect, Rgba};

use crate::{BackdropBlur, Emphasis, FrameWish, GlyphKey};

/// A complete frame. Coordinates are in **physical pixels**, with the origin at the
/// top-left corner of the surface.
///
/// The scene is designed for reuse: [`Scene::reset`] keeps the allocated memory,
/// so in steady state building a frame doesn't allocate.
#[derive(Debug, Clone, Default)]
pub struct Scene {
    pub clear_color: Rgba,
    /// The window's corners rounded by this radius (physical pixels; 0: square): what's
    /// outside them is left transparent, where the surface shows what's behind the window
    /// (Windows: the app rounds its own window, whatever the system does).
    pub window_corners: f32,
    /// The layers drawn before it muted, but in its kept areas ([`Scene::emphasize`]).
    emphasis: Option<Emphasis>,
    layers: Vec<Layer>,
    /// How many layers in `layers` are used in the current frame.
    active: usize,
    /// What the parts drawn in this frame want next (emptied with it).
    wish: FrameWish,
}

impl Scene {
    pub fn new(clear_color: Rgba) -> Self {
        Self {
            clear_color,
            window_corners: 0.0,
            emphasis: None,
            layers: Vec::new(),
            active: 0,
            wish: FrameWish::default(),
        }
    }

    /// Clears the scene for a new frame, keeping the allocated capacity.
    pub fn reset(&mut self, clear_color: Rgba) {
        self.clear_color = clear_color;
        self.window_corners = 0.0;
        self.emphasis = None;
        self.active = 0;
        self.wish.clear();
    }

    /// A part drawn in this frame wants a frame at `at` (now: it moves by itself), `by` its
    /// name: kept only if it's the soonest ([`FrameWish`]).
    pub fn want_frame(&mut self, at: std::time::Instant, by: &'static str) {
        self.wish.want(at, by);
    }

    /// A redraw only at `at` wished by `by` (a blink, a clock: never a movement, nothing to
    /// poll for: [`FrameWish::redraw`]).
    pub fn want_redraw(&mut self, at: std::time::Instant, by: &'static str) {
        self.wish.redraw(at, by);
    }

    /// Frames at a loader's pace wished by `by` while it's drawn (a spinner, a progress
    /// sweeping: work going on, not a movement).
    pub fn want_loader(&mut self, by: &'static str) {
        self.wish.load(by);
    }

    /// What the parts drawn in this frame wished, in the scene or in a layer of it (the app
    /// asks for that frame once it's drawn).
    pub fn frame_wish(&self) -> FrameWish {
        let mut wish = self.wish;
        for layer in self.layers() {
            wish.join(&layer.wish);
        }
        wish
    }

    /// The layers pushed so far muted by `emphasis` (but in its kept areas); those pushed
    /// after it (overlays) are drawn as they are. Once a frame: a second call replaces it.
    /// One that changes nothing (no gray, no dim, no layer under it) is left out.
    pub fn emphasize(&mut self, mut emphasis: Emphasis) {
        emphasis.below = self.active;
        self.emphasis = (emphasis.below > 0 && emphasis.is_visible()).then_some(emphasis);
    }

    /// The frame's emphasis, if any ([`Self::emphasize`]).
    pub fn emphasis(&self) -> Option<&Emphasis> {
        self.emphasis.as_ref()
    }

    /// Adds a new layer on top of the existing ones. `clip` bounds everything drawn in it.
    pub fn push_layer(&mut self, clip: Option<Rect>) -> &mut Layer {
        if self.active == self.layers.len() {
            self.layers.push(Layer::default());
        }
        let layer = &mut self.layers[self.active];
        self.active += 1;
        layer.clip = clip;
        layer.blurs.clear();
        layer.quads.clear();
        layer.images.clear();
        layer.glyphs.clear();
        layer.wish.clear();
        layer
    }

    /// Every layer from `first` on (`layers().len()` before a part drew) clipped to `rect` too:
    /// a part drawn whole, shown only in part (a dock sliding in).
    pub fn clip_from(&mut self, first: usize, rect: Rect) {
        let end = self.active;
        for layer in self.layers.get_mut(first..end).into_iter().flatten() {
            let clipped = match layer.clip {
                Some(clip) => clip
                    .intersect(&rect)
                    .unwrap_or(Rect::new((rect.min_x(), rect.min_y()), (0.0, 0.0))),
                None => rect,
            };
            layer.clip = Some(clipped);
        }
    }

    /// The layer drawn into last (a new one, unclipped, when there's none yet): what a part
    /// draws next goes over everything drawn so far.
    pub fn top_layer(&mut self) -> &mut Layer {
        if self.active == 0 {
            return self.push_layer(None);
        }
        &mut self.layers[self.active - 1]
    }

    /// A layer of the current frame, to draw again in place (a frame where only it
    /// changes: the rest of the scene kept as it was).
    pub fn layer_mut(&mut self, index: usize) -> Option<&mut Layer> {
        self.layers[..self.active].get_mut(index)
    }

    pub fn layers(&self) -> &[Layer] {
        &self.layers[..self.active]
    }

    /// The layers used now from `from` on, to change what was drawn in them (a fade).
    pub(crate) fn layers_since(&mut self, from: usize) -> &mut [Layer] {
        let active = self.active;
        self.layers.get_mut(from.min(active)..active).unwrap_or_default()
    }

    pub fn quad_count(&self) -> usize {
        self.layers.iter().map(|l| l.quads.len()).sum()
    }

    pub fn glyph_count(&self) -> usize {
        self.layers.iter().map(|l| l.glyphs.len()).sum()
    }
}

/// A scene layer. Draw order: layers in the order they were added; within
/// a layer, the backdrop blurs first (what the layers before it drew, blurred), then quads
/// (backgrounds), then images, then glyphs.
#[derive(Debug, Clone, Default)]
pub struct Layer {
    pub clip: Option<Rect>,
    pub blurs: Vec<BackdropBlur>,
    pub quads: Vec<Quad>,
    pub images: Vec<ImageInstance>,
    pub glyphs: Vec<GlyphInstance>,
    /// The frames wished by the parts drawn in it (those that draw in a layer, not the
    /// scene): joined into the scene's ([`Scene::frame_wish`]).
    wish: FrameWish,
}

impl Layer {
    /// A part drawn in this layer wants a frame at `at` (now: it moves by itself), `by` its
    /// name ([`Scene::want_frame`] for one that draws in a layer).
    pub fn want_frame(&mut self, at: std::time::Instant, by: &'static str) {
        self.wish.want(at, by);
    }

    /// A redraw only wished by `by` in this layer ([`Scene::want_redraw`]: a caret's blink).
    pub fn want_redraw(&mut self, at: std::time::Instant, by: &'static str) {
        self.wish.redraw(at, by);
    }

    /// Frames at a loader's pace wished by `by` while it's drawn in this layer
    /// ([`Scene::want_loader`]).
    pub fn want_loader(&mut self, by: &'static str) {
        self.wish.load(by);
    }
}

/// An image's pixels (RGBA8, non-premultiplied — or a [`mask`](Self::mask): one byte of
/// coverage per pixel, drawn in one color), shared: the scene doesn't copy them, and the
/// renderer uploads them to the GPU only once (the key is `id`).
///
/// A [`gpu_only`](Self::gpu_only) image gives up its pixels once they are on the GPU (only
/// the texture holds the image); if the renderer later frees the texture (unused for a
/// while), the image is [lost](Self::is_lost) and its owner decodes it again.
#[derive(Clone)]
pub struct ImageData {
    pub id: u64,
    pub width: u32,
    pub height: u32,
    /// A mask's color (its pixels are coverage, one byte each); `None`: RGBA8 pixels.
    pub tint: Option<crate::Rgba>,
    shared: Arc<Pixels>,
}

struct Pixels {
    /// Its owner gave it up: the renderer frees its texture (a budget kept by the owner).
    released: AtomicBool,
    /// Taken (dropped) after the upload of a `gpu_only` image.
    data: Mutex<Option<Vec<u8>>>,
    gpu_only: bool,
    /// A texture with these pixels exists on the GPU.
    on_gpu: AtomicBool,
    /// Its texture is filled from outside, frame after frame ([`ImageData::live`]).
    live: bool,
    /// The frames put in a live image's texture (each one is drawn again where it shows).
    frames: AtomicU64,
    /// Where a live image's last frames changed it (what a window drawing it must draw
    /// again).
    history: crate::live::FrameHistory,
    /// The bytes a live image's texture takes (set by the importer, 0 once freed).
    live_bytes: AtomicU64,
    /// Its owner doesn't show it for now (a page's popup closed): its texture may go at
    /// the next frame, unshown, not after a while; a frame put in wants it again.
    unwanted: AtomicBool,
    /// Its colors are premultiplied by their alpha (a web engine's frames), not straight.
    premultiplied: bool,
    /// The image its texture is copied from on the GPU, at its first upload (taken then):
    /// a live image's frame kept after its page goes ([`ImageData::copy_of`]).
    copy_of: Mutex<Option<ImageData>>,
    /// Kept on the GPU until its owner releases it, drawn or not (a sleeping view's picture:
    /// nothing could make it again).
    held: bool,
}

impl ImageData {
    /// A new image, with a process-unique `id`; its pixels stay in memory.
    pub fn new(width: u32, height: u32, pixels: Vec<u8>) -> Self {
        Self::make((width, height), pixels, false)
    }

    /// A new image whose pixels are dropped from memory once uploaded to the GPU.
    pub fn gpu_only(width: u32, height: u32, pixels: Vec<u8>) -> Self {
        Self::make((width, height), pixels, true)
    }

    /// An image with no pixels here: its texture is filled on the GPU from outside (a web
    /// page's frames, through the renderer's [`crate::FrameImporter`]), at whatever size its
    /// frames have, their colors premultiplied; drawn once the first frame is in. Kept on
    /// the GPU while it's shown; unshown a while (a page in a tab behind), its texture is
    /// freed: it then has [no frame](Self::has_frame) and its owner asks its engine for one
    /// ([`Self::frame_lost`]). Let go with [`Self::release`].
    pub fn live() -> Self {
        let mut image = Self::make((0, 0), Vec::new(), true);
        if let Some(pixels) = Arc::get_mut(&mut image.shared) {
            pixels.live = true;
            pixels.premultiplied = true;
            pixels.data = Mutex::new(None);
        }
        image
    }

    /// A copy of `source`'s texture as it is now (a live image's last frame), `width` ×
    /// `height` pixels: made on the GPU at the renderer's next frame, drawn or not (its view
    /// may be hidden; `source` must still have its frame then — tried again each frame until
    /// it does, or is released), and kept until it's [released](Self::release).
    pub fn copy_of(source: &ImageData, width: u32, height: u32) -> Self {
        let mut image = Self::make((width, height), Vec::new(), true);
        if let Some(pixels) = Arc::get_mut(&mut image.shared) {
            pixels.data = Mutex::new(None);
            pixels.premultiplied = source.is_premultiplied();
            pixels.copy_of = Mutex::new(Some(source.clone()));
            pixels.held = true;
        }
        pend_copy(image.clone());
        image
    }

    /// `pixels` (RGBA8, `width` × `height`) kept on the GPU until [released](Self::release),
    /// drawn or not (a sleeping view's picture: nothing could make it again); dropped from
    /// memory once uploaded.
    pub fn held(width: u32, height: u32, pixels: Vec<u8>) -> Self {
        let mut image = Self::make((width, height), pixels, true);
        if let Some(shared) = Arc::get_mut(&mut image.shared) {
            shared.held = true;
        }
        image
    }

    /// Kept on the GPU until released ([`Self::copy_of`], [`Self::held`]).
    pub fn is_held(&self) -> bool {
        self.shared.held
    }

    /// The image to copy its texture from, while it hasn't been ([`Self::copy_of`]).
    pub fn copy_source(&self) -> Option<ImageData> {
        self.shared.copy_of.lock().ok().and_then(|s| s.clone())
    }

    /// Its texture was copied: the source let go.
    pub fn copied(&self) {
        if let Ok(mut source) = self.shared.copy_of.lock() {
            *source = None;
        }
        self.shared.on_gpu.store(true, Ordering::Release);
    }

    /// Its colors are premultiplied by their alpha (a live image's), else straight.
    pub fn is_premultiplied(&self) -> bool {
        self.shared.premultiplied
    }

    /// Its texture is filled from outside ([`Self::live`]).
    pub fn is_live(&self) -> bool {
        self.shared.live
    }

    /// A mask: `width * height` bytes of coverage, drawn in `color` (a quarter of an RGBA
    /// image's memory, for what's one color: a diagram's shapes of that color). Its pixels
    /// are dropped once uploaded.
    pub fn mask((width, height): (u32, u32), coverage: Vec<u8>, color: crate::Rgba) -> Self {
        let mut image = Self::make((width, height), coverage, true);
        image.tint = Some(color);
        image
    }

    /// The bytes one of its pixels takes.
    pub fn bytes_per_pixel(&self) -> u64 {
        if self.tint.is_some() { 1 } else { 4 }
    }

    /// Its owner gives it up: the renderer frees its texture at its next frame (it's then
    /// [lost](Self::is_lost)).
    pub fn release(&self) {
        self.shared.released.store(true, Ordering::Release);
    }

    /// Its owner gave it up ([`Self::release`]).
    pub fn released(&self) -> bool {
        self.shared.released.load(Ordering::Acquire)
    }

    fn make((width, height): (u32, u32), pixels: Vec<u8>, gpu_only: bool) -> Self {
        // process-wide: image ids unique within the process.
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            width,
            height,
            tint: None,
            shared: Arc::new(Pixels {
                released: AtomicBool::new(false),
                data: Mutex::new(Some(pixels)),
                gpu_only,
                on_gpu: AtomicBool::new(false),
                live: false,
                frames: AtomicU64::new(0),
                history: crate::live::FrameHistory::default(),
                live_bytes: AtomicU64::new(0),
                unwanted: AtomicBool::new(false),
                premultiplied: false,
                copy_of: Mutex::new(None),
                held: false,
            }),
        }
    }

    /// Runs `f` on the pixels, if they are still in memory.
    pub fn with_pixels<R>(&self, f: impl FnOnce(&[u8]) -> R) -> Option<R> {
        let data = self.shared.data.lock().ok()?;
        data.as_deref().map(f)
    }

    /// The frames its texture was given (a live image's: another frame, drawn again).
    pub fn generation(&self) -> u64 {
        self.shared.frames.load(Ordering::Acquire)
    }

    /// Whether a frame is in its texture (a live image's: one came, and its texture wasn't
    /// freed since).
    pub fn has_frame(&self) -> bool {
        self.generation() > 0 && self.shared.on_gpu.load(Ordering::Acquire)
    }

    /// A live image whose frame was freed (unshown a while): its owner asks its engine to
    /// draw it again before it can show (the engine sends frames only when something
    /// changes).
    pub fn frame_lost(&self) -> bool {
        self.shared.live
            && self.generation() > 0
            && !self.shared.on_gpu.load(Ordering::Acquire)
            && !self.released()
    }

    /// Its owner doesn't show it for now (a page's popup closed): the renderer frees its
    /// texture at its next frame, rather than after a while unshown. A frame put in after
    /// wants it again.
    pub fn let_frame_go(&self) {
        self.shared.unwanted.store(true, Ordering::Release);
    }

    /// Its owner let its frame go ([`Self::let_frame_go`]) and no frame came since.
    pub fn frame_unwanted(&self) -> bool {
        self.shared.unwanted.load(Ordering::Acquire)
    }

    /// The importer put a frame in a live image's texture: where it changed is kept for
    /// the windows drawing it, then the frame counted (in that order: a window seeing the
    /// new count finds where it changed). Sound only from the renderer, under the lock its
    /// textures are kept with, while the texture written is still the image's: told
    /// otherwise, a window would draw a frame that isn't there (or one a freed texture
    /// took with it).
    pub fn frame_copied(&self, copied: crate::CopiedFrame) {
        let next = self.generation() + 1;
        self.shared.history.record(next, &copied);
        self.shared.live_bytes.store(copied.bytes, Ordering::Release);
        self.shared.unwanted.store(false, Ordering::Release);
        self.shared.on_gpu.store(true, Ordering::Release);
        self.shared.frames.store(next, Ordering::Release);
    }

    /// Where a live image's frames after `from` up to `to` changed it, in its frames'
    /// pixels (`None`: all of it, or not known).
    pub(crate) fn changed_between(&self, from: u64, to: u64) -> Option<crate::live::FrameChange> {
        self.shared.history.changed_between(from, to)
    }

    /// The renderer uploaded the pixels: a `gpu_only` image drops them. (A live image's
    /// frames come through [`Self::frame_copied`].)
    pub fn uploaded(&self) {
        self.shared.on_gpu.store(true, Ordering::Release);
        if self.shared.gpu_only
            && let Ok(mut data) = self.shared.data.lock()
            && let Some(pixels) = data.take()
        {
            let large = pixels.len() >= 1 << 20;
            drop(pixels);
            // A large buffer's pages would otherwise stay with the allocator.
            if large {
                kernel::memory::release_free();
            }
        }
    }

    /// The renderer freed the texture.
    pub fn evicted(&self) {
        self.shared.on_gpu.store(false, Ordering::Release);
        self.shared.live_bytes.store(0, Ordering::Release);
    }

    /// Neither in memory nor on the GPU any more: it must be decoded again.
    pub fn is_lost(&self) -> bool {
        !self.shared.on_gpu.load(Ordering::Acquire)
            && self.shared.data.lock().map_or(true, |d| d.is_none())
    }

    /// The bytes held in memory (0 once given up to the GPU).
    pub fn memory(&self) -> usize {
        self.shared.data.lock().ok().and_then(|d| d.as_ref().map(Vec::len)).unwrap_or(0)
    }

    /// The bytes its texture takes on the GPU (RGBA8, or R8 for a mask; a live image's at
    /// its frames' size), while it's there.
    pub fn gpu_memory(&self) -> u64 {
        if self.shared.live {
            return self.shared.live_bytes.load(Ordering::Acquire);
        }
        if self.shared.on_gpu.load(Ordering::Acquire) {
            u64::from(self.width) * u64::from(self.height) * self.bytes_per_pixel()
        } else {
            0
        }
    }
}

/// The copies asked for and not made yet ([`ImageData::copy_of`]): the renderer's next frame
/// makes them.
// process-wide: each renderer takes only its own pages' copies.
static PENDING_COPIES: Mutex<Vec<ImageData>> = Mutex::new(Vec::new());

/// A copy to make at the renderer's next frame (again: its source had no frame yet).
pub fn pend_copy(image: ImageData) {
    PENDING_COPIES.locked().push(image);
}

/// The copies a renderer makes now, taken: those whose source is its own (`owns`), or that
/// have none left, or that were let go (the copy or its source: the renderer drops them,
/// never one kept for ever for a renderer that won't come). The others stay for the
/// renderer holding their source, so two renderers (windows, tests) never take each other's.
/// Cheap when there are none.
pub fn take_pending_copies(owns: impl Fn(&ImageData) -> bool) -> Vec<ImageData> {
    let mut pending = PENDING_COPIES.locked();
    if pending.is_empty() {
        return Vec::new();
    }
    let (mine, others): (Vec<_>, Vec<_>) =
        std::mem::take(&mut *pending).into_iter().partition(|image| {
            image.released()
                || image.copy_source().is_none_or(|source| source.released() || owns(&source))
        });
    *pending = others;
    mine
}

/// The same image: the same id (each made is new).
impl PartialEq for ImageData {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl Eq for ImageData {}

impl std::fmt::Debug for ImageData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ImageData#{} {}x{}", self.id, self.width, self.height)
    }
}

/// An image drawn (scaled) into `bounds`.
#[derive(Debug, Clone)]
pub struct ImageInstance {
    pub image: ImageData,
    pub bounds: Rect,
    pub opacity: f32,
    /// Its corners rounded (as the card it's in: a page's), or square.
    pub corners: ImageCorners,
}

impl ImageInstance {
    /// `image` in `bounds` at `opacity`, its corners square.
    pub fn new(image: ImageData, bounds: Rect, opacity: f32) -> Self {
        Self { image, bounds, opacity, corners: ImageCorners::NONE }
    }
}

/// Which corners of an image are rounded, and by how much (physical pixels): what's past
/// them isn't drawn. By default none (square).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ImageCorners {
    pub radius: f32,
    /// The corners' bits ([`kernel::Corners`]).
    pub which: u8,
}

impl ImageCorners {
    /// Square: every image's but where asked.
    pub const NONE: Self = Self { radius: 0.0, which: 0 };
}

impl Layer {
    /// What the layers before this one drew, blurred by `radius` (physical pixels), shown
    /// in `rect` at `opacity` — under this layer's own primitives. A renderer that can't
    /// blur leaves it out ([`Renderer::backdrop_blur`](crate::Renderer::backdrop_blur)).
    pub fn backdrop_blur(&mut self, rect: Rect, radius: f32, opacity: f32) -> &mut Self {
        if opacity > 0.0 && radius >= 1.0 {
            self.blurs.push(BackdropBlur { rect, radius, opacity, corner: 0.0 });
        }
        self
    }

    pub fn quad(&mut self, quad: Quad) -> &mut Self {
        self.quads.push(quad);
        self
    }

    /// [`Self::backdrop_blur`] with its corners rounded by `corner` (a pane of glass).
    pub fn backdrop_blur_rounded(
        &mut self,
        rect: Rect,
        (radius, opacity): (f32, f32),
        corner: f32,
    ) -> &mut Self {
        if opacity > 0.0 && radius >= 1.0 {
            self.blurs.push(BackdropBlur { rect, radius, opacity, corner });
        }
        self
    }

    pub fn image(&mut self, image: &ImageData, bounds: Rect) -> &mut Self {
        self.images.push(ImageInstance::new(image.clone(), bounds, 1.0));
        self
    }

    /// [`Self::image`] at `opacity` (a fade); nothing at all when it's not seen.
    pub fn image_faded(&mut self, image: &ImageData, bounds: Rect, opacity: f32) -> &mut Self {
        if opacity > 0.001 {
            let opacity = opacity.min(1.0);
            self.images.push(ImageInstance::new(image.clone(), bounds, opacity));
        }
        self
    }

    /// [`Self::image`] with `corners` rounded (a page in a card).
    pub fn image_rounded(
        &mut self,
        image: &ImageData,
        bounds: Rect,
        corners: ImageCorners,
    ) -> &mut Self {
        self.images
            .push(ImageInstance { corners, ..ImageInstance::new(image.clone(), bounds, 1.0) });
        self
    }

    pub fn glyph(&mut self, glyph: GlyphInstance) -> &mut Self {
        self.glyphs.push(glyph);
        self
    }
}

/// Filled rectangle, optionally with rounded corners and an inner border.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quad {
    pub bounds: Rect,
    pub color: Rgba,
    pub corner_radius: f32,
    pub border_width: f32,
    pub border_color: Rgba,
}

impl Quad {
    pub fn filled(bounds: Rect, color: Rgba) -> Self {
        Self {
            bounds,
            color,
            corner_radius: 0.0,
            border_width: 0.0,
            border_color: Rgba::TRANSPARENT,
        }
    }

    pub fn rounded(mut self, radius: f32) -> Self {
        self.corner_radius = radius;
        self
    }

    pub fn bordered(mut self, width: f32, color: Rgba) -> Self {
        self.border_width = width;
        self.border_color = color;
        self
    }
}

/// A glyph to draw. `origin` is the position on the baseline (pen position), aligned
/// to a whole pixel by the text system.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlyphInstance {
    pub key: GlyphKey,
    pub origin: Point,
    pub color: Rgba,
}

#[cfg(test)]
#[path = "../tests/unit/scene.rs"]
mod tests;
