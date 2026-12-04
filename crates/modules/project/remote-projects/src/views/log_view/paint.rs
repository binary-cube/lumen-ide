//! Drawing the view: what it shows, laid out from its state.

use super::*;
use ui_components::ds::Pen;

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
        let header_h = px(44.0);
        let mid = b.min_y() + header_h / 2.0;
        let strong = ds.ui_font(0.0).with_weight(Font::SEMIBOLD);
        let small = ds.ui_font(-1.0);
        let mut x = b.min_x() + px(16.0);
        let name = ctx.text.shape_line(&state.saved.connection.name, &strong);
        draw_text(layer, (&name, (x, ds::optical_baseline(b.min_y(), header_h, &strong)), p.text));
        x += name.width + px(10.0);
        let address = state.saved.connection.address();
        let chip = ds::badge(
            &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
            ds::BadgeSpec { label: &address, x, mid, align_right: false, tone: Tone::Neutral },
        );
        x = chip.max_x() + px(12.0);
        let busy = state.with_shown(|s| *s.busy.get());
        if busy > 0 {
            let label = tr!("remote.transferring", count = busy);
            ds::loader(
                &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
                (x, mid),
                &ds::Loader { size: 14.0, ..ds::Loader::with_text(&label) },
            );
        }
        // Only counted here; the rows drawn are copied below (not the whole log every frame).
        let len = state.with_shown(|s| s.log.get().len());
        let count = tr!("remote.transfers", count = len);
        let shaped = ctx.text.shape_line(&count, &small);
        draw_text(
            layer,
            (
                &shaped,
                (
                    b.max_x() - px(16.0) - shaped.width,
                    ds::optical_baseline(b.min_y(), header_h, &small),
                ),
                p.text_muted,
            ),
        );
        ds::divider_card((layer, &ds), (b.min_x(), b.max_x()), b.min_y() + header_h);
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
        let font = ds.ui_font(-0.5);
        let mono = ds.code_font(-1.0);
        self.row_h = px(28.0);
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
        for (i, transfer) in shown.iter().enumerate().map(|(i, t)| (first + i, t)) {
            let top = self.list.min_y() + i as f32 * self.row_h - scroll;
            let base = ds::optical_baseline(top, self.row_h, &font);
            let mut x = self.list.min_x() + px(16.0);
            let time = ctx.text.shape_line(&clock(transfer.at), &mono);
            draw_text(
                rows,
                (&time, (x, ds::optical_baseline(top, self.row_h, &mono)), p.text_muted),
            );
            x += time.width + px(14.0);
            let (icon, color) = match transfer.action {
                Action::Upload => ("upload", p.accent),
                Action::Download => ("download", p.vcs_added),
                Action::DeleteLocal | Action::DeleteRemote => ("trash", p.vcs_deleted),
            };
            if let Some(id) = ctx.icons.id(icon) {
                let s = px(14.0);
                ui_kit::draw_icon(
                    (rows, ctx.icons),
                    (id, Rect::new((x, top + (self.row_h - s) / 2.0), (s, s)), color),
                );
            }
            x += px(24.0);
            // A long path: its file's name kept, its folders cut first (its size or why it
            // failed keep some room after it).
            let room = (b.max_x() - x - px(120.0)).max(px(80.0));
            let shown = ds::ellipsize_path(ctx.text, (&transfer.path, &font), room);
            let path = ctx.text.shape_line(&shown, &font);
            draw_text(rows, (&path, (x, base), p.text));
            x += path.width + px(12.0);
            let row_mid = top + self.row_h / 2.0;
            match &transfer.error {
                Some(why) => {
                    let why =
                        ds::ellipsize(ctx.text, (why, &small), (b.max_x() - x - px(24.0)).max(0.0));
                    ds::badge(
                        &mut Pen { layer: rows, text: ctx.text, icons: ctx.icons, ds: &ds },
                        ds::BadgeSpec {
                            label: &why,
                            x,
                            mid: row_mid,
                            align_right: false,
                            tone: Tone::Danger,
                        },
                    );
                }
                None => {
                    let shaped = ctx.text.shape_line(&i18n::bytes(transfer.bytes), &small);
                    draw_text(
                        rows,
                        (&shaped, (x, ds::optical_baseline(top, self.row_h, &small)), p.text_muted),
                    );
                }
            }
        }
        // The app's scrollbar, along the list's right edge.
        let content = self.max_scroll + self.list.size.height;
        self.bar.paint(ctx.scene, (p, ctx.scale), (self.list, content, scroll));
    }
}
