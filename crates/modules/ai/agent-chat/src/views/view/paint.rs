//! The chat's drawing: its foot (the permission waited for, the field, the status line) and
//! its conversation's items.

use super::*;
use ui_components::ds::Pen;
use ui_components::ds::space;
use ui_components::ds::type_scale;

/// One of an item's lines at `(x, top)`: its icon, its text, a link's underline while
/// `hovered` says so.
/// Where a link is, to be hit.
fn paint_line(
    pen: &mut Pen<'_, '_>,
    (line, hovered): (&layout::Line, &dyn Fn(Link) -> bool),
    ((x, top), (line_h, font)): ((f32, f32), (f32, &text_layout::Font)),
) -> Option<(Rect, Link)> {
    let ds = pen.ds;
    let px = |v: f32| ds.px(v);
    let color = line.ink.color(ds.palette);
    let mut lx = x + px(line.indent);
    if let Some(id) = line.icon.and_then(|i| pen.icons.id(i)) {
        let s = px(LINE_ICON);
        ui_kit::draw_icon(
            (pen.layer, pen.icons),
            (id, Rect::new((lx, top + (line_h - s) / 2.0), (s, s)), color),
        );
        lx += px(LINE_ICON_ROOM);
    }
    let shaped = pen.text.shape_line(&line.text, font);
    draw_text(pen.layer, (&shaped, (lx, ds::optical_baseline(top, line_h, font)), color));
    let link = line.link?;
    if hovered(link) {
        let under =
            Rect::new((lx, top + line_h - px(LINK_UNDERLINE_UP)), (shaped.width, ds.line()));
        pen.layer.quad(Quad::filled(under, color));
    }
    Some((Rect::new((lx, top), (shaped.width, line_h)), link))
}

// The chat's sizes (logical pixels) and tints (alpha of the color they tint).

/// The status line's height (who, how it stands, "Terminal").
const STATUS_H: f32 = 30.0;
/// The room on the status line kept for its "Terminal" button.
const STATUS_BUTTON_ROOM: f32 = 120.0;
/// Between the field and the status line under it.
const FIELD_GAP: f32 = 6.0;
/// Between the conversation and what's under it (the field, a permission's card).
const FOOT_GAP: f32 = 10.0;
/// The send button's place in the field: from its right edge, from its top.
const SEND_FROM_RIGHT: f32 = 36.0;
const SEND_FROM_TOP: f32 = 6.0;
/// A permission's card: its height, its text's inset, its choices' middle above its bottom.
const PERMISSION_H: f32 = 76.0;
const PERMISSION_PAD: f32 = 14.0;
const CHOICES_UP: f32 = 22.0;
/// A permission's card: the accent's fill and its border.
const PERMISSION_FILL: f32 = 0.06;
const PERMISSION_EDGE: f32 = 0.3;
/// The missing adapter's note: its text and its button above the conversation's end, and
/// the room it takes.
const MISSING_TEXT_UP: f32 = 48.0;
const MISSING_BUTTON_UP: f32 = 20.0;
const MISSING_H: f32 = 64.0;
/// Between two items of the conversation, and inside a message's bubble.
const ITEM_GAP: f32 = 14.0;
const BUBBLE_PAD: f32 = 10.0;
/// The accent's fill of the user's bubble.
const BUBBLE_FILL: f32 = 0.1;
/// A line's icon, and the room it takes before the text.
const LINE_ICON: f32 = 13.0;
const LINE_ICON_ROOM: f32 = 22.0;
/// A link's underline, above its line's bottom.
const LINK_UNDERLINE_UP: f32 = 5.0;
/// The column's room on both sides together, and its least width.
const COLUMN_MARGINS: f32 = 48.0;
const COLUMN_MIN: f32 = 200.0;

impl ChatView {
    /// The foot: the permission waited for, the field, the status line. Returns where the
    /// conversation ends (its bottom).
    pub(super) fn paint_foot(
        &mut self,
        ctx: &mut ViewerPaint<'_>,
        ds: &Ctx<'_>,
        column: Rect,
    ) -> f32 {
        let px = |v: f32| ds.px(v);
        let b = ctx.bounds;
        let layer = ctx.scene.push_layer(Some(b));
        let status_h = px(STATUS_H);
        let status_top = b.max_y() - px(space::SM) - status_h;
        // The status line: who, how it stands; "Terminal" on its right.
        self.paint_status((layer, ctx.text, ctx.icons), ds, (column, status_top, status_h));
        // The field, with send (or stop while a turn runs).
        let field =
            self.paint_field((layer, ctx.text, ctx.icons), ds, (column, status_top, ctx.focused));
        let mut bottom = field.min_y() - px(FOOT_GAP);
        // A permission waited for: what for, its choices.
        if let Some(permission) = self.conversation().permission.clone() {
            bottom = self.paint_permission(
                (layer, ctx.text, ctx.icons),
                ds,
                ((column, bottom), &permission),
            );
        }
        // Its adapter missing: how it's installed.
        if let Phase::Missing(install) = self.phase() {
            let install = install.clone();
            bottom = self.paint_missing(
                (layer, ctx.text, ctx.icons),
                ds,
                ((column, bottom), install.as_ref()),
            );
        }
        bottom
    }

    /// The status line: who, how it stands; "Terminal" on its right.
    fn paint_status(
        &mut self,
        (layer, text, icons): (&mut render_api::Layer, &mut text_layout::TextSystem, &icons::Icons),
        ds: &Ctx<'_>,
        (column, status_top, status_h): (Rect, f32, f32),
    ) {
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let small = ds.ui_font(type_scale::SECONDARY);
        let name = self.agent().map(|a| a.name()).unwrap_or_default();
        let state = match self.phase() {
            Phase::Idle | Phase::Starting => t("chat.starting"),
            Phase::Missing(_) => t("chat.missing"),
            Phase::Failed(why) => why.clone(),
            Phase::Moved => String::new(),
            Phase::Running(_) if self.chat.model().session.get().is_none() => t("chat.opening"),
            Phase::Running(_) if self.conversation().running => t("chat.working"),
            Phase::Running(_) => {
                self.chat.model().problem.get().clone().unwrap_or_else(|| t("chat.ready"))
            }
        };
        let line = if name.is_empty() { state } else { format!("{name} · {state}") };
        let room = column.size.width - px(STATUS_BUTTON_ROOM);
        let line = ds::ellipsize(text, (&line, &small), room.max(0.0));
        let shaped = text.shape_line(&line, &small);
        draw_text(
            layer,
            (
                &shaped,
                (column.min_x(), ds::optical_baseline(status_top, status_h, &small)),
                p.text_muted,
            ),
        );
        if self.start.is_some() && !matches!(self.phase(), Phase::Moved) {
            let label = t("chat.terminal");
            let width = ds::button_width(
                (text, ds),
                &ButtonSpec::new(ButtonKind::Secondary).label(&label),
                px(TEXT_BUTTON_H),
            );
            let x = column.max_x() - width;
            let hovered = self.hover == Some(Hit::Terminal);
            let r = text_button(
                (layer, (text, icons), ds),
                ((x, status_top + status_h / 2.0), &label),
                (hovered, false),
            );
            self.hits.push((r, Hit::Terminal));
        }
    }

    /// The field, with send (or stop while a turn runs) in its room on the right. Its place.
    fn paint_field(
        &mut self,
        (layer, text, icons): (&mut render_api::Layer, &mut text_layout::TextSystem, &icons::Icons),
        ds: &Ctx<'_>,
        (column, status_top, focused): (Rect, f32, bool),
    ) -> Rect {
        let px = |v: f32| ds.px(v);
        let field = Rect::new(
            (column.min_x(), status_top - px(FIELD_GAP) - px(FIELD_H)),
            (column.size.width, px(FIELD_H)),
        );
        self.field = field;
        let size = px(button_size::SPACIOUS);
        let button = Rect::new(
            (field.max_x() - px(SEND_FROM_RIGHT), field.min_y() + px(SEND_FROM_TOP)),
            (size, size),
        );
        let running = self.conversation().running;
        // Send in the accent, Stop in the danger color: a filled circle while it can act.
        let (hit, icon, kind) = if running {
            (Hit::Stop, "stop", ButtonKind::Danger)
        } else {
            (Hit::Send, "arrow-up", ButtonKind::Primary)
        };
        let ready = self.chat.model().ready();
        let spec = ButtonSpec::new(kind)
            .icon(icon)
            .icon_size(SEND_ICON)
            .round()
            .enabled(ready && (running || !self.input.text().trim().is_empty()))
            .hovered(self.hover == Some(hit));
        // The shared field, send kept in its room on the right (the text scrolls short of it).
        let style = ui_kit::TextInputStyle {
            radius: px(radius::LG),
            padding: px(FIELD_PADDING),
            trail: field.max_x() - button.min_x() - px(FIELD_PADDING) * 0.5 + px(SEND_GAP),
            ..ds::field_style(ds, ds.ui_font(type_scale::BODY), false)
        };
        self.input.paint((layer, text), (field, focused), (&t("chat.placeholder"), &style));
        ds::button(&mut Pen { layer, text, icons, ds }, button, spec);
        self.hits.push((button, hit));
        field
    }

    /// A permission waited for, in a card over `bottom`: what for, its choices. Where the
    /// conversation ends now.
    fn paint_permission(
        &mut self,
        (layer, text, icons): (&mut render_api::Layer, &mut text_layout::TextSystem, &icons::Icons),
        ds: &Ctx<'_>,
        ((column, bottom), permission): ((Rect, f32), &acp::conversation::Permission),
    ) -> f32 {
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let card_h = px(PERMISSION_H);
        let card = Rect::new((column.min_x(), bottom - card_h), (column.size.width, card_h));
        layer.quad(
            Quad::filled(card, p.accent.with_alpha(PERMISSION_FILL))
                .rounded(px(radius::LG))
                .bordered(ds.line(), p.accent.with_alpha(PERMISSION_EDGE)),
        );
        let font = ds.ui_font(type_scale::FIELD);
        let what = if permission.title.is_empty() {
            t("chat.permission")
        } else {
            permission.title.clone()
        };
        let what = ds::ellipsize(text, (&what, &font), card.size.width - px(PERMISSION_PAD * 2.0));
        let shaped = text.shape_line(&what, &font);
        draw_text(
            layer,
            (&shaped, (card.min_x() + px(PERMISSION_PAD), card.min_y() + px(space::XL)), p.text),
        );
        let mut x = card.min_x() + px(PERMISSION_PAD);
        let mid = card.max_y() - px(CHOICES_UP);
        for (i, choice) in permission.choices.iter().enumerate() {
            let primary = choice.kind.starts_with("allow");
            let hovered = self.hover == Some(Hit::Choice(i));
            let r = text_button(
                (layer, (text, icons), ds),
                ((x, mid), &choice.name),
                (hovered, primary),
            );
            self.hits.push((r, Hit::Choice(i)));
            x = r.max_x() + px(space::SM);
        }
        card.min_y() - px(FOOT_GAP)
    }

    /// Its adapter missing: how it's installed (its button when it can be). Where the
    /// conversation ends now.
    fn paint_missing(
        &mut self,
        (layer, text, icons): (&mut render_api::Layer, &mut text_layout::TextSystem, &icons::Icons),
        ds: &Ctx<'_>,
        ((column, bottom), install): ((Rect, f32), Option<&agents::Launch>),
    ) -> f32 {
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let font = ds.ui_font(type_scale::FIELD);
        let says = install.map_or_else(|| t("chat.missing_detail"), |l| l.display());
        let says = ds::ellipsize(text, (&says, &font), column.size.width);
        let shaped = text.shape_line(&says, &font);
        draw_text(layer, (&shaped, (column.min_x(), bottom - px(MISSING_TEXT_UP)), p.text_muted));
        if install.is_some() {
            let hovered = self.hover == Some(Hit::Install);
            let r = text_button(
                (layer, (text, icons), ds),
                ((column.min_x(), bottom - px(MISSING_BUTTON_UP)), &t("chat.install")),
                (hovered, true),
            );
            self.hits.push((r, Hit::Install));
        }
        bottom - px(MISSING_H)
    }

    pub(super) fn paint_items(
        &mut self,
        (ctx, ds): (&mut ViewerPaint<'_>, &Ctx<'_>),
        (column, bottom): (Rect, f32),
    ) {
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let font = ds.ui_font(type_scale::BODY);
        let line_h = (font.size * LINE).round();
        let gap = px(ITEM_GAP);
        let bubble_pad = px(BUBBLE_PAD);
        self.lay_out(ctx.text, &font, column.size.width);
        self.area = Rect::new(
            (ctx.bounds.min_x(), ctx.bounds.min_y()),
            (ctx.bounds.size.width, (bottom - ctx.bounds.min_y()).max(0.0)),
        );
        let heights: Vec<f32> = self
            .laid
            .iter()
            .map(|l| l.lines.len() as f32 * line_h + if l.bubble { bubble_pad * 2.0 } else { 0.0 })
            .collect();
        let content = heights.iter().sum::<f32>() + gap * heights.len() as f32 + px(space::LG);
        self.max_scroll = (content - self.area.size.height).max(0.0);
        if self.following {
            self.scroll = self.max_scroll;
        }
        self.scroll = self.scroll.min(self.max_scroll);
        let scroll = self.scroll.round();
        let layer = ctx.scene.push_layer(Some(self.area));
        let mut y = self.area.min_y() + px(space::LG) - scroll;
        for (laid, h) in self.laid.iter().zip(&heights) {
            if y > self.area.max_y() {
                break;
            }
            if y + h < self.area.min_y() {
                y += h + gap;
                continue;
            }
            let mut x = column.min_x();
            let mut top = y;
            if laid.bubble {
                let widest = laid
                    .lines
                    .iter()
                    .map(|l| ctx.text.shape_line(&l.text, &font).width)
                    .fold(0.0, f32::max);
                let w = widest + bubble_pad * 2.0;
                let r = Rect::new((column.max_x() - w, y), (w, *h));
                layer.quad(
                    Quad::filled(r, p.accent.with_alpha(BUBBLE_FILL)).rounded(px(radius::LG)),
                );
                x = r.min_x() + bubble_pad;
                top += bubble_pad;
            }
            for line in &laid.lines {
                let hovered = |link: Link| self.hover == Some(Hit::Link(link));
                let pen =
                    &mut Pen { layer: &mut *layer, text: &mut *ctx.text, icons: ctx.icons, ds };
                if let Some((r, link)) =
                    paint_line(pen, (line, &hovered), ((x, top), (line_h, &font)))
                    && let Some(visible) = r.intersect(&self.area)
                {
                    self.hits.push((visible, Hit::Link(link)));
                }
                top += line_h;
            }
            y += h + gap;
        }
        let total = self.max_scroll + self.area.size.height;
        self.bar.paint(ctx.scene, (p, ctx.scale), (self.area, total, scroll));
    }
}

impl ChatView {
    /// Draws the view (its [`Viewer::paint`]).
    pub(super) fn paint_view(&mut self, mut ctx: ViewerPaint<'_>) {
        if ctx.waker.is_some() {
            self.waker.clone_from(&ctx.waker);
        }
        #[cfg(feature = "snapshot")]
        let sample = self.sample;
        #[cfg(not(feature = "snapshot"))]
        let sample = false;
        if matches!(self.phase(), Phase::Idle) && !sample {
            self.begin();
        }
        self.take();
        let ds = Ctx::new(ctx.palette, ctx.scale);
        let b = ctx.bounds;
        ctx.scene.push_layer(Some(b)).quad(Quad::filled(b, ctx.palette.editor_background));
        let width = ds.px(COLUMN).min(b.size.width - ds.px(COLUMN_MARGINS)).max(ds.px(COLUMN_MIN));
        let column = Rect::new(
            ((b.min_x() + (b.size.width - width) / 2.0).round(), b.min_y()),
            (width, b.size.height),
        );
        self.hits.clear();
        let bottom = self.paint_foot(&mut ctx, &ds, column);
        self.paint_items((&mut ctx, &ds), (column, bottom));
    }
}
