//! How one paint of the tabs draws a tab: its theme, fonts and sizes, its place and state.

use super::*;

/// What one paint of the tabs draws with: the theme, the icons, the fonts, the labels'
/// baseline and the sizes (physical pixels).
pub(super) struct TabLook<'a> {
    pub(super) palette: &'a Palette,
    pub(super) icons: &'a Icons,
    pub(super) bounds: Rect,
    pub(super) scale: f32,
    pub(super) line: f32,
    pub(super) font: Font,
    /// The active tab's label (and the widths, so it doesn't move when activated).
    pub(super) strong: Font,
    /// The titles of provisional tabs (plan 117): the same, in italics.
    pub(super) slanted: Font,
    pub(super) strong_slanted: Font,
    pub(super) baseline: f32,
    pub(super) padding: f32,
    pub(super) icon: f32,
    pub(super) close_size: f32,
    pub(super) gap: f32,
}

/// A tab's place and state: its area, its close button's, active, under the cursor.
#[derive(Clone, Copy)]
pub(super) struct TabSlot {
    pub(super) rect: Rect,
    pub(super) close: Rect,
    pub(super) active: bool,
    pub(super) hovered: bool,
}

impl<'a> TabLook<'a> {
    pub(super) fn new(
        (bounds, scale): (Rect, f32),
        (text, palette, icons): (&mut TextSystem, &'a Palette, &'a Icons),
    ) -> Self {
        let px = |v: f32| (v * scale).round();
        let font = Font::new(palette.ui_font.clone(), px(palette.ui_font_size - 0.5));
        let strong = font.clone().with_weight(500);
        let metrics = text.metrics(&font);
        // The tabs occupy the strip below the top margin (the active tab starts from there).
        let baseline = centered_baseline(bounds.min_y(), bounds.size.height, &metrics);
        Self {
            palette,
            icons,
            bounds,
            scale,
            line: scale.round().max(1.0),
            slanted: font.clone().with_italic(true),
            strong_slanted: strong.clone().with_italic(true),
            font,
            strong,
            baseline,
            padding: px(TAB_PAD),
            icon: px(TAB_ICON),
            close_size: px(CLOSE_SIZE),
            gap: px(TAB_GAP),
        }
    }

    /// A title's font: stronger on the active tab, in italics on a provisional one.
    pub(super) fn title_font(&self, active: bool, provisional: bool) -> &Font {
        match (active, provisional) {
            (true, false) => &self.strong,
            (false, false) => &self.font,
            (true, true) => &self.strong_slanted,
            (false, true) => &self.slanted,
        }
    }

    pub(super) fn px(&self, v: f32) -> f32 {
        (v * self.scale).round()
    }

    pub(super) fn badge_font(&self) -> Font {
        Font::new(self.palette.ui_font.clone(), self.px(self.palette.ui_font_size - 3.0))
            .with_weight(Font::BOLD)
    }

    /// The widest a tab's title gets (physical pixels): longer, it's cut in the middle.
    pub(super) fn title_max(&self) -> f32 {
        self.px(crate::ds::NAME_MAX)
    }

    /// A mark's size (the padlock, ↗), and its room after the title (with the gap before).
    pub(super) fn mark_size(&self) -> f32 {
        self.px(MARK)
    }

    pub(super) fn mark_width(&self) -> f32 {
        self.mark_size() + (self.gap * 0.5).round()
    }

    /// A badge's width: its letters and a little room on each side.
    pub(super) fn badge_width(&self, text: &mut TextSystem, badge: &str) -> f32 {
        let font = self.badge_font();
        let ctx = crate::ds::Ctx::new(self.palette, self.scale);
        self.badge(badge, Rgba::WHITE, &font).width(text, &ctx)
    }

    /// A tab's mark (`badge`, in `tint`): small bold letters on a tinted pill.
    pub(super) fn badge<'f>(
        &self,
        badge: &'f str,
        tint: Rgba,
        font: &'f Font,
    ) -> crate::ds::Badge<'f> {
        crate::ds::Badge::new(badge)
            .color(tint)
            .fill_alpha(BADGE_FILL)
            .size(crate::ds::BadgeSize::Tiny)
            .pad(BADGE_PAD)
            .radius(BADGE_RADIUS)
            .font(font)
            .baseline(crate::ds::BadgeBaseline::Metrics)
    }

    /// The slot of a tab starting at `x`, `width` wide.
    pub(super) fn slot(&self, (x, width): (f32, f32), active: bool, hovered: bool) -> TabSlot {
        let (b, close_size) = (self.bounds, self.close_size);
        let (tab_top, tab_h) = (b.min_y(), b.size.height);
        let rect = Rect::new((x, b.min_y()), (width, b.size.height - self.line));
        let close = Rect::new(
            (rect.max_x() - self.padding * 0.75 - close_size, tab_top + (tab_h - close_size) / 2.0),
            (close_size, close_size),
        );
        TabSlot { rect, close, active, hovered }
    }

    /// A file outside the project: the tab tinted faintly in the theme's warning color, a
    /// line of it along its top (stronger when active or under the cursor) — apart from the
    /// active tab's line below.
    pub(super) fn paint_outside(&self, layer: &mut render_api::Layer, rect: Rect, lit: bool) {
        let (color, b) = (self.palette.warning, self.bounds);
        let tab = Rect::new((rect.min_x(), b.min_y()), (rect.size.width, b.size.height));
        layer.quad(Quad::filled(tab, color.with_alpha(if lit { 0.08 } else { 0.05 })));
        let line = self.px(INDICATOR_H);
        let top = Rect::new(
            (rect.min_x() + self.px(INDICATOR_INSET), b.min_y()),
            (rect.size.width - self.px(INDICATOR_INSET * 2.0), line),
        );
        let alpha = if lit { 0.95 } else { 0.55 };
        layer.quad(
            Quad::filled(top, color.with_alpha(color.a * alpha)).rounded(self.px(INDICATOR_RADIUS)),
        );
    }

    /// A tab tinted to draw the eye: a soft rounded fill in `color`, `amount` of its full
    /// strength, inside the bar.
    pub(super) fn paint_tint(
        &self,
        layer: &mut render_api::Layer,
        rect: Rect,
        (color, amount): (Rgba, f32),
    ) {
        let (b, inset) = (self.bounds, self.px(TINT_INSET));
        let fill = Rect::new(
            (rect.min_x() + self.px(TINT_SIDE_INSET), b.min_y() + inset),
            (
                rect.size.width - self.px(TINT_SIDE_INSET * 2.0),
                (b.size.height - 2.0 * inset).max(0.0),
            ),
        );
        let alpha = color.a * TINT_FILL * amount.clamp(0.0, 1.0);
        layer.quad(Quad::filled(fill, color.with_alpha(alpha)).rounded(self.px(TINT_RADIUS)));
    }

    /// A tab's ground: what's outside the project marked, its tint, and its underline
    /// (the accent on the active tab, subtle under the cursor).
    fn paint_ground(&self, layer: &mut render_api::Layer, tab: &TabTitle<'_>, slot: TabSlot) {
        let (palette, b, rect) = (self.palette, self.bounds, slot.rect);
        let (is_active, hovered) = (slot.active, slot.hovered);
        // The underline: accent on the active tab, subtle under the cursor.
        let underline = self.px(INDICATOR_H);
        let under = Rect::new(
            (rect.min_x() + self.px(INDICATOR_INSET), b.max_y() - underline),
            (rect.size.width - self.px(INDICATOR_INSET * 2.0), underline),
        );
        if tab.outside {
            self.paint_outside(layer, rect, is_active || hovered);
        }
        if let Some((color, amount)) = tab.tint.filter(|(_, amount)| *amount > 0.0) {
            self.paint_tint(layer, rect, (color, amount));
        }
        if is_active {
            layer.quad(
                Quad::filled(under, palette.tab_active_indicator)
                    .rounded(self.px(INDICATOR_RADIUS)),
            );
        } else if hovered {
            layer.quad(
                Quad::filled(under, palette.text.with_alpha(UNDER_INK))
                    .rounded(self.px(INDICATOR_RADIUS)),
            );
        }
    }

    /// A tab: its underline, file icon, title and right slot.
    pub(super) fn paint_tab(
        &self,
        (layer, text): (&mut render_api::Layer, &mut TextSystem),
        tab: &TabTitle<'_>,
        slot: TabSlot,
    ) {
        let (palette, b, rect) = (self.palette, self.bounds, slot.rect);
        let (is_active, hovered) = (slot.active, slot.hovered);
        // To a screen reader: a tab named by its file, chosen while it's shown; its title's
        // text is its name, its close button under it.
        let _told = ui_kit::access::open(|| {
            let told = ui_kit::access::Described::new(ui_kit::access::Role::Tab, tab.title, rect)
                .selected(is_active);
            if tab.provisional { told.value(i18n::t("access.tab_provisional")) } else { told }
        });
        let (tab_top, tab_h, icon) = (b.min_y(), b.size.height, self.icon);
        self.paint_ground(layer, tab, slot);
        let mut label_x = rect.min_x() + self.padding;
        if let Some((id, color)) = tab.icon {
            let r = Rect::new((label_x, (tab_top + (tab_h - icon) / 2.0).round()), (icon, icon));
            // Inactive tab icons, slightly dimmed (the active one stands out).
            let color = if is_active || hovered { color } else { color.with_alpha(color.a * 0.75) };
            draw_icon((layer, self.icons), (id, r, color));
            if let Some(accent) = tab.accent {
                // Its color: a dot on the icon's lower right, ringed in the bar's color.
                let (half, ring) = (self.px(ACCENT_DOT) / 2.0, self.px(ACCENT_RING));
                let center = Point::new(r.max_x() - half + ring, r.max_y() - half + ring);
                let back = if is_active {
                    palette.tab_active_background
                } else {
                    palette.tab_bar_background
                };
                let ctx = crate::ds::Ctx::new(palette, self.scale);
                let size = (ACCENT_DOT, ACCENT_RING);
                crate::ds::ringed_dot((layer, &ctx), (center, size), (accent, &[back]));
            }
            label_x += icon + self.gap * 0.75;
        }
        // A long name cut in the middle (its extension kept): the whole of it, with its path,
        // in the tab's tooltip.
        let font = self.title_font(is_active, tab.provisional);
        let title = crate::ds::ellipsize_file(text, (tab.title, font), self.title_max());
        let label = text.shape_line(&title, font);
        let color = if is_active || hovered { palette.text } else { palette.text_muted };
        draw_text(layer, (&label, (label_x.round(), self.baseline), color));
        let mut after = label_x + label.width;
        // Locked, outside the project: small icons right after the title (muted; the ↗ in
        // the color of what's outside).
        for (name, id) in tab.marks().filter_map(|name| Some((name, self.icons.id(name)?))) {
            let size = self.mark_size();
            let x = (after + (self.gap * 0.5).round()).round();
            let r = Rect::new((x, (tab_top + (tab_h - size) / 2.0).round()), (size, size));
            let color = if name == OUTSIDE_MARK { palette.warning } else { palette.text_muted };
            draw_icon((layer, self.icons), (id, r, color));
            after += self.mark_width();
        }
        if let Some((badge, tint)) = tab.badge {
            // Its mark: small bold letters on a tinted pill after the title.
            let x = (after + self.gap * 0.75).round();
            let font = self.badge_font();
            let ctx = crate::ds::Ctx::new(palette, self.scale);
            self.badge(badge, tint, &font).paint(
                &mut Pen { layer, text, icons: self.icons, ds: &ctx },
                x,
                b.min_y() + b.size.height / 2.0,
            );
        }
        self.paint_right_slot((layer, text), tab, slot);
    }

    /// The right slot: the pin (pinned tab); • for unsaved changes (the active tab too),
    /// turning into × under the mouse; × on the active / hovered tab.
    pub(super) fn paint_right_slot(
        &self,
        (layer, text): (&mut render_api::Layer, &mut TextSystem),
        tab: &TabTitle<'_>,
        slot: TabSlot,
    ) {
        let (palette, close) = (self.palette, slot.close);
        let (is_active, hovered) = (slot.active, slot.hovered);
        let ctx = crate::ds::Ctx::new(palette, self.scale);
        let ghost = crate::ds::ButtonSpec::new(crate::ds::ButtonKind::Ghost);
        if tab.pinned && !hovered {
            let pin = ghost.icon("pin").tone(crate::ds::Tone::Accent);
            crate::ds::button(&mut Pen { layer, text, icons: self.icons, ds: &ctx }, close, pin);
        } else if (is_active && !tab.dirty) || hovered {
            let x = ghost.icon("x").rest_tone(crate::ds::Tone::Neutral);
            crate::ds::button(&mut Pen { layer, text, icons: self.icons, ds: &ctx }, close, x);
        } else if tab.dirty {
            crate::ds::dot((layer, &ctx), (close.center(), DIRTY_DOT), palette.accent);
        }
    }
}

/// A tab's color: a dot on its icon's corner, and its ring (logical pixels).
const ACCENT_DOT: f32 = 7.0;
const ACCENT_RING: f32 = 1.5;
/// The dot of a tab with unsaved changes (logical pixels).
const DIRTY_DOT: f32 = 7.0;
/// A tab (logical pixels): its inset, its icon, its ×, between its parts, a mark's side; its
/// indicator line (its height, its inset from the tab's sides, its corners; when the group
/// isn't in focus, of the text's color), a tint's inset from the tab's sides.
const TAB_PAD: f32 = 12.0;
const TAB_ICON: f32 = 15.0;
const CLOSE_SIZE: f32 = 15.0;
const TAB_GAP: f32 = 7.0;
const MARK: f32 = 11.0;
const INDICATOR_H: f32 = 2.0;
const INDICATOR_INSET: f32 = 4.0;
const INDICATOR_RADIUS: f32 = 1.0;
const UNDER_INK: f32 = 0.14;
const TINT_SIDE_INSET: f32 = 2.0;
