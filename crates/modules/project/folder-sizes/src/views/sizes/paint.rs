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

        // The path gone down: each folder on it goes back there.
        let names = self.crumb_names();
        let crumb_font = ds.ui_font(-0.5);
        let mut cx = x0;
        for (depth, name) in names.iter().enumerate() {
            if depth > 0 {
                let at = Rect::new((cx, y + px(4.0)), (px(12.0), px(12.0)));
                ui_components::tree::chevron((layer, ctx.icons), at, (false, p.text_muted));
                cx += px(18.0);
            }
            let shaped = ctx.text.shape_line(name, &crumb_font);
            let r = Rect::new((cx - px(4.0), y - px(2.0)), (shaped.width + px(8.0), px(24.0)));
            if depth + 1 < names.len() {
                // A folder gone through: a link back to it.
                let spec = ButtonSpec::new(ButtonKind::Ghost)
                    .label(name)
                    .tone(ds::Tone::Accent)
                    .hovered(self.hover == Some(Hit::Crumb(depth)));
                ds::button(&mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds }, r, spec);
                self.hits.push((r, Hit::Crumb(depth)));
            } else {
                draw_text(
                    layer,
                    (
                        &shaped,
                        (cx, ds::optical_baseline(y - px(2.0), px(24.0), &crumb_font)),
                        p.text,
                    ),
                );
            }
            cx += shaped.width + px(6.0);
        }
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

        // The list: every entry, biggest first.
        let lx = ring.max_x() + px(32.0);
        let lw = (x0 + width - lx).max(0.0);
        self.row_h = px(ROW_H);
        self.list = Rect::new((lx, y), (lw, (b.max_y() - y - px(16.0)).max(0.0)));
        if node.children.is_empty() {
            ds::empty_state(
                &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
                self.list,
                (&t("sizes.empty"), None),
            );
            return;
        }
        let rows = ctx.scene.push_layer(Some(self.list));
        let font = ds.ui_font(-0.5);
        let biggest = node.children.first().map_or(1, |c| c.size).max(1);
        let first = (self.scroll / self.row_h).floor() as usize;
        let visible = (self.list.size.height / self.row_h).ceil() as usize + 2;
        let lit = self.lit();
        for (i, child) in node.children.iter().enumerate().skip(first).take(visible) {
            let top = self.list.min_y() + i as f32 * self.row_h - self.scroll;
            let row = Rect::new((lx, top), (lw, self.row_h));
            let enterable = child.dir && !child.other && !child.children.is_empty();
            let hovered = matches!(self.hover, Some(Hit::Row(h) | Hit::Locate(h)) if h == i);
            let shown = hovered || (lit == Some(self.slice_of(i)) && i < SLICES);
            ds::RowHighlight::new(false, shown)
                .hover(ds::HoverFill::Tree)
                .radius(radius::SM)
                .paint(rows, &ds, row);
            if let Some(shown) = row.intersect(&self.list) {
                self.hits.push((shown, Hit::Row(i)));
            }
            // Its slice's color.
            let swatch = look.series(self.slice_of(i));
            rows.quad(
                Quad::filled(
                    Rect::new(
                        (lx + px(8.0), top + (self.row_h - px(10.0)) / 2.0),
                        (px(10.0), px(10.0)),
                    ),
                    swatch,
                )
                .rounded(px(3.0)),
            );
            let icon = if child.dir { "folder" } else { "file" };
            if let Some(id) = ctx.icons.id(icon) {
                draw_icon(
                    (rows, ctx.icons),
                    (
                        id,
                        Rect::new(
                            (lx + px(26.0), top + (self.row_h - px(16.0)) / 2.0),
                            (px(16.0), px(16.0)),
                        ),
                        p.text_muted,
                    ),
                );
            }
            let name = if child.other {
                if child.dir {
                    tr!("sizes.other_folders", count = child.name.parse::<u64>().unwrap_or(0))
                } else {
                    tr!("sizes.other_files", count = child.name.parse::<u64>().unwrap_or(0))
                }
            } else {
                child.name.clone()
            };
            let name_w = lw * 0.42;
            let shown = ds::ellipsize(ctx.text, (&name, &font), name_w);
            let shaped = ctx.text.shape_line(&shown, &font);
            let baseline = ds::optical_baseline(top, self.row_h, &font);
            draw_text(
                rows,
                (&shaped, (lx + px(50.0), baseline), if enterable { p.text } else { p.text_muted }),
            );
            // On hover: its button to its place in the project's tree.
            let locate = ds::square_button(
                &ds,
                (lx + px(50.0) + name_w + px(6.0), top + self.row_h / 2.0),
                button_size::SMALL,
            );
            if hovered && !child.other {
                let spec = ButtonSpec::new(ButtonKind::Ghost)
                    .icon("crosshair")
                    .tone(ds::Tone::Accent)
                    .hovered(self.hover == Some(Hit::Locate(i)));
                ds::button(
                    &mut Pen { layer: rows, text: ctx.text, icons: ctx.icons, ds: &ds },
                    locate,
                    spec,
                );
                self.hits.push((locate, Hit::Locate(i)));
            }
            // Its bar, beside its size and its share.
            let bar_x = lx + px(50.0) + name_w + px(38.0);
            let bar_w = (lw - (bar_x - lx) - px(150.0)).max(0.0);
            let bar_h = px(BAR_H);
            let track = Rect::new((bar_x, top + (self.row_h - bar_h) / 2.0), (bar_w, bar_h));
            ds::ProgressBar::of(child.size as f32 / biggest as f32)
                .color(swatch)
                .track(ds::ProgressTrack::Faint(BAR_TRACK))
                .min_fill(BAR_MIN)
                .paint_bar(rows, &ds, track);
            let share =
                if node.size > 0 { child.size as f64 * 100.0 / node.size as f64 } else { 0.0 };
            let size_text = ctx.text.shape_line(&i18n::bytes(child.size), &font);
            draw_text(rows, (&size_text, (lx + lw - px(64.0) - size_text.width, baseline), p.text));
            let pct = ctx.text.shape_line(&i18n::decimal(format!("{share:.1}%")), &small);
            draw_text(rows, (&pct, (lx + lw - pct.width - px(6.0), baseline), p.text_muted));
        }
    }
}
