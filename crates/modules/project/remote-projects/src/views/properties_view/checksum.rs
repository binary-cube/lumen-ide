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
use ui_components::ds::Pen;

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
    /// The tab: the algorithm and Calculate (Stop while it runs), then each file — its name,
    /// where its digest was computed, how it compares with the local copy, its digest (a
    /// button copies it).
    pub(super) fn paint_checksums(
        &mut self,
        pen: &mut ui_components::ds::Pen<'_, '_>,
        (x0, x1): (f32, f32),
        mut y: f32,
    ) {
        let (layer, text, icons, ds) = (&mut *pen.layer, &mut *pen.text, pen.icons, &pen.ds);
        use i18n::t;
        use kernel::Rect;
        use text_layout::Font;
        use ui_components::ds::{self, ButtonKind, ButtonSpec, Tone, button_size};
        use ui_kit::draw_text;

        use super::{Hit, LABEL_W, Pick, ROW_H};
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let font = ds.ui_font(-0.5);
        y += px(4.0);
        // The algorithm, Calculate.
        let label = text.shape_line(&t("remote.props_algo"), &font);
        draw_text(layer, (&label, (x0, ds::optical_baseline(y, px(ROW_H), &font)), p.text_muted));
        let field = Rect::new((x0 + px(LABEL_W), y), (px(240.0), px(ROW_H)));
        let spec = ds::DropdownSpec {
            value: self.sums.algo().label(),
            open: self.picking == Some(Pick::Algo),
            hovered: self.hover == Some(Hit::Algo),
            enabled: true,
            note: None,
            placeholder: None,
        };
        ds::dropdown(&mut Pen { layer, text, icons, ds }, field, spec);
        self.hits.push((field, Hit::Algo));
        self.anchors.push((Pick::Algo, field));
        let running = self.sums.is_running();
        let go = if running { t("remote.props_measure_stop") } else { t("remote.props_calculate") };
        let w = ds::primary_width(text, ds, &[&go]);
        let button = Rect::new((field.max_x() + px(12.0), y), (w, px(ROW_H)));
        let hovered = self.hover == Some(Hit::Calculate);
        if running {
            ds::secondary_button(
                &mut Pen { layer, text, icons, ds },
                (button, &go),
                (true, hovered),
            );
        } else {
            ds::primary_button(
                &mut Pen { layer, text, icons, ds },
                (button, &go),
                (self.model().reachable(), hovered),
            );
        }
        if self.model().reachable() {
            self.hits.push((button, Hit::Calculate));
        }
        y += px(ROW_H) + px(14.0);
        ds::divider((layer, ds), (x0, x1), y);
        y += px(6.0);
        // The files.
        let strong = ds.ui_font(-0.5).with_weight(Font::SEMIBOLD);
        let small = ds.ui_font(-1.0);
        let mono = ds.code_font(-1.0);
        let row_h = px(58.0);
        let bottom = self.footer_top - px(12.0);
        let fits = ((bottom - y) / row_h).floor().max(1.0) as usize;
        let count = self.sums.rows().len();
        let shown = if count > fits { fits - 1 } else { count };
        for i in 0..shown {
            let (path, sum) = self.sums.rows()[i].clone();
            let top = y + px(6.0);
            let name = path.rsplit('/').next().unwrap_or(&path);
            // On the right: the copy button, how it compares.
            let mut right = x1;
            if let Sum::Done { local, .. } = &sum {
                let s = px(button_size::MEDIUM);
                let copy = Rect::new((right - s, top), (s, s));
                let spec = ButtonSpec::new(ButtonKind::Ghost)
                    .icon("copy")
                    .rest_tone(Tone::Neutral)
                    .hovered(self.hover == Some(Hit::Copy(i)));
                ds::button(&mut Pen { layer, text, icons, ds }, copy, spec);
                self.hits.push((copy, Hit::Copy(i)));
                right = copy.min_x() - px(8.0);
                let (key, tone) = match local {
                    Local::Same => ("remote.props_same", Tone::Success),
                    Local::Different => ("remote.props_different", Tone::Danger),
                    Local::Missing => ("remote.props_missing", Tone::Neutral),
                };
                let badge = t(key);
                let spec = ds::BadgeSpec {
                    label: &badge,
                    x: right,
                    mid: top + s / 2.0,
                    align_right: true,
                    tone,
                };
                right = ds::badge(&mut Pen { layer, text, icons, ds }, spec).min_x() - px(10.0);
            }
            let shown_name = ds::ellipsize_file(text, (name, &strong), (right - x0).max(0.0));
            let shaped = text.shape_line(&shown_name, &strong);
            draw_text(layer, (&shaped, (x0, ds::optical_baseline(top, px(26.0), &strong)), p.text));
            // Under it: the digest and where it was computed, or what's going on.
            let line = top + px(26.0);
            let (body, color, font) = match &sum {
                Sum::Done { sum, .. } => (sum.hex.clone(), p.text, &mono),
                Sum::Failed(why) => (why.clone(), p.danger, &small),
                Sum::Waiting if running => (t("remote.props_sum_running"), p.text_muted, &small),
                Sum::Waiting => (t("remote.props_sum_waiting"), p.text_muted, &small),
            };
            let mut room = x1 - x0;
            if let Sum::Done { sum, .. } = &sum {
                let key =
                    if sum.on_server { "remote.props_sum_server" } else { "remote.props_sum_here" };
                let shaped = text.shape_line(&t(key), &small);
                let wx = x1 - shaped.width;
                draw_text(
                    layer,
                    (&shaped, (wx, ds::optical_baseline(line, px(22.0), &small)), p.text_muted),
                );
                room = wx - x0 - px(12.0);
            }
            let body = ds::ellipsize_middle(text, (&body, font), room.max(0.0));
            let shaped = text.shape_line(&body, font);
            draw_text(layer, (&shaped, (x0, ds::optical_baseline(line, px(22.0), font)), color));
            y += row_h;
        }
        if shown < count {
            let more = i18n::tr!("remote.props_more", count = count - shown);
            let shaped = text.shape_line(&more, &small);
            draw_text(
                layer,
                (&shaped, (x0, ds::optical_baseline(y, px(22.0), &small)), p.text_muted),
            );
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/views/properties_view/checksum.rs"]
mod tests;
