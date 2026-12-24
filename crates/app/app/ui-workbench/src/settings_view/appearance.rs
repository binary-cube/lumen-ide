//! Appearance, icons and language: the theme cards and their previews, the icon sets, the
//! languages.

use super::*;
use crate::ds::radius;
use crate::ds::space;
use ui_components::ds::Pen;
use ui_components::ds::type_scale;

/// The appearance pages (logical pixels): a row's middle below its top, between choices,
/// between sections, between cards, an icon set's card, below the cards; a theme's card (its
/// texts' height, their start, the kind's room and its top), the "follow the system" row's
/// middle, the switch lifted over its label; a card's border when chosen (its hover's, of the
/// muted color), its texts (their room kept, the name and the detail above its bottom).
const ROW_MID: f32 = 34.0;
const CHOICE_GAP: f32 = 10.0;
const SECTION_GAP: f32 = 16.0;
const CARD_GAP: f32 = 14.0;
const SET_CARD_H: f32 = 108.0;
const CARDS_FOOT: f32 = 32.0;
const THEME_TEXT_H: f32 = 40.0;
const THEME_TEXT_X: f32 = 14.0;
const KIND_ROOM: f32 = 36.0;
const KIND_TOP: f32 = 22.0;
const FOLLOW_MID: f32 = 18.0;
const SWITCH_LIFT: f32 = 6.0;
const CHOSEN_EDGE: f32 = 2.0;
const HOVER_EDGE: f32 = 0.6;
const CARD_TEXT_ROOM: f32 = 32.0;
const NAME_UP: f32 = 36.0;
const ABOUT_UP: f32 = 15.0;
/// A set's samples (logical pixels): an icon, below the card's top, between icons; a file's
/// icon and its top.
const SAMPLE_ICON: f32 = 22.0;
const SAMPLE_TOP: f32 = 18.0;
const SAMPLE_GAP: f32 = 14.0;
const FILE_SAMPLE_ICON: f32 = 20.0;
const FILE_SAMPLE_TOP: f32 = 19.0;
/// A theme's preview (logical pixels): its editor (its left, the room it leaves, its
/// corners), a window's dot (its side, its place from the left), a mark's corners, a line of
/// code (its start, its height, the gap after it, its ink).
const PREVIEW_LEFT: f32 = 18.0;
const PREVIEW_ROOM: f32 = 26.0;
const EDITOR_RADIUS: f32 = 5.0;
const DOT: f32 = 6.0;
const DOT_X: f32 = 6.0;
const MARK_RADIUS: f32 = 2.0;
const LINE_X: f32 = 10.0;
const LINE_H: f32 = 4.0;
const LINE_GAP: f32 = 6.0;
const LINE_INK: f32 = 0.9;

impl SettingsView {
    /// The Language section: the interface's languages, as choices.
    pub(super) fn paint_languages(
        &mut self,
        model: &SettingsModel,
        area: SectionArea<'_, '_>,
        title: &str,
    ) {
        let SectionArea { layer, text, icons, ctx, x0, top, .. } = area;
        let y = ds::section_title(
            &mut Pen { layer, text, icons, ds: ctx },
            (x0, top),
            (title, Some(&i18n::t("settings.language_detail"))),
        );
        let mid = y + ctx.px(ROW_MID);
        let mut x = x0;
        for (code, name) in &model.languages {
            let hovered = self.hover == Some(SettingsAction::SelectLanguage(code.clone()));
            let r = ds::choice(
                &mut Pen { layer, text, icons, ds: ctx },
                ds::ChoiceSpec {
                    x,
                    mid,
                    label: name,
                    selected: *code == model.current_language,
                    hovered,
                },
            );
            self.languages.push((r, code.clone()));
            x = r.max_x() + ctx.px(CHOICE_GAP);
        }
        if let (Some(first), Some(last)) = (self.languages.first(), self.languages.last()) {
            let (a, b) = (first.0, last.0);
            self.anchors.push((
                "language",
                Rect::new((a.min_x(), a.min_y()), (b.max_x() - a.min_x(), a.size.height)),
            ));
        }
    }

    /// The Appearance section: the title with All / Dark / Light beside it, then the
    /// theme cards.
    pub(super) fn paint_appearance(&mut self, model: &SettingsModel, area: SectionArea<'_, '_>) {
        let SectionArea { layer, text, icons, ctx, x0, top: title_top, width } = area;
        let mut y = ds::section_title(
            &mut Pen { layer, text, icons, ds: ctx },
            (x0, title_top),
            (&i18n::t("settings.theme"), Some(&i18n::t("settings.theme_detail"))),
        );
        // All / Dark / Light, beside the title.
        let labels = ThemeFilter::ALL.map(ThemeFilter::label);
        let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
        let selected = ThemeFilter::ALL.iter().position(|f| *f == self.theme_filter);
        self.filter_rects = ds::segmented(
            &mut Pen { layer, text, icons, ds: ctx },
            ds::SegmentedSpec {
                right: x0 + width,
                mid: (title_top + y) / 2.0,
                labels: &labels,
                selected: selected.unwrap_or(0),
                hovered: self.filter_hover,
            },
        );
        y += ctx.px(SECTION_GAP);
        self.paint_theme_cards(model, SectionArea { layer, text, icons, ctx, x0, top: y, width });
    }

    /// The "Icons" section: the icon sets, each a card drawing a few icons in its style.
    pub(super) fn paint_icon_sets(&mut self, model: &SettingsModel, area: SectionArea<'_, '_>) {
        let SectionArea { layer, text, icons, ctx, x0, top, width } = area;
        let px = |v: f32| ctx.px(v);
        let y = ds::section_title(
            &mut Pen { layer, text, icons, ds: ctx },
            (x0, top),
            (&i18n::t("settings.icons"), Some(&i18n::t("settings.icons_detail"))),
        ) + px(space::LG);
        let cols = GRID_COLUMNS;
        let gap = px(CARD_GAP);
        let card_w = ((width - gap * (cols - 1) as f32) / cols as f32).floor();
        let card_h = px(SET_CARD_H);
        let font = ctx.ui_font(type_scale::BODY);
        let small = ctx.ui_font(type_scale::SECONDARY);
        for (i, choice) in model.icon_looks.iter().enumerate() {
            let look = choice.look;
            let (c, r) = (i % cols, i / cols);
            let card = Rect::new(
                (x0 + c as f32 * (card_w + gap), y + r as f32 * (card_h + gap)),
                (card_w, card_h),
            );
            let selected = look == model.icon_look;
            let hovered = self.hover == Some(SettingsAction::SelectIcons(look));
            paint_card_frame((layer, ctx), card, (selected, hovered));
            paint_icon_sample((layer, icons, ctx), card, (look, selected));
            paint_card_texts(
                (layer, text, ctx),
                card,
                ((&choice.name, &choice.detail), (&font, &small)),
            );
            self.icon_cards.push((card, look));
        }
        if let (Some((first, _)), Some((last, _))) =
            (self.icon_cards.first(), self.icon_cards.last())
        {
            let area =
                Rect::new((first.min_x(), first.min_y()), (width, last.max_y() - first.min_y()));
            self.anchors.push(("icons", area));
        }
        if model.file_icon_sets.len() > 1 {
            let top = self.icon_cards.last().map_or(y, |(r, _)| r.max_y()) + px(CARDS_FOOT);
            self.paint_file_icon_sets(
                model,
                SectionArea { layer, text, icons, ctx, x0, top, width },
            );
        }
    }

    /// The file icons: ours (by language) or a set's (colored), each card with a preview of
    /// a few files and folders.
    pub(super) fn paint_file_icon_sets(
        &mut self,
        model: &SettingsModel,
        area: SectionArea<'_, '_>,
    ) {
        let SectionArea { layer, text, icons, ctx, x0, top, width } = area;
        let px = |v: f32| ctx.px(v);
        let y = ds::section_title(
            &mut Pen { layer, text, icons, ds: ctx },
            (x0, top),
            (&i18n::t("settings.file_icons"), Some(&i18n::t("settings.file_icons_detail"))),
        ) + px(space::LG);
        let cols = GRID_COLUMNS;
        let gap = px(CARD_GAP);
        let card_w = ((width - gap * (cols - 1) as f32) / cols as f32).floor();
        let card_h = px(SET_CARD_H);
        let font = ctx.ui_font(type_scale::BODY);
        let small = ctx.ui_font(type_scale::SECONDARY);
        for (i, choice) in model.file_icon_sets.iter().enumerate() {
            let (c, r) = (i % cols, i / cols);
            let card = Rect::new(
                (x0 + c as f32 * (card_w + gap), y + r as f32 * (card_h + gap)),
                (card_w, card_h),
            );
            let selected = choice.set == model.file_icon_set;
            let hovered = self.hover == Some(SettingsAction::SelectFileIcons(choice.set));
            paint_card_frame((layer, ctx), card, (selected, hovered));
            paint_file_sample((layer, icons, ctx), card, (choice.set, &model.icon_samples));
            paint_card_texts(
                (layer, text, ctx),
                card,
                ((&choice.name, &choice.detail), (&font, &small)),
            );
            self.file_icon_cards.push((card, choice.set));
        }
    }

    pub(super) fn paint_theme_cards(&mut self, model: &SettingsModel, area: SectionArea<'_, '_>) {
        let SectionArea { layer, text, icons, ctx, x0, top, width } = area;
        let palette = ctx.palette;
        let px = |v: f32| ctx.px(v);
        let font = ctx.ui_font(type_scale::BODY);
        let cols = GRID_COLUMNS;
        let gap = px(CARD_GAP);
        let card_w = ((width - gap * (cols - 1) as f32) / cols as f32).floor();
        let preview_h = (card_w * 0.52).round();
        let card_h = preview_h + px(THEME_TEXT_H);
        let shown: Vec<&ThemeOption> =
            model.themes.iter().filter(|t| self.theme_filter.keeps(t)).collect();
        for (i, theme) in shown.iter().enumerate() {
            let (c, r) = (i % cols, i / cols);
            let card = Rect::new(
                (x0 + c as f32 * (card_w + gap), top + r as f32 * (card_h + gap)),
                (card_w, card_h),
            );
            let selected = theme.id == model.current_theme;
            let hovered = self.hover == Some(SettingsAction::SelectTheme(theme.id.clone()));
            paint_card_frame((layer, ctx), card, (selected, hovered));
            let preview = Rect::new(
                (card.min_x() + px(space::SM), card.min_y() + px(space::SM)),
                (card.size.width - px(space::LG), preview_h),
            );
            paint_preview(layer, preview, (&theme.preview, ctx.scale));
            let row = Rect::new(
                (card.min_x(), preview.max_y()),
                (card.size.width, card.max_y() - preview.max_y()),
            );
            let kind = i18n::t(if theme.dark { "settings.dark" } else { "settings.light" });
            // The name, as much as fits beside its kind.
            let kind_w =
                text.shape_line(&kind, &ctx.ui_font(type_scale::LABEL)).width + px(KIND_ROOM);
            let room = (card.size.width - px(THEME_TEXT_X) - kind_w).max(0.0);
            let name = ds::ellipsize(text, (&theme.name, &font), room);
            let label = text.shape_line(&name, &font);
            let baseline = ds::optical_baseline(row.min_y(), row.size.height, &font);
            draw_text(
                layer,
                (&label, (card.min_x() + px(THEME_TEXT_X), baseline), ctx.fade(palette.text)),
            );
            ds::Badge::new(&kind).tone(ds::Tone::Neutral).paint_right(
                &mut Pen { layer, text, icons, ds: ctx },
                card.max_x() - px(space::MD),
                row.min_y() + row.size.height / 2.0,
            );
            if selected {
                ds::Badge::new("✓").tone(ds::Tone::Accent).paint_right(
                    &mut Pen { layer, text, icons, ds: ctx },
                    card.max_x() - px(space::MD),
                    card.min_y() + px(KIND_TOP),
                );
            }
            self.cards.push((card, theme.id.clone()));
        }
        let rows = shown.len().div_ceil(cols) as f32;
        let mid = top + rows * (card_h + gap) + px(FOLLOW_MID);
        self.paint_follow_and_studio(
            model,
            SectionArea { layer, text, icons, ctx, x0, top: mid, width },
        );
    }

    /// Following the system's theme: its switch and text; then the theme configurator (a
    /// custom theme, starting from the current one) while it's there. Its switch's middle is
    /// the area's `top`.
    fn paint_follow_and_studio(&mut self, model: &SettingsModel, area: SectionArea<'_, '_>) {
        let SectionArea { layer, text, icons, ctx, x0, top: mid, .. } = area;
        let palette = ctx.palette;
        let px = |v: f32| ctx.px(v);
        let font = ctx.ui_font(type_scale::BODY);
        let hovered = self.hover == Some(SettingsAction::ToggleFollowSystem);
        let switch = ds::switch((layer, ctx), (x0, mid), (model.follow_system, hovered));
        let label = text.shape_line(&i18n::t("settings.follow_system"), &font);
        draw_text(
            layer,
            (
                &label,
                (
                    switch.max_x() + px(space::MD),
                    ds::optical_baseline(switch.min_y(), switch.size.height, &font),
                ),
                ctx.fade(palette.text),
            ),
        );
        if let (Some(first), Some(last)) = (self.cards.first(), self.cards.last()) {
            let (a, b) = (first.0, last.0);
            self.anchors.push((
                "theme",
                Rect::new((a.min_x(), a.min_y()), (b.max_x() - a.min_x(), b.max_y() - a.min_y())),
            ));
        }
        self.toggle = Rect::new(
            (x0, switch.min_y() - px(SWITCH_LIFT)),
            (switch.size.width + px(space::MD) + label.width, switch.size.height + px(space::MD)),
        );
        self.anchors.push(("follow", self.toggle));
        // The theme configurator: a custom theme, starting from the current one.
        if !workbench_model::presence::command(workbench_model::THEME_STUDIO) {
            self.studio = Rect::default();
            return;
        }
        let mid = self.toggle.max_y() + px(ROW_MID);
        let hovered = self.hover == Some(SettingsAction::OpenThemeStudio);
        self.studio = ds::choice(
            &mut Pen { layer, text, icons, ds: ctx },
            ds::ChoiceSpec {
                x: x0,
                mid,
                label: &i18n::t("settings.theme_studio"),
                selected: false,
                hovered,
            },
        );
    }
}

/// A card's frame: its accent's border while it's chosen, a muted one under the mouse.
fn paint_card_frame(
    (layer, ctx): (&mut Layer, &Ctx<'_>),
    card: Rect,
    (selected, hovered): (bool, bool),
) {
    let palette = ctx.palette;
    let px = |v: f32| ctx.px(v);
    let (border, line) = if selected {
        (palette.accent, px(CHOSEN_EDGE))
    } else if hovered {
        (palette.text_muted.with_alpha(HOVER_EDGE), ctx.line())
    } else {
        (palette.border, ctx.line())
    };
    layer.quad(
        Quad::filled(card, ctx.fade(palette.popup_background))
            .rounded(px(radius::LG))
            .bordered(line, ctx.fade(border)),
    );
}

/// A card's name and, under it, muted, what it is.
fn paint_card_texts(
    (layer, text, ctx): (&mut Layer, &mut TextSystem, &Ctx<'_>),
    card: Rect,
    ((name, detail), (font, small)): ((&str, &str), (&text_layout::Font, &text_layout::Font)),
) {
    let palette = ctx.palette;
    let px = |v: f32| ctx.px(v);
    let name = ds::ellipsize(text, (name, font), card.size.width - px(CARD_TEXT_ROOM));
    let name = text.shape_line(&name, font);
    draw_text(
        layer,
        (&name, (card.min_x() + px(space::LG), card.max_y() - px(NAME_UP)), ctx.fade(palette.text)),
    );
    let about = ds::ellipsize(text, (detail, small), card.size.width - px(CARD_TEXT_ROOM));
    let about = text.shape_line(&about, small);
    draw_text(
        layer,
        (
            &about,
            (card.min_x() + px(space::LG), card.max_y() - px(ABOUT_UP)),
            ctx.fade(palette.text_muted),
        ),
    );
}

/// An icon set's sample, drawn in its style (in the accent while it's chosen).
fn paint_icon_sample(
    (layer, icons, ctx): (&mut Layer, &icons::Icons, &Ctx<'_>),
    card: Rect,
    (look, selected): (icons::IconLook, bool),
) {
    let palette = ctx.palette;
    let px = |v: f32| ctx.px(v);
    const SAMPLE: &[&str] =
        &["folder", "file-code", "search", "git-branch", "terminal", "palette", "pin"];
    let size = px(SAMPLE_ICON);
    let mut x = card.min_x() + px(space::LG);
    for name in SAMPLE {
        let Some(id) = icons.id(name) else { continue };
        if x + size > card.max_x() - px(space::MD) {
            break;
        }
        let key = icons.key_in(id, size as u16, look);
        layer.glyphs.push(render_api::GlyphInstance {
            key,
            origin: kernel::Point::new(x.round(), (card.min_y() + px(SAMPLE_TOP) + size).round()),
            color: ctx.fade(if selected { palette.accent } else { palette.text }),
        });
        x += size + px(SAMPLE_GAP);
    }
}

/// A file icon set's sample: the folders then the files, as the set (or ours) draws them.
fn paint_file_sample(
    (layer, icons, ctx): (&mut Layer, &icons::Icons, &Ctx<'_>),
    card: Rect,
    (set, samples): (Option<u8>, &[(String, &'static str, String)]),
) {
    let palette = ctx.palette;
    let px = |v: f32| ctx.px(v);
    // A few folders, then the files the languages show there (name, icon, language).
    const FOLDERS: &[&str] = &["src", "tests"];
    let ours = |name: &str, tint: icons::Tint| (icons.id_or_file(name), palette.tint(&tint));
    let sample = FOLDERS
        .iter()
        .map(|f| match set.and_then(|s| icons.folder_icon_in(s, f, false)) {
            Some(id) => (id, palette.tint(&icons::Tint::Own)),
            None => ours("folder", icons::Tint::Folder),
        })
        .chain(samples.iter().map(|(name, icon, language)| {
            match set.and_then(|s| icons.file_icon_in(s, name, language)) {
                Some(id) => (id, palette.tint(&icons::Tint::Own)),
                None => ours(icon, icons::Tint::Language(language.clone())),
            }
        }));
    let size = px(FILE_SAMPLE_ICON);
    let mut x = card.min_x() + px(space::LG);
    for (id, color) in sample {
        if x + size > card.max_x() - px(space::MD) {
            break;
        }
        layer.glyphs.push(render_api::GlyphInstance {
            key: icons.key(id, size as u16),
            origin: kernel::Point::new(
                x.round(),
                (card.min_y() + px(FILE_SAMPLE_TOP) + size).round(),
            ),
            color: ctx.fade(color),
        });
        x += size + px(space::MD);
    }
}

/// Mini editor in the theme's colors: the window, the editor card, a few "code rows".
pub(super) fn paint_preview(layer: &mut Layer, r: Rect, (t, scale): (&ThemePreview, f32)) {
    let px = |v: f32| (v * scale).round();
    layer.quad(Quad::filled(r, t.window).rounded(px(radius::SM)));
    let editor = Rect::new(
        (r.min_x() + px(PREVIEW_LEFT), r.min_y() + px(space::SM)),
        (r.size.width - px(PREVIEW_ROOM), r.size.height - px(space::LG)),
    );
    layer.quad(Quad::filled(editor, t.editor).rounded(px(EDITOR_RADIUS)));
    layer.quad(
        Quad::filled(
            Rect::new((r.min_x() + px(DOT_X), r.min_y() + px(space::SM)), (px(DOT), px(DOT))),
            t.accent,
        )
        .rounded(px(MARK_RADIUS)),
    );
    let rows: [&[(f32, Rgba)]; 5] = [
        &[(0.18, t.keyword), (0.30, t.text)],
        &[(0.10, t.text), (0.22, t.keyword), (0.18, t.string)],
        &[(0.10, t.text), (0.40, t.string)],
        &[(0.16, t.keyword), (0.12, t.accent)],
        &[(0.24, t.text)],
    ];
    let line_h = ((editor.size.height - px(space::MD)) / rows.len() as f32).floor();
    for (i, row) in rows.iter().enumerate() {
        let mut x = editor.min_x() + px(LINE_X);
        let y = editor.min_y() + px(space::SM) + i as f32 * line_h;
        for &(w, color) in row.iter() {
            let width = (editor.size.width * w).round();
            layer.quad(
                Quad::filled(Rect::new((x, y), (width, px(LINE_H))), color.with_alpha(LINE_INK))
                    .rounded(px(MARK_RADIUS)),
            );
            x += width + px(LINE_GAP);
        }
    }
}
