//! The color picker: a card next to the gutter swatch, with the saturation / brightness
//! square, the hue and alpha bands, the output format (HEX, RGBA, HSLA), the field with
//! the color text (editable) and the Cancel / Apply buttons.
//!
//! Gradients are small textures (generated once per hue / color), stretched on the GPU with
//! linear filtering: a few quads, not thousands.

mod paint;
mod process_wide;
use process_wide::EYEDROPPER;

use code_intelligence::{ColorFormat, ColorProvider};
use kernel::{Point, Rect, Rgba};
use render_api::{ImageData, Layer, Quad, Scene};
use text_layout::TextSystem;
use ui_kit::{TextInput, TextInputStyle};

use crate::anim::Appear;
use crate::ds::{self, Ctx, Elevation, radius};

/// The extension of the color picker's view: the colors module contributes it, the editor
/// opens it (a popover) when a color's swatch is clicked.
pub const PICKER_EXTENSION: &str = "view-color-picker";

/// What the picker is opened with: the swatch it opens next to, the code's color, its
/// format and where it is in the active file's text.
#[derive(Debug, Clone, PartialEq)]
pub struct ColorPick {
    pub anchor: Rect,
    pub color: Rgba,
    pub format: ColorFormat,
    pub range: std::ops::Range<usize>,
}

/// Size of the saturation / brightness square's texture.
const SV_TEXELS: u32 = 64;

/// What was requested.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PickerAction {
    /// Writes the color in the given format.
    Apply(Rgba, ColorFormat),
    Cancel,
    /// The eyedropper button: pick a color from the screen (the app starts it and calls
    /// [`ColorPicker::set_color`] with the result).
    Eyedropper,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Drag {
    Sv,
    Hue,
    Alpha,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    Format(usize),
    Eyedropper,
    Cancel,
    Apply,
}

/// The formats' segmented control: its height (logical pixels).
const FORMATS_H: f32 = 28.0;

const FORMATS: [(ColorFormat, &str); 3] =
    [(ColorFormat::Hex, "HEX"), (ColorFormat::Rgb, "RGBA"), (ColorFormat::Hsl, "HSLA")];

#[derive(Debug, Default)]
pub struct ColorPicker {
    open: bool,
    anchor: Rect,
    viewport: Rect,
    scale: f32,
    /// Hue (0..360), saturation, value (HSV), alpha.
    hsva: [f32; 4],
    original: Rgba,
    format: Option<ColorFormat>,
    /// The initial format (a CSS name stays a name unless the format changes).
    initial_format: Option<ColorFormat>,
    input: TextInput,
    input_error: bool,
    drag: Option<Drag>,
    hover: Option<Part>,
    card: Rect,
    sv: Rect,
    hue: Rect,
    alpha: Rect,
    input_rect: Rect,
    /// The hex field has focus (clicked or typed into); otherwise no caret.
    input_focused: bool,
    parts: Vec<(Rect, Part)>,
    sv_image: Option<(u32, ImageData)>,
    hue_image: Option<ImageData>,
    alpha_image: Option<([u8; 3], ImageData)>,
    appear: Appear,
}

impl ColorPicker {
    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn set_viewport(&mut self, viewport: Rect, scale: f32) {
        self.viewport = viewport;
        self.scale = scale;
    }

    /// Appearing (only while open: closed, it's gone at once and moves for nobody).
    pub fn moving(&self) -> bool {
        self.is_open() && self.appear.animating()
    }

    /// Opens the picker next to `anchor`, with the color and its format from the code.
    pub fn open(
        &mut self,
        anchor: Rect,
        (color, format): (Rgba, ColorFormat),
        colors: &dyn ColorProvider,
    ) {
        self.open = true;
        self.input_focused = false;
        self.anchor = anchor;
        self.original = color;
        self.hsva = to_hsva(color);
        self.format = Some(format);
        self.initial_format = Some(format);
        self.drag = None;
        self.hover = None;
        self.sync_input(colors);
        self.appear.start(kernel::anim::look::APPEAR.time);
    }

    /// Whether the platform can pick colors from the screen (set once by the app): every
    /// picker then shows the eyedropper button.
    pub fn enable_eyedropper(available: bool) {
        EYEDROPPER.store(available, std::sync::atomic::Ordering::Relaxed);
    }

    /// A color from elsewhere (the screen eyedropper): it becomes the current color.
    pub fn set_color(&mut self, color: Rgba, colors: &dyn ColorProvider) {
        self.hsva = to_hsva(color);
        self.sync_input(colors);
    }

    pub fn close(&mut self) {
        self.open = false;
        self.drag = None;
        // The gradient textures are rebuilt on the next open.
        self.sv_image = None;
        self.alpha_image = None;
        self.hue_image = None;
    }

    pub fn contains(&self, p: Point) -> bool {
        self.open && self.card.contains(p)
    }

    pub fn color(&self) -> Rgba {
        from_hsva(self.hsva)
    }

    fn format(&self) -> ColorFormat {
        self.format.unwrap_or(ColorFormat::Hex)
    }

    fn sync_input(&mut self, colors: &dyn ColorProvider) {
        let text = colors.format(self.color(), self.format());
        self.input.set_text(&text);
        self.input.select_all();
        self.input_error = false;
    }

    fn apply(&self) -> PickerAction {
        PickerAction::Apply(self.color(), self.format())
    }

    /// Click: inside the card (drag, format, buttons) or outside it. Outside, what was
    /// chosen is kept (applied) — a stray click never loses it; with nothing changed it
    /// just closes. Only Cancel (or Esc) goes back to the original color.
    pub fn mouse_down(&mut self, p: Point, colors: &dyn ColorProvider) -> Option<PickerAction> {
        if !self.open {
            return None;
        }
        self.input_focused = self.input_rect.contains(p);
        if !self.card.contains(p) {
            let changed = self.color().to_rgba8() != self.original.to_rgba8()
                || self.format != self.initial_format;
            return Some(if changed { self.apply() } else { PickerAction::Cancel });
        }
        let grow = |r: Rect, by: f32| {
            Rect::new(
                (r.min_x() - by, r.min_y() - by),
                (r.size.width + 2.0 * by, r.size.height + 2.0 * by),
            )
        };
        let slop = (4.0 * self.scale).round();
        if self.sv.contains(p) {
            self.drag = Some(Drag::Sv);
        } else if grow(self.hue, slop).contains(p) {
            self.drag = Some(Drag::Hue);
        } else if grow(self.alpha, slop).contains(p) {
            self.drag = Some(Drag::Alpha);
        } else if let Some((_, part)) = self.parts.iter().find(|(r, _)| r.contains(p)).copied() {
            return match part {
                Part::Format(i) => {
                    self.format = Some(FORMATS[i].0);
                    self.sync_input(colors);
                    None
                }
                Part::Cancel => Some(PickerAction::Cancel),
                Part::Apply => Some(self.apply()),
                Part::Eyedropper => Some(PickerAction::Eyedropper),
            };
        }
        self.mouse_drag(p, colors);
        None
    }

    /// Drag in the square / bands. `true` if the color changed.
    pub fn mouse_drag(&mut self, p: Point, colors: &dyn ColorProvider) -> bool {
        let Some(drag) = self.drag else { return false };
        let fx = |r: Rect| ((p.x - r.min_x()) / r.size.width.max(1.0)).clamp(0.0, 1.0);
        let fy = |r: Rect| ((p.y - r.min_y()) / r.size.height.max(1.0)).clamp(0.0, 1.0);
        match drag {
            Drag::Sv => {
                self.hsva[1] = fx(self.sv);
                self.hsva[2] = 1.0 - fy(self.sv);
            }
            Drag::Hue => self.hsva[0] = fx(self.hue) * 360.0,
            Drag::Alpha => self.hsva[3] = fx(self.alpha),
        }
        // A CSS name can't hold any color: after a change, hex.
        if self.format == Some(ColorFormat::Named) {
            self.format = Some(ColorFormat::Hex);
        }
        self.sync_input(colors);
        true
    }

    /// A handle is being dragged (after a click in the square or on a band).
    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    pub fn mouse_up(&mut self) -> bool {
        self.drag.take().is_some()
    }

    pub fn hover(&mut self, p: Point) -> bool {
        let hover = self.parts.iter().find(|(r, _)| r.contains(p)).map(|(_, part)| *part);
        let changed = hover != self.hover;
        self.hover = hover;
        changed
    }

    /// Something clickable is under the mouse (buttons, formats, square, bands).
    pub fn over_control(&self, p: Point) -> bool {
        self.parts.iter().any(|(r, _)| r.contains(p))
            || self.sv.contains(p)
            || self.hue.contains(p)
            || self.alpha.contains(p)
    }

    // ─── Text field ───

    pub fn type_text(&mut self, typed: &str, colors: &dyn ColorProvider) {
        self.input_focused = true;
        self.input.insert(typed);
        self.parse_input(colors);
    }

    pub fn backspace(&mut self, colors: &dyn ColorProvider) {
        self.input.backspace(false);
        self.parse_input(colors);
    }

    pub fn move_cursor(&mut self, right: bool, extend: bool) {
        if right {
            self.input.move_right(false, extend);
        } else {
            self.input.move_left(false, extend);
        }
    }

    /// The hex field (for clipboard / select-all routing).
    pub fn input(&self) -> &TextInput {
        &self.input
    }

    pub fn input_mut(&mut self) -> &mut TextInput {
        self.input_focused = true;
        &mut self.input
    }

    pub fn select_all(&mut self) {
        self.input.select_all();
    }

    fn parse_input(&mut self, colors: &dyn ColorProvider) {
        match colors.parse(self.input.text()) {
            Some(literal) => {
                // Hue is kept for grays (where it's undefined).
                let hue = self.hsva[0];
                self.hsva = to_hsva(literal.color);
                if self.hsva[1] == 0.0 {
                    self.hsva[0] = hue;
                }
                self.format = Some(literal.format);
                self.input_error = false;
            }
            None => self.input_error = true,
        }
    }

    /// Enter: apply (if the text is valid).
    pub fn confirm(&self) -> Option<PickerAction> {
        (!self.input_error).then(|| self.apply())
    }

    // ─── Painting ───

    fn sv_texture(&mut self) -> ImageData {
        let key = self.hsva[0].to_bits();
        if let Some((k, image)) = &self.sv_image
            && *k == key
        {
            return image.clone();
        }
        let n = SV_TEXELS;
        let mut pixels = Vec::with_capacity((n * n * 4) as usize);
        for y in 0..n {
            for x in 0..n {
                let c = from_hsva([
                    self.hsva[0],
                    x as f32 / (n - 1) as f32,
                    1.0 - y as f32 / (n - 1) as f32,
                    1.0,
                ]);
                pixels.extend_from_slice(&c.to_rgba8());
            }
        }
        let image = ImageData::new(n, n, pixels);
        self.sv_image = Some((key, image.clone()));
        image
    }

    fn hue_texture(&mut self) -> ImageData {
        self.hue_image
            .get_or_insert_with(|| {
                let n = 128;
                let mut pixels = Vec::with_capacity(n * 4);
                for i in 0..n {
                    let c = from_hsva([i as f32 / (n - 1) as f32 * 360.0, 1.0, 1.0, 1.0]);
                    pixels.extend_from_slice(&c.to_rgba8());
                }
                ImageData::new(n as u32, 1, pixels)
            })
            .clone()
    }

    fn alpha_texture(&mut self) -> ImageData {
        let [r, g, b, _] = from_hsva([self.hsva[0], self.hsva[1], self.hsva[2], 1.0]).to_rgba8();
        if let Some((key, image)) = &self.alpha_image
            && *key == [r, g, b]
        {
            return image.clone();
        }
        let image = ImageData::new(2, 1, vec![r, g, b, 0, r, g, b, 255]);
        self.alpha_image = Some(([r, g, b], image.clone()));
        image
    }
}

/// The card's geometry, shared by the pieces of [`ColorPicker::paint`].
struct Card {
    rect: Rect,
    pad: f32,
    /// The width inside the padding.
    inner_w: f32,
    /// The appearance (0..1), for the images.
    opacity: f32,
}

/// The squares shown under what's transparent, whatever the theme (what everyone reads as
/// "see-through"): white and a light gray.
const CHECKER: (Rgba, Rgba) = (Rgba::rgb(0xffffff), Rgba::rgb(0xd6d6d6));

/// Light and dark squares of `cell` over `r` (behind a translucent color).
fn checkerboard((layer, ctx): (&mut Layer, &Ctx<'_>), r: Rect, cell: f32) {
    layer.quad(Quad::filled(r, ctx.fade(CHECKER.0)));
    let dark = ctx.fade(CHECKER.1);
    let (cols, rows) =
        ((r.size.width / cell).ceil() as usize, (r.size.height / cell).ceil() as usize);
    for row in 0..rows {
        for col in (row % 2..cols).step_by(2) {
            let x = r.min_x() + col as f32 * cell;
            let y = r.min_y() + row as f32 * cell;
            let w = cell.min(r.max_x() - x);
            let h = cell.min(r.max_y() - y);
            layer.quad(Quad::filled(Rect::new((x, y), (w, h)), dark));
        }
    }
}

/// The frame that rounds an image's corners (in the card color) and a thin border.
fn frame((layer, ctx): (&mut Layer, &Ctx<'_>), r: Rect, rad: f32) {
    let edge = ctx.px(3.0);
    let outer = Rect::new(
        (r.min_x() - edge, r.min_y() - edge),
        (r.size.width + 2.0 * edge, r.size.height + 2.0 * edge),
    );
    layer.quad(
        Quad::filled(outer, Rgba::TRANSPARENT)
            .rounded(rad + edge)
            .bordered(edge, ctx.fade(ctx.palette.popup_background)),
    );
    layer.quad(
        Quad::filled(r, Rgba::TRANSPARENT)
            .rounded(rad)
            .bordered(ctx.line(), ctx.fade(ctx.palette.text.with_alpha(0.10))),
    );
}

/// A round handle: white ring with a thin outline, filled with the color.
fn handle((layer, ctx): (&mut Layer, &Ctx<'_>), (center, size): (Point, f32), color: Rgba) {
    let r =
        Rect::new(((center.x - size / 2.0).round(), (center.y - size / 2.0).round()), (size, size));
    let ring = ctx.px(2.5);
    let shadow = Rect::new(
        (r.min_x() - ctx.line(), r.min_y() - ctx.line()),
        (r.size.width + 2.0 * ctx.line(), r.size.height + 2.0 * ctx.line()),
    );
    layer.quad(
        Quad::filled(shadow, ctx.fade(Rgba::BLACK.with_alpha(0.25)))
            .rounded(shadow.size.width / 2.0),
    );
    layer.quad(
        Quad::filled(r, ctx.fade(color)).rounded(size / 2.0).bordered(ring, ctx.fade(Rgba::WHITE)),
    );
}

pub fn to_hsva(c: Rgba) -> [f32; 4] {
    let max = c.r.max(c.g).max(c.b);
    let min = c.r.min(c.g).min(c.b);
    let d = max - min;
    let h = if d == 0.0 {
        0.0
    } else if max == c.r {
        60.0 * ((c.g - c.b) / d).rem_euclid(6.0)
    } else if max == c.g {
        60.0 * ((c.b - c.r) / d + 2.0)
    } else {
        60.0 * ((c.r - c.g) / d + 4.0)
    };
    let s = if max == 0.0 { 0.0 } else { d / max };
    [h, s, max, c.a]
}

pub fn from_hsva([h, s, v, a]: [f32; 4]) -> Rgba {
    let c = v * s;
    let hp = (h.rem_euclid(360.0)) / 60.0;
    let x = c * (1.0 - (hp.rem_euclid(2.0) - 1.0).abs());
    let (r, g, b) = match hp as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    Rgba::new((r + m, g + m, b + m), a)
}

/// An open color picker as a form's control: hit anywhere (outside it, it closes keeping a
/// changed color), its square and strips held while dragged; while open it takes the keys
/// whatever has the focus (which stays with the part under it, theirs again once it
/// closes): its field the text (⇧ ← → selecting, ⌫, ⌘A), ↵ applies, esc gives up. What it
/// asked for is written to `action`; `recolored` is set when the keys or the text changed
/// its color. `colors` reads and writes the color's formats.
pub struct ColorPart<'a> {
    pub picker: &'a mut ColorPicker,
    pub colors: &'a dyn ColorProvider,
    pub action: &'a mut Option<PickerAction>,
    pub recolored: &'a mut bool,
}

impl std::fmt::Debug for ColorPart<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ColorPart").finish_non_exhaustive()
    }
}

impl crate::control::Control for ColorPart<'_> {
    fn hit(&self, _p: Point) -> bool {
        self.picker.is_open()
    }

    fn press(&mut self, p: Point, _clicks: u32) -> crate::control::Press {
        *self.action = self.picker.mouse_down(p, self.colors);
        crate::control::Press::Held
    }

    fn drag(&mut self, p: Point) -> bool {
        self.picker.mouse_drag(p, self.colors)
    }

    fn release(&mut self) -> bool {
        self.picker.mouse_up()
    }

    fn hover(&mut self, p: Option<Point>) -> bool {
        self.picker.hover(p.unwrap_or(crate::control::NOWHERE))
    }

    fn cursor(&self, p: Point) -> Option<crate::ViewerCursor> {
        self.picker.over_control(p).then_some(crate::ViewerCursor::Pointer)
    }

    /// While open it takes the keys over its part (its field, ↵, esc).
    fn captures_keys(&self) -> bool {
        self.picker.is_open()
    }

    fn key(&mut self, key: crate::ViewerKey, reach: crate::KeyReach) -> bool {
        use crate::ViewerKey;
        match key {
            ViewerKey::Escape => *self.action = Some(PickerAction::Cancel),
            // Taken even with nothing to apply yet (a color half typed): never what's behind.
            ViewerKey::Enter => {
                if let Some(action) = self.picker.confirm() {
                    *self.action = Some(action);
                }
            }
            ViewerKey::Backspace => {
                self.picker.backspace(self.colors);
                *self.recolored = true;
            }
            ViewerKey::Left => self.picker.move_cursor(false, reach.extend),
            ViewerKey::Right => self.picker.move_cursor(true, reach.extend),
            _ => return false,
        }
        true
    }

    fn text(&mut self, typed: &str) -> bool {
        self.picker.type_text(typed, self.colors);
        *self.recolored = true;
        true
    }

    fn selected_text(&self) -> Option<String> {
        Some(self.picker.input().selected_text().to_owned()).filter(|s| !s.is_empty())
    }

    fn command(&mut self, id: &str) -> bool {
        if id != "select_all" {
            return false;
        }
        self.picker.select_all();
        true
    }

    // Its appearing frames it asks for itself while it's drawn (`Scene::want_frame`).
}

#[cfg(test)]
#[path = "../tests/unit/color_picker.rs"]
mod tests;
