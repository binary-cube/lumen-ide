//! How the icons look: their style (the line's weight, filled or not), the packs it takes from, an SVG's scale and fills.

use super::*;

/// The set drawn: one of our styles, or a pack (by its place among those registered).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IconLook {
    Style(IconStyle),
    Pack(u8),
}

impl Default for IconLook {
    fn default() -> Self {
        Self::Style(IconStyle::default())
    }
}

impl IconLook {
    /// In a glyph key: a style's index, or a pack's place past the styles.
    pub(super) fn code(self) -> u8 {
        match self {
            Self::Style(style) => style.index(),
            Self::Pack(i) => PACKS_FROM + i,
        }
    }

    pub(super) fn from_code(code: u8) -> Self {
        if code >= PACKS_FROM {
            Self::Pack(code - PACKS_FROM)
        } else {
            Self::Style(IconStyle::from_index(code))
        }
    }
}

/// The looks' codes past our styles' are packs'.
pub(super) const PACKS_FROM: u8 = 16;

/// A style of the icon set: the same drawings, drawn differently.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum IconStyle {
    /// 2px strokes, round caps (the drawings as they are).
    #[default]
    Regular,
    /// 1.5px strokes: airier.
    Light,
    /// 2.5px strokes: firmer.
    Bold,
    /// A soft fill inside the closed shapes.
    Duotone,
    /// Square caps, mitered joins, nearly square corners.
    Sharp,
    /// Drawn as if by hand: lines traced twice, wavering, closed shapes hatched.
    Sketch,
}

impl IconStyle {
    pub const ALL: [IconStyle; 6] = [
        IconStyle::Regular,
        IconStyle::Light,
        IconStyle::Bold,
        IconStyle::Duotone,
        IconStyle::Sharp,
        IconStyle::Sketch,
    ];

    /// The id saved in the settings.
    pub fn id(self) -> &'static str {
        match self {
            IconStyle::Regular => "regular",
            IconStyle::Light => "light",
            IconStyle::Bold => "bold",
            IconStyle::Duotone => "duotone",
            IconStyle::Sharp => "sharp",
            IconStyle::Sketch => "sketch",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        // `lumen`: the regular style's id in settings saved before it was renamed.
        let id = if id == "lumen" { "regular" } else { id };
        Self::ALL.into_iter().find(|s| s.id() == id)
    }

    pub(super) fn index(self) -> u8 {
        Self::ALL.iter().position(|s| *s == self).unwrap_or(0) as u8
    }

    pub(super) fn from_index(i: u8) -> Self {
        Self::ALL.get(usize::from(i)).copied().unwrap_or_default()
    }

    /// The SVG drawn in this style.
    pub fn restyle(self, svg: &str) -> String {
        match self {
            IconStyle::Regular => svg.to_owned(),
            IconStyle::Light => scale_attr(svg, "stroke-width", 0.75),
            IconStyle::Bold => scale_attr(svg, "stroke-width", 1.25),
            IconStyle::Duotone => fill_closed(svg),
            IconStyle::Sharp => {
                let svg = svg
                    .replace("stroke-linecap=\"round\"", "stroke-linecap=\"square\"")
                    .replace("stroke-linejoin=\"round\"", "stroke-linejoin=\"miter\"");
                scale_attr(&scale_attr(&svg, "rx", 0.3), "ry", 0.3)
            }
            IconStyle::Sketch => sketch::sketch(svg).unwrap_or_else(|| svg.to_owned()),
        }
    }
}

/// Every numeric `name="…"` attribute multiplied by `k`.
pub(super) fn scale_attr(svg: &str, name: &str, k: f32) -> String {
    let pattern = format!(" {name}=\"");
    let mut out = String::with_capacity(svg.len());
    let mut rest = svg;
    while let Some(at) = rest.find(&pattern) {
        let start = at + pattern.len();
        out.push_str(&rest[..start]);
        let end = rest[start..].find('"').map_or(rest.len(), |e| start + e);
        match rest[start..end].parse::<f32>() {
            Ok(v) => out.push_str(&format!("{}", (v * k * 100.0).round() / 100.0)),
            Err(_) => out.push_str(&rest[start..end]),
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// A soft fill inside the closed shapes (rectangles, circles, closed paths) without a fill
/// of their own; open strokes (chevrons, lines) stay as they are.
pub(super) fn fill_closed(svg: &str) -> String {
    const FILL: &str = " fill=\"#000\" fill-opacity=\"0.22\"";
    let mut out = String::with_capacity(svg.len() + 64);
    let mut rest = svg;
    while let Some(at) = rest.find('<') {
        out.push_str(&rest[..at]);
        let end = rest[at..].find('>').map_or(rest.len(), |e| at + e + 1);
        let element = &rest[at..end];
        let tag = element[1..].split([' ', '/', '>']).next().unwrap_or("");
        let closed = match tag {
            "rect" | "circle" | "ellipse" | "polygon" => true,
            "path" => element
                .split(" d=\"")
                .nth(1)
                .and_then(|d| d.split('"').next())
                .is_some_and(|d| d.trim_end().ends_with(['z', 'Z'])),
            _ => false,
        };
        if closed && !element.contains(" fill=") {
            out.push('<');
            out.push_str(tag);
            out.push_str(FILL);
            out.push_str(&element[1 + tag.len()..]);
        } else {
            out.push_str(element);
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}
