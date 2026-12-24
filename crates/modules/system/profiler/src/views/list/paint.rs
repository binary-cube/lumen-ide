//! Drawing the view: what it shows, laid out from its state.

use super::*;
use ui_components::ds::Pen;
use ui_components::ds::space;

/// The recordings' list (logical pixels): the room kept for its scrollbar, its filter's
/// width at most, the empty state's height.
const BAR_ROOM: f32 = 20.0;
const FIELD_MAX_W: f32 = 420.0;
const EMPTY_H: f32 = 120.0;

impl RecordingsView {
    /// Draws the view (its [`Viewer::paint`]).
    pub(super) fn paint_view(&mut self, ctx: ViewerPaint<'_>) {
        self.store.set_waker(&ctx.waker);
        if !self.store.model().asked() {
            self.read();
        }
        self.take_read();
        let ViewerPaint { bounds: b, scale, text, scene, palette, icons, focused, .. } = ctx;
        let ds = Ctx::new(palette, scale);
        scene.push_layer(Some(b)).quad(Quad::filled(b, palette.editor_background));
        let room =
            (b.size.width - 2.0 * ds.px(crate::views::view::page::PAD) - ds.px(BAR_ROOM)).max(0.0);
        let width = room.min(ds.px(crate::views::view::page::MAX_W));
        let x = b.min_x() + ds.px(crate::views::view::page::PAD) + ((room - width) / 2.0).max(0.0);
        let top = b.min_y() + ds.px(crate::views::view::page::PAD) - self.scroll;
        self.view_h = b.size.height;
        let shown: Vec<Listed> = self.shown().into_iter().cloned().collect();
        let count = self.store.model().rows.get().as_ref().map_or(0, Vec::len);
        let mut page = Page {
            scene,
            text,
            icons,
            ds: &ds,
            x,
            width,
            y: top,
            clip: b,
            mouse: None,
            hits: Vec::new(),
            hover: None,
            timeline: None,
            flame: None,
            rows: Vec::new(),
            lit_row: self.lit,
            max_rows: MOST,
        };
        page.title(
            &t("profiler.recordings"),
            &tr!("profiler.recordings_count", count = count.to_string().as_str()),
        );
        // The filter.
        let field = Rect::new((x, page.y), (width.min(ds.px(FIELD_MAX_W)), ds.px(FIELD_H)));
        let layer = page.scene.push_layer(Some(b));
        let typing = self.typing() && focused;
        self.filter.paint(
            &mut Pen { layer, text: page.text, icons, ds: &ds },
            (field, typing),
            &t("profiler.filter"),
        );
        page.y += ds.px(FIELD_H + 16.0);
        if self.store.model().rows.get().is_none() {
            let reading = t("profiler.reading");
            let loader = ds::Loader::with_text(&reading);
            let layer = page.scene.push_layer(Some(b));
            ds::loader(
                &mut Pen { layer, text: page.text, icons: page.icons, ds: &ds },
                (x, page.y + ds.px(space::MD)),
                &loader,
            );
        } else if count == 0 {
            let layer = page.scene.push_layer(Some(b));
            let area = Rect::new((x, page.y), (width, ds.px(EMPTY_H)));
            ds::empty_state(
                &mut Pen { layer, text: page.text, icons: page.icons, ds: &ds },
                area,
                (&t("profiler.no_recordings"), Some(&t("profiler.no_recordings_hint"))),
            );
        } else {
            paint_recordings(&mut page, &shown);
        }
        self.content_h = page.y - top + ds.px(crate::views::view::page::PAD);
        self.drawn = std::mem::take(&mut page.rows);
        self.bar.paint(scene, (palette, scale), (b, self.content_h, self.scroll));
    }
}

/// The recordings shown, as a table: when each was made, its file, its size.
fn paint_recordings(page: &mut Page<'_, '_>, shown: &[Listed]) {
    let rows: Vec<Vec<Cell>> = shown
        .iter()
        .map(|r| {
            vec![
                Cell::Text(r.when.clone()),
                Cell::Muted(r.name.clone()),
                Cell::Text(i18n::bytes(r.size)),
            ]
        })
        .collect();
    let (c_when, c_file, c_size) =
        (t("profiler.col_when"), t("profiler.col_file"), t("profiler.col_size"));
    let (s_when, s_file, s_size) =
        (t("profiler.col_when_sub"), t("profiler.col_file_sub"), t("profiler.col_size_sub"));
    page.table(
        &[
            Col { name: &c_when, sub: &s_when, share: 0.3, right: false },
            Col { name: &c_file, sub: &s_file, share: 0.5, right: false },
            Col { name: &c_size, sub: &s_size, share: 0.2, right: true },
        ],
        &rows,
    );
}
