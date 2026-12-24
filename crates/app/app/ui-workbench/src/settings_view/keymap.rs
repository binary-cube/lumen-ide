//! The shortcuts: the presets, the commands with their keys, the one flashed after a change.

use super::*;
use crate::ds::space;
use ui_components::ds::Pen;

/// The keymap page (logical pixels): a row's middle below the top, a row's step, between
/// choices; the flash over a part just changed (its corners, its border's width; its ground
/// and border of the accent at their full).
const ROW_MID: f32 = 34.0;
const ROW_STEP: f32 = 48.0;
const CHOICE_GAP: f32 = 10.0;
const FLASH_RADIUS: f32 = 14.0;
const FLASH_EDGE_W: f32 = 2.0;
const FLASH_FILL: f32 = 0.07;
const FLASH_EDGE: f32 = 0.8;

impl SettingsView {
    /// Highlighting of the found setting (an accent-colored outline that fades out).
    /// The "Keymap" section: the keymap presets and the map of
    /// the active one's shortcuts.
    pub(super) fn paint_keymap(
        &mut self,
        model: &SettingsModel,
        area: SectionArea<'_, '_>,
        title: &str,
    ) {
        let SectionArea { layer, text, icons, ctx, x0, top: y, width } = area;
        let px = |v: f32| ctx.px(v);
        let y = ds::section_title(
            &mut Pen { layer, text, icons, ds: ctx },
            (x0, y),
            (title, Some(&i18n::t("settings.keymap_detail"))),
        );
        // The presets, wrapping onto more rows if needed.
        let mut x = x0;
        let mut mid = y + px(ROW_MID);
        for (id, name) in &model.keymaps {
            let hovered = self.hover == Some(SettingsAction::SelectKeymap(id.clone()));
            let mut r = ds::choice(
                &mut Pen { layer, text, icons, ds: ctx },
                ds::ChoiceSpec {
                    x,
                    mid,
                    label: name,
                    selected: *id == model.current_keymap,
                    hovered,
                },
            );
            if r.max_x() > x0 + width && x > x0 {
                // Doesn't fit: the next row (drawn again there).
                x = x0;
                mid += px(ROW_STEP);
                r = ds::choice(
                    &mut Pen { layer, text, icons, ds: ctx },
                    ds::ChoiceSpec {
                        x,
                        mid,
                        label: name,
                        selected: *id == model.current_keymap,
                        hovered,
                    },
                );
            }
            self.keymap_chips.push((r, id.clone()));
            x = r.max_x() + px(CHOICE_GAP);
        }
        let chips_bottom = self.keymap_chips.iter().map(|(r, _)| r.max_y()).fold(mid, f32::max);
        if let (Some(first), Some(last)) = (self.keymap_chips.first(), self.keymap_chips.last()) {
            let (a, b) = (first.0, last.0);
            self.anchors.push((
                "keymap",
                Rect::new(
                    (a.min_x(), a.min_y()),
                    ((x0 + width) - a.min_x(), b.max_y() - a.min_y()),
                ),
            ));
        }
        // Every command and its keys: searched, changed, its conflicts answered.
        let area = (x0, chips_bottom + px(space::XL), width);
        let focused = self.controls.focused() == Some(super::FILTER);
        let (x, top, width) = area;
        let bottom = self.shortcuts.paint(
            ((layer, text), (ctx, icons)),
            (x, top, width, focused),
            &model.bindings,
        );
        self.binding_rows.push(Rect::new((x0, chips_bottom), (width, bottom - chips_bottom)));
    }

    /// Where the opened result is: its exact element (a theme's card) or its anchor.
    pub(super) fn flash_rect(&self) -> Option<Rect> {
        let (anchor, target, _) = self.flash.as_ref()?;
        if let Some(id) = target
            && let Some((r, _)) = self.cards.iter().find(|(_, card)| card == id)
        {
            return Some(*r);
        }
        if let Some(key) = target
            && let Some((.., r)) = self.row_anchors.iter().find(|(b, k, _)| b == anchor && k == key)
        {
            return Some(*r);
        }
        self.anchors.iter().find(|(a, _)| a == anchor).map(|(_, r)| *r)
    }

    pub(super) fn paint_flash(
        (layer, ctx): (&mut Layer, &Ctx<'_>),
        rect: Option<Rect>,
        value: f32,
    ) {
        let Some(r) = rect else { return };
        if value <= 0.01 {
            return;
        }
        let pad = ctx.px(space::SM);
        let rect = Rect::new(
            (r.min_x() - pad, r.min_y() - pad),
            (r.size.width + 2.0 * pad, r.size.height + 2.0 * pad),
        );
        layer.quad(
            Quad::filled(rect, ctx.fade(ctx.palette.accent.with_alpha(FLASH_FILL * value)))
                .rounded(ctx.px(FLASH_RADIUS))
                .bordered(
                    ctx.px(FLASH_EDGE_W),
                    ctx.fade(ctx.palette.accent.with_alpha(FLASH_EDGE * value)),
                ),
        );
    }
}
