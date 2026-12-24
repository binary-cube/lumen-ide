//! Drawing the view: what it shows, laid out from its state.

use super::*;
use ui_components::ds::Pen;
use ui_components::ds::ScenePen;
use ui_components::ds::space;

/// The release notes' box: its room on each side, how far it reaches up into the header, how
/// much taller than the room between the header and the footer, its least height (points).
const SIDE_PAD: f32 = 24.0;
const NOTES_TOP_RAISE: f32 = 30.0;
const NOTES_TALLER: f32 = 22.0;
const NOTES_LEAST: f32 = 40.0;

impl NotesView {
    /// Draws the view (its [`Viewer::paint`]).
    pub(super) fn paint_view(&mut self, ctx: ViewerPaint<'_>) {
        let ViewerPaint { bounds: b, scale, text, scene, palette: p, icons, .. } = ctx;
        let ds = Ctx::new(p, scale);
        let px = |v: f32| ds.px(v);
        let pad = px(SIDE_PAD);
        let notes_box = Rect::new(
            (b.min_x() + pad, b.min_y() + px(HEADER) - px(NOTES_TOP_RAISE)),
            (
                b.size.width - 2.0 * pad,
                (b.size.height - px(FOOTER) - px(HEADER) + px(NOTES_TALLER)).max(px(NOTES_LEAST)),
            ),
        );
        self.read.paint(&mut ScenePen { scene, text, icons, ds: &ds }, notes_box);
        // Under the notes, while it downloads or once it's ready: how far.
        let progress = match state::phase() {
            Phase::Downloading { received, total, .. } => Some((
                ds::ProgressBar::counted(received, total),
                i18n::tr!(
                    "updates.downloading_detail",
                    received = i18n::bytes(received),
                    total = i18n::bytes(total)
                ),
            )),
            Phase::Ready { .. } => {
                Some((ds::ProgressBar::of(1.0).tone(ds::Tone::Success), t("updates.notes_ready")))
            }
            _ => None,
        };
        if let Some((bar, label)) = &progress {
            let bar = bar.label(label).percent();
            let h = bar.height(&ds);
            let at = Rect::new(
                (notes_box.min_x(), b.max_y() - px(space::MD) - h),
                (notes_box.size.width, h),
            );
            bar.paint(
                &mut Pen { layer: scene.push_layer(Some(b)), text, icons: ctx.icons, ds: &ds },
                at,
            );
        }
    }
}
