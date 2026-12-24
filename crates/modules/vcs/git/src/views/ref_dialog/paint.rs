//! Drawing the view: what it shows, laid out from its state.

use super::*;
use ui_components::ds::Pen;
use ui_components::ds::space;
use ui_components::ds::type_scale;

use crate::views::dialog_field::{
    CHECK_ROW_H, DIALOG_FIELD_H, DIALOG_PAD, DIALOG_STEP, DIALOG_TOP, NOTE_H,
};

impl RefDialog {
    /// Draws the view (its [`Viewer::paint`]).
    pub(super) fn paint_view(&mut self, ctx: ViewerPaint<'_>) {
        if ctx.waker.is_some() {
            self.write.set_waker(&ctx.waker);
        }
        let ViewerPaint { bounds: b, scale, text, scene, palette: p, .. } = ctx;
        let ds = Ctx::new(p, scale);
        let px = |v: f32| ds.px(v);
        self.hits.clear();
        let Some(kind) = self.request.as_ref().map(|r| r.kind.clone()) else { return };
        let pad = px(DIALOG_PAD);
        let layer = scene.push_layer(Some(b));
        let problem = self.problem();
        let style = |bad: bool| ds::field_style(&ds, ds.code_font(-0.5), bad);
        let field = Rect::new(
            (b.min_x() + pad, b.min_y() + px(DIALOG_TOP)),
            (b.size.width - 2.0 * pad, px(DIALOG_FIELD_H)),
        );
        let placeholder = if self.is_tag() { t("git.tag_name") } else { t("git.branch_name") };
        let bad = problem.is_some() && !self.name.text().is_empty();
        self.name.paint(
            (layer, text),
            (field, self.controls.focused() == Some(NAME)),
            (&placeholder, &style(bad)),
        );
        self.hits.push((field, Hit::Name));
        let small = ds.ui_font(type_scale::SECONDARY);
        let mut y = field.max_y() + px(space::SM);
        let (note, color) = match (self.write.model().failed(), &problem) {
            (Some(failed), _) => (failed.to_owned(), p.danger),
            (None, Some(why)) if !self.name.text().is_empty() => (why.clone(), p.danger),
            _ => (t("git.ref_note"), p.text_muted),
        };
        let shown = ds::ellipsize(text, (&note, &small), b.size.width - 2.0 * pad);
        let shaped = text.shape_line(&shown, &small);
        draw_text(
            layer,
            (&shaped, (b.min_x() + pad, ds::optical_baseline(y, px(NOTE_H), &small)), color),
        );
        y += px(DIALOG_STEP);
        match kind {
            RefKindAsked::NewBranch { .. } => {
                // Checked out after creating it.
                let row =
                    Rect::new((b.min_x() + pad, y), (b.size.width - 2.0 * pad, px(CHECK_ROW_H)));
                self.paint_checkout(&mut Pen { layer, text, icons: ctx.icons, ds: &ds }, row);
            }
            RefKindAsked::NewTag { .. } => {
                // The message (an annotated tag).
                let field =
                    Rect::new((b.min_x() + pad, y), (b.size.width - 2.0 * pad, px(DIALOG_FIELD_H)));
                let focused = self.controls.focused() == Some(MESSAGE);
                self.message.paint(
                    (layer, text),
                    (field, focused),
                    (&t("git.tag_message"), &style(false)),
                );
                self.hits.push((field, Hit::Message));
            }
            RefKindAsked::RenameBranch { .. } | RefKindAsked::FromStash { .. } => {}
        }
    }

    /// The row asking to check the new branch out: its checkbox and its label.
    fn paint_checkout(&mut self, pen: &mut Pen<'_, '_>, row: Rect) {
        let ds = pen.ds;
        let state = if self.checkout { ds::Check::On } else { ds::Check::Off };
        let mid = row.min_y() + row.size.height / 2.0;
        let r = ds::checkbox(pen, (row.min_x(), mid), (state, true));
        let font = ds.ui_font(type_scale::FIELD);
        let label = pen.text.shape_line(&t("git.checkout_after"), &font);
        let baseline = ds::optical_baseline(row.min_y(), row.size.height, &font);
        draw_text(pen.layer, (&label, (r.max_x() + ds.px(space::SM), baseline), ds.palette.text));
        self.hits.push((row, Hit::Checkout));
    }
}
