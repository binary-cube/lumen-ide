//! Drawing the view: what it shows, laid out from its state.

use super::*;
use ui_components::ds::Pen;

impl SizesView {
    /// Draws the view (its [`Viewer::paint`]).
    pub(super) fn paint_view(&mut self, ctx: ViewerPaint<'_>) {
        if ctx.waker.is_some() {
            self.sizes.set_waker(&ctx.waker);
        }
        self.sizes.drain();
        self.hits.clear();
        self.ring_at = Rect::default();
        let ds = Ctx::new(ctx.palette, ctx.scale);
        let p = ctx.palette;
        let px = |v: f32| ds.px(v);
        let b = ctx.bounds;
        let layer = ctx.scene.push_layer(Some(b));
        layer.quad(Quad::filled(b, p.editor_background).rounded(px(radius::CARD)));
        let width = px(980.0).min(b.size.width - px(48.0));
        let x0 = (b.min_x() + (b.size.width - width) / 2.0).round();
        let mut y = b.min_y() + px(28.0);

        // The title, and Refresh on its right.
        let title_font = ds.ui_font(4.0).with_weight(Font::SEMIBOLD);
        let title = ctx.text.shape_line(&t("sizes.title"), &title_font);
        draw_text(layer, (&title, (x0, y + title_font.size), p.text));
        let label = t("sizes.refresh");
        let bw = ds::toolbar_button_width(ctx.text, &ds, &label);
        let button = Rect::new((x0 + width - bw, y), (bw, px(ds::TOOLBAR_BUTTON_H)));
        let measuring = self.sizes.model().progress.get().is_some();
        let spec = ButtonSpec::new(ButtonKind::Toolbar)
            .label(&label)
            .icon("refresh")
            .busy(measuring)
            .hovered(self.hover == Some(Hit::Refresh));
        ds::button(&mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds }, button, spec);
        if !measuring {
            self.hits.push((button, Hit::Refresh));
        }
        y += px(46.0);

        // What it holds, when it was measured; or how far the measure has come.
        let small = ds.ui_font(-1.0);
        let line = if let Some(progress) = self.sizes.model().progress.get() {
            tr!(
                "sizes.measuring",
                files = progress.files.load(Ordering::Relaxed),
                size = i18n::bytes(progress.bytes.load(Ordering::Relaxed)).as_str()
            )
        } else if let Some(r) = self.report() {
            let mut line = tr!(
                "sizes.measured",
                size = i18n::bytes(r.root.size).as_str(),
                files = r.root.files,
                when = when(r.at).as_str(),
                ago = i18n::ago(kernel::clock::unix_now() - r.at).as_str()
            );
            if r.partial {
                line = format!("{line} · {}", t("sizes.partial"));
            }
            if r.unreadable > 0 {
                line = format!("{line} · {}", tr!("sizes.unreadable", count = r.unreadable));
            }
            line
        } else {
            String::new()
        };
        // Cut to the content's width (a narrow tab).
        let line = ds::ellipsize(ctx.text, (&line, &small), width);
        if measuring {
            ds::loader(
                &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
                (x0, y + px(10.0)),
                &ds::Loader::with_text(&line),
            );
        } else {
            let shaped = ctx.text.shape_line(&line, &small);
            draw_text(
                layer,
                (&shaped, (x0, ds::optical_baseline(y, px(20.0), &small)), p.text_muted),
            );
        }
        y += px(34.0);

        if self.report().is_none() {
            let area = Rect::new((x0, y), (width, (b.max_y() - y - px(16.0)).max(0.0)));
            if *self.sizes.model().failed.get() {
                ds::empty_state(
                    &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
                    area,
                    (&t("sizes.failed"), None),
                );
            }
            return;
        }

        // The path gone down: each folder on it goes back there. Wider than the content's
        // room, it scrolls sideways (the shared row: no bar, its edges faded), its last
        // folder shown first.
        let names = self.crumb_names();
        let crumb_font = ds.ui_font(-0.5);
        let shaped: Vec<_> = names.iter().map(|n| ctx.text.shape_line(n, &crumb_font)).collect();
        let (pad, chevron, gap) = (px(4.0), px(18.0), px(6.0));
        let content = shaped.iter().map(|s| s.width + gap).sum::<f32>()
            + chevron * names.len().saturating_sub(1) as f32
            + 2.0 * pad
            - gap;
        let m = self.sizes.model();
        let path_for = (m.report.stamp(), m.trail.stamp());
        if self.path_for != Some(path_for) {
            self.path_for = Some(path_for);
            self.path.to_end();
        }
        let room = Rect::new((x0 - pad, y - px(2.0)), (width + pad, px(24.0)));
        let mut cx = self.path.lay(room, content) + pad;
        let layer = ctx.scene.push_layer(Some(room));
        for (depth, (name, shaped)) in names.iter().zip(&shaped).enumerate() {
            if depth > 0 {
                let at = Rect::new((cx, y + px(4.0)), (px(12.0), px(12.0)));
                ui_components::tree::chevron((layer, ctx.icons), at, (false, p.text_muted));
                cx += chevron;
            }
            let r = Rect::new((cx - pad, y - px(2.0)), (shaped.width + 2.0 * pad, px(24.0)));
            if depth + 1 < names.len() {
                // A folder gone through: a link back to it.
                let spec = ButtonSpec::new(ButtonKind::Ghost)
                    .label(name)
                    .tone(ds::Tone::Accent)
                    .hovered(self.hover == Some(Hit::Crumb(depth)));
                ds::button(&mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds }, r, spec);
                if let Some(shown) = self.path.shown(r) {
                    self.hits.push((shown, Hit::Crumb(depth)));
                }
            } else {
                draw_text(
                    layer,
                    (
                        shaped,
                        (cx, ds::optical_baseline(y - px(2.0), px(24.0), &crumb_font)),
                        p.text,
                    ),
                );
            }
            cx += shaped.width + gap;
        }
        self.path.hints(ctx.scene, (ctx.icons, &ds), p.editor_background);
        let layer = ctx.scene.push_layer(Some(b));
        y += px(40.0);

        let Some(node) = self.node().cloned() else { return };
        let look = ring_look(&ds, p.editor_background);

        // The ring (the shared chart), its center saying the folder's size.
        let ring_size = px(RING).min(width * 0.4);
        let ring = Rect::new((x0, y), (ring_size, ring_size));
        self.ring_at = ring;
        let m = self.sizes.model();
        let shown = (m.report.stamp(), m.trail.stamp());
        if self.charted != Some(shown) {
            self.charted = Some(shown);
            let data = self.slices().filter(|_| !node.children.is_empty());
            self.chart.set_data(data.map(Arc::new), shown.0.get().wrapping_add(shown.1.get()) + 1);
            // Its tooltips say sizes as the list does.
            let bytes = |_: usize, v: f64| i18n::bytes(v.max(0.0) as u64);
            self.chart.set_format(Some(ValueFormat(Arc::new(bytes))));
            self.chart.set_title(&node.name);
            let ring = charts_model::spec::Options { hole: HOLE, ..Default::default() };
            self.chart.set_options(ring);
        }
        self.chart.set_waker(&ctx.waker);
        self.chart.paint(
            &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
            &look,
            ring,
        );
        let big = ds.ui_font(3.0).with_weight(Font::SEMIBOLD);
        let size_line = ctx.text.shape_line(&i18n::bytes(node.size), &big);
        let mid = ring.min_y() + ring.size.height / 2.0;
        draw_text(
            layer,
            (
                &size_line,
                (ring.min_x() + (ring.size.width - size_line.width) / 2.0, mid + px(2.0)),
                p.text,
            ),
        );
        let files = ctx.text.shape_line(&tr!("sizes.files", count = node.files), &small);
        draw_text(
            layer,
            (
                &files,
                (ring.min_x() + (ring.size.width - files.width) / 2.0, mid + px(22.0)),
                p.text_muted,
            ),
        );

        // The list: every entry, biggest first (the shared list).
        let lx = ring.max_x() + px(32.0);
        let lw = (x0 + width - lx).max(0.0);
        self.list_at = Rect::new((lx, y), (lw, (b.max_y() - y - px(16.0)).max(0.0)));
        if node.children.is_empty() {
            ds::empty_state(
                &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
                self.list_at,
                (&t("sizes.empty"), None),
            );
            return;
        }
        let file = ctx.icons.id("file");
        let bar = lw / ctx.scale;
        if self.colors.file != file || self.colors.width != bar || self.palette != *p {
            self.palette = p.clone();
            self.colors = rows::Colors::of(p, (file, bar));
        }
        self.list.0.cursor_mut().follow_focus(ctx.focused);
        let source = entries((&self.listed, &self.colors), (self.under, self.hover));
        let mut pen = ui_components::ds::ScenePen {
            scene: ctx.scene,
            text: ctx.text,
            icons: ctx.icons,
            ds: &ds,
        };
        self.list.0.paint(&mut pen, (self.list_at, &source));
    }
}
