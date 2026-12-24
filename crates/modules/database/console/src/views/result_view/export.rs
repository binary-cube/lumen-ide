//! A result exported and its panes followed: the export asked, run and followed, the panes over the rows, its notes, its bar drawn.

use super::*;
use ui_components::ds::Pen;
use ui_components::ds::space;
use ui_components::ds::type_scale;

/// The export's bar (logical pixels): the time's icon, its text's start and end room, between
/// parts, between buttons.
const TIME_ICON: f32 = 13.0;
const TIME_TEXT_X: f32 = 22.0;
const TIME_END: f32 = 6.0;
const PART_GAP: f32 = 10.0;
const BUTTON_GAP: f32 = 2.0;

impl ResultView {
    /// Where every row goes: the system's "Save As", at the console's folder, the result's
    /// name with the format's extension filled in.
    pub(super) fn ask_export(&mut self, format: ExportFormat) {
        let name = format!("{}.{}", self.grid.source().name(), format.extension());
        self.export_format = Some(format);
        // The path picked now is the export's (a pane's "Save As" cancelled before it isn't
        // waiting any more: a cancel sends nothing back).
        self.pane_saving = false;
        self.action = Some(ViewerAction::Request(AppRequest::PickSavePath {
            start: self.folder.clone(),
            name,
        }));
    }

    /// Every row of the result (in the order and filter shown, the columns as shown)
    /// written to `target` in the background (one export at a time).
    pub fn start_export(&mut self, format: ExportFormat, target: Target) {
        if self.exporting() {
            return;
        }
        let source = self.grid.source();
        let Some(view) = source.result().cloned() else { return };
        // The columns as shown (all of them, in their order, before it's first drawn).
        let mut shown_at = self.grid.shown_columns();
        if shown_at.is_empty() {
            shown_at = (0..source.columns().len()).collect();
        }
        let shown: Vec<GridColumn> =
            shown_at.into_iter().filter_map(|c| source.columns().get(c)).cloned().collect();
        let (sql, options) = (source.sql(), extractors::catalog().options());
        // Its rest isn't here: a pure query is run again for it (the runner's).
        if !source.complete() && view.rerunnable {
            if target == Target::Clipboard {
                self.told.push(Notification::warning(i18n::tr!(
                    "database.export_clipboard_limit",
                    count = CLIPBOARD_ROWS
                )));
                return;
            }
            let request = ExportRequest {
                result: view.id,
                columns: shown,
                view: if source.by_server() {
                    ResultSource::server_view(self.grid.query())
                } else {
                    view.view
                },
                format,
                sql,
                options,
                target,
            };
            match self.runner.export(request) {
                Some(job) => self.start(Box::new(job)),
                None => self.told.push(Notification::info(i18n::t("console.busy"))),
            }
            return;
        }
        let order = source.local();
        let count = order.as_ref().map_or(view.len, |o| o.len() as u64);
        if target == Target::Clipboard && count > CLIPBOARD_ROWS {
            self.told.push(Notification::warning(i18n::tr!(
                "database.export_clipboard_limit",
                count = CLIPBOARD_ROWS
            )));
            return;
        }
        if !source.complete() {
            // A write's result: what it brought is all there is.
            self.told.push(Notification::info(i18n::tr!("console.export_partial", count = count)));
        }
        let table = source.name();
        self.start(Box::new(move |cancel, rows| {
            write_rows(
                (&view, order.as_deref().map(Vec::as_slice), &shown),
                (&table, &Writing { format: &format, sql, options }, &target),
                (cancel, rows),
            )
        }));
    }

    /// `job` run by the export's model (the app woken when it ends).
    fn start(&mut self, job: crate::application::result_export::ExportJob) {
        let runner = self.runner.clone();
        self.export.set_waker(&Some(Arc::new(move || runner.wake_up())));
        self.export.send(ExportMessage::Start(job));
        self.export.drain();
    }

    /// How the export is going; its end told (copied rows put on the clipboard).
    pub(super) fn follow_export(&mut self) -> bool {
        self.export.drain();
        if !self.export_seen.changed(self.export.model().ended.stamp()) {
            return false;
        }
        let ended = self.export.model().ended.get().as_ref().and_then(reactive::Handoff::take);
        let Some(outcome) = ended else { return false };
        let (told, copied) = outcome.told();
        if let Some(text) = copied {
            self.action = Some(ViewerAction::Request(AppRequest::CopyText(text)));
        }
        self.told.push(told);
        true
    }

    /// A pane over its rows takes the keys and the text now (its list open).
    pub(super) fn pane_captures(&self) -> bool {
        self.panes.as_ref().is_some_and(|panes| panes.host.captures())
    }

    /// The panes over its rows: made once its result is known (their states read for its
    /// statement), then followed (rows lent as they come, all of them fetched when asked).
    pub(super) fn follow_panes(&mut self) -> bool {
        let source = self.grid.source();
        let Some(view) = source.result() else { return false };
        if self.panes.is_none() {
            let root = self
                .runner
                .project()
                .and_then(crate::consoles::consoles)
                .map(|c| c.root().to_path_buf());
            self.panes = Some(crate::views::result_panes::Panes::new(
                self.offered_panes.clone(),
                (root, &view.statement),
                &self.runtime,
            ));
            return true;
        }
        let Some(panes) = &mut self.panes else { return false };
        let (changed, request) =
            panes.poll((view, source.columns()), (&self.runner, &self.runtime));
        match request {
            Some(ui_components::result_pane::PaneRequest::SaveAs { name }) => {
                self.pane_saving = true;
                self.action = Some(ViewerAction::Request(AppRequest::PickSavePath {
                    start: self.folder.clone(),
                    name,
                }));
            }
            Some(ui_components::result_pane::PaneRequest::Tell { text, ok }) => {
                self.told.push(if ok {
                    Notification::success(text)
                } else {
                    Notification::error(text)
                });
            }
            _ => {}
        }
        changed
    }

    /// What the bar says of the rows (`None`: nothing to say), and its tooltip.
    pub(super) fn note(&self) -> Option<(String, String)> {
        let source = self.grid.source();
        let view = source.result()?;
        if let Some((_, rows)) = &self.export.model().going {
            let rows = rows.load(Ordering::Relaxed);
            let text = i18n::tr!("console.exporting", count = rows);
            return Some((text.clone(), text));
        }
        if view.dropped {
            return Some((i18n::t("console.note_dropped"), i18n::t("console.note_dropped_detail")));
        }
        if matches!(view.more, crate::results::More::Lost) {
            return Some((i18n::t("console.note_lost"), i18n::t("console.rows_left")));
        }
        if source.by_server() {
            return Some((i18n::t("console.note_server"), i18n::t("console.note_server_detail")));
        }
        if view.cut > 0 {
            return Some((
                i18n::tr!("console.note_cut", count = view.cut),
                i18n::t("console.note_cut_detail"),
            ));
        }
        None
    }

    /// How long the result took (its execution and fetching), after a clock, at `x`: where
    /// what follows starts.
    fn paint_time(&mut self, pen: &mut Pen<'_, '_>, (x, bar): (f32, Rect)) -> f32 {
        let Some(view) = self.grid.source().result() else { return x };
        let ds = pen.ds;
        let px = |v: f32| ds.px(v);
        let p = ds.palette;
        let font = ds.ui_font(type_scale::SECONDARY);
        let mid = (bar.min_y() + bar.size.height / 2.0).round();
        let total = view.execution + view.fetching;
        let label = millis(total);
        let shaped = pen.text.shape_line(&label, &font);
        let s = px(TIME_ICON);
        if let Some(id) = pen.icons.id("clock") {
            let ir = Rect::new(((x + px(space::XS)).round(), (mid - s / 2.0).round()), (s, s));
            draw_icon((pen.layer, pen.icons), (id, ir, p.text_muted));
        }
        let base = ds::optical_baseline(bar.min_y(), bar.size.height, &font);
        draw_text(pen.layer, (&shaped, ((x + px(TIME_TEXT_X)).round(), base), p.text_muted));
        let w = px(TIME_TEXT_X) + shaped.width + px(TIME_END);
        self.hits.push((Rect::new((x, bar.min_y()), (w, bar.size.height)), Hit::Time));
        x + w + px(PART_GAP)
    }

    /// What to know of the rows, as a pill between `x` and `right` (when there's room for it:
    /// its label cut to fit).
    fn paint_note(&mut self, pen: &mut Pen<'_, '_>, (x, right, mid): (f32, f32, f32)) {
        let Some((note, _)) = self.note() else { return };
        let ds = pen.ds;
        let px = |v: f32| ds.px(v);
        let room = (right - px(PART_GAP) - x).max(0.0);
        let h = px(button_size::SMALL);
        let hovered = self.hover == Some(Hit::Note);
        let note_spec = |label| {
            ButtonSpec::new(ButtonKind::Soft)
                .round()
                .icon("info")
                .label(label)
                .tone(Tone::Neutral)
                .hovered(hovered)
        };
        // What the pill takes besides its label: its icon, the gap, the padding.
        let chrome = ds::button_width((pen.text, ds), &note_spec(""), h);
        let font = ds::button_label_font(ds);
        let line = ds::ellipsize(pen.text, (&note, &font), (room - chrome).max(0.0));
        if room > px(NOTE_MIN_ROOM) {
            let w = ds::button_width((pen.text, ds), &note_spec(&line), h);
            let r = Rect::new((x, (mid - h / 2.0).round()), (w, h));
            ds::button(pen, r, note_spec(&line));
            self.hits.push((r, Hit::Note));
        }
    }

    pub(super) fn paint_bar(&mut self, ctx: &mut ViewerPaint<'_>, bar: Rect) {
        let p = ctx.palette;
        let ds = Ctx::new(p, ctx.scale);
        let px = |v: f32| ds.px(v);
        let layer = ctx.scene.push_layer(Some(bar));
        layer.quad(Quad::filled(bar, p.editor_background));
        ds::Divider::across((bar.min_x(), bar.max_x()), bar.max_y() - ds.line())
            .paint((layer, &ds));
        let mid = (bar.min_y() + bar.size.height / 2.0).round();
        let mut x = bar.min_x() + px(space::SM);
        let side = px(button_size::MEDIUM);
        let button = |x: f32| Rect::new((x, (mid - side / 2.0).round()), (side, side));
        // Commit and Rollback while the console's transaction is open.
        if self.runner.in_transaction() {
            for (hit, icon, tone) in
                [(Hit::Commit, "check", Some(Tone::Success)), (Hit::Rollback, "undo", None)]
            {
                let r = button(x);
                let mut spec =
                    ButtonSpec::new(ButtonKind::Ghost).icon(icon).hovered(self.hover == Some(hit));
                if let Some(tone) = tone {
                    spec = spec.tone(tone);
                }
                ds::button(&mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds }, r, spec);
                self.hits.push((r, hit));
                x += side + px(BUTTON_GAP);
            }
            ds::Divider::down(
                (x + px(space::XS)).round(),
                (mid - px(space::SM), mid + px(space::SM)),
            )
            .paint((layer, &ds));
            x += px(PART_GAP);
        }
        // How long it took.
        let mut pen = Pen { layer: &mut *layer, text: &mut *ctx.text, icons: ctx.icons, ds: &ds };
        x = self.paint_time(&mut pen, (x, bar));
        // The export, at the right; the panes offered left of it.
        let export = button(bar.max_x() - px(space::SM) - side);
        let mut right = export.min_x() - px(BUTTON_GAP);
        if let Some(panes) = &self.panes {
            let hovered = match self.hover {
                Some(Hit::Pane(i)) => Some(i),
                _ => None,
            };
            let mut hits = Vec::new();
            right = panes.host.paint_buttons(
                (layer, ctx.text, ctx.icons, &ds),
                (right, mid, side),
                (hovered, &mut hits),
            );
            self.hits.extend(hits.into_iter().map(|(r, i)| (r, Hit::Pane(i))));
        }
        let spec = ButtonSpec::new(ButtonKind::Ghost)
            .icon("download")
            .enabled(!self.exporting())
            .hovered(self.hover == Some(Hit::Export));
        ds::button(&mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds }, export, spec);
        if !self.exporting() {
            self.hits.push((export, Hit::Export));
        }
        // What to know of the rows, between.
        let mut pen = Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds };
        self.paint_note(&mut pen, (x, right, mid));
        let _ = Font::SEMIBOLD;
    }
}
