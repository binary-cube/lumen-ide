//! TeX formulas typeset: the tree `tex` reads, set in boxes TeX's way (simplified) —
//! atoms spaced by their classes, scripts raised and lowered, fractions on the math axis,
//! roots, big operators with their limits, delimiters and matrices grown to what they
//! hold, accents. The symbols are glyphs of the math font the module brings (STIX Two Math,
//! OFL — the same formulas on every system), in a text system of its own: made with the
//! first preview showing a formula, dropped with the last. Glyphs, bars, radicals and
//! delimiters are drawn together into one mask per color (on the render pool).

mod accents;
mod layout;
mod process_wide;
use kernel::sync::Locked;
use std::sync::{Arc, Mutex, Weak};

use kernel::{Point, Rect, Rgba};
use render_api::{GlyphRasterizer, ImageData};
use tex::{Accent, Class, Env, Font as TexFont, Node};
use text_layout::{Font, FontFamily, TextSystem};

use crate::mermaid::scene::{self, Anchor, Line, Prim, Scene, Seg, Text};

/// A formula's ink, whole (its coverage is in the mask).
const OPAQUE: f32 = 1.0;

/// The math font (STIX Two Math 2.13, SIL Open Font License 1.1: `data/STIXTwoMath-OFL.txt`),
/// compressed (xz).
const FONT: &[u8] = include_bytes!("../data/STIXTwoMath-Regular.otf.xz");

/// The math font's text system, shared by every preview showing formulas.
// shared with workers: the formulas' workers shape with it, one at a time.
pub type MathText = Arc<Mutex<TextSystem>>;

/// The math font's text system: the one alive, or made (the font decompressed) if none is.
pub fn math_text() -> MathText {
    let mut shared = process_wide::SHARED.locked();
    if let Some(text) = shared.upgrade() {
        return text;
    }
    let mut font = Vec::with_capacity(900_000);
    let decoded =
        std::io::Read::read_to_end(&mut lzma_rust2::XzReader::new(FONT, false), &mut font);
    let fonts = if decoded.is_ok() { vec![font] } else { Vec::new() };
    let text = Arc::new(Mutex::new(TextSystem::with_fonts(fonts)));
    *shared = Arc::downgrade(&text);
    text
}

/// The math font's family in `text`.
fn family(text: &TextSystem) -> FontFamily {
    text.families().first().map_or(FontFamily::SansSerif, |f| FontFamily::Named(f.as_str().into()))
}

/// A formula set: its scene (diagram pixels from its top left), its baseline's distance
/// from the top and its depth under it, its glyphs and shapes as masks.
pub struct Formula {
    pub scene: Scene,
    pub ascent: f32,
    pub descent: f32,
    /// What it draws: a mask per color (device pixels from its corner).
    pub masks: Vec<crate::tiles::Mask>,
}

/// A formula, or why it isn't one.
pub type Typeset = Result<Arc<Formula>, String>;

/// Sets `source` at `size` (display style: centered blocks, big operators, limits above
/// and below), in `color`, drawn at `scale`, with the math font's `text` system.
pub fn typeset(
    (source, display): (&str, bool),
    (size, color, error): (f32, Rgba, Rgba),
    (text, scale): (&mut TextSystem, f32),
) -> Typeset {
    let nodes = tex::parse(source).map_err(|e| format!("{:?}", e.kind))?;
    let fam = family(text);
    let mut t = Typesetter { text, family: fam, math_font: true, color, error };
    let style = if display { Style::Display } else { Style::Text };
    let b = t.list(&nodes, style, size);
    let ascent = b.asc + 2.0;
    let descent = b.desc + 2.0;
    let mut scene =
        Scene { width: b.w.max(1.0) + 2.0, height: ascent + descent, ..Scene::default() };
    for item in b.items {
        t.emit(&mut scene, item, (1.0, ascent));
    }
    let masks = masks((&scene, scale), (t.text, &t.family));
    Ok(Arc::new(Formula { scene, ascent, descent, masks }))
}

/// The scene at scale `k` as a mask per color: its paths and its glyphs together.
fn masks(
    (scene, k): (&Scene, f32),
    (text, family): (&mut TextSystem, &FontFamily),
) -> Vec<crate::tiles::Mask> {
    let (w, h) =
        ((scene.width * k).ceil().max(1.0) as u32, (scene.height * k).ceil().max(1.0) as u32);
    let mut out = Vec::new();
    for color in colors_of(scene) {
        let Some(mut pixmap) = tiny_skia::Pixmap::new(w, h) else { continue };
        scene::draw_paths(&mut pixmap, (scene, k), Some(color));
        let mut alpha: Vec<u8> = pixmap.pixels().iter().map(|p| p.alpha()).collect();
        for prim in &scene.prims {
            let Prim::Text(t) = prim else { continue };
            if t.color == color {
                cover_glyphs(&mut alpha, (t, k, (w, h)), (text, family));
            }
        }
        let Some((cut, place)) = cut_to_ink(&alpha, (w, h)) else { continue };
        let (cw, ch) = (place.size.width as u32, place.size.height as u32);
        out.push((ImageData::mask((cw, ch), cut, color.with_alpha(OPAQUE)), place));
    }
    out
}

/// The colors a scene is drawn in (its paths' fills and lines, its texts'), each once.
fn colors_of(scene: &Scene) -> Vec<Rgba> {
    let mut colors: Vec<Rgba> = Vec::new();
    let mut add = |c: Rgba| {
        if c.a > 0.0 && !colors.contains(&c) {
            colors.push(c);
        }
    };
    for prim in &scene.prims {
        match prim {
            Prim::Path { fill, line, .. } => {
                if let Some(f) = fill {
                    add(*f);
                }
                if let Some(l) = line {
                    add(l.color);
                }
            }
            Prim::Text(t) => add(t.color),
        }
    }
    colors
}

/// A text's glyphs added to a mask's coverage (`w` by `h`, at scale `k`): coverage over
/// coverage.
fn cover_glyphs(
    alpha: &mut [u8],
    (t, k, (w, h)): (&scene::Text, f32, (u32, u32)),
    (text, family): (&mut TextSystem, &FontFamily),
) {
    let weight = if t.bold { Font::SEMIBOLD } else { Font::NORMAL };
    let font = Font::new(family.clone(), (t.size * k).round().max(1.0))
        .with_weight(weight)
        .with_italic(t.italic);
    let metrics = text.metrics(&font);
    let shaped = text.shape_line(&t.text, &font);
    let x0 = t.at.x * k;
    let baseline = t.at.y * k + (metrics.ascent - metrics.descent) / 2.0;
    for g in &shaped.glyphs {
        let Some(r) = text.rasterize(g.key) else { continue };
        let gx = (x0 + g.x).round() as i32 + r.left;
        let gy = (baseline + g.y).round() as i32 - r.top;
        let color_glyph = r.format == render_api::GlyphFormat::Color;
        for row in 0..r.height as i32 {
            for col in 0..r.width as i32 {
                let (x, y) = (gx + col, gy + row);
                if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
                    continue;
                }
                let i = (row * r.width as i32 + col) as usize;
                let c = if color_glyph { r.data[i * 4 + 3] } else { r.data[i] };
                let o = &mut alpha[(y as u32 * w + x as u32) as usize];
                *o = (f32::from(*o) + f32::from(c) * (1.0 - f32::from(*o) / 255.0))
                    .round()
                    .min(255.0) as u8;
            }
        }
    }
}

/// A mask cut to where it's inked (`w` by `h`): its pixels and its place. `None`: nothing.
fn cut_to_ink(alpha: &[u8], (w, h): (u32, u32)) -> Option<(Vec<u8>, Rect)> {
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for y in 0..h {
        let row = &alpha[(y * w) as usize..((y + 1) * w) as usize];
        if let Some(first) = row.iter().position(|b| *b > 0) {
            let last = row.iter().rposition(|b| *b > 0).unwrap_or(first);
            x0 = x0.min(first as u32);
            x1 = x1.max(last as u32 + 1);
            y0 = y0.min(y);
            y1 = y + 1;
        }
    }
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let (cw, ch) = (x1 - x0, y1 - y0);
    let mut cut = Vec::with_capacity((cw * ch) as usize);
    for y in y0..y1 {
        let start = (y * w + x0) as usize;
        cut.extend_from_slice(&alpha[start..start + cw as usize]);
    }
    Some((cut, Rect::new((x0 as f32, y0 as f32), (cw as f32, ch as f32))))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Style {
    Display,
    Text,
    Script,
    ScriptScript,
}

impl Style {
    fn script(self) -> Self {
        match self {
            Self::Display | Self::Text => Self::Script,
            _ => Self::ScriptScript,
        }
    }

    fn fraction(self) -> Self {
        match self {
            Self::Display => Self::Text,
            Self::Text => Self::Script,
            _ => Self::ScriptScript,
        }
    }

    fn shrink(self, base: f32) -> f32 {
        match self {
            Self::Display | Self::Text => base,
            Self::Script => base * 0.72,
            Self::ScriptScript => base * 0.55,
        }
    }

    fn tight(self) -> bool {
        matches!(self, Self::Script | Self::ScriptScript)
    }
}

/// What a box holds, from its left on its baseline (`y` up).
#[derive(Debug, Clone)]
enum Item {
    Glyph {
        x: f32,
        y: f32,
        text: String,
        size: f32,
        italic: bool,
        bold: bool,
        color: Rgba,
        ui: bool,
    },
    Rule {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        color: Rgba,
    },
    Path {
        x: f32,
        y: f32,
        segs: Vec<Seg>,
        width: f32,
        color: Rgba,
        fill: bool,
    },
}

impl Item {
    fn moved(self, dx: f32, dy: f32) -> Self {
        match self {
            Self::Glyph { x, y, text, size, italic, bold, color, ui } => {
                Self::Glyph { x: x + dx, y: y + dy, text, size, italic, bold, color, ui }
            }
            Self::Rule { x, y, w, h, color } => Self::Rule { x: x + dx, y: y + dy, w, h, color },
            Self::Path { x, y, segs, width, color, fill } => {
                Self::Path { x: x + dx, y: y + dy, segs, width, color, fill }
            }
        }
    }
}

#[derive(Debug, Clone, Default)]
struct Box_ {
    w: f32,
    asc: f32,
    desc: f32,
    items: Vec<Item>,
}

impl Box_ {
    fn add(&mut self, other: Box_, dx: f32, dy: f32) {
        self.asc = self.asc.max(other.asc + dy);
        self.desc = self.desc.max(other.desc - dy);
        self.items.extend(other.items.into_iter().map(|i| i.moved(dx, dy)));
    }
}

struct Typesetter<'a> {
    text: &'a mut TextSystem,
    family: FontFamily,
    math_font: bool,
    color: Rgba,
    error: Rgba,
}

/// The math axis (fraction bars, operators' centers) above the baseline.
fn axis(size: f32) -> f32 {
    size * 0.25
}

fn rule(size: f32) -> f32 {
    (size * 0.055).max(0.8)
}

/// How a run of a formula is set: slanted, heavy.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Face {
    pub italic: bool,
    pub bold: bool,
}

impl Typesetter<'_> {
    fn font(&self, size: f32, Face { italic, bold }: Face) -> Font {
        let family = self.family.clone();
        let weight = if bold { Font::BOLD } else { Font::NORMAL };
        Font::new(family, size * 4.0).with_italic(italic).with_weight(weight)
    }

    fn width(&mut self, s: &str, size: f32, face: Face) -> f32 {
        let font = self.font(size, face);
        self.text.shape_line(s, &font).width / 4.0
    }

    /// A glyph run as a box (its height from the font's size: digits and capitals reach
    /// about 0.7 of it, descenders 0.2).
    fn glyphs(
        &mut self,
        (s, size): (&str, f32),
        (italic, bold): (bool, bool),
        color: Rgba,
    ) -> Box_ {
        let w = self.width(s, size, Face { italic, bold });
        let deep = s.chars().any(|c| {
            "gjpqyβγζημξρφχψ(){}[]|∫∑∏,;ℊ".contains(c)
                || ('\u{1d400}'..='\u{1d7ff}').contains(&c) && "gjpqy".contains(plain(c))
        });
        let tall = s.chars().any(|c| {
            c.is_uppercase()
                || c.is_ascii_digit()
                || "bdfhklt∂∫∑∏(){}[]|ℓ√".contains(c)
                || ('\u{1d400}'..='\u{1d7ff}').contains(&c)
        });
        Box_ {
            w,
            asc: size * if tall { 0.72 } else { 0.52 },
            desc: size * if deep { 0.22 } else { 0.02 },
            items: vec![Item::Glyph {
                x: 0.0,
                y: 0.0,
                text: s.to_owned(),
                size,
                italic,
                bold,
                color,
                ui: false,
            }],
        }
    }

    /// A run of atoms, spaced by their classes.
    fn list(&mut self, nodes: &[Node], style: Style, base: f32) -> Box_ {
        let size = style.shrink(base);
        let mut out = Box_::default();
        let mut previous: Option<Class> = None;
        for node in nodes {
            let mut class = class_of(node);
            // A binary operator with nothing to its left is unary (`-x`).
            if class == Class::Bin
                && matches!(
                    previous,
                    None | Some(Class::Bin | Class::Rel | Class::Open | Class::Punct | Class::Op)
                )
            {
                class = Class::Ord;
            }
            if let Some(p) = previous {
                out.w += spacing(p, class, style) * size;
            }
            let b = self.node(node, style, base);
            let w = b.w;
            out.add(b, out.w, 0.0);
            out.w += w;
            if !matches!(node, Node::Space(_)) {
                previous = Some(class);
            }
        }
        if nodes.is_empty() {
            out.asc = size * 0.5;
        }
        out
    }

    fn node(&mut self, node: &Node, style: Style, base: f32) -> Box_ {
        let size = style.shrink(base);
        match node {
            Node::Symbol { text, class, font } => {
                let (text, italic, bold) = self.styled(text, *font);
                let mut b = self.glyphs((&text, size), (italic, bold), self.color);
                if *class == Class::Op {
                    b.asc = size * 0.75;
                }
                b
            }
            Node::Group(nodes) => self.list(nodes, style, base),
            Node::Text { text, font } => {
                let bold = *font == TexFont::Bold;
                let italic = *font == TexFont::Italic;
                self.glyphs((text, size), (italic, bold), self.color)
            }
            Node::Space(em) => Box_ { w: em * size, ..Box_::default() },
            Node::Error(name) => {
                let mut b = self.glyphs((name, size), (false, false), self.error);
                if let Some(Item::Glyph { ui, .. }) = b.items.first_mut() {
                    *ui = true;
                }
                b.w = self.width(name, size, Face::default());
                b
            }
            Node::Colored { color, body } => {
                let saved = self.color;
                if let Some(c) = diagram_text::mermaid::color(color) {
                    self.color = c;
                }
                let b = self.node(body, style, base);
                self.color = saved;
                b
            }
            Node::Scripts { base: nucleus, sub, sup } => {
                self.scripts(nucleus, (sub.as_deref(), sup.as_deref()), (style, base))
            }
            Node::BigOp { text, symbol, .. } => self.big_op(text, *symbol, (style, base)),
            Node::Frac { num, den, bar, parens, display } => {
                self.fraction((num, den), (*bar, *parens, *display), (style, base))
            }
            Node::Sqrt { index, body } => self.sqrt(index.as_deref(), body, (style, base)),
            Node::Delimited { left, body, right } => {
                let inner = self.list(body, style, base);
                self.fenced(inner, layout::Fences { left, right }, size)
            }
            Node::Matrix { env, rows, align } => self.matrix(*env, (rows, align), (style, base)),
            Node::Accent { accent, body } => self.accent(*accent, body, (style, base)),
        }
    }

    /// A symbol's text in its alphabet (the math font's italic, double-struck… letters).
    fn styled(&self, text: &str, font: TexFont) -> (String, bool, bool) {
        let real = self.math_font;
        match font {
            TexFont::Italic if real => {
                (text.chars().map(|c| alphabet(c, 0)).collect(), false, false)
            }
            TexFont::Italic => (text.to_owned(), text.chars().all(char::is_alphabetic), false),
            TexFont::Roman => (text.to_owned(), false, false),
            TexFont::Bold if real => (text.chars().map(|c| alphabet(c, 1)).collect(), false, false),
            TexFont::Bold => (text.to_owned(), false, true),
            TexFont::BoldItalic if real => {
                (text.chars().map(|c| alphabet(c, 2)).collect(), false, false)
            }
            TexFont::BoldItalic => (text.to_owned(), true, true),
            TexFont::DoubleStruck => (text.chars().map(|c| alphabet(c, 3)).collect(), false, false),
            TexFont::Script => (text.chars().map(|c| alphabet(c, 4)).collect(), false, false),
            TexFont::Fraktur => (text.chars().map(|c| alphabet(c, 5)).collect(), false, false),
            TexFont::SansSerif => (text.chars().map(|c| alphabet(c, 6)).collect(), false, false),
            TexFont::Monospace => (text.chars().map(|c| alphabet(c, 7)).collect(), false, false),
        }
    }
}

fn class_of(node: &Node) -> Class {
    match node {
        Node::Symbol { class, .. } => *class,
        Node::BigOp { .. } => Class::Op,
        Node::Scripts { base, .. } => class_of(base),
        Node::Delimited { .. } | Node::Frac { .. } | Node::Matrix { .. } => Class::Ord,
        Node::Colored { body, .. } => class_of(body),
        _ => Class::Ord,
    }
}

/// The space between two atoms (ems), by their classes (TeX's table, simplified; less in
/// scripts).
fn spacing(left: Class, right: Class, style: Style) -> f32 {
    let (thin, medium, thick) = (3.0 / 18.0, 4.0 / 18.0, 5.0 / 18.0);
    use Class::*;
    let s = match (left, right) {
        (Op, Ord | Op) | (Ord, Op) | (Close, Op) => thin,
        (Bin, _) | (_, Bin) => medium,
        (Rel, Rel) => 0.0,
        (Rel, _) | (_, Rel) => thick,
        (Punct, _) => thin,
        _ => 0.0,
    };
    if style.tight() && !matches!((left, right), (Op, _) | (_, Op)) { 0.0 } else { s }
}

/// A letter or digit in one of the Mathematical Alphanumeric Symbols' alphabets: 0
/// italic, 1 bold, 2 bold italic, 3 double-struck, 4 script, 5 fraktur, 6 sans-serif, 7
/// monospace (others as they are).
fn alphabet(c: char, which: usize) -> char {
    // The letters Unicode had before (holes in the blocks).
    let special = match (which, c) {
        (0, 'h') => Some('ℎ'),
        (3, 'C') => Some('ℂ'),
        (3, 'H') => Some('ℍ'),
        (3, 'N') => Some('ℕ'),
        (3, 'P') => Some('ℙ'),
        (3, 'Q') => Some('ℚ'),
        (3, 'R') => Some('ℝ'),
        (3, 'Z') => Some('ℤ'),
        (4, 'B') => Some('ℬ'),
        (4, 'E') => Some('ℰ'),
        (4, 'F') => Some('ℱ'),
        (4, 'H') => Some('ℋ'),
        (4, 'I') => Some('ℐ'),
        (4, 'L') => Some('ℒ'),
        (4, 'M') => Some('ℳ'),
        (4, 'R') => Some('ℛ'),
        (4, 'e') => Some('ℯ'),
        (4, 'g') => Some('ℊ'),
        (4, 'o') => Some('ℴ'),
        (5, 'C') => Some('ℭ'),
        (5, 'H') => Some('ℌ'),
        (5, 'I') => Some('ℑ'),
        (5, 'R') => Some('ℜ'),
        (5, 'Z') => Some('ℨ'),
        _ => None,
    };
    if let Some(s) = special {
        return s;
    }
    // Greek in italics (and bold italics).
    if let ('\u{3b1}'..='\u{3c9}', 0 | 2) = (c, which) {
        let base = if which == 0 { 0x1D6FC } else { 0x1D736 };
        return char::from_u32(base + (c as u32 - 0x3B1)).unwrap_or(c);
    }
    if let ('\u{391}'..='\u{3a9}', 0 | 2) = (c, which) {
        let base = if which == 0 { 0x1D6E2 } else { 0x1D71C };
        return char::from_u32(base + (c as u32 - 0x391)).unwrap_or(c);
    }
    let (upper, lower, digits): (u32, u32, Option<u32>) = match which {
        0 => (0x1D434, 0x1D44E, None),
        1 => (0x1D400, 0x1D41A, Some(0x1D7CE)),
        2 => (0x1D468, 0x1D482, None),
        3 => (0x1D538, 0x1D552, Some(0x1D7D8)),
        4 => (0x1D49C, 0x1D4B6, None),
        5 => (0x1D504, 0x1D51E, None),
        6 => (0x1D5A0, 0x1D5BA, Some(0x1D7E2)),
        _ => (0x1D670, 0x1D68A, Some(0x1D7F6)),
    };
    let code = match c {
        'A'..='Z' => Some(upper + (c as u32 - 'A' as u32)),
        'a'..='z' => Some(lower + (c as u32 - 'a' as u32)),
        '0'..='9' => digits.map(|d| d + (c as u32 - '0' as u32)),
        _ => None,
    };
    code.and_then(char::from_u32).unwrap_or(c)
}

/// A math alphanumeric's plain letter (`𝑔` → `g`), for its depth.
fn plain(c: char) -> char {
    let code = c as u32;
    for (upper, lower) in [(0x1D434u32, 0x1D44Eu32), (0x1D400, 0x1D41A), (0x1D468, 0x1D482)] {
        if (lower..lower + 26).contains(&code) {
            return char::from_u32('a' as u32 + code - lower).unwrap_or(c);
        }
        if (upper..upper + 26).contains(&code) {
            return char::from_u32('A' as u32 + code - upper).unwrap_or(c);
        }
    }
    c
}

#[cfg(test)]
#[path = "../tests/unit/math.rs"]
mod tests;
