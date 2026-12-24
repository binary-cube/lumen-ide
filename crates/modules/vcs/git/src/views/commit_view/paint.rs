//! The screen's parts: its header, the lists, the message.

use super::*;
use ui_components::ds::Pen;
use ui_components::ds::ScenePen;
use ui_components::ds::space;
use ui_components::ds::type_scale;

impl CommitView {
    /// The header at `y`: the title, the branch, the refresh link.
    pub(super) fn paint_header(&mut self, pen: &mut Pen<'_, '_>, page: &Page, y: f32) {
        let (icons, ds) = (pen.icons, pen.ds);
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let Page { x0, width, ref small, .. } = *page;
        let title_font = ds.ui_font(type_scale::DISPLAY_SM).with_weight(Font::SEMIBOLD);
        let title = pen.text.shape_line(&t("git.commit_title"), &title_font);
        draw_text(pen.layer, (&title, (x0, y + title_font.size), p.text));
        if let Some(branch) = &self.branch() {
            ds::Badge::new(branch).tone(Tone::Accent).paint(
                pen,
                x0 + title.width + px(space::MD),
                y + px(HEAD_MID),
            );
        }
        let refresh = pen.text.shape_line(&t("git.refresh"), small);
        let rx = x0 + width - refresh.width;
        let size = px(LINK_ICON);
        if let Some(id) = icons.id("refresh") {
            let at = Rect::new(
                (rx - px(LINK_ICON_GAP) - size, y + (px(LINK_H) - size) / 2.0),
                (size, size),
            );
            ui_kit::draw_icon((pen.layer, icons), (id, at, p.accent));
        }
        let room = refresh.width + px(LINK_ROOM) + size;
        let refresh_rect = Rect::new((rx - px(space::MD) - size, y), (room, px(LINK_H)));
        draw_text(
            pen.layer,
            (&refresh, (rx, ds::optical_baseline(y, px(LINK_H), small)), p.accent),
        );
        self.hits.push((refresh_rect, Hit::Refresh));
        // Stash…, before it (while there's something to put aside).
        if !self.files().is_empty() {
            let stash = pen.text.shape_line(&t("git.stash_link"), small);
            let sx = refresh_rect.min_x() - px(LINK_GAP) - stash.width;
            if let Some(id) = icons.id("archive-down") {
                let at = Rect::new(
                    (sx - px(LINK_ICON_GAP) - size, y + (px(LINK_H) - size) / 2.0),
                    (size, size),
                );
                ui_kit::draw_icon((pen.layer, icons), (id, at, p.accent));
            }
            let room = stash.width + px(LINK_ROOM) + size;
            let stash_rect = Rect::new((sx - px(space::MD) - size, y), (room, px(LINK_H)));
            draw_text(
                pen.layer,
                (&stash, (sx, ds::optical_baseline(y, px(LINK_H), small)), p.accent),
            );
            self.hits.push((stash_rect, Hit::Stash));
        }
    }

    /// A list in `card`: its head (a checkbox for all of it, its name, how many) and its files.
    pub(super) fn paint_section(
        &mut self,
        pen: &mut ScenePen<'_, '_>,
        (card, staged): (Rect, bool),
    ) {
        let (icons, ds) = (pen.icons, pen.ds);
        let px = |v: f32| ds.px(v);
        let which = if staged { STAGED } else { UNSTAGED };
        // Its rows as laid out for the lists (made again only when the files are read).
        self.lay_lists();
        let count = self.file_lists.rows[which].len();
        let layer = pen.scene.push_layer(Some(card));
        let name = if staged { t("git.staged_files") } else { t("git.unstaged_files") };
        let body = paint_card(
            &mut Pen { layer, text: pen.text, icons, ds },
            card,
            (&name, px(SECTION_TITLE_X)),
        );
        // Its keys at its bottom, when there's room for rows above them.
        let foot_h = px(LIST_KEYS_H);
        let foot = (body.size.height >= foot_h * 3.0)
            .then(|| Rect::new((body.min_x(), body.max_y() - foot_h), (body.size.width, foot_h)));
        let body = match foot {
            Some(_) => Rect::new(
                (body.min_x(), body.min_y()),
                (body.size.width, body.size.height - foot_h),
            ),
            None => body,
        };
        // Its checkbox in the rows' boxes' column (the shared list's first part).
        let head = Rect::new((card.min_x(), card.min_y()), (card.size.width, px(CARD_HEAD)));
        let x = body.min_x() + px(ui_components::tree::ROW_PADDING);
        let on = (staged && count > 0, count > 0);
        let head = checkbox(&mut Pen { layer, text: pen.text, icons, ds }, (x, head), on);
        ds::Badge::new(&count.to_string())
            .tone(if count == 0 { Tone::Neutral } else { Tone::Accent })
            .paint_right(
                &mut Pen { layer, text: pen.text, icons, ds },
                card.max_x() - px(SECTION_END_PAD),
                card.min_y() + px(CARD_HEAD) / 2.0,
            );
        if count > 0 {
            self.hits.push((head, Hit::All(staged)));
        }
        self.panes[which] = body;
        if count == 0 {
            let empty = if staged { t("git.nothing_staged") } else { t("git.nothing_unstaged") };
            ds::empty_state(&mut Pen { layer, text: pen.text, icons, ds }, body, (&empty, None));
        } else {
            self.paint_files(pen, (body, staged));
        }
        if let Some(foot) = foot {
            self.paint_list_keys(pen, (foot, staged));
        }
    }

    /// A list's files in `body`, the shared list's: their checkboxes, states, names and
    /// folders; what was drawn (rows, checkboxes, state badges) kept for the clicks and the
    /// tooltips.
    fn paint_files(&mut self, pen: &mut ScenePen<'_, '_>, (body, staged): (Rect, bool)) {
        let which = usize::from(!staged);
        self.tell_list(staged);
        // Moved to by key: the shown file's row in view.
        let reveal = self.reveal.then(|| self.shown_place(staged)).flatten();
        let keyed = self.keys() == Keys::Lists;
        let lists = &mut self.file_lists;
        let view = &mut lists.views[which];
        if let Some(n) = reveal {
            view.reveal(n);
        }
        view.cursor_mut().follow_focus(keyed);
        let files = self.staging.model().files.get();
        let rows = &lists.rows[which];
        let look =
            Some(ui_components::list_view::RowLook { icons: pen.icons, palette: pen.ds.palette });
        let source =
            file_rows::FileRows { files, rows, staged, generation: lists.generation, look };
        // A little room under the card's head before the first row.
        let top = pen.ds.px(file_rows::ROWS_TOP);
        let area = Rect::new(
            (body.min_x(), body.min_y() + top),
            (body.size.width, (body.size.height - top).max(0.0)),
        );
        view.paint(pen, (area, &source));
        for &(rect, n) in view.drawn() {
            if let Some(&i) = rows.get(n) {
                self.hits.push((rect, Hit::Row(i, staged)));
            }
        }
        for &(rect, n) in view.checks_drawn() {
            if let Some(&i) = rows.get(n) {
                self.hits.push((rect, Hit::Check(i, staged)));
            }
        }
        for &(rect, n) in view.icons_drawn() {
            let state = rows
                .get(n)
                .and_then(|&i| files.get(i))
                .and_then(|f| if staged { f.staged } else { f.unstaged });
            if let Some(state) = state {
                self.badges.push((rect, state));
            }
        }
    }

    /// The message (three lines at least, ten at most, then it scrolls), the Commit button
    /// beside its top (in a column, under it), Amend, what happened under them.
    pub(super) fn paint_message(&mut self, pen: &mut ScenePen<'_, '_>, footer: Rect) {
        let (icons, ds) = (pen.icons, pen.ds);
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let (x0, fy) = (footer.min_x(), footer.min_y());
        let (commit, committing) = (t("git.commit"), t("git.committing"));
        let button_w = ds::primary_width(pen.text, ds, &[&commit, &committing]);
        // In a column (a short screen): the button under the message, beside Amend.
        let column = footer.size.width < px(MESSAGE_COLUMN + 1.0);
        let below = if column { px(ds::BUTTON_H) + px(space::SM) } else { 0.0 };
        let field_w =
            if column { footer.size.width } else { footer.size.width - button_w - px(space::MD) };
        // Too short for the message and what's under it: nothing, rather than out of the view.
        let field_h = footer.size.height - px(MESSAGE_CHROME) - below;
        if field_h < px(MESSAGE_LEAST) {
            return;
        }
        let field = Rect::new((x0, fy), (field_w, field_h));
        let spec = MultilineSpec {
            placeholder: &t("git.message_placeholder"),
            focused: self.keys() == Keys::Message,
            subject_limit: Some(72),
            marks: &[],
        };
        self.message.paint(pen, field, spec);
        self.hits.push((field, Hit::Message));
        let layer = pen.scene.push_layer(Some(footer));
        let button = if column {
            let y = field.max_y() + px(space::SM);
            Rect::new((field.max_x() - button_w, y), (button_w, px(ds::BUTTON_H)))
        } else {
            Rect::new((field.max_x() + px(space::MD), fy), (button_w, px(ds::BUTTON_H)))
        };
        let label = if self.staging.model().committing() { committing } else { commit };
        let hovered = self.hover == Some(Hit::Commit);
        ds::primary_button(
            &mut Pen { layer, text: pen.text, icons, ds },
            (button, &label),
            (self.can_commit(), hovered),
        );
        self.hits.push((button, Hit::Commit));
        // Its keys under it (in a column, the footer says them).
        if !column {
            let hint = pen.text.shape_line(&t("git.commit_keys"), &ds.ui_font(type_scale::SMALL));
            draw_text(
                layer,
                (
                    &hint,
                    (
                        button.min_x(),
                        ds::optical_baseline(
                            button.max_y() + px(space::XS),
                            px(HINT_H),
                            &ds.ui_font(type_scale::SMALL),
                        ),
                    ),
                    p.text_muted,
                ),
            );
        }
        // Amend last commit (its message brought in); a warning when it was pushed — in a
        // column, beside the button.
        let row = if column {
            let w = (button.min_x() - x0 - px(space::SM)).max(0.0);
            Rect::new(
                (x0, button.min_y() + (button.size.height - px(AMEND_H)) / 2.0),
                (w, px(AMEND_H)),
            )
        } else {
            Rect::new((x0, field.max_y() + px(space::SM)), (field.size.width, px(AMEND_H)))
        };
        self.paint_amend(&mut Pen { layer, text: pen.text, icons, ds }, (row, x0));
    }

    /// Amend last commit in `row` (its message brought in) and a warning when it was pushed;
    /// what happened under it, from `x0`.
    fn paint_amend(&mut self, pen: &mut Pen<'_, '_>, (row, x0): (Rect, f32)) {
        let ds = pen.ds;
        let (p, px) = (ds.palette, |v: f32| ds.px(v));
        let small = &ds.ui_font(type_scale::SECONDARY);
        let mid = row.min_y() + row.size.height / 2.0;
        let amend = self.staging.model().amend.get().clone();
        let state = if amend.on { ds::Check::On } else { ds::Check::Off };
        let check =
            ds::checkbox(&mut pen.lend(), (row.min_x() + px(CHECK_NUDGE), mid), (state, true));
        let font = ds.ui_font(type_scale::FIELD);
        let label = pen.text.shape_line(&t("git.amend"), &font);
        let lx = check.max_x() + px(space::SM);
        draw_text(
            pen.layer,
            (&label, (lx, ds::optical_baseline(row.min_y(), row.size.height, &font)), p.text),
        );
        self.hits.push((
            Rect::new(
                (row.min_x(), row.min_y()),
                (lx + label.width - row.min_x(), row.size.height),
            ),
            Hit::Amend,
        ));
        if amend.on && amend.pushed {
            let warn = pen.text.shape_line(&t("git.amend_pushed"), small);
            let wx = lx + label.width + px(space::LG);
            draw_text(
                pen.layer,
                (&warn, (wx, ds::optical_baseline(row.min_y(), row.size.height, small)), p.warning),
            );
        }
        if let Some((outcome, error)) = &self.outcome() {
            let shaped = pen.text.shape_line(outcome, small);
            draw_text(
                pen.layer,
                (
                    &shaped,
                    (
                        x0,
                        ds::optical_baseline(row.max_y() + px(space::XS), px(AMEND_NOTE_H), small),
                    ),
                    if *error { p.danger } else { p.vcs_added },
                ),
            );
        }
    }
}

impl CommitView {
    /// A list's keys at its card's bottom: moving through it, staging (or unstaging) the
    /// file shown, opening it, going to the message.
    pub(super) fn paint_list_keys(&self, pen: &mut ScenePen<'_, '_>, (foot, staged): (Rect, bool)) {
        let move_label = if staged { t("git.keys_unstage") } else { t("git.keys_stage") };
        let (choose, open, message) = (t("keys.choose"), t("keys.open"), t("git.keys_message"));
        let hints: &[ui_kit::KeyHint<'_>] = &[
            (&["↑", "↓"], &choose),
            (&["space"], &move_label),
            (&["↵"], &open),
            (&["⇥"], &message),
        ];
        ds::footer_in_card(pen, (foot, radius::MD), hints);
    }
}

impl CommitView {
    /// The repository's places in `area` (docked): each section's head (its icon, its name
    /// in capitals), its rows under it — the files' status lit (this screen), the current
    /// branch marked with what it has to push; they scroll.
    pub(super) fn paint_places(&mut self, pen: &mut ScenePen<'_, '_>, area: Rect) {
        let ScenePen { scene, text, icons, ds } = pen.lend();
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let layer = scene.push_layer(Some(area));
        layer.quad(Quad::filled(area, p.text.with_alpha(PLACES_FILL)).rounded(px(radius::MD)));
        let field = Rect::new(
            (area.min_x() + px(space::SM), area.min_y() + px(space::SM)),
            ((area.size.width - px(space::LG)).max(0.0), px(PLACES_FILTER_H)),
        );
        self.paint_places_filter(&mut Pen { layer, text, icons, ds }, field);
        // The rows under the field, clipped to what's left.
        let top = field.max_y() + px(space::XS);
        let area = Rect::new((area.min_x(), top), (area.size.width, (area.max_y() - top).max(0.0)));
        self.places_area = area;
        let layer = scene.push_layer(Some(area));
        if self.place_rows.is_empty() {
            ds::empty_state(
                &mut Pen { layer, text, icons, ds },
                area,
                (&t("git.places_none"), None),
            );
            return;
        }
        let nodes = super::place_rows::PlaceNodes {
            rows: &self.place_rows,
            texts: &self.place_texts,
            look: Some(ui_components::list_view::RowLook { icons, palette: p }),
            generation: self.place_generation,
        };
        let rows = Rect::new(
            (area.min_x() + px(PLACES_INSET), area.min_y()),
            ((area.size.width - px(space::MD)).max(0.0), area.size.height),
        );
        let mut pen = ScenePen { scene, text, icons, ds };
        self.place_tree.paint(&mut pen, (rows, &nodes));
        // The rows drawn are the screen's hits (its clicks, menus, double clicks).
        let drawn = self.place_tree.list().drawn();
        self.hits.extend(drawn.iter().map(|&(r, n)| (r, Hit::Place(n))));
    }

    /// The places' filter in `field`: the app's search field (the magnifier, what's typed or
    /// its hint, × once something is; the caret only while it has the keys).
    fn paint_places_filter(&mut self, pen: &mut Pen<'_, '_>, field: Rect) {
        let focused = self.keys() == Keys::Places;
        let placeholder = t("git.places_filter");
        let ds = pen.ds;
        self.places_filter.paint(
            &mut Pen { layer: pen.layer, text: pen.text, icons: pen.icons, ds },
            (field, focused),
            &placeholder,
        );
    }
}

/// The page's column and the fonts its parts share.
pub(super) struct Page {
    pub(super) x0: f32,
    pub(super) width: f32,
    pub(super) small: Font,
}

/// A card in `rect` with `title` at `title_x` in its head: its body.
pub(super) fn paint_card(pen: &mut Pen<'_, '_>, rect: Rect, (title, title_x): (&str, f32)) -> Rect {
    let ds = pen.ds;
    let p = ds.palette;
    let px = |v: f32| ds.px(v);
    let (r, edge) = (px(radius::MD), ds.line());
    // The card: a light tint in its outline; its head a shade deeper (opaque, so its rounded
    // top and square bottom meet without a seam), a line under it.
    let body = p.editor_background.mix(p.text, 0.015);
    pen.layer.quad(Quad::filled(rect, body).rounded(r).bordered(edge, p.card_border));
    let head = px(CARD_HEAD);
    let shade = p.editor_background.mix(p.text, 0.04);
    let inner =
        |y: f32, h: f32| Rect::new((rect.min_x() + edge, y), (rect.size.width - 2.0 * edge, h));
    pen.layer.quad(Quad::filled(inner(rect.min_y() + edge, head - edge), shade).rounded(r - edge));
    pen.layer.quad(Quad::filled(inner(rect.min_y() + head / 2.0, head / 2.0), shade));
    ds::Divider::across((rect.min_x(), rect.max_x()), rect.min_y() + head - edge)
        .card()
        .paint((pen.layer, ds));
    let font = ds.ui_font(type_scale::FIELD).with_weight(Font::SEMIBOLD);
    let shaped = pen.text.shape_line(title, &font);
    let baseline = ds::optical_baseline(rect.min_y(), head, &font);
    draw_text(pen.layer, (&shaped, (rect.min_x() + title_x, baseline), p.text));
    Rect::new((rect.min_x(), rect.min_y() + head), (rect.size.width, rect.size.height - head))
}

/// A list head's checkbox, its box from `x` (the rows' boxes' column), centered in `head`;
/// where it answers a click (a little room around it, the head's height).
pub(super) fn checkbox(
    pen: &mut Pen<'_, '_>,
    (x, head): (f32, Rect),
    (on, enabled): (bool, bool),
) -> Rect {
    let ds = pen.ds;
    let state = if on { ds::Check::On } else { ds::Check::Off };
    let mid = head.min_y() + head.size.height / 2.0;
    let boxed = ds::checkbox(pen, (x, mid), (state, enabled));
    let room = ds.px(CHECK_ROOM);
    Rect::new(
        (boxed.min_x() - room, head.min_y()),
        (boxed.size.width + 2.0 * room, head.size.height),
    )
}

/// The room around a list head's checkbox that answers its click (logical pixels).
const CHECK_ROOM: f32 = 7.0;
/// The header (logical pixels): the middle of what's on its line, a link's icon and the room
/// after it, a link's height and its room besides its label, between links.
const HEAD_MID: f32 = 14.0;
const LINK_ICON: f32 = 14.0;
const LINK_ICON_GAP: f32 = 6.0;
const LINK_H: f32 = 28.0;
const LINK_ROOM: f32 = 18.0;
const LINK_GAP: f32 = 14.0;
/// A section's card (logical pixels): its title after the chevron, its end's inset.
const SECTION_TITLE_X: f32 = 36.0;
const SECTION_END_PAD: f32 = 10.0;
/// The message (logical pixels): the room its footer's other parts take, its field's least
/// height, a hint's line under the button; "Amend": its row, its checkbox nudged right, its
/// note's line.
const MESSAGE_CHROME: f32 = 36.0;
const MESSAGE_LEAST: f32 = 32.0;
const HINT_H: f32 = 18.0;
const AMEND_H: f32 = 28.0;
const CHECK_NUDGE: f32 = 2.0;
const AMEND_NOTE_H: f32 = 24.0;
/// The places' box (logical pixels: its rows' inset; its ground of the text's color).
const PLACES_INSET: f32 = 6.0;
const PLACES_FILL: f32 = 0.025;
