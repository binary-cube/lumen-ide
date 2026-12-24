//! How the log is drawn.

use super::*;
use ui_components::ds::Pen;
use ui_components::ds::ScenePen;
use ui_components::ds::type_scale;

/// The log (logical pixels): its toolbar; the details shown beside the list from this width,
/// the branches too from this one; one logical pixel, in the physical pixels the head's
/// height is measured in.
const TOOLBAR_H: f32 = 52.0;
const DETAILS_BESIDE: f32 = 520.0;
const BRANCHES_BESIDE: f32 = 640.0;
const LOGICAL_PIXEL: f32 = 1.0;

impl LogView {
    /// How the log is drawn.
    pub(super) fn paint_view(&mut self, ctx: ViewerPaint<'_>) {
        if ctx.waker.is_some() {
            self.waker.clone_from(&ctx.waker);
            self.history.set_waker(&ctx.waker);
        }
        self.opening.set_waker(&ctx.waker);
        self.follow_refs();
        self.take_refs();
        if std::mem::take(&mut self.stale) {
            self.reload();
        }
        self.hits.clear();
        let ds = Ctx::new(ctx.palette, ctx.scale);
        let p = ctx.palette;
        let px = |v: f32| ds.px(v);
        let b = ctx.bounds;
        let layer = ctx.scene.push_layer(Some(b));
        layer.quad(Quad::filled(b, p.editor_background).rounded(px(radius::CARD)));

        let toolbar_h = px(TOOLBAR_H);
        self.paint_toolbar(
            &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
            Rect::new((b.min_x(), b.min_y()), (b.size.width, toolbar_h)),
        );

        self.bounds = b;
        self.scale = ctx.scale;
        // The panels under the toolbar, each in its own column (the splitters resize them
        // whole): the whole log's have a head — the branches' filter over the branches, the
        // filter bar over the commits; the details have their own.
        let body_top = b.min_y() + toolbar_h + ds.line();
        let body_h = (b.max_y() - body_top).max(0.0);
        let panels = self.lay_panels((ctx.text, &ds), b, body_top);
        let Panels { branches_w, .. } = panels;
        self.paint_heads(
            &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
            &panels,
            (b, body_top),
        );
        let font = ds.ui_font(type_scale::FIELD);
        self.row_h = (font.size * 2.1).round();
        if std::mem::take(&mut self.reveal_selected)
            && let Some(i) = self.selected
        {
            self.reveal(i);
        }
        self.clamp_scroll();
        self.paint_commits(
            &mut ScenePen { scene: ctx.scene, text: ctx.text, icons: ctx.icons, ds: &ds },
            &font,
        );
        // The next page, before the list runs out.
        let last_visible = ((self.scroll + self.list.size.height) / self.row_h.max(1.0)) as usize;
        if last_visible + AHEAD >= self.rows().len() {
            self.load_more();
        }
        if branches_w > 0.0 {
            self.paint_branches(&mut ScenePen {
                scene: ctx.scene,
                text: ctx.text,
                icons: ctx.icons,
                ds: &ds,
            });
        }
        let pen = &mut ScenePen { scene: ctx.scene, text: ctx.text, icons: ctx.icons, ds: &ds };
        self.paint_details_panel(pen, &panels, (body_top, body_h));
        // The separators: each in its seam.
        self.place_splitters((ctx.scene, (p, ctx.scale)), &panels, (body_top, body_h));
        // The open filter's list (or the Date picker), over everything.
        self.paint_open_filter(
            &mut ScenePen { scene: ctx.scene, text: ctx.text, icons: ctx.icons, ds: &ds },
            b,
        );
    }

    /// The details at the right (the files' head in the filter bar's row, aligned with it, as
    /// the branches'); hidden, nothing of theirs is hit.
    fn paint_details_panel(
        &mut self,
        pen: &mut ScenePen<'_, '_>,
        panels: &Panels,
        (body_top, body_h): (f32, f32),
    ) {
        let Panels { details_w, lines, head_h, right_seam, .. } = *panels;
        if details_w <= 0.0 {
            self.details_panel = Rect::default();
            self.detail_room = Rect::default();
            return;
        }
        self.tree.head_row = (lines > 0).then(|| ui_components::changed_files::HeadRow {
            row: filter_bar::BAR_H,
            total: head_h / pen.ds.px(LOGICAL_PIXEL),
        });
        let panel = Rect::new((self.list.max_x() + right_seam, body_top), (details_w, body_h));
        self.paint_details(pen, panel);
    }

    /// The open filter's list, or the Date picker under its pill, within `b`.
    fn paint_open_filter(&mut self, pen: &mut ScenePen<'_, '_>, b: Rect) {
        if self.bar.popup.is_some() {
            self.paint_popup(pen, b);
        }
        let anchor = self.bar.pills.iter().find(|(k, _)| *k == filters::FilterKind::Date);
        if let (Some((_, anchor)), Some(picker)) = (anchor.copied(), self.bar.picker.as_mut()) {
            picker.paint(pen, anchor, b);
        }
    }

    /// The panels' widths under the toolbar (from `body_top`), each in its own column: the
    /// list keeps at least 40% of the width, the panels giving way (the branches first); the
    /// details always show (a commit to choose when none is), unless it's too narrow; a seam
    /// between the panels is the separator's alone. Sets the branches' and the list's rows.
    fn lay_panels(
        &mut self,
        (text, ds): (&mut TextSystem, &Ctx<'_>),
        b: Rect,
        body_top: f32,
    ) -> Panels {
        let px = |v: f32| ds.px(v);
        let width = |w: f32, default: f32| px(if w > 0.0 { w } else { default });
        // The list keeps at least 40% of the width: the panels give way (the branches first).
        // The details always show (a commit to choose when none is), unless it's too narrow.
        let mut details_w = if b.size.width >= px(DETAILS_BESIDE) {
            width(self.details_w, DETAILS_WIDTH).min(b.size.width * 0.4)
        } else {
            0.0
        };
        // Too narrow (the view beside a comparison): the branches step aside.
        let mut branches_w = if self.path.is_none()
            && !self.branch_rows.is_empty()
            && b.size.width >= px(BRANCHES_BESIDE)
        {
            width(self.branches_w, BRANCHES_WIDTH).min(b.size.width * 0.3)
        } else {
            0.0
        };
        // The panels' room with the seams beside them: the list's 40 % is whole.
        let room = (b.size.width * 0.6 - 2.0 * px(super::SEAM)).max(0.0);
        if branches_w + details_w > room {
            branches_w = branches_w.min((room - details_w).max(b.size.width * 0.18));
            details_w = details_w.min(room - branches_w);
        }
        // A seam between the panels, the separator's alone: grabbing it never takes a
        // panel's scrollbar (on its edge) nor a row.
        let seam = px(super::SEAM);
        let left_seam = if branches_w > 0.0 { seam } else { 0.0 };
        let right_seam = if details_w > 0.0 { seam } else { 0.0 };
        let list_x = b.min_x() + branches_w + left_seam;
        let list_w = (b.size.width - branches_w - details_w - left_seam - right_seam).max(0.0);
        // The heads take the filter bar's lines (two when the commits' column is narrow).
        let lines = if self.path.is_none() { self.filter_bar_lines(text, ds, list_w) } else { 0 };
        let head_h =
            if lines > 0 { px(filter_bar::BAR_H) * f32::from(lines) + ds.line() } else { 0.0 };
        let rows_top = body_top + head_h;
        let rows_h = (b.max_y() - rows_top).max(0.0);
        self.branches = Rect::new((b.min_x(), rows_top), (branches_w, rows_h));
        self.list = Rect::new((list_x, rows_top), (list_w, rows_h));
        Panels { branches_w, details_w, list_x, list_w, lines, head_h, seam, right_seam }
    }

    /// The tints (the side panels whole, the commits' head; each up to the middle of its
    /// seam, under the splitter, which then stands where the colors meet), the line under the
    /// heads, the filter bar and the branches' head.
    fn paint_heads(&mut self, pen: &mut Pen<'_, '_>, panels: &Panels, (b, body_top): (Rect, f32)) {
        let ds = pen.ds;
        let p = ds.palette;
        let Panels { branches_w, details_w, list_x, list_w, lines, head_h, seam, .. } = *panels;
        let body_h = (b.max_y() - body_top).max(0.0);
        // The tints: the side panels whole, the commits' head; each up to the middle of its
        // seam, under the splitter (which then stands where the colors meet).
        let tint = filter_bar::panel_tint(p);
        let left_edge = if branches_w > 0.0 { list_x - seam / 2.0 } else { b.min_x() };
        let right_edge = if details_w > 0.0 { list_x + list_w + seam / 2.0 } else { b.max_x() };
        if branches_w > 0.0 {
            let side = Rect::new((b.min_x(), body_top), (left_edge - b.min_x(), body_h));
            pen.layer.quad(Quad::filled(side, tint));
        }
        if details_w > 0.0 {
            let side = Rect::new((right_edge, body_top), (b.max_x() - right_edge, body_h));
            pen.layer.quad(Quad::filled(side, tint));
        }
        if lines > 0 {
            let head =
                Rect::new((left_edge, body_top), (right_edge - left_edge, head_h - ds.line()));
            pen.layer.quad(Quad::filled(head, tint));
            // One line under the heads, across the seams between them (the details' too when
            // its head is in their row).
            let end =
                if details_w > 0.0 && self.tree.head_in_row() { b.max_x() } else { right_edge };
            ds::Divider::across((b.min_x(), end), head.max_y()).card().paint((&mut *pen.layer, ds));
        }
        if lines > 0 {
            let bar_h = head_h - ds.line();
            let bar = Rect::new((list_x, body_top), (list_w, bar_h));
            self.paint_filter_bar(&mut pen.lend(), (bar, lines));
            if branches_w > 0.0 {
                let head = Rect::new((b.min_x(), body_top), (branches_w, bar_h));
                self.paint_branches_head(&mut pen.lend(), head);
            }
        }
    }

    /// The commits: the loader while the first page is read, what's filtered by when nothing
    /// is left, the log empty, or the rows and their scrollbar.
    fn paint_commits(&mut self, pen: &mut ScenePen<'_, '_>, font: &Font) {
        let ds = pen.ds;
        // Clipped to the list: the rows, or what's said in their place.
        let layer = pen.scene.push_layer(Some(self.list));
        if self.rows().is_empty() && (self.reading() || self.stale) {
            // Reading the first page: the loader, centered.
            let label = t("git.log_loading");
            let spinner = ds::Loader::with_text(&label);
            let w = spinner.width(pen.text, ds);
            let mid = self.list.min_y() + self.list.size.height / 2.0;
            let x = self.list.min_x() + (self.list.size.width - w) / 2.0;
            ds::loader(
                &mut Pen { layer, text: pen.text, icons: pen.icons, ds },
                (x, mid),
                &spinner,
            );
        } else if self.rows().is_empty() && !self.filter.is_empty() {
            // Filtered to nothing: what's filtered by.
            let summary = self.filters_summary();
            let title = t("git.log_nothing_found");
            ds::empty_state(
                &mut Pen { layer, text: pen.text, icons: pen.icons, ds },
                self.list,
                (&title, Some(&summary)),
            );
        } else if self.rows().is_empty() {
            ds::empty_state(
                &mut Pen { layer, text: pen.text, icons: pen.icons, ds },
                self.list,
                (&t("git.log_empty"), None),
            );
        } else {
            self.paint_rows(&mut Pen { layer, text: pen.text, icons: pen.icons, ds }, font);
            let content = self.list_content();
            self.list_bar.set_auto_hiding(true);
            self.list_bar.paint(
                pen.scene,
                (ds.palette, ds.scale),
                (self.list, content, self.scroll),
            );
        }
    }

    /// The separators, each in its seam (none where its panel isn't shown).
    fn place_splitters(
        &mut self,
        (scene, (p, scale)): (&mut render_api::Scene, (&Palette, f32)),
        panels: &Panels,
        (body_top, body_h): (f32, f32),
    ) {
        let Panels { branches_w, details_w, seam, .. } = *panels;
        // The separators: each in its seam.
        let style = SplitterStyle::from_palette(p);
        let edges = [
            (branches_w > 0.0).then(|| self.branches.max_x()),
            (details_w > 0.0).then(|| self.list.max_x()),
        ];
        for (splitter, edge) in self.splitters.iter_mut().zip(edges) {
            let area =
                edge.map_or_else(Rect::default, |x| Rect::new((x, body_top), (seam, body_h)));
            splitter.set_style(style.clone());
            splitter.set_bounds(area, scale);
            if edge.is_some() {
                splitter.paint(scene);
            }
        }
    }
}

/// The log's panels under the toolbar: their widths, where the list is, the filter bar's
/// lines and the heads' height, the seams.
#[derive(Clone, Copy)]
struct Panels {
    branches_w: f32,
    details_w: f32,
    list_x: f32,
    list_w: f32,
    lines: u8,
    head_h: f32,
    seam: f32,
    right_seam: f32,
}
