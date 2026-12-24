//! `Modal` drawn: its parts painted on the scene.

use super::*;
use crate::ds::space;
use ui_components::Painter;
use ui_components::ds::Pen;
use ui_components::ds::type_scale;

/// A modal's frame (logical pixels): how far it rises while it appears, its inside's inset,
/// what else its width takes, the room it keeps from the window's edges; its header (plain,
/// with a subtitle), a field in it (its gap before ×, its height), its icon's tile (its side,
/// its icon, the gap after it; its ground of the accent); the keys' footer when it has no
/// buttons; the zoom's buttons (their width, height, gap).
const APPEAR_LIFT: f32 = 10.0;
const FRAME_PAD: f32 = 22.0;
const CHROME_EXTRA: f32 = 40.0;
const VIEW_MARGIN: f32 = 48.0;
const HEADER_H: f32 = 56.0;
const HEADER_H_SUBTITLED: f32 = 68.0;
const HEADER_FIELD_GAP: f32 = 14.0;
const HEADER_FIELD_H: f32 = 34.0;
const ICON_TILE: f32 = 38.0;
const TILE_ICON: f32 = 20.0;
const TILE_GAP: f32 = 14.0;
const TILE_FILL: f32 = 0.12;
const HINTS_H: f32 = 44.0;
const ZOOM_BUTTON_W: f32 = 22.0;
const ZOOM_H: f32 = 24.0;
const ZOOM_GAP: f32 = 2.0;
/// The navigation on a modal's left (logical pixels): its width, its rows' inset, its list's
/// room above and below, below its header, its tabs' inset, their top and the gap between.
const NAV_W: f32 = 200.0;
const NAV_INSET: f32 = 10.0;
const NAV_PAD: f32 = 8.0;
const NAV_HEADER_GAP: f32 = 12.0;
const NAV_TABS_PAD: f32 = 16.0;
const NAV_TABS_TOP: f32 = 6.0;
const NAV_TAB_GAP: f32 = 2.0;

/// What a modal drew: its content's area and how it shows (its scale, how far it has faded
/// in), so the content is drawn in step with it.
#[derive(Debug, Clone, Copy)]
pub struct ModalShown {
    pub content: Rect,
    pub scale: f32,
    pub opacity: f32,
}

impl ModalShown {
    /// The design context its content draws with, in `palette`.
    pub fn ctx<'p>(&self, palette: &'p Palette) -> Ctx<'p> {
        Ctx::new(palette, self.scale).with_opacity(self.opacity)
    }
}

impl Modal {
    /// Draws the frame and returns what it shows: the content area, its scale and fade.
    pub fn paint(&mut self, spec: &ModalSpec<'_>, painter: Painter<'_>) -> Option<ModalShown> {
        let Painter { text, scene, palette, icons } = painter;
        self.sections.clear();
        self.buttons.clear();
        self.status_tip = None;
        if !self.open {
            return None;
        }
        // Appearing: it asks for its own frames while it's drawn.
        if self.moving() {
            scene.want_frame(kernel::time::now(), "modal");
        }
        let t = self.appear.value();
        let ctx = Ctx::new(palette, self.scale).with_opacity(t);
        let px = |v: f32| ctx.px(v);
        let v = self.viewport;
        let (w, h) = spec.size.logical();
        let width = panel_width(spec, (w, v), (text, &ctx));
        let (header_h, footer_h, height) = panel_heights(spec, (h, v), &ctx);
        let lift = (1.0 - t) * px(APPEAR_LIFT);
        let p = Rect::new(
            (
                (v.min_x() + (v.size.width - width) / 2.0).round(),
                (v.min_y() + (v.size.height - height) / 2.0 + lift).round(),
            ),
            (width.round(), height.round()),
        );
        self.panel = p;

        let layer = scene.push_layer(None);
        ds::backdrop(layer, &ctx, v);
        ds::surface((layer, &ctx), p, (Elevation::High, radius::XL));
        let layer = scene.push_layer(Some(p));

        let frame = frame_of(p, (header_h, footer_h), &ctx);
        self.paint_header(spec, &frame, &mut Pen { layer, text, icons, ds: &ctx });
        if footer_h > 0.0 {
            self.paint_footer(
                spec,
                &frame,
                &mut ui_components::ds::ScenePen { scene, text, icons, ds: &ctx },
            );
        }
        let content = if spec.sections.is_empty() {
            frame.body
        } else {
            self.paint_nav(
                spec,
                &frame,
                &mut ui_components::ds::ScenePen { scene, text, icons, ds: &ctx },
            )
        };
        self.content = content;
        Some(ModalShown { content, scale: self.scale, opacity: t })
    }

    /// The footer's zoom, `− 100% +`, ending at `right` (each a step to click, lit on hover).
    pub(super) fn paint_zoom(
        &mut self,
        pen: &mut ui_components::ds::Pen<'_, '_>,
        (right, mid): (f32, f32),
        level: f32,
    ) {
        let ui_components::ds::Pen { layer, text, icons, ds: ctx } = pen.lend();
        let px = |v: f32| ctx.px(v);
        let font = ctx.ui_font(type_scale::FIELD);
        let pct = format!("{}%", (level * 100.0).round());
        let widest = text.shape_line("000%", &font).width;
        let parts = [
            (ZoomStep::In, "+".to_owned(), px(ZOOM_BUTTON_W)),
            (ZoomStep::Reset, pct, widest + px(space::MD)),
            (ZoomStep::Out, "−".to_owned(), px(ZOOM_BUTTON_W)),
        ];
        let h = px(ZOOM_H);
        let mut x = right;
        for (step, label, w) in parts {
            x -= w;
            let r = Rect::new((x.round(), (mid - h / 2.0).round()), (w.round(), h));
            let spec = ds::ButtonSpec::new(ds::ButtonKind::Ghost)
                .label(&label)
                .rest_tone(ds::Tone::Neutral)
                .hovered(self.hover == Some(ModalHit::Zoom(step)));
            ds::button(&mut Pen { layer, text, icons, ds: ctx }, r, spec);
            self.zoom.push((r, step));
            x -= px(ZOOM_GAP);
        }
    }

    /// The header: the title (and subtitle, after an optional icon tile), closing with
    /// the `esc` key.
    pub(super) fn paint_header(
        &mut self,
        spec: &ModalSpec<'_>,
        frame: &Frame,
        pen: &mut Pen<'_, '_>,
    ) {
        let (icons, ctx) = (pen.icons, pen.ds);
        let px = |v: f32| ctx.px(v);
        let palette = ctx.palette;
        let (p, header_h, pad) = (frame.panel, frame.header_h, frame.pad);
        let mid = p.min_y() + header_h / 2.0;
        // Close: the `esc` key, clickable (with hover); the field left of it.
        let hovered = self.hover == Some(ModalHit::Close);
        self.close = if spec.closable {
            ds::keycap(pen, ("esc", hovered), (p.max_x() - pad, mid))
        } else {
            Rect::new((p.max_x() - pad, mid), (0.0, 0.0))
        };
        self.header_field = if spec.header_field > 0.0 {
            let w = px(spec.header_field).min(p.size.width * 0.45);
            Rect::new(
                (
                    (self.close.min_x() - px(HEADER_FIELD_GAP) - w).round(),
                    (mid - px(HEADER_FIELD_H / 2.0)).round(),
                ),
                (w.round(), px(HEADER_FIELD_H)),
            )
        } else {
            Rect::default()
        };
        let right = if spec.header_field > 0.0 {
            self.header_field.min_x() - px(space::LG)
        } else {
            self.close.min_x() - px(space::LG)
        };
        let title_font = ctx.ui_font(type_scale::HEADING_XL).with_weight(Font::SEMIBOLD);
        let tm = pen.text.metrics(&title_font);
        let sub_font = ctx.ui_font(type_scale::SECONDARY);
        let sm = pen.text.metrics(&sub_font);
        let block = tm.ascent
            + tm.descent
            + spec.subtitle.map_or(0.0, |_| px(space::XS) + sm.ascent + sm.descent);
        let top = p.min_y() + (header_h - block) / 2.0;
        let mut text_x = p.min_x() + pad;
        if let Some(id) = spec.icon.and_then(|name| icons.id(name)) {
            let tile = px(ICON_TILE);
            let r = Rect::new((text_x, (mid - tile / 2.0).round()), (tile, tile));
            pen.layer.quad(
                Quad::filled(r, ctx.fade(palette.accent.with_alpha(TILE_FILL)))
                    .rounded(px(radius::LG)),
            );
            let size = px(TILE_ICON);
            let at = Rect::new(
                (
                    (r.min_x() + (tile - size) / 2.0).round(),
                    (r.min_y() + (tile - size) / 2.0).round(),
                ),
                (size, size),
            );
            draw_icon((pen.layer, icons), (id, at, ctx.fade(palette.accent)));
            text_x = r.max_x() + px(TILE_GAP);
        }
        // Cut where the field (or `esc`) starts: never under it.
        let room = (right - text_x).max(0.0);
        let title = ds::ellipsize(pen.text, (spec.title, &title_font), room);
        let title = pen.text.shape_line(&title, &title_font);
        draw_text(pen.layer, (&title, (text_x, (top + tm.ascent).round()), ctx.fade(palette.text)));
        if let Some(subtitle) = spec.subtitle {
            let subtitle = ds::ellipsize(pen.text, (subtitle, &sub_font), room);
            let shaped = pen.text.shape_line(&subtitle, &sub_font);
            let y = top + tm.ascent + tm.descent + px(space::XS) + sm.ascent;
            draw_text(pen.layer, (&shaped, (text_x, y.round()), ctx.fade(palette.text_muted)));
        }
        ds::Divider::across((p.min_x(), p.max_x()), p.min_y() + header_h).paint((pen.layer, ctx));
    }

    /// The footer, its background clipped to the panel's shape: the keys (or the status) on
    /// its left, the buttons on its right.
    pub(super) fn paint_footer(
        &mut self,
        spec: &ModalSpec<'_>,
        frame: &Frame,
        pen: &mut ui_components::ds::ScenePen<'_, '_>,
    ) {
        let ui_components::ds::ScenePen { scene, text, icons, ds: ctx } = pen.lend();
        let (p, footer_h) = (frame.panel, frame.footer_h);
        let footer = KeyFooter { panel: p, height: footer_h, pad: frame.pad, radius: radius::XL };
        self.zoom.clear();
        if spec.buttons.is_empty() && spec.status.is_none() {
            paint_key_footer(
                &mut ScenePen { scene, text, icons, ds: ctx },
                (footer, p.size.width / 2.0),
                spec.hints,
            );
            if let Some(level) = spec.zoom {
                let layer = scene.push_layer(Some(p));
                let mid = p.max_y() - footer_h / 2.0;
                self.paint_zoom(
                    &mut ui_components::ds::Pen { layer, text, icons, ds: ctx },
                    (p.max_x() - frame.pad, mid),
                    level,
                );
            }
            return;
        }
        paint_key_footer(&mut ScenePen { scene, text, icons, ds: ctx }, (footer, 0.0), &[]);
        let layer = scene.push_layer(Some(p));
        let foot = Rect::new((p.min_x(), p.max_y() - footer_h), (p.size.width, footer_h));
        let mid = foot.min_y() + footer_h / 2.0;
        let buttons: Vec<ds::FooterButton<'_>> = spec
            .buttons
            .iter()
            .enumerate()
            .map(|(i, b)| ds::FooterButton {
                label: &b.label,
                main: b.main,
                danger: b.danger,
                enabled: b.enabled,
                hovered: self.hover == Some(ModalHit::Button(i)),
                separated: b.separated,
                focused: b.focused,
                keyless: b.keyless,
            })
            .collect();
        let (areas, left) = ds::footer_buttons(
            &mut Pen { layer, text, icons, ds: ctx },
            (p.max_x() - frame.pad, mid),
            &buttons,
        );
        self.buttons = areas;
        let x = p.min_x() + frame.pad;
        let room = (left - x).max(0.0);
        let area = Rect::new((x, foot.min_y()), (room, footer_h));
        self.paint_status(
            (spec.status, spec.hints),
            area,
            &mut Pen { layer, text, icons, ds: ctx },
        );
    }

    /// The footer's left, beside its buttons (`area`): what's under way, a warning, a
    /// success, a note or a failure (each with its tooltip when cut); else the keys.
    fn paint_status(
        &mut self,
        (status, hints): (Option<&ui_components::ModalStatus>, &[KeyHint<'_>]),
        area: Rect,
        pen: &mut Pen<'_, '_>,
    ) {
        let ctx = pen.ds;
        let palette = ctx.palette;
        let (x, room) = (area.min_x(), area.size.width);
        let mid = area.min_y() + area.size.height / 2.0;
        match status {
            Some(ui_components::ModalStatus::Busy(what)) => {
                let what = ds::ellipsize(
                    pen.text,
                    (what, &ctx.ui_font(type_scale::FIELD)),
                    room - ctx.px(space::XL),
                );
                ds::loader(pen, (x, mid), &ds::Loader::with_text(&what));
            }
            Some(ui_components::ModalStatus::Warning(what)) => {
                let font = ctx.ui_font(type_scale::FIELD).with_weight(Font::SEMIBOLD);
                let at = StatusLine { area, mid, icon: None, color: palette.warning };
                self.status_tip = status_line(pen, at, (what, &font));
            }
            Some(ui_components::ModalStatus::Done(what)) => {
                let at = StatusLine { area, mid, icon: Some("check"), color: palette.vcs_added };
                self.status_tip = status_line(pen, at, (what, &ctx.ui_font(type_scale::FIELD)));
            }
            Some(ui_components::ModalStatus::Note(what)) => {
                let at = StatusLine { area, mid, icon: None, color: palette.text_muted };
                self.status_tip = status_line(pen, at, (what, &ctx.ui_font(type_scale::FIELD)));
            }
            Some(ui_components::ModalStatus::Failed(what)) => {
                let at = StatusLine { area, mid, icon: Some("alert"), color: palette.danger };
                self.status_tip = status_line(pen, at, (what, &ctx.ui_font(type_scale::FIELD)));
            }
            None => {
                let row = Rect::new(
                    (x, area.min_y() + ctx.line()),
                    (room, area.size.height - ctx.line()),
                );
                let style = ctx.palette.key_hints(ctx.scale);
                ui_kit::paint_key_hints((&mut *pen.layer, &mut *pen.text), (hints, row, &style));
            }
        }
    }

    /// The section navigation, on the left (its groups under their captions); as tabs over
    /// the content when the window is narrow or the list wouldn't fit. Returns the content
    /// area.
    pub(super) fn paint_nav(
        &mut self,
        spec: &ModalSpec<'_>,
        frame: &Frame,
        pen: &mut ui_components::ds::ScenePen<'_, '_>,
    ) -> Rect {
        let ui_components::ds::ScenePen { scene, text, icons, ds: ctx } = pen.lend();
        let px = |v: f32| ctx.px(v);
        let body = frame.body;
        let groups = group_runs(spec.sections);
        let grouped = groups.iter().any(|g| !g.caption.is_empty());
        let captions = groups.iter().filter(|g| !g.caption.is_empty()).count() as f32;
        let list_h = px(NAV_PAD + spec.nav_header + NAV_PAD)
            + spec.sections.len() as f32 * px(NAV_ROW + 2.0)
            + captions * px(ui_components::form::NAV_CAPTION + 4.0)
            + (captions - 1.0).max(0.0) * px(NAV_GROUP_GAP);
        // Tabs over the content only when the window is narrow; a list taller than its room
        // scrolls (its scrollbar in a lane of its own, right of the rows).
        if grouped && frame.panel.size.width < px(NAV_TABS_BELOW) {
            self.nav_overflows = false;
            self.reset_nav_scroll();
            return self.paint_nav_tabs(
                (spec, frame),
                &groups,
                &mut ui_components::ds::ScenePen { scene, text, icons, ds: ctx },
            );
        }
        let nav_w = px(NAV_W);
        let nav = Rect::new((body.min_x(), body.min_y()), (nav_w, body.size.height));
        let _ = Self::paint_nav_background((nav, frame), scene, ctx);
        self.nav = nav;
        self.nav_overflows = list_h > nav.size.height + 0.5;
        if !self.nav_overflows {
            self.reset_nav_scroll();
        }
        self.nav_scroll.set_viewport(nav.size.height);
        self.reveal_active(spec.active, nav.size.height);
        // Its scrollbar lies on the dividing line (no lane of its own beside the rows).
        let lane = 0.0;
        let layer = scene.push_layer(Some(nav));
        let hovered = match self.hover {
            Some(ModalHit::Section(id)) => Some(id),
            _ => None,
        };
        let (x, w) = (nav.min_x() + px(NAV_INSET), nav_w - px(NAV_INSET * 2.0) - lane);
        let top = self.nav_scroll.origin(nav.min_y());
        let mut y = top + px(space::SM) + px(spec.nav_header);
        self.nav_rows.clear();
        for (i, group) in groups.iter().enumerate() {
            y = self.paint_nav_group(
                &mut ui_components::ds::Pen { layer, text, icons, ds: ctx },
                (spec, group, i),
                (nav, (x, w), (top, y), hovered),
            );
        }
        if self.nav_overflows {
            // What was drawn, from its top (the scroll's limit).
            self.nav_scroll.measure(top, y + px(space::XS));
            // Its first paint (the rows not known before): the active one shown from the
            // next frame on (the window appearing gives it).
            self.reveal_active(spec.active, nav.size.height);
            let (content, offset) = (self.nav_scroll.content(), self.nav_scroll.offset());
            // On the line between the navigation and the page: one thin line, no gap.
            let line = (nav.max_x() + ctx.line() / 2.0, nav.min_y(), nav.size.height);
            self.nav_bar.paint_on_line_in(scene, ctx, (line, content, offset));
        }
        Rect::new(
            (nav.max_x() + ctx.line(), body.min_y()),
            (body.max_x() - nav.max_x() - ctx.line(), body.size.height),
        )
    }

    /// One group of the navigation from `y`: its caption (more room above it but the
    /// first's), then its rows (only what shows clickable). Where the next group starts.
    fn paint_nav_group(
        &mut self,
        pen: &mut ui_components::ds::Pen<'_, '_>,
        (spec, group, i): (&ModalSpec<'_>, &GroupRun<'_>, usize),
        (nav, (x, w), (top, mut y), hovered): (Rect, (f32, f32), (f32, f32), Option<&'static str>),
    ) -> f32 {
        let px = |v: f32| pen.ds.px(v);
        let sections = &spec.sections[group.range.clone()];
        // Where the group starts (the list's top for the first): its first row brought
        // into view shows its caption too.
        let group_top = if i == 0 { 0.0 } else { y - top };
        if !group.caption.is_empty() {
            // More room above each group but the first.
            if i > 0 {
                y += px(NAV_GROUP_GAP);
            }
            let open = sections.iter().any(|s| Some(s.id) == spec.active);
            y = ui_components::form::nav_caption(pen, (x, y, w), (group.caption, open));
        }
        let items: Vec<NavItem<'_>> = sections
            .iter()
            .map(|s| NavItem { icon: s.icon, label: s.label, count: None, dot: false })
            .collect();
        let selected = sections.iter().position(|s| Some(s.id) == spec.active);
        let lit = sections.iter().position(|s| Some(s.id) == hovered);
        let mut hits = Vec::new();
        let rows = &mut self.nav_rows;
        y = ui_components::form::nav_list(
            pen,
            (
                ui_components::form::NavPlace { x, y, width: w, row_h: NAV_ROW },
                ui_components::form::Nav::new(&items, selected.unwrap_or(usize::MAX), lit),
            ),
            |i, r| {
                // Only what shows is clickable (rows scrolled out aren't).
                if let Some(shown) = r.intersect(&nav) {
                    hits.push((shown, sections[i].id));
                }
                let from = if i == 0 { group_top } else { r.min_y() - top };
                rows.push((sections[i].id, from, r.max_y() - top - from));
            },
        );
        self.sections.extend(hits);
        y += px(space::XS);
        y
    }

    /// The navigation back at its top: its active section to be shown again once it scrolls
    /// (a window shrunk until it overflows, back from the tabs).
    fn reset_nav_scroll(&mut self) {
        self.nav_scroll = ui_components::ScrollState::default();
        self.nav_revealed = None;
    }

    /// The active section's row brought into the navigation's view (`view` tall) when it
    /// changed since it was last shown: scrolled just enough (`row_keys::scrolled_to`), from
    /// where the rows stood at the last paint (or, at its first, as they were just drawn).
    fn reveal_active(&mut self, active: Option<&'static str>, view: f32) {
        // A list that fits shows every row, and one not measured yet can't scroll: nothing
        // brought in, nothing marked shown (once it overflows and is measured, it is).
        if !self.nav_overflows || self.nav_scroll.max() <= 0.0 || active == self.nav_revealed {
            return;
        }
        let Some((_, top, height)) = self.nav_rows.iter().find(|(id, ..)| Some(*id) == active)
        else {
            return;
        };
        let scroll = self.nav_scroll.offset();
        let to = ui_components::row_keys::scrolled_to(
            (*top, *height),
            (scroll, view, self.nav_scroll.max()),
        );
        self.nav_scroll.scroll_to(to);
        self.nav_revealed = active;
    }

    /// The navigation as tabs over the content: the groups, then the chosen group's
    /// sections (a group's tab opens its first). Returns the content area under them.
    pub(super) fn paint_nav_tabs(
        &mut self,
        (spec, frame): (&ModalSpec<'_>, &Frame),
        groups: &[GroupRun<'_>],
        pen: &mut ui_components::ds::ScenePen<'_, '_>,
    ) -> Rect {
        let (scene, text, icons, ctx) = (&mut *pen.scene, &mut *pen.text, pen.icons, &pen.ds);
        let px = |v: f32| ctx.px(v);
        let body = frame.body;
        let room = if spec.nav_header > 0.0 { px(NAV_HEADER_GAP + spec.nav_header) } else { 0.0 };
        self.nav = Rect::new((body.min_x(), body.min_y()), (body.size.width, room));
        let layer = scene.push_layer(Some(frame.panel));
        let pad = px(NAV_TABS_PAD);
        let (x, w) = (body.min_x() + pad, body.size.width - 2.0 * pad);
        let active = spec.sections.iter().position(|s| Some(s.id) == spec.active);
        let chosen = active.and_then(|a| groups.iter().position(|g| g.range.contains(&a)));
        let hovered = match self.hover {
            Some(ModalHit::Section(id)) => spec.sections.iter().position(|s| s.id == id),
            _ => None,
        };
        let group_items: Vec<NavItem<'_>> = groups
            .iter()
            .map(|g| NavItem { icon: g.icon, label: g.caption, count: None, dot: false })
            .collect();
        let lit = hovered.and_then(|h| groups.iter().position(|g| g.range.start == h));
        let mut hits = Vec::new();
        let y = ui_components::form::nav_tabs(
            &mut ui_components::ds::Pen { layer, text, icons, ds: ctx },
            (
                (x, body.min_y() + room + px(NAV_TABS_TOP), w),
                ui_components::form::Nav::new(&group_items, chosen.unwrap_or(usize::MAX), lit),
            ),
            |i, r| hits.push((r, spec.sections[groups[i].range.start].id)),
        );
        let shown = &groups[chosen.unwrap_or(0).min(groups.len().saturating_sub(1))];
        let sections = &spec.sections[shown.range.clone()];
        let items: Vec<NavItem<'_>> = sections
            .iter()
            .map(|s| NavItem { icon: s.icon, label: s.label, count: None, dot: false })
            .collect();
        let selected = sections.iter().position(|s| Some(s.id) == spec.active);
        let lit =
            hovered.and_then(|h| h.checked_sub(shown.range.start)).filter(|i| *i < items.len());
        let y = ui_components::form::nav_tabs(
            &mut ui_components::ds::Pen { layer, text, icons, ds: ctx },
            (
                (x, y + px(NAV_TAB_GAP), w),
                ui_components::form::Nav::new(&items, selected.unwrap_or(usize::MAX), lit),
            ),
            |i, r| hits.push((r, sections[i].id)),
        );
        // A page's tab before its group's (the group's opens the same page).
        hits.reverse();
        self.sections.extend(hits);
        Rect::new((body.min_x(), y), (body.size.width, (body.max_y() - y).max(0.0)))
    }

    /// The navigation's background and its border on the right; returns the layer its
    /// sections are drawn on.
    pub(super) fn paint_nav_background<'s>(
        (nav, frame): (Rect, &Frame),
        scene: &'s mut Scene,
        ctx: &Ctx<'_>,
    ) -> &'s mut Layer {
        let palette = ctx.palette;
        let nav_w = nav.size.width;
        // The navigation on the theme's side-panel color. With no footer it reaches the
        // panel's bottom, so its corner follows the panel's (the rect runs past the
        // navigation up and right, clipped to it, so only that corner is round); above a
        // footer it's square.
        let fill = ctx.fade(palette.sidebar_background);
        let under = scene.push_layer(Some(nav));
        // Inside the panel's border (it stays drawn on the left edge).
        if frame.footer_h > 0.0 {
            let inside = Rect::new(
                (nav.min_x() + ctx.line(), nav.min_y()),
                (nav_w - ctx.line(), nav.size.height),
            );
            under.quad(Quad::filled(inside, fill));
        } else {
            let r = ctx.px(radius::XL) - ctx.line();
            under.quad(
                Quad::filled(
                    Rect::new(
                        (nav.min_x() + ctx.line(), nav.min_y() - r),
                        (nav_w + r, nav.size.height + r - ctx.line()),
                    ),
                    fill,
                )
                .rounded(r),
            );
        }
        let layer = scene.push_layer(Some(frame.panel));
        ds::Divider::down(nav.max_x(), (nav.min_y(), nav.max_y())).paint((layer, ctx));
        layer
    }
}

/// The panel's width: its size's, or (fitted) as wide as its content asked and its title
/// needs with what's beside it; never past the window `v`.
fn panel_width(
    spec: &ModalSpec<'_>,
    (w, v): (f32, Rect),
    (text, ctx): (&mut text_layout::TextSystem, &Ctx<'_>),
) -> f32 {
    let px = |v: f32| ctx.px(v);
    match spec.fit_width {
        Some(least) => {
            // The title's own width with what's beside it: the margins, the icon's tile,
            // the gap before `esc` and its cap.
            let title_font = ctx.ui_font(type_scale::HEADING_XL).with_weight(Font::SEMIBOLD);
            let title = if spec.title_widens {
                text.shape_line(spec.title, &title_font).width
            } else {
                0.0
            };
            let tile = if spec.icon.is_some() { px(ICON_TILE + TILE_GAP) } else { 0.0 };
            let chrome = px(FRAME_PAD) * 2.0 + tile + px(space::LG) + px(CHROME_EXTRA);
            // The content inside the panel's border on both sides: as wide as it asked.
            let least = (px(least.min(w)) + 2.0 * ctx.line()).min(px(w));
            if spec.title_widens { (title + chrome).clamp(least, px(w)) } else { least }
        }
        None => px(w),
    }
    .min(v.size.width - px(VIEW_MARGIN))
}

/// The panel's header, footer and whole height: its size's, or fitted to its content's
/// (`spec.fit`); never past the window `v`.
fn panel_heights(spec: &ModalSpec<'_>, (h, v): (f32, Rect), ctx: &Ctx<'_>) -> (f32, f32, f32) {
    let px = |v: f32| ctx.px(v);
    let header_h = if spec.subtitle.is_some() { px(HEADER_H_SUBTITLED) } else { px(HEADER_H) };
    let footer_h = if !spec.buttons.is_empty() || spec.status.is_some() {
        px(ds::MODAL_FOOTER_H)
    } else if spec.hints.is_empty() {
        0.0
    } else {
        px(HINTS_H)
    };
    let wanted =
        // The header's line and the border under the content.
        spec.fit.map_or(px(h), |fit| {
            (header_h + 2.0 * ctx.line() + px(fit) + footer_h).min(px(h))
        });
    let height = wanted.min(v.size.height - px(VIEW_MARGIN));
    (header_h, footer_h, height)
}

/// The panel's parts: its header, its footer and the body between them, inside its border
/// (the content never covers it, nor the footer's line).
fn frame_of(p: Rect, (header_h, footer_h): (f32, f32), ctx: &Ctx<'_>) -> Frame {
    let px = |v: f32| ctx.px(v);
    Frame {
        panel: p,
        pad: px(FRAME_PAD),
        header_h,
        footer_h,
        // Inside the panel's border (the content never covers it, nor the footer's line).
        body: Rect::new(
            (p.min_x() + ctx.line(), p.min_y() + header_h + ctx.line()),
            (
                p.size.width - 2.0 * ctx.line(),
                p.size.height - header_h - 2.0 * ctx.line() - footer_h,
            ),
        ),
    }
}
