//! Drawing the view: what it shows, laid out from its state.

use super::*;
use ui_components::ds::Pen;
use ui_components::ds::space;
use ui_components::ds::type_scale;

/// The log (logical pixels): its header, a row, after the name, after the time, a transfer's
/// icon and the room it takes, the room kept for its detail, its name's least room.
const HEADER_H: f32 = 44.0;
const ROW_H: f32 = 28.0;
const NAME_GAP: f32 = 10.0;
const TIME_GAP: f32 = 14.0;
const ICON: f32 = 14.0;
const ICON_ROOM: f32 = 24.0;
const DETAIL_ROOM: f32 = 120.0;
const NAME_LEAST: f32 = 80.0;

impl TransferLog {
    /// Draws the view (its [`Viewer::paint`]).
    pub(super) fn paint_view(&mut self, ctx: ViewerPaint<'_>) {
        let ds = Ctx::new(ctx.palette, ctx.scale);
        let p = ctx.palette;
        let px = |v: f32| ds.px(v);
        let b = ctx.bounds;
        let layer = ctx.scene.push_layer(Some(b));
        layer.quad(Quad::filled(b, p.editor_background).rounded(px(radius::CARD)));
        let Some(state) = self.project.and_then(crate::session::session) else {
            ds::empty_state(
                &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
                b,
                (&t("remote.not_remote"), None),
            );
            return;
        };
        // The header: the connection, where, and whether it's busy.
        let header_h = px(HEADER_H);
        let len = paint_log_header(
            &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
            &state,
            Rect::new((b.min_x(), b.min_y()), (b.size.width, header_h)),
        );
        ds::Divider::across((b.min_x(), b.max_x()), b.min_y() + header_h)
            .card()
            .paint((layer, &ds));
        self.list =
            Rect::new((b.min_x(), b.min_y() + header_h), (b.size.width, b.size.height - header_h));
        if len == 0 {
            ds::empty_state(
                &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
                self.list,
                (&t("remote.no_transfers"), None),
            );
            return;
        }
        // The transfers, newest first.
        self.row_h = px(ROW_H);
        self.max_scroll = (len as f32 * self.row_h - self.list.size.height).max(0.0);
        self.scroll = self.scroll.min(self.max_scroll);
        // Whole pixels: no jitter with trackpad momentum.
        let scroll = self.scroll.round();
        let rows = ctx.scene.push_layer(Some(self.list));
        let first = (scroll / self.row_h) as usize;
        let visible = (self.list.size.height / self.row_h) as usize + 2;
        let shown: Vec<_> = state
            .log
            .lock()
            .map(|l| l.iter().rev().skip(first).take(visible).cloned().collect())
            .unwrap_or_default();
        let pen = &mut Pen { layer: rows, text: ctx.text, icons: ctx.icons, ds: &ds };
        for (i, transfer) in shown.iter().enumerate().map(|(i, t)| (first + i, t)) {
            let top = self.list.min_y() + i as f32 * self.row_h - scroll;
            paint_transfer(pen, transfer, (top, self.row_h, (self.list.min_x(), b.max_x())));
        }
        // The app's scrollbar, along the list's right edge.
        let content = self.max_scroll + self.list.size.height;
        self.bar.paint(ctx.scene, (p, ctx.scale), (self.list, content, scroll));
    }
}

/// The log's header in `head`: the connection's name, its address, how many transfers run
/// now, how many there were (on the right). How many there were.
fn paint_log_header(pen: &mut Pen<'_, '_>, state: &crate::session::State, head: Rect) -> usize {
    let ds = pen.ds;
    let (p, px) = (ds.palette, |v: f32| ds.px(v));
    let (b, header_h) = (head, head.size.height);
    let mid = b.min_y() + header_h / 2.0;
    let strong = ds.ui_font(type_scale::BODY).with_weight(Font::SEMIBOLD);
    let small = ds.ui_font(type_scale::SECONDARY);
    let mut x = b.min_x() + px(space::LG);
    let name = pen.text.shape_line(&state.saved.connection.name, &strong);
    draw_text(pen.layer, (&name, (x, ds::optical_baseline(b.min_y(), header_h, &strong)), p.text));
    x += name.width + px(NAME_GAP);
    let address = state.saved.connection.address();
    let chip = ds::Badge::new(&address).tone(Tone::Neutral).paint(&mut pen.lend(), x, mid);
    x = chip.max_x() + px(space::MD);
    let busy = state.with_shown(|s| *s.busy.get());
    if busy > 0 {
        let label = tr!("remote.transferring", count = busy);
        ds::loader(
            &mut pen.lend(),
            (x, mid),
            &ds::Loader { size: 14.0, ..ds::Loader::with_text(&label) },
        );
    }
    // Only counted here; the rows drawn are copied below (not the whole log every frame).
    let len = state.with_shown(|s| s.log.get().len());
    let count = tr!("remote.transfers", count = len);
    let shaped = pen.text.shape_line(&count, &small);
    draw_text(
        pen.layer,
        (
            &shaped,
            (
                b.max_x() - px(space::LG) - shaped.width,
                ds::optical_baseline(b.min_y(), header_h, &small),
            ),
            p.text_muted,
        ),
    );
    len
}

/// A transfer's row at `top` (`row_h` tall, from `left` to `right`): when, what (its icon in
/// its color), its path (its folders cut first), its size or why it failed.
fn paint_transfer(
    pen: &mut Pen<'_, '_>,
    transfer: &remote::application::Transfer,
    (top, row_h, (left, right)): (f32, f32, (f32, f32)),
) {
    let ds = pen.ds;
    let (p, px) = (ds.palette, |v: f32| ds.px(v));
    let font = ds.ui_font(type_scale::FIELD);
    let mono = ds.code_font(-1.0);
    let small = ds.ui_font(type_scale::SECONDARY);
    let b = Rect::new((left, top), ((right - left).max(0.0), row_h));
    let base = ds::optical_baseline(top, row_h, &font);
    let mut x = left + px(space::LG);
    let time = pen.text.shape_line(&clock(transfer.at), &mono);
    draw_text(pen.layer, (&time, (x, ds::optical_baseline(top, row_h, &mono)), p.text_muted));
    x += time.width + px(TIME_GAP);
    let (icon, color) = match transfer.action {
        Action::Upload => ("upload", p.accent),
        Action::Download => ("download", p.vcs_added),
        Action::DeleteLocal | Action::DeleteRemote => ("trash", p.vcs_deleted),
    };
    if let Some(id) = pen.icons.id(icon) {
        let s = px(ICON);
        ui_kit::draw_icon(
            (&mut *pen.layer, pen.icons),
            (id, Rect::new((x, top + (row_h - s) / 2.0), (s, s)), color),
        );
    }
    x += px(ICON_ROOM);
    // A long path: its file's name kept, its folders cut first (its size or why it
    // failed keep some room after it).
    let room = (b.max_x() - x - px(DETAIL_ROOM)).max(px(NAME_LEAST));
    let shown = ds::ellipsize_path(pen.text, (&transfer.path, &font), room);
    let path = pen.text.shape_line(&shown, &font);
    draw_text(pen.layer, (&path, (x, base), p.text));
    x += path.width + px(space::MD);
    let row_mid = top + row_h / 2.0;
    match &transfer.error {
        Some(why) => {
            let why =
                ds::ellipsize(pen.text, (why, &small), (b.max_x() - x - px(space::XL)).max(0.0));
            ds::Badge::new(&why).tone(Tone::Danger).paint(&mut pen.lend(), x, row_mid);
        }
        None => {
            let shaped = pen.text.shape_line(&i18n::bytes(transfer.bytes), &small);
            draw_text(
                pen.layer,
                (&shaped, (x, ds::optical_baseline(top, row_h, &small)), p.text_muted),
            );
        }
    }
}
