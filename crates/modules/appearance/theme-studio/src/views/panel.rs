//! The chosen category's panel: its title and the line saying what it holds, then its
//! sections (each under its header), each a card of rows — a setting's label, the line
//! saying what it does, its control (a swatch with its hex, a segmented choice, pills, a
//! slider with its value in words, a switch, the name's field), "↺" while it differs from the
//! starting theme. While searching, the panel lists what's found across every category.

mod controls;
mod sections;
use crate::views::rows::{BackdropRow, FloatingRow};
use crate::*;
use model::{CARET, INTERFACE, SYNTAX, TokenGroup, keys_of};
use ui_components::ds::Pen;
use ui_components::ds::space;
use ui_components::ds::type_scale;
use ui_components::ds::{ButtonKind, ButtonSpec, button_size};
use ui_components::form::{self, RowSpec};

/// A row's control.
#[derive(Debug, Clone)]
pub(crate) enum Control {
    /// A few short choices, side by side.
    Segmented(Row),
    /// Choices as pills, wrapped under the label (many, or long).
    Pills(Row),
    /// Values in order: a slider, its value said after it.
    Slider(Row),
    /// On / off.
    Switch(Row),
    /// A color (its key): its swatch and hex.
    Swatch(String),
    /// A layer's colors (the layer, its option): a swatch each, "+" / "−".
    Swatches(usize, &'static str),
    /// A corner's icons.
    Icons(Row),
    /// The theme's name.
    Name,
    /// One of the decorations' own settings (a switch for following the system, segments
    /// for the rest).
    Global(model::Global),
}

/// The pills' height and gap (logical pixels).
const PILL_H: f32 = 30.0;
/// A search result under the mouse: its fill's alpha of the text.
const FOUND_HOVER: f32 = 0.04;
const PILL_GAP: f32 = 8.0;
/// The swatch control's width (logical pixels).
const SWATCH_W: f32 = 168.0;

/// Where a row goes and what it is.
pub(crate) struct RowAt<'a> {
    pub col: &'a Column<'a>,
    pub y: f32,
    pub id: Option<SettingId>,
    pub label: String,
    pub detail: Option<String>,
    pub control: Control,
    /// It differs from the starting theme: its "↺" and what that does.
    pub reset: Option<Hit>,
}

impl Studio {
    /// The middle panel: the category (or what the search found), scrolled, clipped.
    pub(crate) fn paint_panel(
        &mut self,
        ctx: &mut ViewerPaint<'_>,
        (input, draft): (&StudioInput, &ThemeDraft),
        base: &ThemeDraft,
    ) {
        let ds = Ctx::new(ctx.palette, ctx.scale);
        let (scene, text, icons) = (&mut *ctx.scene, &mut *ctx.text, ctx.icons);
        let px = |v: f32| ds.px(v);
        let list = self.list;
        let mut pen = Pen { layer: scene.push_layer(Some(list)), text, icons, ds: &ds };
        let (hits, sliders) = (self.hits.len(), self.sliders.len());
        // Twice when a jump from the search waits: once to find its row, once scrolled to it.
        for _ in 0..2 {
            self.headers.clear();
            self.rows_at.clear();
            self.name_field = None;
            self.hits.truncate(hits);
            self.sliders.truncate(sliders);
            pen.layer.quads.clear();
            pen.layer.images.clear();
            pen.layer.glyphs.clear();
            let pad = px(layout::PANEL_PAD);
            let w = (list.size.width - 2.0 * pad).min(px(layout::PANEL_MAX)).max(0.0);
            let col = Column { ds, x0: list.min_x() + pad, w };
            let top = list.min_y() + px(26.0) - self.scrolled().round();
            let mut y = top;
            if !self.query.text().trim().is_empty() {
                y = self.paint_found((&mut pen, &col), (input, draft), y);
            } else {
                y = self.paint_title((&mut pen, &col), y, self.category);
                y = match self.category {
                    Category::General => self.paint_general((&mut pen, &col), (input, draft), y),
                    Category::Interface => {
                        let y = self.paint_tokens((&mut pen, &col), (draft, base), (INTERFACE, y));
                        let y = self.paint_backdrop((&mut pen, &col), (draft, base), y);
                        self.paint_floating((&mut pen, &col), (draft, base), y)
                    }
                    Category::Syntax => {
                        self.paint_tokens((&mut pen, &col), (draft, base), (SYNTAX, y))
                    }
                    Category::Caret => self.paint_caret((&mut pen, &col), (draft, base), y),
                    Category::Effects => self.paint_decorations((&mut pen, &col), (draft, base), y),
                    Category::Options => self.paint_options((&mut pen, &col), (draft, base), y),
                };
            }
            // `top` and `y` are both offset by the scroll; the end keeps the padding below it.
            self.content_h = y - top + px(52.0);
            if !self.finish_jump() {
                break;
            }
        }
        // The name's field, over its row, clipped to the panel.
        if let Some(field) = self.name_field
            && let Some(clip) = field.intersect(&self.list)
        {
            self.name.paint(
                (scene.push_layer(Some(clip)), text),
                (field, self.editing_name()),
                (&t("studio.default_name"), &name_style(&ds)),
            );
        }
    }

    /// A category's title and the line under it; returns where its sections start.
    fn paint_title(
        &mut self,
        (pen, col): (&mut Pen<'_, '_>, &Column<'_>),
        y: f32,
        c: Category,
    ) -> f32 {
        let ds = &col.ds;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let font = ds.ui_font(type_scale::DISPLAY_SM).with_weight(Font::SEMIBOLD);
        let title = pen.text.shape_line(&c.label(), &font);
        draw_text(pen.layer, (&title, (col.x0, ds::optical_baseline(y, px(28.0), &font)), p.text));
        let small = ds.ui_font(type_scale::SECONDARY);
        let mut y = y + px(32.0);
        for line in ds::wrap(pen.text, (&c.detail(), &small), (col.w, 2)) {
            let shaped = pen.text.shape_line(&line, &small);
            draw_text(
                pen.layer,
                (&shaped, (col.x0, ds::optical_baseline(y, px(20.0), &small)), p.text_muted),
            );
            y += px(20.0);
        }
        y + px(space::XL)
    }

    /// A section's header (see `ds::section_header`): the space above it (and below the
    /// section before) unless it's the first; returns where its content starts.
    pub(crate) fn header(
        &mut self,
        (pen, col): (&mut Pen<'_, '_>, &Column<'_>),
        mut y: f32,
        ((id, icon), title): ((&'static str, &str), &str),
    ) -> f32 {
        let ds = &col.ds;
        let space = if self.headers.is_empty() { 0.0 } else { 2.0 * ds.px(ds::SECTION_SPACE) };
        y += space;
        let below = ds::section_header(pen, (col.x0, y, col.w), (icon, title));
        self.headers.push((id, Rect::new((col.x0, y), (col.w, below - y)), space));
        below
    }

    /// Rows in a card: each drawn by `rows` (given where it starts, returning where it
    /// ends), a line between them, the card under them. Returns the y after the card.
    pub(crate) fn group(
        &mut self,
        (pen, col): (&mut Pen<'_, '_>, &Column<'_>),
        (y, count): (f32, usize),
        mut row: impl FnMut(&mut Self, &mut Pen<'_, '_>, usize, f32) -> f32,
    ) -> f32 {
        let ds = &col.ds;
        let at = pen.layer.quads.len();
        let mut bottom = y;
        for i in 0..count {
            if i > 0 {
                form::row_divider((pen.layer, ds), (col.x0, col.x0 + col.w), bottom);
            }
            bottom = row(self, pen, i, bottom);
        }
        if count > 0 {
            let rect = Rect::new((col.x0, y), (col.w, bottom - y));
            pen.layer.quads.insert(at, form::group_quad(ds, rect));
        }
        bottom
    }
}

/// How tall (physical) `labels` are as pills wrapped in `width`.
fn pills_height((text, ds): (&mut TextSystem, &Ctx<'_>), labels: &[String], width: f32) -> f32 {
    let px = |v: f32| ds.px(v);
    let (mut x, mut rows) = (0.0, 1);
    for label in labels {
        let w = ds::choice_width(text, ds, label);
        if x + w > width && x > 0.0 {
            x = 0.0;
            rows += 1;
        }
        x += w + px(PILL_GAP);
    }
    rows as f32 * px(PILL_H) + (rows - 1) as f32 * px(PILL_GAP)
}

/// A group's icon in its section header.
fn group_icon(id: &str) -> &'static str {
    match id {
        "backgrounds" => "layers",
        "text" => "file-text",
        "accent" => "palette",
        "states" => "circle-alert",
        "borders" => "square",
        "keywords" => "braces",
        "literals" => "hash",
        "comments" => "comment",
        "types" => "file-code",
        "variables" => "parameter",
        _ => "tag",
    }
}

/// A theme in miniature (a gallery card's): its window's background, a side panel, the
/// editor with three lines of code in its syntax colors and its accent.
pub(crate) fn paint_thumb((layer, ds): (&mut Layer, &Ctx<'_>), r: Rect, d: &ThemeDraft) {
    let px = |v: f32| ds.px(v);
    let c = |k: &str| draft_color(d, k);
    layer.quad(Quad::filled(r, c("base")).rounded(px(radius::SM)));
    let inset = px(6.0);
    let side = Rect::new(
        (r.min_x() + inset, r.min_y() + inset),
        ((r.size.width * 0.24).round(), r.size.height - 2.0 * inset),
    );
    layer.quad(Quad::filled(side, c("panel")).rounded(px(3.0)));
    for k in 0..3 {
        let bar = Rect::new(
            (side.min_x() + px(space::XS), side.min_y() + px(6.0) + k as f32 * px(8.0)),
            (side.size.width * if k == 1 { 0.5 } else { 0.7 }, px(3.0)),
        );
        layer.quad(Quad::filled(bar, c("muted").with_alpha(0.6)).rounded(px(1.5)));
    }
    let card = Rect::new(
        (side.max_x() + px(5.0), side.min_y()),
        (r.max_x() - inset - side.max_x() - px(5.0), side.size.height),
    );
    layer.quad(Quad::filled(card, c("card")).rounded(px(3.0)));
    let lines: [(&str, f32, &str, f32); 3] = [
        ("syntax.keyword", 0.22, "syntax.function", 0.38),
        ("syntax.type", 0.18, "syntax.string", 0.46),
        ("syntax.variable", 0.3, "syntax.number", 0.12),
    ];
    for (k, (a, aw, b, bw)) in lines.iter().enumerate() {
        let y = card.min_y() + px(space::SM) + k as f32 * px(9.0);
        let x = card.min_x() + px(7.0) + if k == 2 { px(8.0) } else { 0.0 };
        let w = card.size.width - px(14.0);
        layer.quad(
            Quad::filled(Rect::new((x, y), ((w * aw).round(), px(3.5))), c(a)).rounded(px(1.75)),
        );
        layer.quad(
            Quad::filled(
                Rect::new((x + (w * aw).round() + px(space::XS), y), ((w * bw).round(), px(3.5))),
                c(b),
            )
            .rounded(px(1.75)),
        );
    }
    let accent =
        Rect::new((card.max_x() - px(26.0), card.max_y() - px(space::MD)), (px(20.0), px(6.0)));
    layer.quad(Quad::filled(accent, c("accent")).rounded(px(3.0)));
}
