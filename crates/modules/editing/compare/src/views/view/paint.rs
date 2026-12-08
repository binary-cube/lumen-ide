//! Drawing the view: what it shows, laid out from its state.

use super::*;
use ui_components::ds::ScenePen;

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
        let toolbar_h = px(48.0);
        self.paint_toolbar(
            &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
            Rect::new((b.min_x(), b.min_y()), (b.size.width, toolbar_h)),
        );
        let font = ds.code_font(-0.5);
        self.row_h = (font.size * 1.6).round();
        let overview_w = px(12.0);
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
                let font = ds.ui_font(-0.5);
                let shaped = ctx.text.shape_line(&t("compare.comparing"), &font);
                let list = self.list;
                draw_text(
                    layer,
                    (&shaped, (list.min_x() + px(20.0), list.min_y() + px(32.0)), p.text_muted),
                );
            }
            return;
        }
        let columns = self.columns(&ds);
        let number_font = ds.code_font(-2.0);
        let number_w = ctx
            .text
            .shape_line(&format!("{}", self.left.len().max(self.right.len()) + 1), &number_font)
            .width
            + px(16.0);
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
        let number_w = |which: usize| if which == 1 { px(12.0) } else { grid.number_w };
        for (which, col) in each {
            let across = &mut self.across[which];
            let Some(col) = col else {
                *across = Across::default();
                continue;
            };
            across.area = col;
            across.room = (col.size.width - number_w(which) - px(6.0)).max(0.0);
            let content = self.widest[which] as f32 * advance + px(24.0);
            across.max = (content - across.room).max(0.0);
            // Wrapping: every line fits its column (a column kept for the wrap's mark).
            if self.wrap {
                across.max = 0.0;
            }
            across.clamp();
        }
        // The columns' widths in characters, while wrapping; the rows' heights for them.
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
                (&rows, &self.left, &self.right),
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
                .settle_shown((&rows, &self.left, &self.right), (top, screen, self.wrap_columns));
            let held = self.overview_grab.is_some();
            if moved != 0 && !held {
                self.scroll = (self.scroll + moved as f32 * row_h).round();
                self.clamp_scroll();
            }
        }
        (grid.first, grid.visible) = self.rows_in_view_of(rows.len());
        for (which, col) in each {
            let Some(col) = col else { continue };
            // The tints and the numbers (fixed), then the code clipped after the numbers.
            let layer = ctx.scene.push_layer(Some(col));
            let pen = Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds };
            self.paint_column(pen, (&grid, &rows), (which, col, Pass::Back));
            let code = Rect::new(
                (col.min_x() + number_w(which), col.min_y()),
                ((col.size.width - number_w(which)).max(0.0), col.size.height),
            );
            self.code_x[which] = code.min_x();
            let layer = ctx.scene.push_layer(Some(code));
            // What's selected, under the code.
            self.paint_selection((layer, &ds), which, (&grid, &rows));
            let pen = Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds };
            self.paint_column(pen, (&grid, &rows), (which, col, Pass::Code));
        }
        // A click on a difference's rows (any column) makes it the current one.
        for (ri, row) in rows.iter().enumerate().skip(grid.first).take(grid.visible) {
            if let Some(change) = row.change {
                let y = (self.list.min_y() + self.row_top(ri) - self.scroll).round();
                let r =
                    Rect::new((self.list.min_x(), y), (self.list.size.width, self.row_height(ri)));
                // Only the visible part: a row under the toolbar must not take its clicks.
                if let Some(r) = r.intersect(&self.list) {
                    self.hits.push((r, Hit::Select(change)));
                }
            }
        }
        // "Compose": the current difference and the one under the mouse get their choices —
        // one pill in the result column (the separators stay plain splitters).
        if self.merge
            && !writing
            && let Some(mid) = columns.mid
        {
            let layer = ctx.scene.push_layer(Some(mid));
            self.paint_compose(Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds }, mid);
        }
        if let (Some(mid), focused) = (columns.mid, ctx.focused)
            && let Some(field) = self.by_hand()
        {
            let spec = ui_components::MultilineSpec {
                placeholder: "",
                focused,
                subject_limit: None,
                marks: &[],
            };
            field.paint(
                &mut ScenePen { scene: ctx.scene, text: ctx.text, icons: ctx.icons, ds: &ds },
                mid,
                spec,
            );
        }
        // Over the columns and their choices: the handles reach into both sides.
        self.paint_splitters(ctx.scene, &columns, (p, ctx.scale));
        self.rows = rows;
        let overview = ctx.scene.push_layer(Some(b));
        self.paint_overview(overview, &ds);
        // A column with lines longer than its room: its own bar across, along its bottom.
        // The whole track: the thumb widened on hover fits it (a thinner one cut its
        // rounded ends); at rest it sits by the edge as before.
        let thickness = ui_components::Scrollbar::track_thickness(ctx.scale);
        let style = ui_components::ScrollbarStyle::from_palette(p);
        for (which, across) in self.across.iter_mut().enumerate() {
            if across.max <= 0.0 {
                across.bar = None;
                continue;
            }
            let c = across.area;
            let x = c.min_x() + number_w(which);
            let track =
                Rect::new((x, c.max_y() - thickness), ((c.max_x() - x).max(0.0), thickness));
            let metrics = across.metrics();
            let bar = across.bar.get_or_insert_with(|| {
                ui_components::Scrollbar::new(style.clone(), ui_components::Orientation::Horizontal)
            });
            bar.set_style(style.clone());
            bar.set_track(track, ctx.scale);
            // A thin line; hovered or held, only its thumb thickens (no wide rail).
            bar.set_expansion(0.0);
            bar.paint(ctx.scene, metrics);
        }
        self.with_controls(|c, parts| c.settle(parts));
    }
}
