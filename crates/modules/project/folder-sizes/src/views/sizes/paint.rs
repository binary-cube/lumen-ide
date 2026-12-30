//! Drawing the view: what it shows, laid out from its state.

use super::*;
use ui_components::ds::Pen;
use ui_components::ds::space;
use ui_components::ds::type_scale;

/// The content's widest (points): wider tabs keep it in their middle.
const CONTENT_MOST: f32 = 980.0;
/// The room kept beside the content in a narrow tab, both sides together (points).
const SIDES: f32 = 48.0;
/// The content's top, from the view's (points).
const TOP: f32 = 28.0;
/// The title's row and the room under it (points).
const TITLE_ROW: f32 = 46.0;
/// The line saying what was measured (points); with the room under it: [`LINE_ROW`].
const LINE_H: f32 = 20.0;
const LINE_ROW: f32 = 34.0;
/// The path's crumbs: the room around a folder's name, a chevron's room between two, the gap
/// after a name, how far above the row they start, their height (points).
const CRUMB_PAD: f32 = 4.0;
const CRUMB_CHEVRON: f32 = 18.0;
const CRUMB_GAP: f32 = 6.0;
const CRUMB_LIFT: f32 = 2.0;
const CRUMB_H: f32 = 24.0;
/// A chevron between two crumbs (points).
const CHEVRON: f32 = 12.0;
/// The path's row and the room under it (points).
const TRAIL_ROW: f32 = 40.0;
/// In the ring's middle: the size's baseline and the files' below its center (points).
const SIZE_BELOW_MID: f32 = 2.0;
const FILES_BELOW_MID: f32 = 22.0;
/// Between the ring and the list (points).
const RING_GAP: f32 = 32.0;

impl SizesView {
    /// Draws the view (its [`Viewer::paint`]): the title and what was measured, the path
    /// gone down, the ring of the folder's entries, the list of them.
    pub(super) fn paint_view(&mut self, mut ctx: ViewerPaint<'_>) {
        if ctx.waker.is_some() {
            self.sizes.set_waker(&ctx.waker);
        }
        self.sizes.drain();
        self.hits.clear();
        self.ring_at = Rect::default();
        let ds = Ctx::new(ctx.palette, ctx.scale);
        let px = |v: f32| ds.px(v);
        let b = ctx.bounds;
        let layer = ctx.scene.push_layer(Some(b));
        layer.quad(Quad::filled(b, ctx.palette.editor_background).rounded(px(radius::CARD)));
        let width = px(CONTENT_MOST).min(b.size.width - px(SIDES));
        let page = Page { x0: (b.min_x() + (b.size.width - width) / 2.0).round(), width };
        let Some(y) = self.paint_head(ctx.lend(), page) else { return };
        let y = self.paint_trail(ctx.lend(), (page, y));
        let Some(shown) = self.node().map(Shown::of) else { return };
        let ring = self.paint_ring(ctx.lend(), (page, y, shown));
        self.paint_entries(ctx, (page, ring, shown));
    }

    /// The title with Refresh on its right, and what was measured (or how far the measure
    /// has come). Where the path starts; `None`: nothing measured to show.
    fn paint_head(&mut self, ctx: ViewerPaint<'_>, page: Page) -> Option<f32> {
        let ds = Ctx::new(ctx.palette, ctx.scale);
        let p = ctx.palette;
        let px = |v: f32| ds.px(v);
        let b = ctx.bounds;
        let Page { x0, width } = page;
        let layer = ctx.scene.push_layer(Some(b));
        let mut y = b.min_y() + px(TOP);
        // The title, and Refresh on its right.
        let title_font = ds.ui_font(type_scale::DISPLAY_SM).with_weight(Font::SEMIBOLD);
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
        y += px(TITLE_ROW);

        // What it holds, when it was measured; or how far the measure has come.
        let small = ds.ui_font(type_scale::SECONDARY);
        let line = self.measured_line();
        // Cut to the content's width (a narrow tab).
        let line = ds::ellipsize(ctx.text, (&line, &small), width);
        if measuring {
            ds::loader(
                &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
                (x0, y + px(LINE_H / 2.0)),
                &ds::Loader::with_text(&line),
            );
        } else {
            let shaped = ctx.text.shape_line(&line, &small);
            draw_text(
                layer,
                (&shaped, (x0, ds::optical_baseline(y, px(LINE_H), &small)), p.text_muted),
            );
        }
        y += px(LINE_ROW);

        if self.report().is_none() {
            let area = Rect::new((x0, y), (width, (b.max_y() - y - px(space::LG)).max(0.0)));
            if *self.sizes.model().failed.get() {
                ds::empty_state(
                    &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
                    area,
                    (&t("sizes.failed"), None),
                );
            }
            return None;
        }

        Some(y)
    }

    /// What was measured (its size, its files, when; partial, unreadable), or how far the
    /// measure has come; empty when nothing was.
    fn measured_line(&self) -> String {
        if let Some(progress) = self.sizes.model().progress.get() {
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
        }
    }

    /// The path gone down: each folder on it goes back there. Wider than the content's room,
    /// it scrolls sideways (the shared row: no bar, its edges faded), its last folder shown
    /// first. Where the ring starts.
    fn paint_trail(&mut self, ctx: ViewerPaint<'_>, (page, y): (Page, f32)) -> f32 {
        let ds = Ctx::new(ctx.palette, ctx.scale);
        let p = ctx.palette;
        let px = |v: f32| ds.px(v);
        let Page { x0, width } = page;
        let names = self.crumb_names();
        let crumb_font = ds.ui_font(type_scale::FIELD);
        let shaped: Vec<_> = names.iter().map(|n| ctx.text.shape_line(n, &crumb_font)).collect();
        let (pad, chevron, gap) = (px(CRUMB_PAD), px(CRUMB_CHEVRON), px(CRUMB_GAP));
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
        let room = Rect::new((x0 - pad, y - px(CRUMB_LIFT)), (width + pad, px(CRUMB_H)));
        let mut cx = self.path.lay(room, content) + pad;
        let layer = ctx.scene.push_layer(Some(room));
        for (depth, (name, shaped)) in names.iter().zip(&shaped).enumerate() {
            if depth > 0 {
                let at = Rect::new((cx, y + px(space::XS)), (px(CHEVRON), px(CHEVRON)));
                ui_components::tree::chevron((layer, ctx.icons), at, (false, p.text_muted));
                cx += chevron;
            }
            let r =
                Rect::new((cx - pad, y - px(CRUMB_LIFT)), (shaped.width + 2.0 * pad, px(CRUMB_H)));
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
                        (cx, ds::optical_baseline(y - px(CRUMB_LIFT), px(CRUMB_H), &crumb_font)),
                        p.text,
                    ),
                );
            }
            cx += shaped.width + gap;
        }
        self.path.hints(ctx.scene, (ctx.icons, &ds), p.editor_background);
        y + px(TRAIL_ROW)
    }

    /// The ring (the shared chart), its center saying the folder's size. Its room.
    fn paint_ring(&mut self, ctx: ViewerPaint<'_>, (page, y, folder): (Page, f32, Shown)) -> Rect {
        let ds = Ctx::new(ctx.palette, ctx.scale);
        let p = ctx.palette;
        let px = |v: f32| ds.px(v);
        let b = ctx.bounds;
        let Page { x0, width } = page;
        let layer = ctx.scene.push_layer(Some(b));
        let small = ds.ui_font(type_scale::SECONDARY);
        let look = ring_look(&ds, p.editor_background);
        // The ring (the shared chart), its center saying the folder's size.
        let ring_size = px(RING).min(width * 0.4);
        let ring = Rect::new((x0, y), (ring_size, ring_size));
        self.ring_at = ring;
        let m = self.sizes.model();
        let shown = (m.report.stamp(), m.trail.stamp());
        if self.charted != Some(shown) {
            self.charted = Some(shown);
            let data = self.slices().filter(|_| !folder.empty);
            self.chart.set_data(data.map(Arc::new), shown.0.get().wrapping_add(shown.1.get()) + 1);
            // Its tooltips say sizes as the list does.
            let bytes = |_: usize, v: f64| i18n::bytes(v.max(0.0) as u64);
            self.chart.set_format(Some(ValueFormat(Arc::new(bytes))));
            if let Some(node) = self.sizes.model().node() {
                self.chart.set_title(&node.name);
            }
            let ring = charts_model::spec::Options { hole: HOLE, ..Default::default() };
            self.chart.set_options(ring);
        }
        self.chart.set_waker(&ctx.waker);
        self.chart.paint(
            &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
            &look,
            ring,
        );
        let big = ds.ui_font(type_scale::HEADING_XL).with_weight(Font::SEMIBOLD);
        let size_line = ctx.text.shape_line(&i18n::bytes(folder.size), &big);
        let mid = ring.min_y() + ring.size.height / 2.0;
        draw_text(
            layer,
            (
                &size_line,
                (
                    ring.min_x() + (ring.size.width - size_line.width) / 2.0,
                    mid + px(SIZE_BELOW_MID),
                ),
                p.text,
            ),
        );
        let files = ctx.text.shape_line(&tr!("sizes.files", count = folder.files), &small);
        draw_text(
            layer,
            (
                &files,
                (ring.min_x() + (ring.size.width - files.width) / 2.0, mid + px(FILES_BELOW_MID)),
                p.text_muted,
            ),
        );

        ring
    }

    /// The list: every entry, biggest first (the shared list), right of the ring.
    fn paint_entries(&mut self, ctx: ViewerPaint<'_>, (page, ring, folder): (Page, Rect, Shown)) {
        let ds = Ctx::new(ctx.palette, ctx.scale);
        let p = ctx.palette;
        let px = |v: f32| ds.px(v);
        let b = ctx.bounds;
        let Page { x0, width } = page;
        let layer = ctx.scene.push_layer(Some(b));
        let y = ring.min_y();
        // The list: every entry, biggest first (the shared list).
        let lx = ring.max_x() + px(RING_GAP);
        let lw = (x0 + width - lx).max(0.0);
        self.list_at = Rect::new((lx, y), (lw, (b.max_y() - y - px(space::LG)).max(0.0)));
        if folder.empty {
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

/// The content's column: its left and its width.
#[derive(Debug, Clone, Copy)]
struct Page {
    x0: f32,
    width: f32,
}

/// What a frame says of the folder shown: never a copy of its tree, which can hold hundreds
/// of thousands of entries.
#[derive(Debug, Clone, Copy)]
struct Shown {
    size: u64,
    files: u64,
    /// Nothing in it.
    empty: bool,
}

impl Shown {
    fn of(node: &Node) -> Self {
        Self { size: node.size, files: node.files, empty: node.children.is_empty() }
    }
}
