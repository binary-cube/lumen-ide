//! The panel's sections drawn: general, the tokens, the backdrop, the floating surfaces, the caret, the options, what a search found.

use super::*;
use ui_components::ds::Pen;
use ui_components::ds::space;
use ui_components::ds::type_scale;

/// The sections (logical pixels): the base's filter (its text above the middle and its line,
/// the room below it), a general card's width and height; a search's result (a line, its
/// row, its label's top, its path's top and line).
const FILTER_TEXT_UP: f32 = 10.0;
const FILTER_TEXT_H: f32 = 20.0;
const FILTER_FOOT: f32 = 14.0;
const CARD_W: f32 = 150.0;
const CARD_H: f32 = 112.0;
const FOUND_LINE_H: f32 = 20.0;
const FOUND_H: f32 = 48.0;
const FOUND_LABEL_TOP: f32 = 6.0;
const FOUND_PATH_TOP: f32 = 25.0;
const FOUND_PATH_H: f32 = 16.0;

impl Studio {
    /// The themes' filter by appearance (in segments) and how many it shows (`count`), from
    /// `y`. Where the gallery starts.
    fn paint_base_filter(
        &mut self,
        (pen, col): (&mut Pen<'_, '_>, &Column<'_>),
        (count, y): (usize, f32),
    ) -> f32 {
        let ds = col.ds;
        let px = |v: f32| ds.px(v);
        let labels: Vec<String> = BaseFilter::ALL.iter().map(|f| f.label()).collect();
        let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
        let width = ds::segmented_width(pen.text, &ds, &refs);
        let mid = y + px(space::LG);
        let selected = BaseFilter::ALL.iter().position(|f| *f == self.base_filter).unwrap_or(0);
        let hovered = match &self.hover {
            Some(Hit::BaseFilter(f)) => BaseFilter::ALL.iter().position(|x| x == f),
            _ => None,
        };
        let mut segs = Vec::new();
        ds::segmented_with(
            &mut Pen { layer: pen.layer, text: pen.text, icons: pen.icons, ds: &ds },
            ds::SegmentedSpec { right: col.x0 + width, mid, labels: &refs, selected, hovered },
            |i, r| segs.push((r, Hit::BaseFilter(BaseFilter::ALL[i]))),
        );
        for (r, hit) in segs {
            self.push_list_hit(r, hit);
        }
        let font = ds.ui_font(type_scale::SMALL);
        let count = pen.text.shape_line(&i18n::tr!("studio.themes_count", n = count as i64), &font);
        draw_text(
            pen.layer,
            (
                &count,
                (
                    col.x0 + col.w - count.width,
                    ds::optical_baseline(mid - px(FILTER_TEXT_UP), px(FILTER_TEXT_H), &font),
                ),
                ds.palette.text_muted,
            ),
        );
        mid + px(space::LG) + px(FILTER_FOOT)
    }

    /// General: the theme's name, then the themes to start from (a gallery, filtered by
    /// appearance).
    pub(super) fn paint_general(
        &mut self,
        (pen, col): (&mut Pen<'_, '_>, &Column<'_>),
        (input, draft): (&StudioInput, &ThemeDraft),
        y: f32,
    ) -> f32 {
        let ds = col.ds;
        let px = |v: f32| ds.px(v);
        let mut y = self.header((pen, col), y, (("name", "tag"), &t("studio.section_name")));
        y = self.group((pen, col), (y, 1), |s, pen, _, y| {
            s.paint_setting(
                pen,
                draft,
                RowAt {
                    col,
                    y,
                    id: Some(SettingId::Name),
                    label: t("studio.name"),
                    detail: Some(t("studio.name_detail")),
                    control: Control::Name,
                    reset: None,
                },
            )
        });
        y = self.header((pen, col), y, (("start", "layers"), &t("studio.section_start")));
        // The filter (and how many there are), then the gallery.
        let shown: Vec<usize> = (0..input.themes.len())
            .filter(|i| input.themes[*i].id != PREVIEW_ID && self.passes(*i))
            .collect();
        y = self.paint_base_filter((pen, col), (shown.len(), y));
        let grid = form::Grid::new(((col.x0, y), col.w), (px(CARD_W), px(CARD_H), px(space::MD)));
        for (n, i) in shown.iter().enumerate() {
            let cell = grid.cell(n);
            let theme = &input.themes[*i];
            let current = theme.id == input.current;
            let badge = current.then(|| (t("studio.in_use"), ds::Tone::Accent));
            let thumb = form::gallery_card(
                &mut Pen { layer: pen.layer, text: pen.text, icons: pen.icons, ds: &ds },
                form::GalleryCardSpec {
                    rect: cell,
                    thumb_h: 64.0,
                    title: &theme.name,
                    detail: None,
                    badge: badge.as_ref().map(|(l, tone)| (l.as_str(), *tone)),
                    selected: *i == self.base(),
                    hovered: self.hover == Some(Hit::Base(*i)),
                },
            );
            if let Some(Some(d)) = self.thumbs().get(*i) {
                paint_thumb((pen.layer, &ds), thumb, d);
            }
            self.push_list_hit(cell, Hit::Base(*i));
        }
        if !shown.is_empty() {
            self.rows_at
                .push((SettingId::Base, Rect::new((col.x0, y), (col.w, grid.height(shown.len())))));
        }
        let _ = draft;
        y + grid.height(shown.len())
    }

    /// Whether theme `i` passes the gallery's filter.
    pub(super) fn passes(&self, i: usize) -> bool {
        match self.base_filter {
            BaseFilter::All => true,
            f => match self.thumbs().get(i) {
                Some(Some(d)) => rows::dark(d) == (f == BaseFilter::Dark),
                _ => true,
            },
        }
    }

    /// Interface or syntax colors, by group: a row each (its swatch and hex, "↺").
    pub(super) fn paint_tokens(
        &mut self,
        (pen, col): (&mut Pen<'_, '_>, &Column<'_>),
        (draft, base): (&ThemeDraft, &ThemeDraft),
        (groups, mut y): (&[TokenGroup], f32),
    ) -> f32 {
        for group in groups {
            let keys: Vec<&'static str> = keys_of(group, draft).collect();
            if keys.is_empty() {
                continue;
            }
            y = self.header(
                (pen, col),
                y,
                ((group.id, group_icon(group.id)), &model::group_name(group.id)),
            );
            y = self.group((pen, col), (y, keys.len()), |s, pen, n, y| {
                let key = keys[n];
                let reset =
                    (draft.get(key) != base.get(key)).then(|| Hit::ResetToken(key.to_owned()));
                s.paint_setting(
                    pen,
                    draft,
                    RowAt {
                        col,
                        y,
                        id: Some(SettingId::Token(key)),
                        label: model::token_name(key),
                        detail: Some(model::token_detail(key)),
                        control: Control::Swatch(key.to_owned()),
                        reset,
                    },
                )
            });
        }
        y
    }

    /// The backdrop under the windows over the editor: its color, how it shows the window
    /// behind, how much of the color, how far it blurs (seen at once on the studio's own
    /// dialogs and every overlay).
    pub(super) fn paint_backdrop(
        &mut self,
        (pen, col): (&mut Pen<'_, '_>, &Column<'_>),
        (draft, base): (&ThemeDraft, &ThemeDraft),
        y: f32,
    ) -> f32 {
        let name = model::group_name("backdrop");
        let y = self.header((pen, col), y, (("backdrop", "layers"), &name));
        let key = theming::studio::BACKDROP_COLOR;
        self.group((pen, col), (y, 1 + BackdropRow::ALL.len()), |s, pen, n, y| {
            let at = match n.checked_sub(1).and_then(|i| BackdropRow::ALL.get(i)) {
                None => RowAt {
                    col,
                    y,
                    id: Some(SettingId::BackdropColor),
                    label: t("studio.backdrop_color"),
                    detail: Some(t("studio.backdrop_color_detail")),
                    control: Control::Swatch(key.to_owned()),
                    reset: (draft.get(key) != base.get(key))
                        .then(|| Hit::ResetToken(key.to_owned())),
                },
                Some(row) => {
                    let r = Row::Backdrop(*row);
                    RowAt {
                        col,
                        y,
                        id: Some(SettingId::Backdrop(*row)),
                        label: r.label(draft),
                        detail: r.detail(draft),
                        control: if r.is_slider(draft) {
                            Control::Slider(r)
                        } else {
                            Control::Segmented(r)
                        },
                        reset: rows::differs(r, draft, base).then_some(Hit::ResetRow(r)),
                    }
                }
            };
            s.paint_setting(pen, draft, at)
        })
    }

    /// The floating panels' glass (the menu drawer's): opaque or glass, the panel's opacity,
    /// how far it blurs (seen on the preview's dialog).
    pub(super) fn paint_floating(
        &mut self,
        (pen, col): (&mut Pen<'_, '_>, &Column<'_>),
        (draft, base): (&ThemeDraft, &ThemeDraft),
        y: f32,
    ) -> f32 {
        let name = model::group_name("floating");
        let y = self.header((pen, col), y, (("floating", "menu"), &name));
        self.group((pen, col), (y, FloatingRow::ALL.len()), |s, pen, n, y| {
            let r = Row::Floating(FloatingRow::ALL[n]);
            let at = RowAt {
                col,
                y,
                id: Some(SettingId::Floating(FloatingRow::ALL[n])),
                label: r.label(draft),
                detail: r.detail(draft),
                control: if r.is_slider(draft) {
                    Control::Slider(r)
                } else {
                    Control::Segmented(r)
                },
                reset: rows::differs(r, draft, base).then_some(Hit::ResetRow(r)),
            };
            s.paint_setting(pen, draft, at)
        })
    }

    /// The caret: its shape, then how it moves.
    pub(super) fn paint_caret(
        &mut self,
        (pen, col): (&mut Pen<'_, '_>, &Column<'_>),
        (draft, base): (&ThemeDraft, &ThemeDraft),
        mut y: f32,
    ) -> f32 {
        for (group, caret_rows) in CARET {
            let icon = if *group == "shape" { "pen.text-cursor" } else { "play" };
            y = self.header((pen, col), y, ((group, icon), &model::group_name(group)));
            y = self.group((pen, col), (y, caret_rows.len()), |s, pen, n, y| {
                let row = Row::Caret(caret_rows[n]);
                let control = if row.is_slider(draft) {
                    Control::Slider(row)
                } else {
                    Control::Segmented(row)
                };
                s.paint_setting(
                    pen,
                    draft,
                    RowAt {
                        col,
                        y,
                        id: Some(SettingId::Caret(caret_rows[n])),
                        label: row.label(draft),
                        detail: row.detail(draft),
                        control,
                        reset: rows::differs(row, draft, base).then_some(Hit::ResetRow(row)),
                    },
                )
            });
        }
        y
    }

    /// The theme's own settings, a row each.
    pub(crate) fn paint_options(
        &mut self,
        (pen, col): (&mut Pen<'_, '_>, &Column<'_>),
        (draft, base): (&ThemeDraft, &ThemeDraft),
        y: f32,
    ) -> f32 {
        use theming::options::OptionKind;
        let y = self.header((pen, col), y, (("options", "gear"), &t("studio.section_options")));
        self.group((pen, col), (y, draft.options.len()), |s, pen, n, y| {
            let row = Row::Option(n);
            let control = match draft.options[n].kind {
                OptionKind::Toggle => Control::Switch(row),
                OptionKind::Choice(_) => Control::Segmented(row),
                OptionKind::Slider { .. } => Control::Slider(row),
                OptionKind::Color { .. } => {
                    Control::Swatch(theming::studio::option_color_key(&draft.options[n].id))
                }
            };
            s.paint_setting(
                pen,
                draft,
                RowAt {
                    col,
                    y,
                    id: Some(SettingId::Option(n)),
                    label: row.label(draft),
                    detail: None,
                    control,
                    reset: rows::differs(row, draft, base).then_some(Hit::ResetRow(row)),
                },
            )
        })
    }

    /// What the search found, across every category: a row each (its name, where it is),
    /// a click shows it.
    pub(super) fn paint_found(
        &mut self,
        (pen, col): (&mut Pen<'_, '_>, &Column<'_>),
        (input, draft): (&StudioInput, &ThemeDraft),
        y: f32,
    ) -> f32 {
        let ds = &col.ds;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let entries = model::catalog(draft, input, false);
        let found = model::search(&entries, self.query.text());
        let title = i18n::tr!("studio.found", n = found.len() as i64);
        let mut y = ds::section_title(
            &mut Pen { layer: pen.layer, text: pen.text, icons: pen.icons, ds },
            (col.x0, y),
            (&title, None),
        ) + px(space::LG);
        if found.is_empty() {
            let font = ds.ui_font(type_scale::SECONDARY);
            let shaped = pen.text.shape_line(&t("studio.found_none"), &font);
            draw_text(
                pen.layer,
                (&shaped, (col.x0, ds::optical_baseline(y, px(FOUND_LINE_H), &font)), p.text_muted),
            );
            return y + px(FOUND_LINE_H);
        }
        let h = px(FOUND_H);
        let label_font = ds.ui_font(type_scale::FIELD);
        let small = ds.ui_font(type_scale::SMALL);
        let rows: Vec<(String, String)> = found
            .iter()
            .map(|e| (e.label.clone(), format!("{} › {}", e.category.label(), e.group)))
            .collect();
        y = self.group((pen, col), (y, rows.len()), |s, pen, n, y| {
            let r = Rect::new((col.x0, y), (col.w, h));
            ds::RowHighlight::new(false, s.hover == Some(Hit::Found(n)))
                .hover(ds::HoverFill::Faint(FOUND_HOVER))
                .paint(pen.layer, ds, r);
            let x = col.x0 + px(form::ROW_PAD);
            let (label, place) = &rows[n];
            let shaped = pen.text.shape_line(label, &label_font);
            draw_text(
                pen.layer,
                (
                    &shaped,
                    (
                        x,
                        ds::optical_baseline(
                            y + px(FOUND_LABEL_TOP),
                            px(FOUND_LINE_H),
                            &label_font,
                        ),
                    ),
                    p.text,
                ),
            );
            let shaped = pen.text.shape_line(place, &small);
            draw_text(
                pen.layer,
                (
                    &shaped,
                    (x, ds::optical_baseline(y + px(FOUND_PATH_TOP), px(FOUND_PATH_H), &small)),
                    p.text_muted,
                ),
            );
            s.push_list_hit(r, Hit::Found(n));
            y + h
        });
        y
    }
}
