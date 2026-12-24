//! The properties' Checksum tab: the algorithm (SHA-512 … MD5, the last one chosen kept),
//! **Calculate** — each chosen file's digest computed on the server where it can (its
//! tools, FTP's `HASH`), else downloaded and computed here —, each compared with the local
//! copy's (the same, different, not here) and copied to the clipboard.
//!
//! It runs in the background on one session of the project's pool, one file after the
//! other, stopped by its button or when the dialog closes.

use kernel::sync::Locked;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use ui_components::ds;
use ui_components::ds::Pen;
use ui_components::ds::space;
use ui_components::ds::type_scale;

use remote::application::Connector;
use remote::properties::Algo;

/// The algorithm chosen last (the next dialog starts with it).
// process-wide: the user's last choice in this run, the same for every window.
static LAST: Mutex<Algo> = Mutex::new(Algo::Sha256);

pub(crate) fn last_algo() -> Algo {
    *LAST.locked()
}

pub(crate) fn remember_algo(algo: Algo) {
    *LAST.locked() = algo;
}

use crate::application::checksums::{Asked, ChecksumsMessage, ChecksumsRun};

/// The checksums (logical pixels): the algorithm's field and the room after its row, a sum's
/// right inset, its title's line, a line under it, above the sums, a sum's row.
const ALGO_FIELD_W: f32 = 240.0;
const ALGO_FOOT: f32 = 14.0;
const SUM_RIGHT: f32 = 10.0;
const SUM_TITLE_H: f32 = 26.0;
const SUM_LINE_H: f32 = 22.0;
const SUMS_TOP: f32 = 6.0;
const SUM_ROW_H: f32 = 58.0;
pub(crate) use crate::application::checksums::{Local, Sum};

/// The tab's state: the algorithm, and the files' digests and what runs (its model).
#[derive(Debug, Default)]
pub(crate) struct Checksums {
    pub algo: Option<Algo>,
    run: reactive::Store<ChecksumsRun>,
}

impl Checksums {
    /// The files to compute (folders have none).
    pub fn for_files(paths: impl IntoIterator<Item = String>) -> Self {
        let mut sums = Self { algo: Some(last_algo()), run: reactive::Store::default() };
        sums.tell(ChecksumsMessage::Files(paths.into_iter().collect()));
        sums
    }

    fn tell(&mut self, message: ChecksumsMessage) {
        self.run.send(message);
        self.run.drain();
    }

    /// Each file and its digest, as last taken in.
    pub fn rows(&self) -> &[(String, Sum)] {
        self.run.model().rows.get()
    }

    /// Row `i` shown as given (snapshots, tests).
    #[cfg(any(test, feature = "snapshot"))]
    pub fn set(&mut self, i: usize, sum: Sum) {
        self.tell(ChecksumsMessage::Set(i, sum));
    }

    pub fn algo(&self) -> Algo {
        self.algo.unwrap_or_else(last_algo)
    }

    /// Another algorithm: what was computed with the last one is let go.
    pub fn choose(&mut self, algo: Algo) {
        if self.algo() != algo {
            let paths = self.rows().iter().map(|(p, _)| p.clone()).collect();
            self.tell(ChecksumsMessage::Files(paths));
        }
        self.algo = Some(algo);
        remember_algo(algo);
    }

    pub fn is_running(&self) -> bool {
        self.run.model().running()
    }

    pub fn stop(&mut self) {
        self.tell(ChecksumsMessage::Stop);
    }

    /// Computes every file's digest in the background (`local`: the local copy's root).
    pub fn start(&mut self, connector: Arc<dyn Connector>, local: PathBuf, wake: kernel::Wake) {
        self.run.set_waker(&Some(wake));
        self.tell(ChecksumsMessage::Start(Asked { connector, local, algo: self.algo() }));
    }

    /// What came from the background: `true` if something did.
    pub fn poll(&mut self) -> bool {
        self.run.drain().changed
    }
}

impl super::PropertiesView {
    /// The algorithm's choice and Calculate (Stop while it runs), on the row at `y`. Where
    /// the files start.
    fn paint_algo_row(&mut self, pen: &mut Pen<'_, '_>, (x0, y): (f32, f32), running: bool) -> f32 {
        use super::{Hit, LABEL_W, Pick, ROW_H};
        let ds = pen.ds;
        let (p, px) = (ds.palette, |v: f32| ds.px(v));
        let font = ds.ui_font(type_scale::FIELD);
        let label = pen.text.shape_line(&i18n::t("remote.props_algo"), &font);
        let base = ds::optical_baseline(y, px(ROW_H), &font);
        ui_kit::draw_text(pen.layer, (&label, (x0, base), p.text_muted));
        let field = kernel::Rect::new((x0 + px(LABEL_W), y), (px(ALGO_FIELD_W), px(ROW_H)));
        let spec = ds::DropdownSpec {
            value: self.sums.algo().label(),
            open: self.picking == Some(Pick::Algo),
            hovered: self.hover == Some(Hit::Algo),
            enabled: true,
            note: None,
            placeholder: None,
        };
        ds::dropdown(pen, field, spec);
        self.hits.push((field, Hit::Algo));
        self.anchors.push((Pick::Algo, field));
        let go = if running {
            i18n::t("remote.props_measure_stop")
        } else {
            i18n::t("remote.props_calculate")
        };
        let w = ds::primary_width(pen.text, ds, &[&go]);
        let button = kernel::Rect::new((field.max_x() + px(space::MD), y), (w, px(ROW_H)));
        let hovered = self.hover == Some(Hit::Calculate);
        if running {
            ds::secondary_button(pen, (button, &go), (true, hovered));
        } else {
            ds::primary_button(pen, (button, &go), (self.model().reachable(), hovered));
        }
        if self.model().reachable() {
            self.hits.push((button, Hit::Calculate));
        }
        y + px(ROW_H) + px(ALGO_FOOT)
    }

    /// File `i`'s row from `top`: its name, how it compares with the local copy and a button
    /// copying its digest (on the right), under it the digest and where it was computed — or
    /// what's going on.
    fn paint_sum_row(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (i, path, sum): (usize, &str, &Sum),
        (x0, x1, top, running): (f32, f32, f32, bool),
    ) {
        use super::Hit;
        use i18n::t;
        use ui_components::ds::{ButtonKind, ButtonSpec, Tone, button_size};
        let ds = pen.ds;
        let (p, px) = (ds.palette, |v: f32| ds.px(v));
        let strong = ds.ui_font(type_scale::FIELD).with_weight(text_layout::Font::SEMIBOLD);
        let small = ds.ui_font(type_scale::SECONDARY);
        let mono = ds.code_font(-1.0);
        let name = path.rsplit('/').next().unwrap_or(path);
        let mut right = x1;
        if let Sum::Done { local, .. } = sum {
            let s = px(button_size::MEDIUM);
            let copy = kernel::Rect::new((right - s, top), (s, s));
            let spec = ButtonSpec::new(ButtonKind::Ghost)
                .icon("copy")
                .rest_tone(Tone::Neutral)
                .hovered(self.hover == Some(Hit::Copy(i)));
            ds::button(pen, copy, spec);
            self.hits.push((copy, Hit::Copy(i)));
            right = copy.min_x() - px(space::SM);
            let (key, tone) = match local {
                Local::Same => ("remote.props_same", Tone::Success),
                Local::Different => ("remote.props_different", Tone::Danger),
                Local::Missing => ("remote.props_missing", Tone::Neutral),
            };
            let badge = t(key);
            right =
                ds::Badge::new(&badge).tone(tone).paint_right(pen, right, top + s / 2.0).min_x()
                    - px(SUM_RIGHT);
        }
        let shown_name = ds::ellipsize_file(pen.text, (name, &strong), (right - x0).max(0.0));
        let shaped = pen.text.shape_line(&shown_name, &strong);
        ui_kit::draw_text(
            pen.layer,
            (&shaped, (x0, ds::optical_baseline(top, px(SUM_TITLE_H), &strong)), p.text),
        );
        let line = top + px(SUM_TITLE_H);
        let (body, color, font) = match sum {
            Sum::Done { sum, .. } => (sum.hex.clone(), p.text, &mono),
            Sum::Failed(why) => (why.clone(), p.danger, &small),
            Sum::Waiting if running => (t("remote.props_sum_running"), p.text_muted, &small),
            Sum::Waiting => (t("remote.props_sum_waiting"), p.text_muted, &small),
        };
        let mut room = x1 - x0;
        if let Sum::Done { sum, .. } = sum {
            let key =
                if sum.on_server { "remote.props_sum_server" } else { "remote.props_sum_here" };
            let shaped = pen.text.shape_line(&t(key), &small);
            let wx = x1 - shaped.width;
            let base = ds::optical_baseline(line, px(SUM_LINE_H), &small);
            ui_kit::draw_text(pen.layer, (&shaped, (wx, base), p.text_muted));
            room = wx - x0 - px(space::MD);
        }
        let body = ds::ellipsize_middle(pen.text, (&body, font), room.max(0.0));
        let shaped = pen.text.shape_line(&body, font);
        ui_kit::draw_text(
            pen.layer,
            (&shaped, (x0, ds::optical_baseline(line, px(SUM_LINE_H), font)), color),
        );
    }

    /// The tab: the algorithm and Calculate (Stop while it runs), then each file — its name,
    /// where its digest was computed, how it compares with the local copy, its digest (a
    /// button copies it).
    pub(super) fn paint_checksums(
        &mut self,
        pen: &mut ui_components::ds::Pen<'_, '_>,
        (x0, x1): (f32, f32),
        mut y: f32,
    ) {
        let ds = pen.ds;
        let (p, px) = (ds.palette, |v: f32| ds.px(v));
        y += px(space::XS);
        // The algorithm, Calculate.
        let running = self.sums.is_running();
        y = self.paint_algo_row(&mut pen.lend(), (x0, y), running);
        ds::Divider::across((x0, x1), y).paint((&mut *pen.layer, ds));
        y += px(SUMS_TOP);
        // The files.
        let small = ds.ui_font(type_scale::SECONDARY);
        let row_h = px(SUM_ROW_H);
        let bottom = self.footer_top - px(space::MD);
        let fits = ((bottom - y) / row_h).floor().max(1.0) as usize;
        let count = self.sums.rows().len();
        let shown = if count > fits { fits - 1 } else { count };
        for i in 0..shown {
            let (path, sum) = self.sums.rows()[i].clone();
            self.paint_sum_row(
                &mut pen.lend(),
                (i, &path, &sum),
                (x0, x1, y + px(SUMS_TOP), running),
            );
            y += row_h;
        }
        if shown < count {
            let more = i18n::tr!("remote.props_more", count = count - shown);
            let shaped = pen.text.shape_line(&more, &small);
            let base = ds::optical_baseline(y, px(SUM_LINE_H), &small);
            ui_kit::draw_text(pen.layer, (&shaped, (x0, base), p.text_muted));
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/views/properties_view/checksum.rs"]
mod tests;
