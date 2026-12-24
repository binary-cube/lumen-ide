//! Drawing the view: what it shows, laid out from its state.

use super::*;
use ui_components::ds::ScenePen;
use ui_components::ds::space;
use ui_components::ds::type_scale;

use crate::views::paint::{MIDDLE_GUTTER, TEXT_END_ROOM};

/// The overview of the changes beside the columns (logical pixels).
const OVERVIEW_W: f32 = 12.0;
/// "Comparing…" while the comparison is made: its place in the list's corner (logical
/// pixels).
const COMPARING_X: f32 = 20.0;
const COMPARING_Y: f32 = 32.0;

impl Compare {
    /// Draws the view (its [`Viewer::paint`]).
    pub(super) fn paint_view(&mut self, ctx: ViewerPaint<'_>) {
        self.bounds = ctx.bounds;
        self.scale = ctx.scale;
        // The thread wakes the app from now on; found already: taken now.
        self.diffing.set_waker(&ctx.waker);
        self.poll();
        self.hits.clear();
        let ds = Ctx::new(ctx.palette, ctx.scale);
        let p = ctx.palette;
        let b = ctx.bounds;
        let px = |v: f32| ds.px(v);
        let layer = ctx.scene.push_layer(Some(b));
        // Rounded like the editor's card it fills (its bottom corners show).
        layer.quad(Quad::filled(b, p.editor_background).rounded(px(ds::radius::CARD)));
        let toolbar_h = self.toolbar_height((&mut *ctx.text, &ds), b.size.width);
        self.paint_toolbar(
            &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
            Rect::new((b.min_x(), b.min_y()), (b.size.width, toolbar_h)),
        );
        let font = ds.code_font(-0.5);
        self.row_h = (font.size * 1.6).round();
        let overview_w = px(OVERVIEW_W);
        self.list = Rect::new(
            (b.min_x(), b.min_y() + toolbar_h + ds.line()),
            (b.size.width - overview_w, (b.size.height - toolbar_h - ds.line()).max(0.0)),
        );
        self.overview =
            Rect::new((self.list.max_x(), self.list.min_y()), (overview_w, self.list.size.height));
        // Opened: straight to the first difference (once the view's size is known).
        if std::mem::take(&mut self.reveal_first) {
            self.reveal_change(self.current);
        }
        self.clamp_scroll();
        if !self.loaded {
            if self.diffing.model().busy {
                self.paint_comparing((layer, ctx.text), &ds);
            }
            return;
        }
        let columns = self.columns(&ds);
        let number_font = ds.code_font(-2.0);
        let number_w = self.numbers_width(ctx.text, (&number_font, &ds));
        let mut grid = Grid { font, number_font, number_w, first: 0, visible: 0 };
        let rows = std::mem::take(&mut self.rows);
        // Columns, each in its own layer (clipped to its edges: long text does not spill into the
        // gutter), then the choices, then the separators over them.
        let writing = self.resolving.as_ref().is_some_and(|r| r.by_hand.is_some());
        let result = columns.mid.filter(|_| !writing);
        let each = [(0, Some(columns.left)), (1, result), (2, Some(columns.right))];
        // How far each column's code scrolls across: its longest line past its room.
        let advance = ctx.text.metrics(&grid.font).advance;
        self.advance = advance;
        let gutters = [grid.number_w, px(MIDDLE_GUTTER), grid.number_w];
        self.lay_across(each, (advance, &gutters));
        // The columns' widths in characters, while wrapping; the rows' heights for them.
        self.settle_wrap(each, &rows, advance);
        (grid.first, grid.visible) = self.rows_in_view_of(rows.len());
        let pen = &mut ScenePen { scene: ctx.scene, text: ctx.text, icons: ctx.icons, ds: &ds };
        self.paint_columns(pen, (&grid, &rows), (each, &gutters));
        // A click on a difference's rows (any column) makes it the current one.
        self.push_change_hits(&grid, &rows);
        // "Compose": the current difference and the one under the mouse get their choices —
        // one pill in the result column (the separators stay plain splitters).
        if self.merge
            && !writing
            && let Some(mid) = columns.mid
        {
            let layer = ctx.scene.push_layer(Some(mid));
            self.paint_compose(Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds }, mid);
        }
        if let Some(mid) = columns.mid {
            let pen = &mut ScenePen { scene: ctx.scene, text: ctx.text, icons: ctx.icons, ds: &ds };
            self.paint_by_hand(pen, (mid, ctx.focused));
        }
        // Over the columns and their choices: the handles reach into both sides.
        self.paint_splitters(ctx.scene, &columns, (p, ctx.scale));
        self.rows = rows;
        let overview = ctx.scene.push_layer(Some(b));
        self.paint_overview(overview, &ds);
        self.paint_across_bars(ctx.scene, (p, ctx.scale), &gutters);
    }

    /// Said while the files are compared, at the list's top.
    fn paint_comparing(
        &self,
        (layer, text): (&mut render_api::Layer, &mut text_layout::TextSystem),
        ds: &Ctx<'_>,
    ) {
        let font = ds.ui_font(type_scale::FIELD);
        let shaped = text.shape_line(&t("compare.comparing"), &font);
        let at = (self.list.min_x() + ds.px(COMPARING_X), self.list.min_y() + ds.px(COMPARING_Y));
        draw_text(layer, (&shaped, at, ds.palette.text_muted));
    }

    /// The line numbers' column: as wide as the longest side's last number, and some room.
    fn numbers_width(
        &self,
        text: &mut text_layout::TextSystem,
        (font, ds): (&Font, &Ctx<'_>),
    ) -> f32 {
        let last = format!("{}", self.left.len().max(self.right.len()) + 1);
        text.shape_line(&last, font).width + ds.px(space::LG)
    }

    /// Each column: its tints and numbers (fixed), then — clipped after its numbers
    /// (`gutters`) — what's selected under its code, and its code.
    fn paint_columns(
        &mut self,
        pen: &mut ScenePen<'_, '_>,
        (grid, rows): (&Grid, &[Row]),
        (each, gutters): ([(usize, Option<Rect>); 3], &[f32; 3]),
    ) {
        for (which, col) in each {
            let Some(col) = col else { continue };
            // The tints and the numbers (fixed), then the code clipped after the numbers.
            let layer = pen.scene.push_layer(Some(col));
            let back = Pen { layer, text: &mut *pen.text, icons: pen.icons, ds: pen.ds };
            self.paint_column(back, (grid, rows), (which, col, Pass::Back));
            let code = Rect::new(
                (col.min_x() + gutters[which], col.min_y()),
                ((col.size.width - gutters[which]).max(0.0), col.size.height),
            );
            self.code_x[which] = code.min_x();
            let layer = pen.scene.push_layer(Some(code));
            // What's selected, under the code.
            self.paint_selection((&mut *layer, pen.ds), which, (grid, rows));
            let front = Pen { layer, text: &mut *pen.text, icons: pen.icons, ds: pen.ds };
            self.paint_column(front, (grid, rows), (which, col, Pass::Code));
        }
    }

    /// The result written by hand, in the middle column (its caret while the view has the
    /// keys).
    fn paint_by_hand(&mut self, pen: &mut ScenePen<'_, '_>, (mid, focused): (Rect, bool)) {
        let Some(field) = self.by_hand() else { return };
        let spec = ui_components::MultilineSpec {
            placeholder: "",
            focused,
            subject_limit: None,
            marks: &[],
        };
        field.paint(pen, mid, spec);
    }

    /// How far each column's code scrolls across: its longest line past its room (`advance`:
    /// a character's width; `gutters`: each column's numbers); wrapping, never.
    fn lay_across(
        &mut self,
        each: [(usize, Option<Rect>); 3],
        (advance, gutters): (f32, &[f32; 3]),
    ) {
        let px = |v: f32| (v * self.scale).round();
        for (which, col) in each {
            let across = &mut self.across[which];
            let Some(col) = col else {
                *across = Across::default();
                continue;
            };
            across.area = col;
            across.room = (col.size.width - gutters[which] - px(TEXT_END_ROOM)).max(0.0);
            let content = self.widest[which] as f32 * advance + px(space::XL);
            across.max = (content - across.room).max(0.0);
            // Wrapping: every line fits its column (a column kept for the wrap's mark).
            if self.wrap {
                across.max = 0.0;
            }
            across.clamp();
        }
    }

    /// Wrapping: each column's width in characters (a column kept for the wrap's mark), the
    /// rows' heights for them; the rows shown wrapped for real (a long file at a new width:
    /// only these), the row at the top kept where it is unless the thumb is held.
    fn settle_wrap(&mut self, each: [(usize, Option<Rect>); 3], rows: &[Row], advance: f32) {
        self.wrap_columns = [0; 3];
        if self.wrap {
            for (which, col) in each {
                if col.is_some() {
                    let room = self.across[which].room;
                    self.wrap_columns[which] =
                        ((room / advance.max(1.0)).floor() as usize).saturating_sub(1);
                }
            }
            self.heights.refresh(
                (rows, &self.left, &self.right),
                self.rows_generation,
                self.wrap_columns,
            );
            // The rows shown wrapped for real (a long file at a new width: only these), the
            // row at the top kept where it is unless the thumb is held.
            let row_h = self.row_h.max(1.0);
            let top = (self.scroll / row_h).floor().max(0.0) as u32;
            let screen = (self.list.size.height / row_h).ceil() as u32 + 1;
            let moved = self
                .heights
                .settle_shown((rows, &self.left, &self.right), (top, screen, self.wrap_columns));
            let held = self.overview_grab.is_some();
            if moved != 0 && !held {
                self.scroll = (self.scroll + moved as f32 * row_h).round();
                self.clamp_scroll();
            }
        }
    }

    /// The rows of the differences in view, hit (only their visible part: a row under the
    /// toolbar must not take their clicks).
    fn push_change_hits(&mut self, grid: &Grid, rows: &[Row]) {
        for (ri, row) in rows.iter().enumerate().skip(grid.first).take(grid.visible) {
            if let Some(change) = row.change {
                let y = (self.list.min_y() + self.row_top(ri) - self.scroll).round();
                let r =
                    Rect::new((self.list.min_x(), y), (self.list.size.width, self.row_height(ri)));
                if let Some(r) = r.intersect(&self.list) {
                    self.hits.push((r, Hit::Select(change)));
                }
            }
        }
    }

    /// Each column with lines longer than its room: its own bar across, along its bottom.
    /// The whole track: the thumb widened on hover fits it (a thinner one cut its rounded
    /// ends); at rest it sits by the edge.
    fn paint_across_bars(
        &mut self,
        scene: &mut render_api::Scene,
        (p, scale): (&ui_components::Palette, f32),
        gutters: &[f32; 3],
    ) {
        let thickness = ui_components::Scrollbar::track_thickness(scale);
        let style = ui_components::ScrollbarStyle::from_palette(p);
        for (which, across) in self.across.iter_mut().enumerate() {
            if across.max <= 0.0 {
                across.bar = None;
                continue;
            }
            let c = across.area;
            let x = c.min_x() + gutters[which];
            let track =
                Rect::new((x, c.max_y() - thickness), ((c.max_x() - x).max(0.0), thickness));
            let metrics = across.metrics();
            let bar = across.bar.get_or_insert_with(|| {
                ui_components::Scrollbar::new(style.clone(), ui_components::Orientation::Horizontal)
            });
            bar.set_style(style.clone());
            bar.set_track(track, scale);
            // A thin line; hovered or held, only its thumb thickens (no wide rail).
            bar.set_expansion(0.0);
            bar.paint(scene, metrics);
        }
    }
}
