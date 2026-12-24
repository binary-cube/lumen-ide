//! The dialog painted: its tabs, the icon and the name, the rows (location, size, date,
//! owner, group), the permissions' grid and octal, the recursive choice, the failures.

use super::*;
use ui_components::ds::Pen;
use ui_components::ds::space;
use ui_components::ds::type_scale;

/// The dialog's size (logical pixels).
pub(super) const WIDTH: f32 = 560.0;
pub(super) const HEIGHT: f32 = 600.0;
/// A label's column.
pub(super) const LABEL_W: f32 = 112.0;
pub(super) const ROW_H: f32 = 30.0;
/// The properties (logical pixels): their inset; the head's icon and the room after it; a
/// fact's button height, between facts and after them, after the "recursive" box, the octal
/// field; a permission bit's column, its line and step, its hit (its lead, its width); the
/// failures (above them, a failure's line, its text's line, its detail below it).
const PAD: f32 = 20.0;
const HEAD_ICON: f32 = 28.0;
const HEAD_GAP: f32 = 14.0;
const FACT_BUTTON_H: f32 = 26.0;
const FACT_GAP: f32 = 6.0;
const FACTS_FOOT: f32 = 10.0;
const RECURSIVE_GAP: f32 = 10.0;
const OCTAL_W: f32 = 90.0;
const BIT_COL: f32 = 72.0;
const BIT_LINE_H: f32 = 22.0;
const BIT_ROOM: f32 = 24.0;
const BIT_HIT_LEAD: f32 = 6.0;
const BIT_HIT_W: f32 = 36.0;
const FAILURES_TOP: f32 = 10.0;
const FAILURE_LINE: f32 = 40.0;
const FAILURE_TEXT_H: f32 = 20.0;
const FAILURE_DETAIL_DOWN: f32 = 18.0;

impl PropertiesView {
    pub(super) fn paint_body(&mut self, pen: &mut Pen<'_, '_>, b: Rect, focused: bool) {
        let px = |v: f32| pen.ds.px(v);
        let pad = px(PAD);
        let (x0, x1) = (b.min_x() + pad, b.max_x() - pad);
        self.footer_top = b.max_y();
        if self.paint_waiting(&mut pen.lend(), b) {
            return;
        }
        let y = self.paint_header(&mut pen.lend(), (b, x0, x1));
        if self.tab == Tab::Checksum {
            self.paint_checksums(&mut pen.lend(), (x0, x1), y);
            return;
        }
        let y = self.paint_facts(&mut pen.lend(), (x0, x1, y));
        self.paint_permissions(&mut pen.lend(), (x0, x1, y), focused);
    }

    /// What shows instead of the properties: why they couldn't be read or changed, or the
    /// loader while they're read. Whether it showed.
    fn paint_waiting(&mut self, pen: &mut Pen<'_, '_>, body: Rect) -> bool {
        let ds = pen.ds;
        if let Phase::Failed(failed) = &self.phase() {
            paint_failures(pen, body, failed);
            return true;
        }
        if let Some(why) = &self.model().failed.get() {
            ds::empty_state(pen, body, (&t("remote.props_failed"), Some(why)));
            return true;
        }
        if self.model().loaded.get().is_none() {
            let reading = t("remote.props_reading");
            let loader = ds::Loader::with_text(&reading);
            let w = loader.width(pen.text, ds);
            let mid = body.min_y() + body.size.height / 2.0;
            ds::loader(pen, (body.min_x() + (body.size.width - w) / 2.0, mid), &loader);
            return true;
        }
        false
    }

    /// The header: the icon, the name, the tabs on the right (the Checksum one only for
    /// files). Where the rows start.
    fn paint_header(&mut self, pen: &mut Pen<'_, '_>, (b, x0, x1): (Rect, f32, f32)) -> f32 {
        let (icons, ds) = (pen.icons, pen.ds);
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let strong = ds.ui_font(type_scale::HEADING_XS).with_weight(Font::SEMIBOLD);
        let mut y = b.min_y() + px(space::MD);
        let s = px(HEAD_ICON);
        if let Some(id) = icons.id(self.icon()) {
            ui_kit::draw_icon((pen.layer, icons), (id, Rect::new((x0, y), (s, s)), p.accent));
        }
        // On the right: the tabs (the Checksum one only for files).
        let mut name_room = x1 - x0 - s - px(space::MD);
        if !self.sums.rows().is_empty() {
            let labels = [t("remote.props_tab_general"), t("remote.props_tab_checksum")];
            let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
            let hovered = match self.hover {
                Some(Hit::Tab(Tab::General)) => Some(0),
                Some(Hit::Tab(Tab::Checksum)) => Some(1),
                _ => None,
            };
            let selected = usize::from(self.tab == Tab::Checksum);
            let mid = y + s / 2.0;
            let spec = ds::SegmentedSpec { right: x1, mid, labels: &labels, selected, hovered };
            let tabs = ds::segmented(pen, spec);
            for (r, tab) in tabs.iter().zip([Tab::General, Tab::Checksum]) {
                self.hits.push((*r, Hit::Tab(tab)));
            }
            name_room = tabs
                .first()
                .map_or(name_room, |r| r.min_x() - px(space::LG) - x0 - s - px(space::MD));
        }
        let name = ds::ellipsize_file(pen.text, (&self.subject(), &strong), name_room.max(0.0));
        let shaped = pen.text.shape_line(&name, &strong);
        draw_text(
            pen.layer,
            (&shaped, (x0 + s + px(space::MD), ds::optical_baseline(y, s, &strong)), p.text),
        );
        y += s + px(HEAD_GAP);
        ds::Divider::across((x0, x1), y).paint((pen.layer, ds));
        y += px(space::SM);
        y
    }

    /// Where, how big, when; the owner and the group. Where the permissions start.
    fn paint_facts(&mut self, pen: &mut Pen<'_, '_>, (x0, x1, mut y): (f32, f32, f32)) -> f32 {
        let ds = pen.ds;
        let px = |v: f32| ds.px(v);
        let font = ds.ui_font(type_scale::FIELD);
        let vx = x0 + px(LABEL_W);
        let rows = Lines { ds, font: &font, x0, vx };
        rows.label((pen.layer, pen.text), (y, &t("remote.props_location")));
        rows.value((pen.layer, pen.text), (y, &self.location(), x1));
        y += px(ROW_H);
        rows.label((pen.layer, pen.text), (y, &t("remote.props_size")));
        let has_folders = self.props().iter().any(|p| p.is_dir);
        let mut right = x1;
        if has_folders {
            let label = if *self.model().measuring.get() {
                t("remote.props_measure_stop")
            } else {
                t("remote.props_measure")
            };
            let w = ds::primary_width(pen.text, ds, &[&label]);
            let h = px(FACT_BUTTON_H);
            let r = Rect::new((x1 - w, y + (px(ROW_H) - h) / 2.0), (w, h));
            ds::secondary_button(
                &mut pen.lend(),
                (r, &label),
                (true, self.hover == Some(Hit::Measure)),
            );
            self.hits.push((r, Hit::Measure));
            right = r.min_x() - px(space::SM);
            if *self.model().measuring.get() {
                let loader = ds::Loader { size: 12.0, ..ds::Loader::default() };
                ds::loader(&mut pen.lend(), (right - px(space::MD), y + px(ROW_H) / 2.0), &loader);
                right -= px(PAD);
            }
        }
        rows.value((pen.layer, pen.text), (y, &self.size_text(), right));
        y += px(ROW_H);
        rows.label((pen.layer, pen.text), (y, &t("remote.props_modified")));
        rows.value((pen.layer, pen.text), (y, &self.modified_text(), x1));
        y += px(ROW_H) + px(FACT_GAP);
        ds::Divider::across((x0, x1), y).paint((pen.layer, ds));
        y += px(FACTS_FOOT);
        // The owner and the group.
        for choice in [Choice::Owner, Choice::Group] {
            let key = match choice {
                Choice::Owner => "remote.props_owner",
                Choice::Group => "remote.props_group",
            };
            rows.label((pen.layer, pen.text), (y, &t(key)));
            // As wide as the row: its list opens as wide.
            let r = Rect::new((vx, y), (x1 - vx, px(ROW_H)));
            let enabled = self.may_change(choice);
            let not_allowed = t("remote.props_not_allowed");
            let spec = ds::DropdownSpec {
                value: &self.label_of(choice),
                open: self.picking == Some(Pick::Account(choice)),
                hovered: self.hover == Some(Hit::Choice(choice)),
                enabled,
                // Why it can't be chosen.
                note: (!self.allowed(choice)).then_some(not_allowed.as_str()),
                placeholder: None,
            };
            ds::dropdown(&mut pen.lend(), r, spec);
            if enabled {
                self.hits.push((r, Hit::Choice(choice)));
            }
            self.anchors.push((Pick::Account(choice), r));
            y += px(ROW_H) + px(space::SM);
        }
        y += px(space::XS);
        ds::Divider::across((x0, x1), y).paint((pen.layer, ds));
        y += px(space::MD);
        y
    }

    /// The permissions: the grid, the special bits, the octal; then the recursive choice.
    fn paint_permissions(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (x0, x1, mut y): (f32, f32, f32),
        focused: bool,
    ) {
        let ds = pen.ds;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let font = ds.ui_font(type_scale::FIELD);
        let muted = p.text_muted;
        let vx = x0 + px(LABEL_W);
        let rows = Lines { ds, font: &font, x0, vx };
        let Some(edit) = *self.model().edit.get() else {
            let note = t("remote.props_no_mode");
            let note = ds::ellipsize(pen.text, (&note, &font), x1 - x0);
            let shaped = pen.text.shape_line(&note, &font);
            draw_text(pen.layer, (&shaped, (x0, ds::optical_baseline(y, px(ROW_H), &font)), muted));
            self.paint_recursive(&mut pen.lend(), x0, y + px(ROW_H) + px(RECURSIVE_GAP));
            return;
        };
        let enabled = self.model().loaded.get().as_ref().is_some_and(|l| l.caps.chmod);
        y = self.paint_bits(pen, &rows, (y, &edit, enabled));
        y += px(space::SM);
        rows.label((pen.layer, pen.text), (y, &t("remote.props_octal")));
        let field = Rect::new((vx, y), (px(OCTAL_W), px(ROW_H)));
        let style = ds::field_style(ds, ds.code_font(-0.5), self.octal_invalid());
        let placeholder =
            if edit.octal().is_none() { t("remote.props_mixed") } else { String::new() };
        self.octal.paint(
            (pen.layer, pen.text),
            (field, self.typing() && focused),
            (&placeholder, &style),
        );
        if enabled {
            self.hits.push((field, Hit::Octal));
            self.octal_area = Some(field);
        }
        // Beside it: as `ls -l` writes it, or why the octal isn't taken.
        let (note, color) = if self.octal_invalid() {
            (t("remote.props_octal_bad"), p.danger)
        } else {
            (edit.whole().map(|m| m.symbolic()).unwrap_or_default(), muted)
        };
        let small = ds.code_font(-0.5);
        let nx = field.max_x() + px(space::MD);
        let note = ds::ellipsize(pen.text, (&note, &small), x1 - nx);
        let shaped = pen.text.shape_line(&note, &small);
        draw_text(pen.layer, (&shaped, (nx, ds::optical_baseline(y, px(ROW_H), &small)), color));
        self.paint_recursive(&mut pen.lend(), x0, y + px(ROW_H) + px(space::MD));
    }

    /// The permissions' grid: read, write, execute for each class, its special bit on its
    /// right (as WinSCP lays them). Where the octal's row starts.
    fn paint_bits(
        &mut self,
        pen: &mut Pen<'_, '_>,
        rows: &Lines<'_>,
        (mut y, edit, enabled): (f32, &remote::properties::ModeEdit, bool),
    ) -> f32 {
        let ds = pen.ds;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let (font, vx, muted) = (rows.font, rows.vx, p.text_muted);
        let col = px(BIT_COL);
        let heads = ["remote.props_read", "remote.props_write", "remote.props_execute"];
        for (i, key) in heads.iter().enumerate() {
            let shaped = pen.text.shape_line(&t(key), font);
            let cx = vx + col * i as f32;
            draw_text(
                pen.layer,
                (&shaped, (cx, ds::optical_baseline(y, px(BIT_LINE_H), font)), muted),
            );
        }
        y += px(BIT_ROOM);
        let classes = [
            (Class::Owner, "remote.props_class_owner"),
            (Class::Group, "remote.props_class_group"),
            (Class::Others, "remote.props_class_others"),
        ];
        let check = |state: Tri| match state {
            Tri::On => Check::On,
            Tri::Off => Check::Off,
            Tri::Mixed => Check::Mixed,
        };
        let specials = [
            (Special::SetUid, "remote.props_setuid"),
            (Special::SetGid, "remote.props_setgid"),
            (Special::Sticky, "remote.props_sticky"),
        ];
        let sx = vx + col * 3.0 + px(space::LG);
        for ((class, key), (special, special_key)) in classes.into_iter().zip(specials) {
            rows.label((pen.layer, pen.text), (y, &t(key)));
            let mid = y + px(ROW_H) / 2.0;
            for (i, access) in Access::ALL.into_iter().enumerate() {
                let bit = Bit::Access(class, access);
                let x = vx + col * i as f32;
                let r = ds::checkbox(&mut pen.lend(), (x, mid), (check(edit.state(bit)), enabled));
                let area = Rect::new((r.min_x() - px(BIT_HIT_LEAD), y), (px(BIT_HIT_W), px(ROW_H)));
                if enabled {
                    self.hits.push((area, Hit::Bit(bit)));
                }
            }
            let bit = Bit::Special(special);
            let r = ds::checkbox(&mut pen.lend(), (sx, mid), (check(edit.state(bit)), enabled));
            let shaped = pen.text.shape_line(&t(special_key), font);
            let lx = r.max_x() + px(space::SM);
            draw_text(pen.layer, (&shaped, (lx, ds::optical_baseline(y, px(ROW_H), font)), p.text));
            if enabled {
                self.hits
                    .push((Rect::new((sx, y), (lx + shaped.width - sx, px(ROW_H))), Hit::Bit(bit)));
            }
            y += px(ROW_H);
        }
        y
    }

    /// With a folder chosen: "Apply recursively" and "Add X to folders" (only then).
    fn paint_recursive(&mut self, pen: &mut Pen<'_, '_>, x0: f32, y: f32) {
        let ds = pen.ds;
        if !self.has_folders() {
            return;
        }
        let px = |v: f32| ds.px(v);
        let font = ds.ui_font(type_scale::FIELD);
        let mut x = x0;
        let boxes = [
            (Hit::Recursive, *self.model().recursive.get(), true, "remote.props_recursive"),
            (
                Hit::XOnFolders,
                *self.model().x_on_folders.get(),
                *self.model().recursive.get(),
                "remote.props_x_on_folders",
            ),
        ];
        for (hit, on, enabled, key) in boxes {
            let mid = y + px(ROW_H) / 2.0;
            let state = if on && enabled { Check::On } else { Check::Off };
            let r = ds::checkbox(pen, (x, mid), (state, enabled));
            let shaped = pen.text.shape_line(&t(key), &font);
            let lx = r.max_x() + px(space::SM);
            let color = if enabled { ds.palette.text } else { ds.palette.text_muted };
            draw_text(pen.layer, (&shaped, (lx, ds::optical_baseline(y, px(ROW_H), &font)), color));
            let area = Rect::new((x, y), (lx + shaped.width - x, px(ROW_H)));
            if enabled {
                self.hits.push((area, hit));
            }
            x = area.max_x() + px(space::XL);
        }
    }
}

/// What the server refused, each and why (a lost connection: why only).
fn paint_failures(pen: &mut Pen<'_, '_>, body: Rect, failed: &[(String, String)]) {
    let ds = pen.ds;
    let px = |v: f32| ds.px(v);
    let p = ds.palette;
    let x0 = body.min_x() + px(PAD);
    let width = body.size.width - px(PAD * 2.0);
    let title = tr!("remote.props_refused", count = failed.len());
    let mut y = ds::section_title(pen, (x0, body.min_y() + px(space::LG)), (&title, None));
    y += px(FAILURES_TOP);
    let mono = ds.code_font(-1.0);
    let small = ds.ui_font(type_scale::SECONDARY);
    let line_h = px(FAILURE_LINE);
    let fits = ((body.max_y() - y) / line_h).floor().max(1.0) as usize;
    let shown = if failed.len() > fits { fits - 1 } else { failed.len() };
    for (path, why) in &failed[..shown] {
        if !path.is_empty() {
            let path = ds::ellipsize_path(pen.text, (&format!("/{path}"), &mono), width);
            let shaped = pen.text.shape_line(&path, &mono);
            draw_text(
                pen.layer,
                (&shaped, (x0, ds::optical_baseline(y, px(FAILURE_TEXT_H), &mono)), p.text),
            );
        }
        let why = ds::ellipsize(pen.text, (why, &small), width);
        let shaped = pen.text.shape_line(&why, &small);
        draw_text(
            pen.layer,
            (
                &shaped,
                (x0, ds::optical_baseline(y + px(FAILURE_DETAIL_DOWN), px(FAILURE_TEXT_H), &small)),
                p.danger,
            ),
        );
        y += line_h;
    }
    if shown < failed.len() {
        let more = tr!("remote.props_more", count = failed.len() - shown);
        let shaped = pen.text.shape_line(&more, &small);
        draw_text(
            pen.layer,
            (&shaped, (x0, ds::optical_baseline(y, px(FAILURE_TEXT_H), &small)), p.text_muted),
        );
    }
}

/// A row's label on the left, its value from `vx`: how the properties' rows are written.
struct Lines<'a> {
    ds: &'a Ctx<'a>,
    font: &'a text_layout::Font,
    x0: f32,
    vx: f32,
}

impl Lines<'_> {
    /// `label` on the row at `y`, muted.
    fn label(
        &self,
        (layer, text): (&mut render_api::Layer, &mut text_layout::TextSystem),
        (y, label): (f32, &str),
    ) {
        let shaped = text.shape_line(label, self.font);
        let base = ds::optical_baseline(y, self.ds.px(ROW_H), self.font);
        draw_text(layer, (&shaped, (self.x0, base), self.ds.palette.text_muted));
    }

    /// `v` on the row at `y`, cut in its middle to end before `right`.
    fn value(
        &self,
        (layer, text): (&mut render_api::Layer, &mut text_layout::TextSystem),
        (y, v, right): (f32, &str, f32),
    ) {
        let shown = ds::ellipsize_middle(text, (v, self.font), right - self.vx);
        let shaped = text.shape_line(&shown, self.font);
        let base = ds::optical_baseline(y, self.ds.px(ROW_H), self.font);
        draw_text(layer, (&shaped, (self.vx, base), self.ds.palette.text));
    }
}
