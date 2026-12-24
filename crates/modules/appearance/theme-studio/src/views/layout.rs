//! The studio's frame: the header (its title, the search, the unsaved changes), the
//! categories (down the left, or as tabs when narrow), the chosen category's panel
//! (scrolled), the live preview (on the right, or behind a button when narrow) and the
//! footer (where the theme is used, Discard, Save).

use crate::*;
use ui_components::Painter;
use ui_components::ds::Pen;
use ui_components::ds::ScenePen;
use ui_components::ds::space;
use ui_components::ds::type_scale;
use ui_components::form::{self, NavItem};

/// The dot before "N changes" (logical pixels).
const CHANGED_DOT: f32 = 8.0;

/// Below this width (logical pixels) the preview hides behind a button.
pub(crate) const PREVIEW_MIN: f32 = 760.0;
/// Below this width the categories become tabs.
pub(crate) const NAV_MIN: f32 = 1180.0;
/// The header's and the footer's heights; the navigation's width (logical pixels).
pub(crate) const HEADER_H: f32 = 64.0;
pub(crate) const FOOTER_H: f32 = 64.0;
pub(crate) const NAV_W: f32 = 212.0;
/// The search's row when narrow (logical pixels).
pub(crate) const SEARCH_ROW: f32 = 50.0;
/// Below this width the footer puts the scope above the buttons.
pub(crate) const FOOTER_MIN: f32 = 620.0;
/// The panel's content: its padding and widest (logical pixels).
pub(crate) const PANEL_PAD: f32 = 32.0;
pub(crate) const PANEL_MAX: f32 = 760.0;
/// The preview's width (logical pixels): at least, at most.
const PREVIEW_W_LEAST: f32 = 300.0;
const PREVIEW_W_MOST: f32 = 600.0;
/// The navigation (logical pixels: its inset, above its first row); its own ground none, the
/// window's showing (of the sidebar's color).
const NAV_PAD: f32 = 14.0;
const NAV_TOP: f32 = 18.0;
const NAV_GROUND: f32 = 0.0;
/// The header (logical pixels): the studio's title (above the middle, its line), its subtitle
/// (at most this wide, below the middle, its line), the changes' count (above the middle, its
/// line, the dot's gap, the room it takes), the search (its height, at most this wide, shown
/// from this width).
const TITLE_UP: f32 = 19.0;
const TITLE_H: f32 = 22.0;
const SUB_MAX_W: f32 = 240.0;
const SUB_DOWN: f32 = 2.0;
const SUB_H: f32 = 18.0;
const CHANGES_UP: f32 = 10.0;
const CHANGES_H: f32 = 20.0;
const DOT_GAP: f32 = 8.0;
const CHANGES_ROOM: f32 = 32.0;
const SEARCH_H: f32 = 34.0;
const SEARCH_MAX_W: f32 = 360.0;
const SEARCH_LEAST: f32 = 140.0;
/// The footer (logical pixels): the scope's note after its chooser, shown from this width,
/// its line; between the buttons; the light switch below them when it doesn't fit beside.
const SCOPE_GAP: f32 = 14.0;
const SCOPE_LEAST: f32 = 120.0;
const SCOPE_LINE_H: f32 = 17.0;
const BUTTON_GAP: f32 = 10.0;
const SWITCH_DOWN: f32 = 42.0;
/// The preview's pane (logical pixels): its title's top and line, its head below the title,
/// between its tools.
const PANE_TITLE_TOP: f32 = 22.0;
const PANE_TITLE_H: f32 = 20.0;
const PANE_HEAD_DOWN: f32 = 26.0;
const PANE_TOOL_GAP: f32 = 10.0;

/// Where the frame's parts are, for a size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Frame {
    pub header: Rect,
    /// The search's own row under the header (narrow: no room beside the title).
    pub search_row: Option<Rect>,
    /// The footer on two lines (narrow): the scope above the buttons.
    pub stacked_footer: bool,
    /// The navigation down the side (none: tabs at the panel's top).
    pub nav: Option<Rect>,
    pub panel: Rect,
    /// The preview beside the panel (none: behind a button).
    pub preview: Option<Rect>,
    pub footer: Rect,
}

impl Frame {
    pub(crate) fn of(b: Rect, scale: f32) -> Self {
        let px = |v: f32| (v * scale).round();
        let logical = b.size.width / scale.max(0.5);
        let narrow = logical < PREVIEW_MIN;
        let header = Rect::new((b.min_x(), b.min_y()), (b.size.width, px(HEADER_H)));
        let search_row =
            narrow.then(|| Rect::new((b.min_x(), header.max_y()), (b.size.width, px(SEARCH_ROW))));
        let stacked_footer = logical < FOOTER_MIN;
        let footer_h = px(if stacked_footer { FOOTER_H + 48.0 } else { FOOTER_H });
        let footer = Rect::new((b.min_x(), b.max_y() - footer_h), (b.size.width, footer_h));
        let top = search_row.map_or(header.max_y(), |r| r.max_y());
        let h = (footer.min_y() - top).max(0.0);
        let nav = (logical >= NAV_MIN).then(|| Rect::new((b.min_x(), top), (px(NAV_W), h)));
        let preview_w = if logical >= PREVIEW_MIN {
            (b.size.width * 0.36).clamp(px(PREVIEW_W_LEAST), px(PREVIEW_W_MOST))
        } else {
            0.0
        };
        let preview =
            (preview_w > 0.0).then(|| Rect::new((b.max_x() - preview_w, top), (preview_w, h)));
        let x0 = nav.map_or(b.min_x(), |n| n.max_x());
        let x1 = preview.map_or(b.max_x(), |p| p.min_x());
        let panel = Rect::new((x0, top), ((x1 - x0).max(0.0), h));
        Self { header, search_row, stacked_footer, nav, panel, preview, footer }
    }
}

impl Studio {
    /// The categories' navigation: down the side, or tabs over the panel (`tab_h` tall), each
    /// with its count and a dot where something changed.
    fn paint_navigation(
        &mut self,
        ctx: &mut ViewerPaint<'_>,
        (frame, tab_h): (Frame, f32),
        (draft, entries, base): (&ThemeDraft, &[model::Entry], &ThemeDraft),
    ) {
        let ds = Ctx::new(ctx.palette, ctx.scale);
        let p = ctx.palette;
        let items: Vec<(Category, String)> =
            Category::shown(draft).map(|c| (c, c.label())).collect();
        let nav_items: Vec<NavItem<'_>> = items
            .iter()
            .map(|(c, label)| NavItem {
                icon: c.icon(),
                label,
                count: (*c == Category::Effects).then_some(draft.decorations.layers.len()),
                dot: model::category_changed(entries, (draft, base), *c),
            })
            .collect();
        let selected = items.iter().position(|(c, _)| *c == self.category).unwrap_or(0);
        let hovered = items.iter().position(|(c, _)| self.hover == Some(Hit::Category(*c)));
        let mut nav_hits = Vec::new();
        if let Some(nav) = frame.nav {
            let layer = ctx.scene.push_layer(Some(nav));
            layer.quad(Quad::filled(nav, p.sidebar_background.with_alpha(NAV_GROUND)));
            ds::Divider::down(nav.max_x() - ds.line(), (nav.min_y(), nav.max_y()))
                .paint((layer, &ds));
            let pad = ds.px(NAV_PAD);
            form::nav_list(
                &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
                (
                    form::NavPlace::new(
                        nav.min_x() + pad,
                        nav.min_y() + ds.px(NAV_TOP),
                        nav.size.width - 2.0 * pad,
                    ),
                    form::Nav::new(&nav_items, selected, hovered),
                ),
                |i, r| nav_hits.push((r, i)),
            );
        } else {
            let strip = Rect::new(
                (frame.panel.min_x(), frame.panel.min_y()),
                (frame.panel.size.width, tab_h),
            );
            let layer = ctx.scene.push_layer(Some(strip));
            layer.quad(Quad::filled(strip, p.editor_background));
            let pad = ds.px(space::LG);
            form::nav_tabs(
                &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
                (
                    (
                        strip.min_x() + pad,
                        strip.min_y() + ds.px(space::XS),
                        strip.size.width - 2.0 * pad,
                    ),
                    form::Nav::new(&nav_items, selected, hovered),
                ),
                |i, r| nav_hits.push((r, i)),
            );
        }
        for (r, i) in nav_hits {
            self.hits.push((r, Hit::Category(items[i].0)));
        }
    }

    /// The footer: where the theme is used (only this project, everywhere), and the buttons —
    /// on two rows when narrow.
    fn paint_footer(&mut self, ctx: &mut ViewerPaint<'_>, frame: Frame, changed: bool) {
        let ds = Ctx::new(ctx.palette, ctx.scale);
        let p = ctx.palette;
        let footer = frame.footer;
        let layer = ctx.scene.push_layer(Some(footer));
        layer.quad(Quad::filled(footer, p.editor_background));
        ds::Divider::across((footer.min_x(), footer.max_x()), footer.min_y()).paint((layer, &ds));
        let pad = ds.px(space::XL);
        if frame.stacked_footer {
            let half = footer.size.height / 2.0;
            let top = Rect::new(
                (footer.min_x(), footer.min_y() + ds.px(space::XS)),
                (footer.size.width, half),
            );
            let bottom = Rect::new(
                (footer.min_x(), footer.min_y() + half - ds.px(space::XS)),
                (footer.size.width, half),
            );
            self.paint_buttons(
                &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
                (bottom, pad),
                changed,
            );
            self.paint_scope(
                &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
                (top, pad),
                top.max_x() - pad,
            );
        } else {
            let buttons = self.paint_buttons(
                &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
                (footer, pad),
                changed,
            );
            self.paint_scope(
                &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
                (footer, pad),
                buttons,
            );
        }
    }

    /// The whole view, for one frame.
    pub(crate) fn paint_frame(
        &mut self,
        mut ctx: ViewerPaint<'_>,
        input: &StudioInput,
        draft: &ThemeDraft,
    ) {
        let ds = Ctx::new(ctx.palette, ctx.scale);
        let p = ctx.palette;
        let b = ctx.bounds;
        let frame = Frame::of(b, ctx.scale);
        let base = self.base_draft().clone().unwrap_or_else(|| draft.clone());
        let entries = model::catalog(draft, input, false);

        // ── The panel (scrolled; under the rest). ──
        self.list = frame.panel;
        let mut panel = frame.panel;
        let tabs = frame.nav.is_none();
        let tab_h = if tabs { ds.px(form::NAV_TAB) + ds.line() + ds.px(space::XS) } else { 0.0 };
        panel = Rect::new(
            (panel.min_x(), panel.min_y() + tab_h),
            (panel.size.width, panel.size.height - tab_h),
        );
        self.list = panel;
        self.clamp_scroll();
        self.paint_panel(&mut ctx, (input, draft), &base);
        // Its scrollbar (not over the gallery, which is laid out on its own).
        if !self.gallery_open {
            self.bar.set_auto_hiding(true);
            let scrolled = self.scrolled();
            self.bar.paint(ctx.scene, (p, ctx.scale), (panel, self.content_h, scrolled));
        }

        // ── The navigation: down the side, or tabs over the panel. ──
        self.paint_navigation(&mut ctx, (frame, tab_h), (draft, &entries, &base));

        // ── The preview: beside, or over the panel when asked for (narrow). ──
        let preview = frame.preview.or_else(|| self.preview_open.then_some(frame.panel));
        if let Some(area) = preview {
            let layer = ctx.scene.push_layer(Some(area));
            layer.quad(Quad::filled(area, p.editor_background));
            if frame.preview.is_some() {
                ds::Divider::down(area.min_x(), (area.min_y(), area.max_y())).paint((layer, &ds));
            }
            self.paint_preview_pane(&mut ctx, area, (input, draft));
        }

        // ── The header: the title, the search, the changes. ──
        self.paint_header(&mut ctx, frame, (&entries, draft));

        // ── The footer: where it is used, and the buttons. ──
        let changed = model::changes(&entries, draft, &base) > 0;
        self.paint_footer(&mut ctx, frame, changed);

        // Over the panel: the gallery of effects.
        self.paint_gallery(
            &mut ScenePen { scene: ctx.scene, text: ctx.text, icons: ctx.icons, ds: &ds },
            draft,
        );
        // Color picker, above everything.
        self.picker.set_viewport(b, ctx.scale);
        self.picker.paint(Painter {
            text: ctx.text,
            scene: ctx.scene,
            palette: p,
            icons: ctx.icons,
        });
    }

    /// The studio's title on the header's left (`h`, its middle `mid`), the theme it starts
    /// from under it. Where the room after it begins.
    fn paint_studio_title(&self, pen: &mut Pen<'_, '_>, (h, mid, pad): (Rect, f32, f32)) -> f32 {
        let ds = pen.ds;
        let (p, px) = (ds.palette, |v: f32| ds.px(v));
        let title_font = ds.ui_font(type_scale::HEADING_LG).with_weight(Font::SEMIBOLD);
        let small = ds.ui_font(type_scale::SMALL);
        let title = pen.text.shape_line(&t("studio.title"), &title_font);
        draw_text(
            pen.layer,
            (
                &title,
                (
                    h.min_x() + pad,
                    ds::optical_baseline((mid - px(TITLE_UP)).round(), px(TITLE_H), &title_font),
                ),
                p.text,
            ),
        );
        let base_name = self
            .input()
            .as_ref()
            .and_then(|i| i.themes.get(self.base()))
            .map_or_else(String::new, |th| th.name.clone());
        let sub = i18n::tr!("studio.based_on", theme = base_name.as_str());
        let sub = ds::ellipsize(pen.text, (&sub, &small), px(SUB_MAX_W));
        let sub = pen.text.shape_line(&sub, &small);
        draw_text(
            pen.layer,
            (
                &sub,
                (
                    h.min_x() + pad,
                    ds::optical_baseline((mid + px(SUB_DOWN)).round(), px(SUB_H), &small),
                ),
                p.text_muted,
            ),
        );
        h.min_x() + pad + title.width.max(sub.width) + px(space::XL)
    }

    /// How many changes are unsaved, ending at `right` (a dot before them when there are
    /// some). Where the room before them ends.
    fn paint_changes(
        &self,
        pen: &mut Pen<'_, '_>,
        (entries, draft): (&[model::Entry], &ThemeDraft),
        (right, mid): (f32, f32),
    ) -> f32 {
        let ds = pen.ds;
        let (p, px) = (ds.palette, |v: f32| ds.px(v));
        let base = self.base_draft().as_ref().unwrap_or(draft);
        let n = model::changes(entries, draft, base);
        let label =
            if n == 0 { t("studio.no_changes") } else { i18n::tr!("studio.changes", n = n as i64) };
        let font = ds.ui_font(type_scale::SECONDARY);
        let shaped = pen.text.shape_line(&label, &font);
        let lx = right - shaped.width;
        draw_text(
            pen.layer,
            (
                &shaped,
                (lx, ds::optical_baseline((mid - px(CHANGES_UP)).round(), px(CHANGES_H), &font)),
                if n == 0 { p.text_muted } else { p.text },
            ),
        );
        if n > 0 {
            let center = Point::new(lx - px(DOT_GAP + CHANGED_DOT / 2.0), mid);
            ds::dot((&mut *pen.layer, ds), (center, CHANGED_DOT), p.accent);
        }
        lx - px(CHANGES_ROOM)
    }

    /// The header: the studio's title on the left, the search in the middle, how many
    /// changes are unsaved on the right (and, narrow, the preview's button).
    fn paint_header(
        &mut self,
        ctx: &mut ViewerPaint<'_>,
        frame: Frame,
        (entries, draft): (&[model::Entry], &ThemeDraft),
    ) {
        let ds = Ctx::new(ctx.palette, ctx.scale);
        let (scene, text, icons) = (&mut *ctx.scene, &mut *ctx.text, ctx.icons);
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let h = frame.header;
        let whole = frame.search_row.map_or(h, |r| {
            Rect::new((h.min_x(), h.min_y()), (h.size.width, r.max_y() - h.min_y()))
        });
        let layer = scene.push_layer(Some(whole));
        layer.quad(Quad::filled(whole, p.editor_background));
        if frame.search_row.is_none() {
            ds::Divider::across((h.min_x(), h.max_x()), h.max_y() - ds.line()).paint((layer, &ds));
        }
        let mid = h.min_y() + h.size.height / 2.0;
        let pad = px(space::XL);
        let pen = &mut Pen { layer, text, icons, ds: &ds };
        let left_end = self.paint_studio_title(pen, (h, mid, pad));
        // On the right: the changes (and the preview's button, narrow).
        let mut right = h.max_x() - pad;
        if frame.preview.is_none() {
            let label = t("studio.preview_button");
            let w = ds::choice_width(pen.text, &ds, &label);
            let spec = ds::ChoiceSpec {
                x: right - w,
                mid,
                label: &label,
                selected: self.preview_open,
                hovered: self.hover == Some(Hit::PreviewOpen),
            };
            let r = ds::choice(pen, spec);
            self.hits.push((r, Hit::PreviewOpen));
            right = r.min_x() - px(space::LG);
        }
        right = self.paint_changes(pen, (entries, draft), (right, mid));
        // The search: in the middle (as wide as there's room for, at most 360), or on its
        // own row under the header when narrow.
        let place = match frame.search_row {
            Some(row) => {
                ds::Divider::across((row.min_x(), row.max_x()), row.max_y() - ds.line())
                    .paint((&mut *pen.layer, &ds));
                let w = row.size.width - 2.0 * pad;
                Some(Rect::new(
                    (row.min_x() + pad, (row.min_y() + px(space::XS)).round()),
                    (w, px(SEARCH_H)),
                ))
            }
            None => {
                let w = (right - left_end).min(px(SEARCH_MAX_W));
                let x = (h.min_x() + (h.size.width - w) / 2.0).max(left_end).min(right - w);
                (w > px(SEARCH_LEAST)).then(|| {
                    Rect::new((x.round(), (mid - px(SEARCH_H / 2.0)).round()), (w, px(SEARCH_H)))
                })
            }
        };
        if let Some(r) = place {
            self.hits.push((r, Hit::Search));
            // Its caret only while the view has the keyboard: one caret in the window.
            let focused = self.editing_query() && ctx.focused;
            self.query.paint(pen, (r, focused), &t("studio.search"));
        }
    }

    /// The footer's scope switch (only this project | everywhere) and its note, which keeps
    /// left of `limit` (the buttons): on one line, on two when narrower, gone when too narrow.
    pub(crate) fn paint_scope(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (footer, pad): (Rect, f32),
        limit: f32,
    ) {
        let ds = pen.ds;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let mid = footer.min_y() + footer.size.height / 2.0;
        let labels = [t("studio.scope_project"), t("studio.scope_global")];
        let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
        let width = ds::segmented_width(pen.text, ds, &refs);
        let selected = usize::from(self.global());
        let hovered = match &self.hover {
            Some(Hit::Scope(g)) => Some(usize::from(*g)),
            _ => None,
        };
        let mut segs = Vec::with_capacity(2);
        ds::segmented_with(
            pen,
            ds::SegmentedSpec {
                right: footer.min_x() + pad + width,
                mid,
                labels: &refs,
                selected,
                hovered,
            },
            |i, r| segs.push((r, Hit::Scope(i == 1))),
        );
        self.hits.extend(segs);
        let note_font = ds.ui_font(type_scale::SMALL);
        let x = footer.min_x() + pad + width + px(SCOPE_GAP);
        let room = limit - px(space::LG) - x;
        if room > px(SCOPE_LEAST) {
            let lines = ds::wrap(pen.text, (&t("studio.saved_globally"), &note_font), (room, 2));
            let line_h = px(SCOPE_LINE_H);
            let top = mid - line_h * lines.len() as f32 / 2.0;
            for (i, line) in lines.iter().enumerate() {
                let shaped = pen.text.shape_line(line, &note_font);
                draw_text(
                    pen.layer,
                    (
                        &shaped,
                        (
                            x,
                            ds::optical_baseline(
                                (top + line_h * i as f32).round(),
                                line_h,
                                &note_font,
                            ),
                        ),
                        p.text_muted,
                    ),
                );
            }
        }
    }

    /// The footer's buttons, on the right: Discard (Close when nothing changed), then Save;
    /// returns where they start.
    pub(crate) fn paint_buttons(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (footer, pad): (Rect, f32),
        changed: bool,
    ) -> f32 {
        let ds = pen.ds;
        let px = |v: f32| ds.px(v);
        let mid = footer.min_y() + footer.size.height / 2.0;
        let (save_label, discard_label) =
            (t("studio.save"), t(if changed { "studio.cancel" } else { "studio.close" }));
        let bh = px(ds::BUTTON_H);
        let sw = ds::primary_width(pen.text, ds, &[&save_label]);
        let dw = ds::primary_width(pen.text, ds, &[&t("studio.cancel"), &t("studio.close")]);
        let save = Rect::new((footer.max_x() - pad - sw, (mid - bh / 2.0).round()), (sw, bh));
        let discard = Rect::new((save.min_x() - px(BUTTON_GAP) - dw, save.min_y()), (dw, bh));
        ds::primary_button(pen, (save, &save_label), (true, self.hover == Some(Hit::Save)));
        ds::secondary_button(
            pen,
            (discard, &discard_label),
            (true, self.hover == Some(Hit::Discard)),
        );
        self.hits.push((save, Hit::Save));
        self.hits.push((discard, Hit::Discard));
        discard.min_x()
    }

    /// Dark / light for a theme with both (which variant the preview shows: the draft's, or
    /// the other one), from `x` on the row at `mid` — on a row of its own when there's no room
    /// beside. The row's middle, and where it answers.
    fn paint_light_switch(
        &self,
        pen: &mut Pen<'_, '_>,
        draft: &ThemeDraft,
        (x, mid, (left, right)): (f32, f32, (f32, f32)),
    ) -> (f32, Vec<(Rect, Hit)>) {
        let ds = pen.ds;
        let labels = [t("studio.preview_dark"), t("studio.preview_light")];
        let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
        let width = ds::segmented_width(pen.text, ds, &refs);
        let hovered = match &self.hover {
            Some(Hit::PreviewLight(l)) => Some(usize::from(*l)),
            _ => None,
        };
        let light = rows::dark(draft) == self.preview_light;
        let (x, mid) = if x + width > right { (left, mid + ds.px(SWITCH_DOWN)) } else { (x, mid) };
        let mut segs = Vec::new();
        ds::segmented_with(
            pen,
            ds::SegmentedSpec {
                right: x + width,
                mid,
                labels: &refs,
                selected: usize::from(light),
                hovered,
            },
            |i, r| segs.push((r, Hit::PreviewLight(i == 1))),
        );
        (mid, segs)
    }

    /// The preview's pane: its title and switches (moving / still; dark / light for a theme
    /// with both), then the window in miniature.
    fn paint_preview_pane(
        &mut self,
        ctx: &mut ViewerPaint<'_>,
        area: Rect,
        (input, draft): (&StudioInput, &ThemeDraft),
    ) {
        let ds = &Ctx::new(ctx.palette, ctx.scale);
        let (scene, text, icons) = (&mut *ctx.scene, &mut *ctx.text, ctx.icons);
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let pad = px(space::XL);
        let layer = scene.push_layer(Some(area));
        let font = ds.ui_font(type_scale::LABEL).with_weight(Font::SEMIBOLD);
        let title = text.shape_line(&t("studio.preview").to_uppercase(), &font);
        let title_top = area.min_y() + px(PANE_TITLE_TOP);
        draw_text(
            layer,
            (
                &title,
                (area.min_x() + pad, ds::optical_baseline(title_top, px(PANE_TITLE_H), &font)),
                p.text_muted,
            ),
        );
        // The switches, on a row under the title: moving / still, then dark / light.
        let mut head_mid = title_top + px(PANE_TITLE_H) + px(PANE_HEAD_DOWN);
        let mut x = area.min_x() + pad;
        let mut segs: Vec<(Rect, Hit)> = Vec::new();
        let labels = [t("studio.preview_moving"), t("studio.preview_still")];
        let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
        let hovered = match &self.hover {
            Some(Hit::PreviewMoving(m)) => Some(usize::from(!*m)),
            _ => None,
        };
        let width = ds::segmented_width(text, ds, &refs);
        ds::segmented_with(
            &mut Pen { layer, text, icons, ds },
            ds::SegmentedSpec {
                right: x + width,
                mid: head_mid,
                labels: &refs,
                selected: usize::from(self.preview_still),
                hovered,
            },
            |i, r| segs.push((r, Hit::PreviewMoving(i == 0))),
        );
        x += width + px(PANE_TOOL_GAP);
        if self.sibling(input).is_some() {
            let pen = &mut Pen { layer, text, icons, ds };
            let (mid, light_segs) = self.paint_light_switch(
                pen,
                draft,
                (x, head_mid, (area.min_x() + pad, area.max_x() - pad)),
            );
            head_mid = mid;
            segs.extend(light_segs);
        }
        self.hits.extend(segs);
        let window = Rect::new(
            (area.min_x(), head_mid + px(space::XS)),
            (area.size.width, area.max_y() - head_mid - px(space::XS)),
        );
        let shown = self.preview_draft(input, draft);
        let shown = shown.as_ref().unwrap_or(draft);
        self.sync_live(shown);
        let time = self.anim_time();
        let effects =
            self.live.as_mut().map(|l| PreviewEffects { painter: l.painter.as_mut(), time, icons });
        let backdrop = self.backdrop_shown;
        paint_preview(
            &mut ScenePen { scene, text, icons, ds },
            (window, shown),
            (effects, backdrop),
        );
    }

    /// The other variant of the starting theme (`…-dark` / `…-light`), if there is one.
    pub(crate) fn sibling(&self, input: &StudioInput) -> Option<usize> {
        let id = &input.themes.get(self.base())?.id;
        let other = if let Some(stem) = id.strip_suffix("-dark") {
            format!("{stem}-light")
        } else {
            format!("{}-dark", id.strip_suffix("-light")?)
        };
        input.themes.iter().position(|th| th.id == other)
    }

    /// What the preview shows: the draft, or (the other variant asked for) that variant's
    /// colors with the draft's effects.
    fn preview_draft(&self, input: &StudioInput, draft: &ThemeDraft) -> Option<ThemeDraft> {
        if !self.preview_light {
            return None;
        }
        let other = self.thumbs().get(self.sibling(input)?)?.clone()?;
        let mut shown = other;
        shown.decorations = draft.decorations.clone();
        Some(shown)
    }
}
