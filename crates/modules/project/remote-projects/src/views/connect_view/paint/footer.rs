//! The connection's footer: saving, its buttons, the folder and the status.

use super::*;
use ui_components::ModalView;
use ui_components::ds::ScenePen;
use ui_components::ds::type_scale;

/// The saving's note above its line and the room it takes; the footer's folder (the room its
/// badge keeps, after the label), the status's room (logical pixels).
const NOTE_UP: f32 = 6.0;
const NOTE_ROOM: f32 = 22.0;
const FOLDER_BADGE_ROOM: f32 = 32.0;
const FOLDER_BADGE_GAP: f32 = 10.0;
const STATUS_ROOM: f32 = 30.0;

impl ConnectView {
    /// Where the project is kept: its name and label, the local folder, where the
    /// connection and its secrets are saved.
    pub(in crate::views::connect_view) fn paint_saving(
        &mut self,
        mut pen: Pen<'_, '_>,
        column: Column,
        y: &mut f32,
    ) {
        let Column { x0, width } = column;
        let px = |v: f32| pen.ds.px(v);
        let gap = px(PAIR_GAP);
        let half = (width - gap) / 2.0;
        self.field(pen.lend(), Field::Name, ((x0, *y), half));
        self.field(pen.lend(), Field::Label, ((x0 + half + gap, *y), half));
        *y += px(FIELD_STEP);
        self.field(pen.lend(), Field::Local, ((x0, *y), width));
        *y += px(FIELD_STEP);
        // Editing: why the local copy stays where it is.
        if self.editing() {
            let small = pen.ds.ui_font(type_scale::SECONDARY);
            let note = ds::ellipsize(pen.text, (&t("remote.local_fixed"), &small), width);
            let shaped = pen.text.shape_line(&note, &small);
            let base = ds::optical_baseline(*y - px(NOTE_UP), px(LABEL_H), &small);
            draw_text(pen.layer, (&shaped, (x0, base), pen.ds.palette.text_muted));
            *y += px(NOTE_ROOM);
        }
        let saved_in =
            [(SavedIn::Project, "remote.saved_project"), (SavedIn::Global, "remote.saved_global")]
                .iter()
                .map(|(k, key)| (t(key), *k == self.form_choices().saved_in, Hit::SavedIn(*k)))
                .collect();
        self.choices(pen.lend(), (x0, y), (&t("remote.saved_in"), saved_in));
        if self.form_choices().auth != AuthKind::Agent {
            let secrets = [
                (SecretsIn::Keychain, "remote.secrets_keychain"),
                (SecretsIn::ProjectEncrypted, "remote.secrets_project"),
            ]
            .iter()
            .map(|(k, key)| (t(key), *k == self.form_choices().secrets_in, Hit::SecretsIn(*k)))
            .collect();
            self.choices(pen, (x0, y), (&t("remote.secrets_in"), secrets));
        }
    }

    /// The footer: what's happening, Back, and the step's main button.
    pub(in crate::views::connect_view) fn paint_footer(
        &mut self,
        pen: &mut ScenePen<'_, '_>,
        column: Column,
        foot: Rect,
    ) {
        let (icons, ds) = (pen.icons, pen.ds);
        let p = ds.palette;
        let layer = ds::modal_footer_bar(pen.scene, ds, foot);
        let mid = foot.min_y() + foot.size.height / 2.0;
        let busy = *self.model().waiting.get() > 0 || self.model().downloading();
        let right = self.paint_footer_buttons(
            &mut Pen { layer, text: pen.text, icons, ds },
            column,
            (mid, busy),
        );
        let bar = FooterBar { x0: column.x0, right, rect: foot, mid };
        // Nothing happening: the folder chosen (on its step) or the keys.
        if self.status().is_none() {
            if self.step() == Step::Folder {
                self.paint_footer_folder(&mut Pen { layer, text: pen.text, icons, ds }, &bar);
            } else {
                let mut hints = self.key_hints();
                hints.retain(|(keys, _)| keys != &vec!["↵"]);
                hints.push((vec!["esc"], t("keys.close")));
                let hints: Vec<ui_kit::KeyHint<'_>> =
                    hints.iter().map(|(k, w)| (k.as_slice(), w.as_str())).collect();
                let row = Rect::new(
                    (bar.x0, foot.min_y()),
                    ((right - bar.x0).max(0.0), foot.size.height),
                );
                ui_kit::paint_key_hints((layer, pen.text), (&hints, row, &p.key_hints(ds.scale)));
            }
        }
        self.paint_footer_status(&mut Pen { layer, text: pen.text, icons, ds }, &bar, busy);
    }

    /// The footer's buttons, right to left: the main one (with the key that presses it),
    /// then Back — or Cancel while working (also while connecting, on the first step).
    /// Returns where the room left of them ends.
    pub(in crate::views::connect_view) fn paint_footer_buttons(
        &mut self,
        pen: &mut Pen<'_, '_>,
        column: Column,
        (mid, busy): (f32, bool),
    ) -> f32 {
        let editing = self.editing();
        let (label, hit) = match self.step() {
            Step::Connection | Step::Contents if editing => (t("remote.save"), Hit::Save),
            Step::Connection if self.model().unknown.get().is_some() => {
                (t("remote.trust"), Hit::Next)
            }
            Step::Connection => (t("remote.continue"), Hit::Next),
            Step::Folder => (t("remote.choose_folder"), Hit::Choose),
            Step::Contents if self.form_choices().mode == Mode::OnDemand => {
                (t("remote.connect_on_demand"), Hit::Connect)
            }
            Step::Contents => (t("remote.connect"), Hit::Connect),
        };
        // Right to left after it: Cancel while working; else Back (past the first step) —
        // editing, on the form: Continue (browse from the saved folder) and Test Connection
        // ("Trust" when the server's fingerprint is shown).
        let seconds: Vec<(Hit, String)> = if busy {
            vec![(Hit::Cancel, t("remote.review_cancel"))]
        } else if self.step() != Step::Connection {
            vec![(Hit::Back, t("remote.back"))]
        } else if editing {
            let test =
                if self.model().unknown.get().is_some() { "remote.trust" } else { "remote.test" };
            vec![(Hit::Next, t("remote.continue")), (Hit::Test, t(test))]
        } else {
            Vec::new()
        };
        let mut hits = vec![hit];
        let mut buttons = vec![ds::FooterButton {
            label: &label,
            main: true,
            enabled: !busy,
            hovered: self.hover == Some(hit),
            ..ds::FooterButton::default()
        }];
        for (second_hit, second_label) in &seconds {
            hits.push(*second_hit);
            buttons.push(ds::FooterButton {
                label: second_label,
                main: false,
                enabled: true,
                hovered: self.hover == Some(*second_hit),
                ..ds::FooterButton::default()
            });
        }
        let (areas, left) = ds::footer_buttons(pen, (column.x0 + column.width, mid), &buttons);
        self.hits.extend(areas.into_iter().zip(hits));
        left
    }

    /// The folder chosen, in a chip (on the folder's step, nothing happening).
    pub(in crate::views::connect_view) fn paint_footer_folder(
        &self,
        pen: &mut Pen<'_, '_>,
        bar: &FooterBar,
    ) {
        let ds = pen.ds;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let FooterBar { x0, right, rect: foot, mid } = *bar;
        let small = ds.ui_font(type_scale::SECONDARY);
        let mono = ds.code_font(-1.0);
        let label = pen.text.shape_line(&t("remote.selected"), &small);
        draw_text(
            pen.layer,
            (
                &label,
                (x0, ds::optical_baseline(foot.min_y(), foot.size.height, &small)),
                p.text_muted,
            ),
        );
        let path = self.value(Field::Path);
        let room = (right - x0 - label.width - px(FOLDER_BADGE_ROOM)).max(0.0);
        let path = ds::ellipsize(pen.text, (&path, &mono), room);
        ds::Badge::new(&path)
            .color(p.text)
            .fill(p.popup_background)
            .border(p.card_border)
            .font(&mono)
            .size(ds::BadgeSize::Custom(SELECTED_CHIP_H))
            .pad(SELECTED_CHIP_PAD)
            .radius(radius::SM)
            .paint(pen, x0 + label.width + px(FOLDER_BADGE_GAP), mid);
    }

    /// What's happening (a loader while working, the download's progress).
    pub(in crate::views::connect_view) fn paint_footer_status(
        &self,
        pen: &mut Pen<'_, '_>,
        bar: &FooterBar,
        busy: bool,
    ) {
        let ds = pen.ds;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let FooterBar { x0, right, rect: foot, mid } = *bar;
        let room = (right - x0).max(0.0);
        let Some((message, tone)) = self.status() else {
            return;
        };
        if busy {
            let (done, total) = (
                self.model().progress.0.load(Ordering::Relaxed),
                self.model().progress.1.load(Ordering::Relaxed),
            );
            let shown = if self.model().downloading() && total > 0 {
                format!("{message} {done} / {total}")
            } else {
                message
            };
            let shown = ds::ellipsize(
                pen.text,
                (&shown, &ds.ui_font(type_scale::FIELD)),
                room - px(STATUS_ROOM),
            );
            ds::loader(pen, (x0, mid), &ds::Loader::with_text(&shown));
        } else {
            let small = ds.ui_font(type_scale::SECONDARY);
            let color = tone.color(p);
            let shown = ds::ellipsize(pen.text, (&message, &small), room);
            let shaped = pen.text.shape_line(&shown, &small);
            draw_text(
                pen.layer,
                (
                    &shaped,
                    (x0, ds::optical_baseline(foot.min_y(), foot.size.height, &small)),
                    color,
                ),
            );
        }
    }
}
