//! The live preview: a window with code, a button and the theme's colors as the draft has them.

use crate::*;
use ui_components::ds::space;
use ui_components::ds::{Pen, ScenePen};

/// The preview: a miniature editor (tabs, gutter, current line, selection, colored
/// code) with the work-in-progress theme's colors.
pub(crate) fn paint_preview(
    pen: &mut ScenePen<'_, '_>,
    (area, draft): (Rect, &ThemeDraft),
    (effects, backdrop): (Option<PreviewEffects<'_>>, bool),
) {
    let ScenePen { scene, text, icons, ds } = pen.lend();
    let ui = Font::new(ds.palette.ui_font.clone(), ds.px(MOCK_FONT));
    let frame = preview_frame(ds, area);
    // The window's background, then its effects (behind the panels), then the rest.
    scene.push_layer(Some(area)).quad(
        Quad::filled(frame, draft_color(draft, "base"))
            .rounded(ds.px(radius::LG))
            .bordered(ds.line(), draft_color(draft, "line")),
    );
    if let Some(e) = effects {
        let inner = Rect::new(
            (frame.min_x() + ds.line(), frame.min_y() + ds.line()),
            (frame.size.width - 2.0 * ds.line(), frame.size.height - 2.0 * ds.line()),
        );
        let layer = scene.push_layer(Some(inner));
        let geometry = ui_components::decorations::Geometry {
            window: inner,
            scale: ds.scale,
            top_inset: 0.0,
            top_bar: 0.0,
            keep_clear: &[],
        };
        let (_, side, card) = preview_rects(ds, area);
        let covered = [card, side];
        let frame = ui_components::decorations::DecorationFrame {
            geometry,
            covered: &covered,
            editor: &covered[..1],
            time: e.time,
            icons: Some(e.icons),
        };
        e.painter.paint(&frame, layer);
    }
    let layer = scene.push_layer(Some(area));
    let card = paint_preview_window(&mut Pen { layer, text, icons, ds }, (area, draft), &ui);
    // Code (clipped to the card edges).
    let layer = scene.push_layer(Some(card));
    paint_preview_code(&mut Pen { layer, text, icons, ds }, card, draft);
    paint_preview_button(&mut Pen { layer, text, icons, ds }, (card, draft), &ui);
    // A sample notification in the window's corner (its colors: the popups').
    let layer = scene.push_layer(Some(area));
    paint_preview_toast(&mut Pen { layer, text, icons, ds }, (area, draft), &ui);
    if backdrop {
        paint_preview_dialog(&mut ScenePen { scene, text, icons, ds }, (area, draft), &ui);
    }
}

/// A dialog over the preview's window, on the draft's backdrop (blurred too, for Glass):
/// shown while its backdrop is being changed.
fn paint_preview_dialog(pen: &mut ScenePen<'_, '_>, (area, draft): (Rect, &ThemeDraft), ui: &Font) {
    let ds = pen.ds;
    let px = |v: f32| ds.px(v);
    let c = |k: &str| draft_color(draft, k);
    let frame = preview_frame(ds, area);
    let inner = Rect::new(
        (frame.min_x() + ds.line(), frame.min_y() + ds.line()),
        (frame.size.width - 2.0 * ds.line(), frame.size.height - 2.0 * ds.line()),
    );
    let style = ui_components::BackdropStyle::resolve(draft.backdrop, c("base"))
        .with_user(Default::default());
    let palette = ui_components::Palette { backdrop: style, ..ds.palette.clone() };
    let ctx = Ctx::new(&palette, ds.scale);
    let layer = pen.scene.push_layer(Some(inner));
    ds::backdrop(layer, &ctx, inner);
    let label = pen.text.shape_line(&t("studio.sample_dialog"), ui);
    let (w, h) =
        ((label.width + px(DIALOG_ROOM)).min(inner.size.width - px(space::XL)), px(DIALOG_H));
    let r = Rect::new(
        (
            (inner.min_x() + (inner.size.width - w) / 2.0).round(),
            (inner.min_y() + (inner.size.height - h) / 2.0).round(),
        ),
        (w, h),
    );
    layer.quad(
        Quad::filled(
            Rect::new((r.min_x(), r.min_y() + px(space::XS)), (w, h)),
            Rgba::BLACK.with_alpha(DIALOG_SHADOW),
        )
        .rounded(px(DIALOG_RADIUS)),
    );
    // Its panel as the draft's floating panels are (frosted over the glass backdrop).
    let glass = ui_components::backdrop::SurfaceStyle::resolve(draft.floating);
    let blurred = style.blur_radius(ds.scale).is_some();
    let fill = if glass.is_glass() && blurred { glass.fill(c("panel")) } else { c("panel") };
    layer.quad(Quad::filled(r, fill).rounded(px(DIALOG_RADIUS)).bordered(ds.line(), c("line")));
    draw_text(
        layer,
        (
            &label,
            ((r.min_x() + (w - label.width) / 2.0).round(), ds::optical_baseline(r.min_y(), h, ui)),
            c("fg"),
        ),
    );
}

/// The effects drawn in the preview: their painter, the time, the app's icons.
pub(crate) struct PreviewEffects<'a> {
    pub painter: &'a mut dyn ui_components::decorations::WindowDecorations,
    pub time: f32,
    pub icons: &'a icons::Icons,
}

/// The preview window's parts in `area`: its frame, its side panel, its editor's card.
fn preview_rects(ds: &Ctx<'_>, area: Rect) -> (Rect, Rect, Rect) {
    let px = |v: f32| ds.px(v);
    let frame = preview_frame(ds, area);
    let side = Rect::new(
        (frame.min_x() + px(space::MD), frame.min_y() + px(space::MD)),
        (px(SIDE_W).min(frame.size.width * 0.32).round(), frame.size.height - px(space::XL)),
    );
    let card = Rect::new(
        (side.max_x() + px(space::MD), side.min_y()),
        (frame.max_x() - side.max_x() - px(space::XL), side.size.height),
    );
    (frame, side, card)
}

/// How opaque the preview's panels and editor are: the draft's effects' glass (the same
/// as the window's, its contrast kept).
fn glass_of(draft: &ThemeDraft) -> (f32, f32) {
    let Some(see) = crate::views::effects::resolved(draft).see_through() else { return (1.0, 1.0) };
    let c = |k: &str| draft_color(draft, k);
    let behind: Vec<(Rgba, f32)> = see.colors.iter().map(|(col, o)| (*col, o.min(1.0))).collect();
    let texts = [
        (c("fg"), ui_components::decorations::TEXT_CONTRAST),
        (c("muted"), ui_components::decorations::MUTED_CONTRAST),
    ];
    let alpha = |card: Rgba| {
        ui_components::decorations::glass_alpha(
            (card, &texts),
            (c("base"), &behind),
            see.card_opacity,
        )
    };
    let panels = alpha(c("panel")).max(alpha(c("card")));
    (panels, if see.editor { alpha(c("card")) } else { 1.0 })
}

/// The preview window's frame in `area`.
fn preview_frame(ds: &Ctx<'_>, area: Rect) -> Rect {
    let pad = ds.px(FRAME_PAD);
    Rect::new(
        (area.min_x() + pad, area.min_y() + pad),
        (area.size.width - 2.0 * pad, area.size.height - 2.0 * pad),
    )
}

/// A sample notification in the preview window's bottom-right corner: a card with the
/// accent's mark and a line of text.
fn paint_preview_toast(pen: &mut Pen<'_, '_>, (area, draft): (Rect, &ThemeDraft), ui: &Font) {
    let ds = pen.ds;
    let px = |v: f32| ds.px(v);
    let c = |k: &str| draft_color(draft, k);
    let label = pen.text.shape_line(&t("studio.sample_toast"), ui);
    let w = label.width + px(TOAST_ROOM);
    let h = px(TOAST_H);
    // Inside the preview's window (its corner, as the app's toasts are): a sample, never
    // taken for the app's own notification.
    let frame = preview_frame(ds, area);
    let r =
        Rect::new((frame.max_x() - px(space::LG) - w, frame.max_y() - px(space::LG) - h), (w, h));
    if r.min_x() < frame.min_x() + px(TOAST_LEAST_X) {
        return;
    }
    pen.layer.quad(
        Quad::filled(
            Rect::new((r.min_x(), r.min_y() + px(SHADOW_DOWN)), (w, h)),
            Rgba::BLACK.with_alpha(TOAST_SHADOW),
        )
        .rounded(px(TOAST_RADIUS)),
    );
    pen.layer
        .quad(Quad::filled(r, c("panel")).rounded(px(TOAST_RADIUS)).bordered(ds.line(), c("line")));
    let d = px(TOAST_DOT);
    pen.layer.quad(
        Quad::filled(
            Rect::new((r.min_x() + px(TOAST_DOT_X), (r.min_y() + (h - d) / 2.0).round()), (d, d)),
            c("accent"),
        )
        .rounded(d / 2.0),
    );
    draw_text(
        pen.layer,
        (&label, (r.min_x() + px(TOAST_TEXT_X), ds::optical_baseline(r.min_y(), h, ui)), c("fg")),
    );
}

/// A token the draft has no color for: a neutral grey, seen in either theme.
const MISSING: Rgba = Rgba::rgb(0x888888);
// The preview: a small window drawn in the theme's colors (logical pixels; tints are the
// alpha of the color they tint).

/// Its text's size, its frame's inset, its side's width.
const MOCK_FONT: f32 = 12.0;
const FRAME_PAD: f32 = 32.0;
const SIDE_W: f32 = 150.0;
/// A dialog: its room besides its label, its height, its corners; its shadow (of black).
const DIALOG_ROOM: f32 = 64.0;
const DIALOG_H: f32 = 64.0;
const DIALOG_RADIUS: f32 = 10.0;
const DIALOG_SHADOW: f32 = 0.2;
/// A toast: its room besides its label, its height, how far left it may go, its shadow's
/// drop, its corners, its dot (its side, its place), its text's start; its shadow (of black).
const TOAST_ROOM: f32 = 44.0;
const TOAST_H: f32 = 36.0;
const TOAST_LEAST_X: f32 = 40.0;
const SHADOW_DOWN: f32 = 3.0;
const TOAST_RADIUS: f32 = 8.0;
const TOAST_DOT: f32 = 8.0;
const TOAST_DOT_X: f32 = 14.0;
const TOAST_TEXT_X: f32 = 30.0;
const TOAST_SHADOW: f32 = 0.18;
/// The side's list: a name's room kept, its first row's top and a row, the chosen row's pill
/// (its start, height, corners; its fill of the accent), its text's start.
const SIDE_TEXT_ROOM: f32 = 22.0;
const SIDE_TOP: f32 = 18.0;
const SIDE_ROW: f32 = 24.0;
const SIDE_PILL_X: f32 = 6.0;
const SIDE_PILL_H: f32 = 22.0;
const SIDE_PILL_RADIUS: f32 = 5.0;
const SIDE_CHOSEN: f32 = 0.18;
const SIDE_TEXT_X: f32 = 14.0;
/// The tabs: the current one's line (its lead, below the card's top, its height), between
/// tabs, the tabs' strip.
const TAB_LEAD: f32 = 6.0;
const TAB_LINE_DOWN: f32 = 34.0;
const TAB_LINE_H: f32 = 2.0;
const TAB_GAP: f32 = 28.0;
const TABS_H: f32 = 36.0;
/// The code: its size, a line, its first line's top, how many lines the card holds, the line
/// numbers' end and the text's start; the current line (of the text's color), a number (of the
/// muted color); a match (inset in its line, corners; of the accent).
const CODE_SIZE: f32 = 13.0;
const CODE_ROW: f32 = 22.0;
const CODE_TOP: f32 = 48.0;
const CODE_LINES: f32 = 11.0;
const NUMBER_END: f32 = 36.0;
const CODE_X: f32 = 52.0;
const CURRENT_LINE: f32 = 0.04;
const NUMBER_INK: f32 = 0.7;
const MATCH_INSET: f32 = 2.0;
const MATCH_RADIUS: f32 = 3.0;
const MATCH_FILL: f32 = 0.25;
/// The button under the code: the room it takes, above the card's bottom, its size, its
/// corners.
const BUTTON_ROOM: f32 = 52.0;
const BUTTON_UP: f32 = 44.0;
const BUTTON_W: f32 = 100.0;
const BUTTON_H: f32 = 28.0;
const BUTTON_RADIUS: f32 = 7.0;

/// A token's color in the draft (grey when it has none).
pub(crate) fn draft_color(draft: &ThemeDraft, key: &str) -> Rgba {
    draft.get(key).unwrap_or(MISSING)
}

/// The preview's window: the background, the sidebar with its files, the editor card and
/// its tabs; returns the card.
pub(crate) fn paint_preview_window(
    pen: &mut Pen<'_, '_>,
    (area, draft): (Rect, &ThemeDraft),
    ui: &Font,
) -> Rect {
    let ds = pen.ds;
    let px = |v: f32| ds.px(v);
    let c = |k: &str| draft_color(draft, k);
    let (_, side, card) = preview_rects(ds, area);
    // Effects shown through the panels (the draft's): the cards let them through, as the
    // window's will.
    let (panels, editor) = glass_of(draft);
    pen.layer.quad(
        Quad::filled(side, c("panel").with_alpha(panels))
            .rounded(px(radius::MD))
            .bordered(ds.line(), c("line")),
    );
    for (i, name) in ["src", "class.php", "index.php", "style.css"].iter().enumerate() {
        // Kept inside the side panel, cut short when narrow.
        let name = ds::ellipsize(pen.text, (name, ui), side.size.width - px(SIDE_TEXT_ROOM));
        let shaped = pen.text.shape_line(&name, ui);
        let y = side.min_y() + px(SIDE_TOP) + i as f32 * px(SIDE_ROW);
        if i == 1 {
            pen.layer.quad(
                Quad::filled(
                    Rect::new(
                        (side.min_x() + px(SIDE_PILL_X), y - px(space::XS)),
                        (side.size.width - px(space::MD), px(SIDE_PILL_H)),
                    ),
                    c("accent").with_alpha(SIDE_CHOSEN),
                )
                .rounded(px(SIDE_PILL_RADIUS)),
            );
        }
        draw_text(
            pen.layer,
            (
                &shaped,
                (side.min_x() + px(SIDE_TEXT_X), y + px(space::MD)),
                if i == 1 { c("fg") } else { c("muted") },
            ),
        );
    }
    pen.layer.quad(
        Quad::filled(card, c("card").with_alpha(editor))
            .rounded(px(radius::MD))
            .bordered(ds.line(), c("line")),
    );
    // Tabs.
    let tab = pen.text.shape_line("class.php", ui);
    let tx = card.min_x() + px(space::LG);
    draw_text(pen.layer, (&tab, (tx, card.min_y() + px(space::XL)), c("fg")));
    pen.layer.quad(Quad::filled(
        Rect::new(
            (tx - px(TAB_LEAD), card.min_y() + px(TAB_LINE_DOWN)),
            (tab.width + px(space::MD), px(TAB_LINE_H)),
        ),
        c("accent"),
    ));
    // The second tab, when it fits in the card.
    let other = pen.text.shape_line("index.php", ui);
    let ox = tx + tab.width + px(TAB_GAP);
    if ox + other.width <= card.max_x() - px(space::MD) {
        draw_text(pen.layer, (&other, (ox, card.min_y() + px(space::XL)), c("muted")));
    }
    pen.layer.quad(Quad::filled(
        Rect::new((card.min_x(), card.min_y() + px(TABS_H)), (card.size.width, ds.line())),
        c("line"),
    ));
    card
}

/// The preview's code: line numbers, the current line, a selection and the colored tokens.
pub(crate) fn paint_preview_code(pen: &mut Pen<'_, '_>, card: Rect, draft: &ThemeDraft) {
    let ds = pen.ds;
    let px = |v: f32| ds.px(v);
    let c = |k: &str| draft_color(draft, k);
    let code = Font::new(ds.palette.code_font.clone(), px(CODE_SIZE));
    let k = |s: &str| (s.to_owned(), "syntax.keyword");
    let lines: Vec<Vec<(String, &str)>> = vec![
        vec![("<?php".to_owned(), "syntax.keyword")],
        vec![],
        vec![(format!("// {}", i18n::t("studio.sample_comment")), "syntax.comment")],
        vec![k("final class "), ("Car".to_owned(), "syntax.type"), (" {".to_owned(), "code")],
        vec![
            ("    ".to_owned(), "code"),
            k("private int "),
            ("$speed".to_owned(), "syntax.variable"),
            (" = ".to_owned(), "code"),
            ("42".to_owned(), "syntax.number"),
            (";".to_owned(), "code"),
        ],
        vec![],
        vec![
            ("    ".to_owned(), "code"),
            k("public function "),
            ("drive".to_owned(), "syntax.function"),
            ("(".to_owned(), "code"),
            ("string ".to_owned(), "syntax.type"),
            ("$to".to_owned(), "syntax.variable"),
            ("): ".to_owned(), "code"),
            ("string".to_owned(), "syntax.type"),
        ],
        vec![("    {".to_owned(), "code")],
        vec![
            ("        ".to_owned(), "code"),
            k("return "),
            ("\"Spre \"".to_owned(), "syntax.string"),
            (" . ".to_owned(), "code"),
            ("$this".to_owned(), "syntax.variable"),
            ("->".to_owned(), "code"),
            ("speed".to_owned(), "syntax.property"),
            (";".to_owned(), "code"),
        ],
        vec![("    }".to_owned(), "code")],
        vec![("}".to_owned(), "code")],
    ];
    let row = px(CODE_ROW);
    let mut y = card.min_y() + px(CODE_TOP);
    for (i, line) in lines.iter().enumerate() {
        if i == 4 {
            pen.layer.quad(Quad::filled(
                Rect::new((card.min_x() + ds.line(), y), (card.size.width - 2.0 * ds.line(), row)),
                c("fg").with_alpha(CURRENT_LINE),
            ));
        }
        let n = pen.text.shape_line(&(i + 1).to_string(), &code);
        let base = ds::optical_baseline(y, row, &code);
        draw_text(
            pen.layer,
            (
                &n,
                (card.min_x() + px(NUMBER_END) - n.width, base),
                c("muted").with_alpha(NUMBER_INK),
            ),
        );
        let mut x = card.min_x() + px(CODE_X);
        for (s, key) in line {
            let shaped = pen.text.shape_line(s, &code);
            if i == 6 && key == &"syntax.function" {
                pen.layer.quad(
                    Quad::filled(
                        Rect::new((x, y + px(MATCH_INSET)), (shaped.width, row - px(space::XS))),
                        c("accent").with_alpha(MATCH_FILL),
                    )
                    .rounded(px(MATCH_RADIUS)),
                );
            }
            draw_text(pen.layer, (&shaped, (x, base), c(key)));
            x += shaped.width;
        }
        y += row;
    }
}

/// A button and a badge in the accent color, in the card's corner.
pub(crate) fn paint_preview_button(
    pen: &mut Pen<'_, '_>,
    (card, draft): (Rect, &ThemeDraft),
    ui: &Font,
) {
    let ds = pen.ds;
    let px = |v: f32| ds.px(v);
    // Under the code (11 lines from its top), when there's room.
    if card.size.height < px(CODE_TOP + CODE_LINES * CODE_ROW + BUTTON_ROOM) {
        return;
    }
    let chip = Rect::new(
        (card.min_x() + px(CODE_X), card.max_y() - px(BUTTON_UP)),
        (px(BUTTON_W), px(BUTTON_H)),
    );
    pen.layer.quad(Quad::filled(chip, draft_color(draft, "accent")).rounded(px(BUTTON_RADIUS)));
    let label = pen.text.shape_line(&t("studio.token.accent"), ui);
    draw_text(
        pen.layer,
        (
            &label,
            (
                chip.min_x() + (chip.size.width - label.width) / 2.0,
                ds::optical_baseline(chip.min_y(), chip.size.height, ui),
            ),
            Rgba::WHITE,
        ),
    );
}
