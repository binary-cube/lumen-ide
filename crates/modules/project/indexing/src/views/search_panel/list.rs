//! The list (the sections, the rows, their scrollbar) and the footer.

use super::*;
use ui_components::ds::Pen;
use ui_components::ds::space;
use ui_components::ds::{ButtonKind, ButtonSpec, Tone};

/// "Clear recent searches" (logical pixels): its place from the panel's right, below its
/// header's top. The footer's "enable" link's hit, begun this much before its text.
const CLEAR_RIGHT: f32 = 22.0;
const CLEAR_TOP: f32 = 2.0;
const ENABLE_LEAD: f32 = 6.0;

impl ProjectSearch {
    /// "Clear all" at the right of the recent searches' header (`top`): a quiet link,
    /// lit under the mouse.
    fn paint_clear_all(
        &mut self,
        (layer, text): (&mut Layer, &mut TextSystem),
        (f, fonts): (&Frame<'_>, &Fonts),
        top: f32,
    ) {
        let ctx = &f.ctx;
        let px = |v: f32| ctx.px(v);
        let shaped = text.shape_line(&t("search.clear_recent"), &fonts.small);
        let right = f.panel.max_x() - px(CLEAR_RIGHT);
        let pad = px(space::SM);
        let area = Rect::new(
            (right - shaped.width - pad, top + px(CLEAR_TOP)),
            (shaped.width + pad * 2.0, f.header_h - px(space::XS)),
        );
        let label = t("search.clear_recent");
        // Forgetting them all: in the danger color under the mouse.
        let spec = ButtonSpec::new(ButtonKind::Ghost)
            .label(&label)
            .rest_tone(Tone::Neutral)
            .hover_content_tone(Tone::Danger)
            .hovered(self.clear_hover);
        ds::button(&mut Pen { layer, text, icons: f.icons, ds: ctx }, area, spec);
        self.clear_all = area;
    }

    /// What the list is made of now (the panel's lists, what's shown, the query).
    pub(super) fn listed(&self) -> results::Listed<'_> {
        results::Listed {
            recent: &self.recent,
            named: &self.named,
            folders: &self.folders,
            results: &self.results,
            showing: (self.showing_recent(), self.listing),
            query: self.input.text(),
            generation: self.listed,
        }
    }

    /// The list's source as it is now (`drawn`: what rows are drawn with, while painting).
    pub(super) fn source<'a>(&'a self, drawn: Option<results::Drawn<'a>>) -> results::Results<'a> {
        let chosen = self.showing_recent().then_some(self.selected);
        results::Results {
            lines: &self.lines,
            listed: self.listed(),
            drawn,
            forget: (chosen, self.hover, self.forget_hover.is_some()),
        }
    }

    /// The list's lines as it would draw them now: each one's label, whether it's a title,
    /// its subtitle and its tags (a test's view of the rows).
    #[cfg(test)]
    pub(crate) fn shown_lines(&mut self) -> Vec<(String, bool, Option<String>, usize)> {
        use ui_components::list_view::{ListSource, RowKind};
        let mut lines = std::mem::take(&mut self.lines);
        lines.follow(&self.listed());
        self.lines = lines;
        let source = self.source(None);
        (0..source.len())
            .map(|n| {
                let row = source.row(n);
                let title = row.kind == RowKind::Header;
                (
                    row.label.to_owned(),
                    title,
                    row.subtitle.map(str::to_owned),
                    row.tags.iter().count(),
                )
            })
            .collect()
    }

    /// The list (the sections' titles, the rows, their scrollbar) in `list`: the shared one,
    /// at the panel's opacity, the row chosen by the panel's keys lit and kept in view.
    pub(super) fn paint_list(
        &mut self,
        (text, scene): (&mut TextSystem, &mut Scene),
        (f, fonts): (&Frame<'_>, &Fonts),
        (list, file_icon): (Rect, FileIconOf<'_>),
    ) {
        let ctx = &f.ctx;
        let area = Rect::new(
            (list.min_x(), list.min_y() + ctx.px(space::SM)),
            (list.size.width, (list.size.height - ctx.px(space::SM) * 2.0).max(0.0)),
        );
        let mut lines = std::mem::take(&mut self.lines);
        lines.follow(&self.listed());
        self.lines = lines;
        if let Some(n) = self.lines.line_of(self.selected) {
            if self.list.0.chosen() != Some(&n) {
                self.list.0.choose(n);
            }
            if std::mem::take(&mut self.revealing) {
                self.list.0.reveal_later(n);
            }
        }
        self.list.0.cursor_mut().follow_focus(true);
        self.list.0.set_opacity(ctx.opacity);
        let drawn = results::Drawn {
            file_icon,
            search: f.icons.id("search"),
            folder: f.icons.id("folder"),
            accent: ctx.palette.accent,
            muted: ctx.palette.text_muted,
        };
        // The list taken out while it paints over the panel's lists (they stay borrowed).
        let mut list = std::mem::take(&mut self.list);
        let source = self.source(Some(drawn));
        let mut pen = ds::ScenePen { scene, text, icons: f.icons, ds: ctx };
        list.0.paint(&mut pen, (area, &source));
        self.list = list;
        self.list_area = area;
        if f.recent {
            let layer = scene.push_layer(Some(f.panel));
            self.paint_clear_all((layer, text), (f, fonts), area.min_y());
        }
    }

    /// How many results there are (still searching, capped), when there's a search to count.
    fn results_label(&self, f: &Frame<'_>) -> Option<String> {
        let exact = self.exact.filter(|_| !f.recent);
        if exact.is_none() && (f.recent || f.count + f.folders == 0) {
            return None;
        }
        let count = f.count + f.folders;
        Some(match exact {
            Some(ExactState { done: false, .. }) => tr!("search.searching_count", count = count),
            Some(ExactState { capped: true, .. }) => tr!("search.results_capped", count = count),
            _ => tr!("search.results", count = count),
        })
    }

    /// The footer: the keys on the left; on the right the search mode or its action.
    pub(super) fn paint_footer(
        &mut self,
        mode: &SearchMode,
        (text, scene): (&mut TextSystem, &mut Scene),
        (f, fonts): (&Frame<'_>, &Fonts),
    ) {
        let (ctx, p, palette) = (&f.ctx, f.panel, f.ctx.palette);
        let px = |v: f32| ctx.px(v);
        let (footer_h, small) = (f.footer_h, &fonts.small);
        let foot = Rect::new((p.min_x(), p.max_y() - footer_h), (p.size.width, footer_h));
        let foot_layer = scene.push_layer(Some(p));
        let (choose, open) = (t("keys.choose"), t("keys.open"));
        // While the folders suggested show, esc closes their list first.
        let close = if self.has_suggestions() { t("search.close_list") } else { t("keys.close") };
        // Tab goes between the search's field and the folder's: named for where it goes.
        let (take, tab) = if self.in_scope {
            (t("search.take_folder"), t("search.back_to_search"))
        } else if self.in_mask || self.in_replace {
            (open, t("search.back_to_search"))
        } else if self.replace_open {
            (open, t("search.replace_key"))
        } else {
            (open, t("search.folder_key"))
        };
        let hints: &[KeyHint<'_>] =
            &[(&["↑", "↓"], &choose), (&["↵"], &take), (&["⇥"], &tab), (&["esc"], &close)];
        let right =
            ds::footer(&mut Pen { layer: foot_layer, text, icons: f.icons, ds: ctx }, foot, hints);
        let mid = foot.min_y() + footer_h / 2.0;
        // The number of results, after the keys.
        if let Some(label) = self.results_label(f) {
            let shaped = text.shape_line(&label, small);
            let x = foot.min_x() + foot.size.width * 0.5 - shaped.width / 2.0;
            draw_text(
                foot_layer,
                (
                    &shaped,
                    (x.round(), ds::optical_baseline(foot.min_y(), footer_h, small)),
                    ctx.fade(palette.text_muted),
                ),
            );
        }
        // The mode as a badge; lexical (or failed), the action that turns semantic on.
        let (label, tone) = match mode {
            SearchMode::Semantic => (t("search.semantic"), Tone::Accent),
            SearchMode::Downloading(got, total) => (
                tr!("search.downloading", got = got >> 20, total = (*total).max(1) >> 20),
                Tone::Neutral,
            ),
            SearchMode::Loading | SearchMode::Standby => {
                (t("settings.semantic_loading"), Tone::Neutral)
            }
            SearchMode::Lexical | SearchMode::Failed(_) => {
                let key = if matches!(mode, SearchMode::Failed(_)) {
                    "search.failed"
                } else {
                    "search.enable_semantic"
                };
                let shaped = text.shape_line(&t(key), small);
                let x = right - shaped.width;
                draw_text(
                    foot_layer,
                    (
                        &shaped,
                        (x, centered_baseline(foot.min_y(), footer_h, &fonts.small_metrics)),
                        palette.accent,
                    ),
                );
                self.enable = Rect::new(
                    (x - px(ENABLE_LEAD), foot.min_y()),
                    (shaped.width + px(space::MD), footer_h),
                );
                return;
            }
        };
        let pen = &mut Pen { layer: foot_layer, text, icons: f.icons, ds: ctx };
        ds::Badge::new(&label).tone(tone).paint_right(pen, right, mid);
    }
}
