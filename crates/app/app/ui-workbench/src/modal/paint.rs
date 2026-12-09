//! `Modal` drawn: its parts painted on the scene.

use super::*;
use ui_components::Painter;
use ui_components::ds::Pen;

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
        let width = match spec.fit_width {
            Some(least) => {
                // The title's own width with what's beside it: the margins, the icon's tile,
                // the gap before `esc` and its cap.
                let title_font = ctx.ui_font(3.0).with_weight(Font::SEMIBOLD);
                let title = if spec.title_widens {
                    text.shape_line(spec.title, &title_font).width
                } else {
                    0.0
                };
                let tile = if spec.icon.is_some() { px(38.0 + 14.0) } else { 0.0 };
                let chrome = px(22.0) * 2.0 + tile + px(16.0) + px(40.0);
                // The content inside the panel's border on both sides: as wide as it asked.
                let least = (px(least.min(w)) + 2.0 * ctx.line()).min(px(w));
                if spec.title_widens { (title + chrome).clamp(least, px(w)) } else { least }
            }
            None => px(w),
        }
        .min(v.size.width - px(48.0));
        let header_h = if spec.subtitle.is_some() { px(68.0) } else { px(56.0) };
        let footer_h = if !spec.buttons.is_empty() || spec.status.is_some() {
            px(ds::MODAL_FOOTER_H)
        } else if spec.hints.is_empty() {
            0.0
        } else {
            px(44.0)
        };
        let wanted =
            // The header's line and the border under the content.
            spec.fit.map_or(px(h), |fit| {
                (header_h + 2.0 * ctx.line() + px(fit) + footer_h).min(px(h))
            });
        let height = wanted.min(v.size.height - px(48.0));
        let lift = (1.0 - t) * px(10.0);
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

        let frame = Frame {
            panel: p,
            pad: px(22.0),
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
        };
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
        let font = ctx.ui_font(-0.5);
        let pct = format!("{}%", (level * 100.0).round());
        let widest = text.shape_line("000%", &font).width;
        let parts = [
            (ZoomStep::In, "+".to_owned(), px(22.0)),
            (ZoomStep::Reset, pct, widest + px(12.0)),
            (ZoomStep::Out, "−".to_owned(), px(22.0)),
        ];
        let h = px(24.0);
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
            x -= px(2.0);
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
        let Pen { layer, text, icons, ds: ctx } = pen.lend();
        let px = |v: f32| ctx.px(v);
        let palette = ctx.palette;
        let (p, header_h, pad) = (frame.panel, frame.header_h, frame.pad);
        let mid = p.min_y() + header_h / 2.0;
        // Close: the `esc` key, clickable (with hover); the field left of it.
        let hovered = self.hover == Some(ModalHit::Close);
        self.close = if spec.closable {
            ds::keycap(
                &mut Pen { layer, text, icons, ds: ctx },
                ("esc", hovered),
                (p.max_x() - pad, mid),
            )
        } else {
            Rect::new((p.max_x() - pad, mid), (0.0, 0.0))
        };
        self.header_field = if spec.header_field > 0.0 {
            let w = px(spec.header_field).min(p.size.width * 0.45);
            Rect::new(
                ((self.close.min_x() - px(14.0) - w).round(), (mid - px(17.0)).round()),
                (w.round(), px(34.0)),
            )
        } else {
            Rect::default()
        };
        let right = if spec.header_field > 0.0 {
            self.header_field.min_x() - px(16.0)
        } else {
            self.close.min_x() - px(16.0)
        };
        let title_font = ctx.ui_font(3.0).with_weight(Font::SEMIBOLD);
        let tm = text.metrics(&title_font);
        let sub_font = ctx.ui_font(-1.0);
        let sm = text.metrics(&sub_font);
        let block = tm.ascent
            + tm.descent
            + spec.subtitle.map_or(0.0, |_| px(4.0) + sm.ascent + sm.descent);
        let top = p.min_y() + (header_h - block) / 2.0;
        let mut text_x = p.min_x() + pad;
        if let Some(id) = spec.icon.and_then(|name| icons.id(name)) {
            let tile = px(38.0);
            let r = Rect::new((text_x, (mid - tile / 2.0).round()), (tile, tile));
            layer.quad(
                Quad::filled(r, ctx.fade(palette.accent.with_alpha(0.12))).rounded(px(radius::LG)),
            );
            let size = px(20.0);
            let at = Rect::new(
                (
                    (r.min_x() + (tile - size) / 2.0).round(),
                    (r.min_y() + (tile - size) / 2.0).round(),
                ),
                (size, size),
            );
            draw_icon((layer, icons), (id, at, ctx.fade(palette.accent)));
            text_x = r.max_x() + px(14.0);
        }
        // Cut where the field (or `esc`) starts: never under it.
        let room = (right - text_x).max(0.0);
        let title = ds::ellipsize(text, (spec.title, &title_font), room);
        let title = text.shape_line(&title, &title_font);
        draw_text(layer, (&title, (text_x, (top + tm.ascent).round()), ctx.fade(palette.text)));
        if let Some(subtitle) = spec.subtitle {
            let subtitle = ds::ellipsize(text, (subtitle, &sub_font), room);
            let shaped = text.shape_line(&subtitle, &sub_font);
            let y = top + tm.ascent + tm.descent + px(4.0) + sm.ascent;
            draw_text(layer, (&shaped, (text_x, y.round()), ctx.fade(palette.text_muted)));
        }
        ds::divider((layer, ctx), (p.min_x(), p.max_x()), p.min_y() + header_h);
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
        let palette = ctx.palette;
        let area = Rect::new((x, foot.min_y()), (room, footer_h));
        match spec.status {
            Some(ui_components::ModalStatus::Busy(what)) => {
                let what = ds::ellipsize(text, (what, &ctx.ui_font(-0.5)), room - ctx.px(24.0));
                ds::loader(
                    &mut Pen { layer, text, icons, ds: ctx },
                    (x, mid),
                    &ds::Loader::with_text(&what),
                );
            }
            Some(ui_components::ModalStatus::Warning(what)) => {
                let font = ctx.ui_font(-0.5).with_weight(Font::SEMIBOLD);
                let at = StatusLine { area, mid, icon: None, color: palette.warning };
                self.status_tip =
                    status_line(&mut Pen { layer, text, icons, ds: ctx }, at, (what, &font));
            }
            Some(ui_components::ModalStatus::Done(what)) => {
                let at = StatusLine { area, mid, icon: Some("check"), color: palette.vcs_added };
                self.status_tip = status_line(
                    &mut Pen { layer, text, icons, ds: ctx },
                    at,
                    (what, &ctx.ui_font(-0.5)),
                );
            }
            Some(ui_components::ModalStatus::Note(what)) => {
                let at = StatusLine { area, mid, icon: None, color: palette.text_muted };
                self.status_tip = status_line(
                    &mut Pen { layer, text, icons, ds: ctx },
                    at,
                    (what, &ctx.ui_font(-0.5)),
                );
            }
            Some(ui_components::ModalStatus::Failed(what)) => {
                let at = StatusLine { area, mid, icon: Some("alert"), color: palette.danger };
                self.status_tip = status_line(
                    &mut Pen { layer, text, icons, ds: ctx },
                    at,
                    (what, &ctx.ui_font(-0.5)),
                );
            }
            None => {
                let row = Rect::new((x, foot.min_y() + ctx.line()), (room, footer_h - ctx.line()));
                let style = ctx.palette.key_hints(ctx.scale);
                ui_kit::paint_key_hints((layer, text), (spec.hints, row, &style));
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
        let list_h = px(8.0 + spec.nav_header + 8.0)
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
        let nav_w = px(200.0);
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
        let (x, w) = (nav.min_x() + px(10.0), nav_w - px(20.0) - lane);
        let top = self.nav_scroll.origin(nav.min_y());
        let mut y = top + px(8.0) + px(spec.nav_header);
        self.nav_rows.clear();
        for (i, group) in groups.iter().enumerate() {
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
                y = ui_components::form::nav_caption(
                    &mut ui_components::ds::Pen { layer, text, icons, ds: ctx },
                    (x, y, w),
                    (group.caption, open),
                );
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
                &mut ui_components::ds::Pen { layer, text, icons, ds: ctx },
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
            y += px(4.0);
        }
        if self.nav_overflows {
            // What was drawn, from its top (the scroll's limit).
            self.nav_scroll.measure(top, y + px(4.0));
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
        let room = if spec.nav_header > 0.0 { px(12.0 + spec.nav_header) } else { 0.0 };
        self.nav = Rect::new((body.min_x(), body.min_y()), (body.size.width, room));
        let layer = scene.push_layer(Some(frame.panel));
        let pad = px(16.0);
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
                (x, body.min_y() + room + px(6.0), w),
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
                (x, y + px(2.0), w),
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
        ds::divider_vertical((layer, ctx), nav.max_x(), (nav.min_y(), nav.max_y()));
        layer
    }
}
