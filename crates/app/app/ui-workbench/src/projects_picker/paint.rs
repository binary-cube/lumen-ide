//! Painting the picker: the modal, the home screen, the list's rows (actions, files, projects,
//! groups) and what a drag shows.

use super::*;
use crate::ds::space;
use ui_components::ds::type_scale;

/// How far the rows reach left of the filter's edge, so their text lines up with the field's
/// (logical pixels).
const LIST_OUTSET: f32 = 6.0;
/// The room between the filter and the first row (logical pixels).
const LIST_GAP: f32 = 10.0;
/// Where "nothing found" is written, from the list's top-left corner (logical pixels).
const NOTHING_AT: (f32, f32) = (12.0, 24.0);
/// The list in its modal (logical pixels): its inset, above and below it.
const MODAL_PAD: f32 = 18.0;
const MODAL_TOP: f32 = 14.0;
const MODAL_BOTTOM: f32 = 12.0;
/// The home screen's card (logical pixels): the room it keeps from the window's edges, the
/// least it's drawn at, its list below the title, its footer (its height, its inset at the
/// top).
const HOME_MARGIN: f32 = 48.0;
const HOME_LEAST: f32 = 160.0;
const HOME_LIST_TOP: f32 = 44.0;
const HOME_FOOTER_H: f32 = 36.0;
const FOOTER_INSET: f32 = 6.0;

impl ProjectsPicker {
    /// The modal opened from the top bar (the `Modal` frame, like settings).
    pub fn paint_modal(
        &mut self,
        current: Option<&RecentProject>,
        recent: &RecentList,
        painter: Painter<'_>,
    ) {
        let Painter { text, scene, palette, icons } = painter;
        if !self.modal.is_open() {
            return;
        }
        let title = i18n::t("home.title");
        let subtitle = i18n::t("home.subtitle");
        let [mv, open, close] = hints();
        let hints: [KeyHint<'_>; 3] = [(&["↑", "↓"], &mv), (&["↵"], &open), (&["esc"], &close)];
        let spec = ModalSpec {
            title: &title,
            icon: Some("folder-open"),
            subtitle: Some(&subtitle),
            size: ModalSize::Medium,
            sections: &[],
            nav_header: 0.0,
            header_field: 0.0,
            active: None,
            hints: &hints,
            buttons: &[],
            status: None,
            fit: None,
            fit_width: None,
            title_widens: true,
            closable: true,
            zoom: None,
        };
        let _dialog = self.modal.told(&spec);
        let Some(shown) = self.modal.paint(&spec, Painter { text, scene, palette, icons }) else {
            return;
        };
        let (content, ctx) = (shown.content, shown.ctx(palette));
        let pad = ctx.px(MODAL_PAD);
        // Room above the footer too: the last row never touches its line.
        let inner = Rect::new(
            (content.min_x() + pad, content.min_y() + ctx.px(MODAL_TOP)),
            (
                content.size.width - 2.0 * pad,
                content.size.height - ctx.px(MODAL_TOP + MODAL_BOTTOM),
            ),
        );
        self.rebuild(current, recent);
        self.paint_content(inner, Painter { text, scene, palette, icons }, &ctx);
    }

    /// On the editor's empty screen: a centered card with the same content and the key
    /// hints below.
    pub fn paint_home(
        &mut self,
        (area, scale): (Rect, f32),
        (content, current, recent): (HomeContent<'_>, Option<&RecentProject>, &RecentList),
        painter: Painter<'_>,
    ) {
        let Painter { text, scene, palette, icons } = painter;
        let ctx = Ctx::new(palette, scale);
        let px = |v: f32| ctx.px(v);
        let w = px(HOME_WIDTH).min(area.size.width - px(HOME_MARGIN));
        let h = px(HOME_HEIGHT).min(area.size.height - px(HOME_MARGIN));
        if w <= px(HOME_LEAST) || h <= px(HOME_LEAST) {
            return;
        }
        let card = Rect::new(
            (
                (area.min_x() + (area.size.width - w) / 2.0).round(),
                (area.min_y() + (area.size.height - h) / 2.0 - px(space::MD)).round(),
            ),
            (w, h),
        );
        let layer = scene.push_layer(Some(area));
        // The title, above the list.
        let title_font = ctx.ui_font(type_scale::DISPLAY_LG).with_weight(Font::SEMIBOLD);
        let (title, subtitle) = match content {
            HomeContent::Projects => (i18n::t("home.welcome"), i18n::t("home.subtitle")),
            HomeContent::Project { name, .. } => {
                (name.to_owned(), i18n::t("home.project_subtitle"))
            }
        };
        let shaped = text.shape_line(&title, &title_font);
        draw_text(
            layer,
            (&shaped, (card.min_x() + px(space::XS), card.min_y() + title_font.size), palette.text),
        );
        let sub = ctx.ui_font(type_scale::FIELD);
        let shaped = text.shape_line(&subtitle, &sub);
        draw_text(
            layer,
            (
                &shaped,
                (card.min_x() + px(space::XS), card.min_y() + title_font.size + px(space::XL)),
                palette.text_muted,
            ),
        );
        let top = card.min_y() + title_font.size + px(HOME_LIST_TOP);
        let footer_h = px(HOME_FOOTER_H);
        let inner =
            Rect::new((card.min_x(), top), (card.size.width, card.max_y() - top - footer_h));
        match content {
            HomeContent::Projects => self.rebuild(current, recent),
            HomeContent::Project { files, searching, .. } => self.rebuild_project(files, searching),
        }
        self.paint_content(inner, Painter { text, scene, palette, icons }, &ctx);
        // The key hints.
        let layer = scene.push_layer(Some(area));
        let [mv, open, _] = hints();
        let close = i18n::t("home.hint_clear");
        let remove = i18n::t("home.hint_remove");
        let mut hints: Vec<KeyHint<'_>> = vec![(&["↑", "↓"], &mv), (&["↵"], &open)];
        // A recent project selected: ⌦ takes it off the list (as its menu's row).
        if matches!(self.confirm(), Some(PickerAction::OpenRecent(_))) {
            hints.push((&["⌦"], &remove));
        }
        hints.push((&["esc"], &close));
        let row = Rect::new(
            (card.min_x() + px(space::XS), card.max_y() - footer_h + px(FOOTER_INSET)),
            (card.size.width, footer_h - px(FOOTER_INSET)),
        );
        ui_kit::paint_key_hints((layer, text), (&hints, row, &palette.key_hints(scale)));
    }

    pub(super) fn paint_content(&mut self, area: Rect, painter: Painter<'_>, ctx: &Ctx<'_>) {
        let Painter { text, scene, icons, .. } = painter;
        let p = ctx.palette;
        let px = |v: f32| ctx.px(v);
        let field = self
            .paint_filter(area, &mut ui_components::ds::ScenePen { scene, text, icons, ds: ctx });
        // The list, its rows reaching a little past the field's left edge and up to its right
        // one: the scrollbar goes in its lane beside them, in the margin.
        let (out, gap) = (px(LIST_OUTSET), px(LIST_GAP));
        self.list = Rect::new(
            (area.min_x() - out, field.max_y() + gap),
            (area.size.width + out, (area.max_y() - field.max_y() - gap).max(0.0)),
        );
        let folded = Section::ALL.into_iter().filter(|s| self.folded.contains(s)).collect();
        self.listed.take((&self.items, folded), (ctx, icons));
        self.keep_choice();
        if self.items.is_empty() {
            let layer = scene.push_layer(Some(self.list));
            let small = ctx.ui_font(type_scale::LABEL);
            let shaped = text.shape_line(&i18n::t("home.nothing"), &small);
            let at = (self.list.min_x() + px(NOTHING_AT.0), self.list.min_y() + px(NOTHING_AT.1));
            draw_text(layer, (&shaped, at, ctx.fade(p.text_muted)));
            return;
        }
        // The rows lit as having the keys (the modal's always; the home screen's while its
        // field has them).
        let keys = self.modal.is_open() || self.focused;
        self.tree.0.list_mut().cursor_mut().follow_focus(keys);
        let chosen = self.tree.0.list().chosen().cloned();
        let source = rows::of(&self.listed, (chosen.as_ref(), self.on_button.as_ref()));
        let mut pen = ui_components::ds::ScenePen { scene, text, icons, ds: ctx };
        self.tree.0.paint(&mut pen, (self.list, &source));
    }
}

/// The home screen card's width at most (logical pixels); a narrower window gives it what
/// it has.
const HOME_WIDTH: f32 = 640.0;
/// The home screen card's height at most (logical pixels): the past sessions and the recent
/// projects under them shown without scrolling at first; a lower window gives it what it has.
const HOME_HEIGHT: f32 = 720.0;

fn hints() -> [String; 3] {
    [i18n::t("home.hint_move"), i18n::t("home.hint_open"), i18n::t("home.hint_close")]
}
