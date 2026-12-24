//! Drawing the view: what it shows, laid out from its state.

use super::*;
use ui_components::ds::type_scale;

use crate::views::dialog_field::{DIALOG_FIELD_H, DIALOG_PAD, DIALOG_STEP, DIALOG_TOP, NOTE_H};

/// Below the message's field, a step past an option with its note (logical pixels).
const BELOW_FIELD: f32 = 14.0;
const OPTION_STEP: f32 = 36.0;

impl StashDialog {
    /// Draws the view (its [`Viewer::paint`]).
    pub(super) fn paint_view(&mut self, ctx: ViewerPaint<'_>) {
        if ctx.waker.is_some() {
            self.write.set_waker(&ctx.waker);
        }
        let ViewerPaint { bounds: b, scale, text, scene, palette: p, icons, .. } = ctx;
        let ds = Ctx::new(p, scale);
        let px = |v: f32| ds.px(v);
        self.hits.clear();
        self.tips.clear();
        let Some(asked) = self.request.as_ref().map(|r| r.asked.clone()) else { return };
        let pad = px(DIALOG_PAD);
        let layer = scene.push_layer(Some(b));
        let width = b.size.width - 2.0 * pad;
        let x = b.min_x() + pad;
        let mut y = b.min_y() + px(DIALOG_TOP);
        match &asked {
            StashAsked::Push { branch, staged, .. } => {
                let field = Rect::new((x, y), (width, px(DIALOG_FIELD_H)));
                let style = ds::field_style(&ds, ds.ui_font(type_scale::FIELD), false);
                let placeholder = tr!("git.stash_message_placeholder", name = branch.as_str());
                self.message.paint((layer, text), (field, true), (&placeholder, &style));
                self.hits.push((field, Hit::Message));
                y = field.max_y() + px(BELOW_FIELD);
                self.check_row(
                    &mut Pen { layer, text, icons, ds: &ds },
                    (x, y, width),
                    (Hit::KeepIndex, self.keep_index, &t("git.stash_keep_index")),
                );
                y += px(DIALOG_STEP);
                self.check_row(
                    &mut Pen { layer, text, icons, ds: &ds },
                    (x, y, width),
                    (Hit::Untracked, self.untracked, &t("git.stash_untracked")),
                );
                y += px(DIALOG_STEP);
                let row = self.check_row(
                    &mut Pen { layer, text, icons, ds: &ds },
                    (x, y, width),
                    (Hit::StagedOnly, self.staged_only, &t("git.stash_staged_only")),
                );
                if !*staged {
                    self.tips.push((row, t("git.stash_staged_needs_git")));
                } else if !self.can_tick(Hit::StagedOnly) {
                    self.tips.push((row, t("git.stash_staged_exclusive")));
                }
                y += px(OPTION_STEP);
            }
            StashAsked::Apply(_) => {
                self.check_row(
                    &mut Pen { layer, text, icons, ds: &ds },
                    (x, y, width),
                    (Hit::Pop, self.pop, &t("git.stash_drop_after")),
                );
                y += px(OPTION_STEP);
            }
        }
        // What git answered, or what happens.
        let small = ds.ui_font(type_scale::SECONDARY);
        let (note, color) = match self.write.model().failed() {
            Some(failed) => (failed.to_owned(), p.danger),
            None if self.pushing() => (t("git.stash_note"), p.text_muted),
            None => (t("git.stash_apply_note"), p.text_muted),
        };
        for line in ds::wrap(text, (&note, &small), (width, 2)) {
            let shaped = text.shape_line(&line, &small);
            draw_text(layer, (&shaped, (x, ds::optical_baseline(y, px(NOTE_H), &small)), color));
            y += px(NOTE_H);
        }
    }
}
