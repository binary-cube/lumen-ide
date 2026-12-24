//! Painting the wizard: the connection's form, the folder chosen on the server, its contents as a
//! tree, the footer.

mod folders;
mod footer;
use super::*;
use ui_components::ds::ScenePen;
use ui_components::ds::space;
use ui_components::ds::type_scale;
use ui_components::ds::{ButtonKind, ButtonSpec, button_size};

/// A row of the lists (the folders completing a path, a folder's entries): the chosen one in
/// the accent, the one under the mouse faint.
fn lit_row(chosen: bool, hovered: bool) -> ds::RowHighlight {
    ds::RowHighlight::new(chosen, hovered)
        .selected_alpha(ROW_CHOSEN)
        .hover(ds::HoverFill::Faint(ROW_HOVER))
}

/// The lists' rows: the chosen one's accent alpha and the hovered one's text alpha.
const ROW_CHOSEN: f32 = 0.14;
const ROW_HOVER: f32 = 0.05;
/// A path's chip: its fill's alpha of the accent; the folder's chip on the form, the chosen
/// path's in the footer (height and room on each side, logical pixels).
const CHIP_FILL: f32 = 0.08;
const FOLDER_CHIP_H: f32 = 28.0;
const FOLDER_CHIP_PAD: f32 = 10.0;
const SELECTED_CHIP_H: f32 = 26.0;
const SELECTED_CHIP_PAD: f32 = 9.0;
/// The suggestions under a field (logical pixels): a row, its icon, its text's start, its
/// inset, the dimmed part shown only with this much room.
const SUGGESTION_ROW: f32 = 30.0;
const SUGGESTION_ICON: f32 = 15.0;
const SUGGESTION_TEXT_X: f32 = 32.0;
const SUGGESTION_PAD: f32 = 10.0;
const DIM_LEAST: f32 = 40.0;
/// A field (logical pixels): its button's inset, its icon and the room kept for it; a
/// read-only one's ground (of the text's color).
const FIELD_BUTTON_INSET: f32 = 6.0;
const FIELD_ICON: f32 = 16.0;
const FIELD_ICON_ROOM: f32 = 24.0;
const READ_ONLY_FILL: f32 = 0.03;
/// The choices' label's room and their step; the port's width (logical pixels).
const CHOICES_LABEL_ROOM: f32 = 24.0;
const CHOICES_STEP: f32 = 46.0;
const PORT_W: f32 = 110.0;
/// The host key's card (logical pixels: its height and step; its ground and border of the
/// accent).
const KEY_CARD_H: f32 = 40.0;
const KEY_CARD_STEP: f32 = 52.0;
const KEY_CARD_FILL: f32 = 0.08;
const KEY_CARD_EDGE: f32 = 0.4;
/// A mode's card, the room after them; the transfers' step; an option's row, its label after
/// the checkbox, its step (logical pixels).
const MODE_CARD_H: f32 = 92.0;
const MODES_FOOT: f32 = 20.0;
const TRANSFERS_STEP: f32 = 48.0;
const OPTION_H: f32 = 28.0;
const OPTION_GAP: f32 = 10.0;
const OPTION_STEP: f32 = 36.0;

/// A quiet icon button beside a field or a row (the shared ghost one): muted at rest, lit
/// under the mouse.
fn quiet_icon(icon: &str) -> ButtonSpec<'_> {
    ButtonSpec::new(ButtonKind::Ghost).icon(icon).rest_tone(ds::Tone::Neutral)
}

impl ConnectView {
    pub(super) fn style(&self, ds: &Ctx<'_>) -> TextInputStyle {
        TextInputStyle {
            padding: ds.px(space::MD),
            ..ds::field_style(ds, ds.ui_font(type_scale::BODY), false)
        }
    }

    /// The folders completing the focused path (the local copy's, the server's), in a list
    /// under its field.
    pub(super) fn paint_suggestions(&mut self, pen: &mut ScenePen<'_, '_>) {
        let (icons, ds) = (pen.icons, pen.ds);
        if self.suggestions.is_empty() {
            return;
        }
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let field = self.completed_field;
        let row_h = px(SUGGESTION_ROW);
        let list = Rect::new(
            (field.min_x(), field.max_y() + px(space::XS)),
            (field.size.width, self.suggestions.len() as f32 * row_h + px(space::SM)),
        );
        let layer = pen.scene.push_layer(None);
        ds::surface((layer, ds), list, (ds::Elevation::High, radius::MD));
        let font = ds.ui_font(type_scale::FIELD);
        let mono = ds.ui_font(type_scale::SECONDARY);
        for (i, path) in self.suggestions.iter().enumerate() {
            let r = Rect::new(
                (list.min_x() + px(space::XS), list.min_y() + px(space::XS) + i as f32 * row_h),
                (list.size.width - px(space::SM), row_h),
            );
            lit_row(self.suggested == Some(i), self.hover == Some(Hit::Suggestion(i)))
                .radius(radius::SM)
                .paint(layer, ds, r);
            if let Some(id) = icons.id("folder") {
                let s = px(SUGGESTION_ICON);
                ui_kit::draw_icon(
                    (layer, icons),
                    (
                        id,
                        Rect::new(
                            (r.min_x() + px(space::SM), r.min_y() + (row_h - s) / 2.0),
                            (s, s),
                        ),
                        p.folder_icon,
                    ),
                );
            }
            let (parent, name) =
                path.rsplit_once(['/', std::path::MAIN_SEPARATOR]).unwrap_or(("", path));
            let shaped = pen.text.shape_line(name, &font);
            let x = r.min_x() + px(SUGGESTION_TEXT_X);
            draw_text(layer, (&shaped, (x, ds::optical_baseline(r.min_y(), row_h, &font)), p.text));
            let room = r.max_x() - px(SUGGESTION_PAD) - (x + shaped.width + px(SUGGESTION_PAD));
            if room > px(DIM_LEAST) {
                let shown = ds::ellipsize_start(pen.text, (parent, &mono), room);
                let dim = pen.text.shape_line(&shown, &mono);
                draw_text(
                    layer,
                    (
                        &dim,
                        (
                            r.max_x() - px(SUGGESTION_PAD) - dim.width,
                            ds::optical_baseline(r.min_y(), row_h, &mono),
                        ),
                        p.text_muted,
                    ),
                );
            }
            self.hits.push((r, Hit::Suggestion(i)));
        }
    }

    /// A field's label key (the secret's: a passphrase with a key, a password otherwise).
    fn field_label(&self, f: Field) -> &'static str {
        match f {
            Field::Host => "remote.host",
            Field::Port => "remote.port",
            Field::User => "remote.user",
            Field::Secret if self.form_choices().auth == AuthKind::Key => "remote.passphrase",
            Field::Secret => "remote.password",
            Field::Key => "remote.key",
            Field::Name => "remote.name",
            Field::Label => "remote.connection_name",
            Field::Local => "remote.local",
            Field::Path => "remote.step_folder",
        }
    }

    /// The buttons inside field `f` at `r` (`field_h` tall): the secret's eye (shows / hides
    /// it), the local folder's picker.
    fn paint_field_buttons(&mut self, pen: &mut Pen<'_, '_>, f: Field, (r, field_h): (Rect, f32)) {
        let px = |v: f32| pen.ds.px(v);
        // The eye: shows / hides the secret.
        if f == Field::Secret {
            let size = px(button_size::SMALL);
            let eye = Rect::new(
                (r.max_x() - size - px(space::SM), r.min_y() + (field_h - size) / 2.0),
                (size, size),
            );
            let icon = if self.input(f).is_masked() { "eye" } else { "eye-off" };
            let spec = quiet_icon(icon).hovered(self.hover == Some(Hit::Eye));
            ds::button(pen, eye, spec);
            self.hits.push((eye, Hit::Eye));
        }
        // The local folder: chosen in the system's picker too.
        if f == Field::Local {
            self.completed_field = r;
            let size = px(button_size::MEDIUM);
            let browse = Rect::new(
                (r.max_x() - size - px(FIELD_BUTTON_INSET), r.min_y() + (field_h - size) / 2.0),
                (size, size),
            );
            let spec = quiet_icon("folder-open").hovered(self.hover == Some(Hit::Browse));
            ds::button(pen, browse, spec);
            self.hits.push((browse, Hit::Browse));
        }
    }

    /// A label and its field at (`x`, `y`), `w` wide.
    pub(super) fn field(&mut self, pen: Pen<'_, '_>, f: Field, ((x, y), w): ((f32, f32), f32)) {
        let Pen { layer, text, icons, ds } = pen;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let key = self.field_label(f);
        let label_font = ds.ui_font(type_scale::SECONDARY);
        let label = text.shape_line(&t(key), &label_font);
        draw_text(
            layer,
            (&label, (x, ds::optical_baseline(y, px(LABEL_H), &label_font)), p.text_muted),
        );
        let field_h = px(FIELD_H);
        let r = Rect::new((x, y + px(FIELD_TOP)), (w, field_h));
        // Editing: the kept password is never shown; empty, it stays.
        let kept = t("remote.secret_kept");
        let placeholder = match f {
            Field::Host => "example.com",
            Field::Key => "~/.ssh/id_ed25519",
            Field::Secret if self.editing() => kept.as_str(),
            _ => "",
        };
        // Editing, the project's folder stays: shown, not typed in.
        let fixed = self.editing() && matches!(f, Field::Name | Field::Local);
        // What the field holds, as an icon before the text (in the accent while typed in).
        let icon = field_icon(f);
        let focused = self.focused() == f && !self.on_list && !fixed;
        let mut style = self.style(ds);
        if icon.is_some() {
            style.lead = px(FIELD_ICON_ROOM);
        }
        if self.invalid() == Some(f) {
            (style.border, style.border_focused) = (p.danger, p.danger);
        }
        if fixed {
            (style.background, style.text) = (p.text.with_alpha(READ_ONLY_FILL), p.text_muted);
        }
        self.input(f).paint((layer, text), (r, focused), (placeholder, &style));
        if let Some(id) = icon.and_then(|name| icons.id(name)) {
            let s = px(FIELD_ICON);
            let at = Rect::new(
                ((r.min_x() + px(space::MD)).round(), (r.min_y() + (field_h - s) / 2.0).round()),
                (s, s),
            );
            ui_kit::draw_icon(
                (layer, icons),
                (id, at, if focused { p.accent } else { p.text_muted }),
            );
        }
        if fixed {
            return;
        }
        self.hits.push((r, Hit::Field(f)));
        self.paint_field_buttons(&mut Pen { layer, text, icons, ds }, f, (r, field_h));
    }

    /// A row of choices (pills) under a label.
    pub(super) fn choices(
        &mut self,
        pen: Pen<'_, '_>,
        (x0, y): (f32, &mut f32),
        (label, options): (&str, Vec<(String, bool, Hit)>),
    ) {
        let Pen { layer, text, icons, ds } = pen;
        let px = |v: f32| ds.px(v);
        let label_font = ds.ui_font(type_scale::SECONDARY);
        let shaped = text.shape_line(label, &label_font);
        draw_text(
            layer,
            (
                &shaped,
                (x0, ds::optical_baseline(*y, px(LABEL_H), &label_font)),
                ds.palette.text_muted,
            ),
        );
        *y += px(CHOICES_LABEL_ROOM);
        // One of a few, side by side (a segmented control).
        let names: Vec<&str> = options.iter().map(|(name, _, _)| name.as_str()).collect();
        let selected = options.iter().position(|(_, on, _)| *on).unwrap_or(0);
        let hovered = options.iter().position(|(_, _, hit)| self.hover == Some(*hit));
        let right = x0 + ds::segmented_width(text, ds, &names);
        let rects = ds::segmented(
            &mut Pen { layer, text, icons, ds },
            ds::SegmentedSpec { right, mid: *y + px(space::LG), labels: &names, selected, hovered },
        );
        for (r, (_, _, hit)) in rects.into_iter().zip(options) {
            self.hits.push((r, hit));
        }
        *y += px(CHOICES_STEP);
    }

    pub(super) fn paint_connection(&mut self, pen: Pen<'_, '_>, column: Column, y: &mut f32) {
        let Pen { layer, text, icons, ds } = pen;
        let Column { x0, width } = column;
        let px = |v: f32| ds.px(v);
        if self.editing() {
            let fonts = Fonts::of(ds);
            self.paint_root_chip(Pen { layer, text, icons, ds }, (column, &fonts), y);
        }
        let protocols = PROTOCOLS
            .iter()
            .enumerate()
            .map(|(i, pr)| {
                (
                    t(&format!("remote.protocol_{}", pr.id().replace('-', "_"))),
                    *pr == self.form_choices().protocol,
                    Hit::Protocol(i),
                )
            })
            .collect();
        self.choices(Pen { layer, text, icons, ds }, (x0, y), (&t("remote.protocol"), protocols));
        let gap = px(PAIR_GAP);
        let port_w = px(PORT_W);
        self.field(Pen { layer, text, icons, ds }, Field::Host, ((x0, *y), width - port_w - gap));
        self.field(
            Pen { layer, text, icons, ds },
            Field::Port,
            ((x0 + width - port_w, *y), port_w),
        );
        *y += px(FIELD_STEP);
        if self.form_choices().protocol == Protocol::Sftp {
            let auths = [
                (AuthKind::Password, "remote.auth_password"),
                (AuthKind::Key, "remote.auth_key"),
                (AuthKind::Agent, "remote.auth_agent"),
            ]
            .iter()
            .map(|(k, key)| (t(key), *k == self.form_choices().auth, Hit::Auth(*k)))
            .collect();
            self.choices(Pen { layer, text, icons, ds }, (x0, y), (&t("remote.auth"), auths));
        }
        let half = (width - gap) / 2.0;
        self.field(Pen { layer, text, icons, ds }, Field::User, ((x0, *y), half));
        if self.form_choices().auth != AuthKind::Agent {
            self.field(
                Pen { layer, text, icons, ds },
                Field::Secret,
                ((x0 + half + gap, *y), half),
            );
        }
        *y += px(FIELD_STEP);
        if self.form_choices().auth == AuthKind::Key
            && self.form_choices().protocol == Protocol::Sftp
        {
            self.field(Pen { layer, text, icons, ds }, Field::Key, ((x0, *y), width));
            *y += px(FIELD_STEP);
        }
        // An unknown server: its fingerprint and "Trust".
        if let Some(fingerprint) = self.model().unknown.get().clone() {
            let p = ds.palette;
            let mono = ds.code_font(-1.0);
            let shown = ds::ellipsize(text, (&fingerprint, &mono), width - px(space::XL));
            let shaped = text.shape_line(&shown, &mono);
            let card = Rect::new((x0, *y), (width, px(KEY_CARD_H)));
            layer.quad(
                Quad::filled(card, p.accent.with_alpha(KEY_CARD_FILL))
                    .rounded(px(radius::MD))
                    .bordered(ds.line(), p.accent.with_alpha(KEY_CARD_EDGE)),
            );
            draw_text(
                layer,
                (
                    &shaped,
                    (x0 + px(space::MD), ds::optical_baseline(*y, px(KEY_CARD_H), &mono)),
                    p.text,
                ),
            );
            *y += px(KEY_CARD_STEP);
        }
    }

    /// How the folder is worked on: two cards, one chosen.
    pub(super) fn paint_modes(
        &mut self,
        pen: Pen<'_, '_>,
        (column, fonts): (Column, &Fonts),
        y: &mut f32,
    ) {
        let Pen { layer, text, icons, ds } = pen;
        let Column { x0, width } = column;
        let px = |v: f32| ds.px(v);
        let label = text.shape_line(&t("remote.mode"), &fonts.small);
        draw_text(
            layer,
            (
                &label,
                (x0, ds::optical_baseline(*y, px(LABEL_H), &fonts.small)),
                ds.palette.text_muted,
            ),
        );
        *y += px(LABEL_ROOM);
        let gap = px(PAIR_GAP);
        let card_w = ((width - gap) / 2.0).floor();
        let card_h = px(MODE_CARD_H);
        for (i, (mode, title, detail)) in [
            (Mode::Mirror, "remote.mode_mirror", "remote.mode_mirror_detail"),
            (Mode::OnDemand, "remote.mode_on_demand", "remote.mode_on_demand_detail"),
        ]
        .into_iter()
        .enumerate()
        {
            let card = Rect::new((x0 + i as f32 * (card_w + gap), *y), (card_w, card_h));
            let hit = Hit::Mode(mode);
            ds::radio_card(
                &mut Pen { layer, text, icons, ds },
                ds::RadioCardSpec {
                    rect: card,
                    title: &t(title),
                    detail: &t(detail),
                    selected: self.form_choices().mode == mode,
                    hovered: self.hover == Some(hit),
                },
            );
            self.hits.push((card, hit));
        }
        *y += card_h + px(MODES_FOOT);
    }

    /// Transfers at once: as in the settings (their value shown), or this connection's.
    pub(super) fn paint_transfers(
        &mut self,
        pen: Pen<'_, '_>,
        (column, fonts): (Column, &Fonts),
        y: &mut f32,
    ) {
        let Pen { layer, text, icons, ds } = pen;
        let x0 = column.x0;
        let px = |v: f32| ds.px(v);
        let small = &fonts.small;
        let global = crate::settings::defaults().limits;
        for (key, current, global_n, choices, hit_of) in [
            (
                "remote.parallel_uploads",
                self.form_choices().uploads,
                global.uploads,
                [1, 2, 4],
                Hit::Uploads as fn(Option<usize>) -> Hit,
            ),
            (
                "remote.parallel_downloads",
                self.form_choices().downloads,
                global.downloads,
                [2, 4, 8],
                Hit::Downloads,
            ),
        ] {
            let label = text.shape_line(&t(key), small);
            draw_text(
                layer,
                (&label, (x0, ds::optical_baseline(*y, px(LABEL_H), small)), ds.palette.text_muted),
            );
            *y += px(LABEL_ROOM);
            let mut x = x0;
            let options = std::iter::once(None).chain(choices.into_iter().map(Some));
            for option in options {
                let name = match option {
                    None => tr!("remote.parallel_global", count = global_n),
                    Some(n) => n.to_string(),
                };
                let hit = hit_of(option);
                let r = ds::choice(
                    &mut Pen { layer, text, icons, ds },
                    ds::ChoiceSpec {
                        x,
                        mid: *y + px(space::LG),
                        label: &name,
                        selected: current == option,
                        hovered: self.hover == Some(hit),
                    },
                );
                self.hits.push((r, hit));
                x = r.max_x() + px(space::SM);
            }
            *y += px(TRANSFERS_STEP);
        }
    }

    /// An option of the connection, on or off: a checkbox and its label (`key`), `hit` when
    /// clicked.
    pub(super) fn paint_option(
        &mut self,
        pen: Pen<'_, '_>,
        (column, fonts): (Column, &Fonts),
        (y, (on, key, hit)): (&mut f32, (bool, &str, Hit)),
    ) {
        let Pen { layer, text, icons, ds } = pen;
        let Column { x0, width } = column;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let font = &fonts.ui;
        let row = Rect::new((x0, *y), (width, px(OPTION_H)));
        let state = if on { Check::On } else { Check::Off };
        let mid = row.min_y() + row.size.height / 2.0;
        let check = ds::checkbox(&mut Pen { layer, text, icons, ds }, (x0, mid), (state, true));
        let label = text.shape_line(&t(key), font);
        let lit = self.hover == Some(hit);
        draw_text(
            layer,
            (
                &label,
                (
                    check.max_x() + px(OPTION_GAP),
                    ds::optical_baseline(row.min_y(), row.size.height, font),
                ),
                if lit { p.text } else { p.text_muted },
            ),
        );
        let hit_w = check.max_x() + px(OPTION_GAP) + label.width - x0;
        self.hits.push((Rect::new((x0, row.min_y()), (hit_w, row.size.height)), hit));
        *y += px(OPTION_STEP);
    }
}

impl Fonts {
    pub(super) fn of(ds: &Ctx<'_>) -> Self {
        Self {
            ui: ds.ui_font(type_scale::FIELD),
            small: ds.ui_font(type_scale::SECONDARY),
            mono: ds.code_font(-1.0),
        }
    }
}

/// What field `f` holds, as an icon before its text (the server's folder: none).
fn field_icon(f: Field) -> Option<&'static str> {
    match f {
        Field::Host => Some("globe"),
        Field::Port => Some("hash"),
        Field::User => Some("user"),
        Field::Secret => Some("lock"),
        Field::Key => Some("key"),
        Field::Name | Field::Label => Some("tag"),
        Field::Local => Some("folder"),
        Field::Path => None,
    }
}
