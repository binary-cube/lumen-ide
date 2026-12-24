//! How the environments' view is drawn.

use super::*;
use ui_components::ds::Pen;
use ui_components::ds::space;
use ui_components::ds::type_scale;

use crate::views::parts::{CELL_GAP, CELL_INSET, PAD};

/// The environments' tabs (logical pixels): their row, a tab's name field's inset, its room
/// around the text and its least width, its inset in the row.
const TABS_H: f32 = 38.0;
const TAB_FIELD_PAD: f32 = 6.0;
const TAB_TEXT_ROOM: f32 = 28.0;
const TAB_LEAST: f32 = 120.0;
const TAB_INSET: f32 = 5.0;
/// The variables (logical pixels): below the tabs, a row's tail (its secret's switch and
/// buttons), a checkbox's label after it.
const BELOW_TABS: f32 = 10.0;
const TAIL_W: f32 = 130.0;
const CHECK_GAP: f32 = 6.0;

impl EnvView {
    /// How the environments' view is drawn.
    pub(super) fn paint_view(&mut self, ctx: ViewerPaint<'_>) {
        let ViewerPaint {
            bounds: b, scale, text, scene, palette: p, icons, waker, focused, ..
        } = ctx;
        self.files.set_waker(&waker);
        self.take_work();
        self.save();
        let ds = Ctx::new(p, scale);
        let px = |v: f32| ds.px(v);
        let layer = scene.push_layer(Some(b));
        layer.quad(Quad::filled(b, p.editor_background));
        let mut hits = Vec::new();
        let pen = &mut Pen { layer, text, icons, ds: &ds };
        let bar = self.paint_env_bar(pen, b, &mut hits);
        let tabs = self.paint_env_tabs(pen, (bar, focused), &mut hits);
        let (area, row_h, visible, rows, first) =
            self.paint_variables(pen, (b, tabs, focused), &mut hits);
        let rows_r = Rect::new((b.min_x(), area.min_y()), (b.size.width, visible * row_h));
        self.bar.paint(scene, (p, scale), (rows_r, rows as f32 * row_h, first));
        // A name that can't be one, else why the files weren't written.
        let said = self.error.as_ref().or(self.files.model().error.get().as_ref());
        if let Some(why) = said {
            let layer = scene.push_layer(Some(b));
            let shaped = text.shape_line(why, &ds.ui_font(type_scale::SECONDARY));
            draw_text(layer, (&shaped, (area.min_x(), area.max_y() - px(space::SM)), p.danger));
        }
        self.hits = hits;
    }

    /// The bar: the folder, the buttons opening the JSON files. Its room.
    fn paint_env_bar(&self, pen: &mut Pen<'_, '_>, b: Rect, hits: &mut Vec<(Rect, Hit)>) -> Rect {
        let ds = pen.ds;
        let (p, px) = (ds.palette, |v: f32| ds.px(v));
        let font = ds.ui_font(type_scale::BODY);
        let bar = Rect::new((b.min_x(), b.min_y()), (b.size.width, px(BAR)));
        ds::Divider::across((bar.min_x(), bar.max_x()), bar.max_y()).paint((&mut *pen.layer, ds));
        let folder = self.files.model().folder.get().as_ref();
        let folder = folder.map(|f| f.display().to_string()).unwrap_or_default();
        let mut x = bar.max_x() - px(space::MD);
        for (hit, key) in
            [(Hit::OpenPrivate, "http.env_open_private"), (Hit::OpenPublic, "http.env_open_public")]
        {
            let label = t(key);
            let w = ds::toolbar_button_width(pen.text, ds, &label);
            let r = Rect::new(
                (x - w, bar.min_y() + (bar.size.height - px(ds::TOOLBAR_BUTTON_H)) / 2.0),
                (w, px(ds::TOOLBAR_BUTTON_H)),
            );
            ds::toolbar_button(
                &mut pen.lend(),
                r,
                ToolbarButton {
                    label: &label,
                    icon: "file-json",
                    accent: false,
                    hovered: self.hover == Some(hit),
                },
            );
            hits.push((r, hit));
            x = r.min_x() - px(space::SM);
        }
        let shown =
            ds::ellipsize(pen.text, (&folder, &font), (x - bar.min_x() - px(space::XL)).max(0.0));
        let shaped = pen.text.shape_line(&shown, &font);
        draw_text(
            pen.layer,
            (
                &shaped,
                (bar.min_x() + px(PAD), ds::optical_baseline(bar.min_y(), bar.size.height, &font)),
                p.text_muted,
            ),
        );
        bar
    }

    /// The environments' tabs under `bar` (one being renamed: a field in its place), "+"
    /// after them. Their strip's room.
    fn paint_env_tabs(
        &self,
        pen: &mut Pen<'_, '_>,
        (bar, focused): (Rect, bool),
        hits: &mut Vec<(Rect, Hit)>,
    ) -> Rect {
        let ds = pen.ds;
        let px = |v: f32| ds.px(v);
        let font = ds.ui_font(type_scale::BODY);
        let b = bar;
        let tabs = Rect::new((b.min_x(), bar.max_y()), (b.size.width, px(TABS_H)));
        ds::Divider::across((tabs.min_x(), tabs.max_x()), tabs.max_y())
            .paint((&mut *pen.layer, ds));
        let mut x = tabs.min_x() + px(PAD);
        let mut style = ds::field_style(ds, font.clone(), true);
        style.padding = px(TAB_FIELD_PAD);
        let tabs_mid = tabs.min_y() + tabs.size.height / 2.0;
        for (i, name) in self.names.iter().enumerate() {
            // Its name being typed: a field in its place.
            if let Some((_, input)) = self.renaming.as_ref().filter(|(r, _)| *r == i) {
                let typed = pen.text.shape_line(input.text(), &font).width;
                let w = (typed + px(TAB_TEXT_ROOM)).max(px(TAB_LEAST));
                let field = Rect::new(
                    (x, tabs.min_y() + px(TAB_INSET)),
                    (w, tabs.size.height - px(TAB_INSET * 2.0)),
                );
                input.paint((&mut *pen.layer, &mut *pen.text), (field, focused), ("", &style));
                hits.push((field, Hit::Tab(i)));
                x = field.max_x() + px(space::XS);
                continue;
            }
            let tab = UnderlineTab::new(name).on(i == self.tab);
            let at = (x, tabs.min_y(), tabs.size.height);
            let r = tab_strip::underline_tab(&mut pen.lend(), (&font, &tab), at);
            hits.push((r, Hit::Tab(i)));
            x = r.max_x() + px(TAB_GAP);
        }
        let add = ds::square_button(ds, (x, tabs_mid), button_size::COMPACT);
        let spec = ButtonSpec::new(ButtonKind::Ghost)
            .icon("plus")
            .rest_tone(Tone::Neutral)
            .hovered(self.hover == Some(Hit::AddEnvironment));
        ds::button(&mut pen.lend(), add, spec);
        hits.push((add, Hit::AddEnvironment));
        tabs
    }

    /// The tab's variables under `tabs`, scrolled by whole rows: a name, a value, private or
    /// not, remove. Their area, a row's height, how many fit, how many there are, the first
    /// shown's top.
    /// Variable `i` (`line`) on its row at `y`: its name, its value, private or not, remove.
    fn paint_variable(
        &self,
        pen: &mut Pen<'_, '_>,
        grid: &VarGrid<'_>,
        (i, line, y): (usize, &Line, f32),
    ) -> [(Rect, Hit); 4] {
        let ds = pen.ds;
        let (p, px) = (ds.palette, |v: f32| ds.px(v));
        let VarGrid { area, name_w, tail, row_h, style, focus } = *grid;
        let name_r =
            Rect::new((area.min_x(), y + px(CELL_INSET)), (name_w, row_h - px(CELL_INSET * 2.0)));
        let value_r = Rect::new(
            (name_r.max_x() + px(CELL_GAP), y + px(CELL_INSET)),
            (
                (area.size.width - tail - name_w - px(CELL_GAP)).max(0.0),
                row_h - px(CELL_INSET * 2.0),
            ),
        );
        line.name.paint(
            (&mut *pen.layer, &mut *pen.text),
            (name_r, focus == Some((i, false))),
            (&t("http.cell_name"), style),
        );
        line.value.paint(
            (&mut *pen.layer, &mut *pen.text),
            (value_r, focus == Some((i, true))),
            (&t("http.cell_value"), style),
        );
        let mid = y + row_h / 2.0;
        let check = ds::checkbox(
            &mut pen.lend(),
            (value_r.max_x() + px(space::MD), mid),
            (if line.private { Check::On } else { Check::Off }, true),
        );
        let label = pen.text.shape_line(&t("http.env_private"), &ds.ui_font(type_scale::SECONDARY));
        draw_text(
            pen.layer,
            (
                &label,
                (
                    check.max_x() + px(CHECK_GAP),
                    ds::optical_baseline(y, row_h, &ds.ui_font(type_scale::SECONDARY)),
                ),
                p.text_muted,
            ),
        );
        let private = (
            Rect::new((check.min_x(), y), (check.size.width + px(CHECK_GAP) + label.width, row_h)),
            Hit::Private(i),
        );
        // Removing it: in the danger color under the mouse.
        let at = area.max_x() - px(TRASH_RIGHT) - px(button_size::SMALL) / 2.0;
        let trash = ds::square_button(ds, (at, mid), button_size::SMALL);
        let spec = ButtonSpec::new(ButtonKind::Ghost)
            .icon("trash")
            .rest_tone(Tone::Neutral)
            .hover_content_tone(Tone::Danger)
            .hovered(self.hover == Some(Hit::Remove(i)));
        ds::button(&mut pen.lend(), trash, spec);
        ds::Divider::across((area.min_x(), area.max_x()), y + row_h).paint((&mut *pen.layer, ds));
        [
            (name_r, Hit::Cell(i, false)),
            (value_r, Hit::Cell(i, true)),
            private,
            (trash, Hit::Remove(i)),
        ]
    }

    fn paint_variables(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (b, tabs, focused): (Rect, Rect, bool),
        hits: &mut Vec<(Rect, Hit)>,
    ) -> (Rect, f32, f32, usize, f32) {
        let ds = pen.ds;
        let px = |v: f32| ds.px(v);
        let area = Rect::new(
            (b.min_x() + px(PAD), tabs.max_y() + px(BELOW_TABS)),
            (b.size.width - px(PAD * 2.0), (b.max_y() - tabs.max_y() - px(PAD)).max(0.0)),
        );
        let mut style = ds::field_style(ds, ds.code_font(-0.5), false);
        style.background = Rgba::TRANSPARENT;
        style.border = Rgba::TRANSPARENT;
        // Between the table's lines: no frame of its own, typed in or not.
        style.border_focused = Rgba::TRANSPARENT;
        let row_h = px(ROW);
        let tail = px(TAIL_W);
        let name_w = ((area.size.width - tail) * 0.4).round();
        let focus = if focused { self.focus } else { None };
        let rows = self.lines.get(self.tab).map_or(0, Vec::len);
        // Scrolled by whole rows: none drawn half under the tabs (nor clicked there).
        let visible = (area.size.height / row_h).floor().max(1.0);
        self.row_px = row_h;
        self.visible_rows = visible as usize;
        self.max_scroll = (rows as f32 - visible).max(0.0) * row_h;
        self.scroll = self.scroll.clamp(0.0, self.max_scroll);
        let first = (self.scroll / row_h).round() * row_h;
        let grid = VarGrid { area, name_w, tail, row_h, style: &style, focus };
        if let Some(lines) = self.lines.get(self.tab) {
            for (i, line) in lines.iter().enumerate() {
                let y = area.min_y() + i as f32 * row_h - first;
                if y < area.min_y() {
                    continue;
                }
                if y + row_h > area.max_y() {
                    break;
                }
                hits.extend(self.paint_variable(pen, &grid, (i, line, y)));
            }
        }
        (area, row_h, visible, rows, first)
    }
}

/// Where the variables' rows go: their area, a name's width, the room after the value (private,
/// remove), a row's height, the fields' look, which field has the keys.
#[derive(Clone, Copy)]
struct VarGrid<'a> {
    area: Rect,
    name_w: f32,
    tail: f32,
    row_h: f32,
    style: &'a ui_kit::TextInputStyle,
    focus: Option<(usize, bool)>,
}
