//! The diagram's bar: its tools, their tooltips and the filter.

use super::*;
use ui_components::ds::ScenePen;
use ui_components::ds::space;
use ui_components::ds::type_scale;

/// The toolbar (logical pixels): its sides' room, a button's lead before its place and the
/// room after it; the search's width and height, shown only with this much room left after
/// it; the neighbors' caption, shown only this far from the bar's end.
const BAR_PAD: f32 = 20.0;
const BUTTON_LEAD: f32 = 6.0;
const BUTTON_GAP: f32 = 10.0;
const SEARCH_W: f32 = 230.0;
const SEARCH_H: f32 = 32.0;
const SEARCH_CLEARANCE: f32 = 200.0;
const NEIGHBORS_CLEARANCE: f32 = 220.0;
/// The legend (logical pixels): an item's room besides its label, a relation's sample, an
/// item's hit beyond its label and its height.
const LEGEND_ITEM_ROOM: f32 = 40.0;
const SAMPLE_W: f32 = 26.0;
const LEGEND_HIT_ROOM: f32 = 34.0;
const LEGEND_HIT_H: f32 = 24.0;

impl RelationsView {
    pub(super) fn paint_toolbar(&mut self, pen: &mut ScenePen<'_, '_>, b: Rect, focused: bool) {
        let (icons, ds) = (pen.icons, pen.ds);
        let px = |v: f32| ds.px(v);
        let layer = pen.scene.push_layer(Some(b));
        let bar = diagram::toolbar((layer, ds), b, TOOLBAR_H);
        self.hits.push((bar, Hit::Bar));
        let mid = bar.min_y() + bar.size.height / 2.0;
        let mut x = bar.min_x() + px(BAR_PAD);
        if !self.history.is_empty() {
            let r = ds::square_button(ds, (x - px(BUTTON_LEAD), mid), ds::button_size::LARGE);
            diagram::back_button(
                Pen { layer, text: pen.text, icons, ds },
                r,
                self.hover == Some(Hit::Back),
            );
            self.hits.push((r, Hit::Back));
            self.tip(Hit::Back, r, ("relations.tip_back", Some("database.diagram_back")));
            x = r.max_x() + px(BUTTON_GAP);
        }
        x = diagram::toolbar_title(
            &mut Pen { layer, text: pen.text, icons, ds },
            (bar, x),
            &t("relations.title"),
        ) + px(space::MD);
        if let Some(request) = &self.request {
            let name = match &request.schema {
                Some(schema) => format!("{} · {schema}", request.access.name()),
                None => request.access.name(),
            };
            let badge = ds::Badge::new(&name).tone(Tone::Accent);
            x = badge.paint(&mut Pen { layer, text: pen.text, icons, ds }, x, mid).max_x()
                + px(space::LG);
        }

        let right = bar.max_x() - px(BAR_PAD);
        // The filter.
        let field_w = px(SEARCH_W);
        if x + field_w + px(SEARCH_CLEARANCE) < right {
            let f = Rect::new((x, mid - px(space::LG)), (field_w, px(SEARCH_H)));
            self.paint_filter(
                Pen { layer, text: pen.text, icons, ds },
                f,
                focused && self.typing(),
            );
            x = f.max_x() + px(space::LG);
        }
        // A table's neighbors: how far, and every table again.
        x = self.paint_neighbors(&mut Pen { layer, text: pen.text, icons, ds }, (bar, x, right));
        // The legend, on the right (as room allows): the kinds of lines drawn.
        self.paint_legend(&mut Pen { layer, text: pen.text, icons, ds }, (bar, x, right));
    }

    /// A table's neighbors (one chosen, from `x`, keeping room before `right`): whose they
    /// are, how far (the depths), every table again. Where the bar goes on.
    fn paint_neighbors(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (bar, mut x, right): (Rect, f32, f32),
    ) -> f32 {
        let ds = pen.ds;
        let (p, px) = (ds.palette, |v: f32| ds.px(v));
        let small = ds.ui_font(type_scale::LABEL);
        let mid = bar.min_y() + bar.size.height / 2.0;
        let Some(name) = self
            .focus
            .and_then(|f| self.graph.as_ref()?.tables.get(f))
            .map(|t| t.table().name.clone())
        else {
            return x;
        };
        {
            let caption = pen.text.shape_line(&tr!("relations.neighbors_of", table = name), &small);
            if x + caption.width < right - px(NEIGHBORS_CLEARANCE) {
                draw_text(
                    pen.layer,
                    (
                        &caption,
                        (x, ds::optical_baseline(bar.min_y(), bar.size.height, &small)),
                        p.text_muted,
                    ),
                );
                x += caption.width + px(BUTTON_GAP);
            }
            let labels: Vec<String> = DEPTHS.iter().map(ToString::to_string).collect();
            let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
            let width = ds::segmented_width(pen.text, ds, &labels);
            let hovered = match self.hover {
                Some(Hit::Depth(d)) => DEPTHS.iter().position(|&x| x == d),
                _ => None,
            };
            let selected = DEPTHS.iter().position(|&d| d == self.depth).unwrap_or(0);
            let spec =
                ds::SegmentedSpec { right: x + width, mid, labels: &labels, selected, hovered };
            for (seg, d) in ds::segmented(&mut pen.lend(), spec).into_iter().zip(DEPTHS) {
                self.hits.push((seg, Hit::Depth(d)));
                let tip = Tip::new(seg, tr!("relations.tip_depth", count = d));
                self.tips.push((Hit::Depth(d), tip));
            }
            x += width + px(space::MD);
            let all = t("relations.show_all");
            let spec = ButtonSpec::new(ButtonKind::Ghost)
                .label(&all)
                .tone(Tone::Accent)
                .hovered(self.hover == Some(Hit::ShowAll));
            let h = px(button_size::LARGE);
            let w = ds::button_width((pen.text, ds), &spec, h);
            let r = Rect::new((x - px(BUTTON_LEAD), (mid - h / 2.0).round()), (w, h));
            ds::button(&mut pen.lend(), r, spec);
            self.hits.push((r, Hit::ShowAll));
            x = r.max_x() + px(space::LG);
        }
        x
    }

    /// The legend on the right, as room after `x` allows: the kinds of lines drawn besides
    /// the engine's keys (right to left, while they fit), then the keys'.
    fn paint_legend(&mut self, pen: &mut Pen<'_, '_>, (bar, x, mut right): (Rect, f32, f32)) {
        let ds = pen.ds;
        let (p, px) = (ds.palette, |v: f32| ds.px(v));
        let small = ds.ui_font(type_scale::LABEL);
        let mid = bar.min_y() + bar.size.height / 2.0;
        let legend = t("relations.legend_key");
        let shaped = pen.text.shape_line(&legend, &small);
        let legend_w = shaped.width + px(LEGEND_ITEM_ROOM);
        let extra: Vec<(String, EdgeStyle, String)> = [
            (1, "relations.legend_virtual", "relations.tip_legend_virtual", Origin::Virtual),
            (
                2,
                "relations.legend_inferred",
                "relations.tip_legend_inferred",
                Origin::Inferred(Confidence::High),
            ),
        ]
        .into_iter()
        .filter(|(i, ..)| self.kinds_drawn[*i])
        .map(|(_, key, tip, origin)| (t(key), edge_style(origin, true, p), t(tip)))
        .collect();

        // The kinds besides the engine's keys, right to left, while they fit.
        let mut room = right - legend_w - x;
        for (label, style, tip) in extra.iter().rev() {
            let item = pen.text.shape_line(label, &small);
            let w = item.width + px(LEGEND_ITEM_ROOM) + px(space::LG);
            if room < w {
                break;
            }
            room -= w;
            right -= item.width;
            draw_text(
                pen.layer,
                (
                    &item,
                    (right, ds::optical_baseline(bar.min_y(), bar.size.height, &small)),
                    p.text_muted,
                ),
            );
            let x1 = right - px(space::SM);
            diagram::legend_sample((&mut *pen.layer, ds), ((x1 - px(SAMPLE_W), x1), mid), *style);
            let area = Rect::new(
                (x1 - px(SAMPLE_W), mid - px(space::MD)),
                (item.width + px(LEGEND_HIT_ROOM), px(LEGEND_HIT_H)),
            );
            self.tips.push((Hit::Bar, Tip::new(area, tip.clone())));
            right = x1 - px(SAMPLE_W) - px(space::LG);
        }
        if right - legend_w > x {
            right -= shaped.width;
            draw_text(
                pen.layer,
                (
                    &shaped,
                    (right, ds::optical_baseline(bar.min_y(), bar.size.height, &small)),
                    p.text_muted,
                ),
            );
            let x1 = right - px(space::SM);
            let x0 = x1 - px(SAMPLE_W);
            let area = Rect::new(
                (x0, mid - px(space::MD)),
                (shaped.width + px(LEGEND_HIT_ROOM), px(LEGEND_HIT_H)),
            );
            self.tips.push((Hit::Bar, Tip::new(area, t("relations.tip_legend_key"))));
            let style = EdgeStyle {
                color: p.text_muted,
                dashed: false,
                head: Head::Arrow { hollow: None },
                width: EdgeStyle::LINE,
            };
            diagram::legend_sample((&mut *pen.layer, ds), ((x0, x1), mid), style);
        }
    }

    /// A control's tooltip (`key` translated), with command `command`'s keys when it has
    /// any.
    pub(super) fn tip(&mut self, hit: Hit, anchor: Rect, (key, command): (&str, Option<&str>)) {
        let keys = command.and_then(ui_components::shortcuts::label);
        self.tips.push((hit, Tip::new(anchor, t(key)).with_shortcut(keys)));
    }

    /// The filter: the app's search field (the magnifier, the text or what it's for, ×
    /// once there's text, the caret while it has the keys).
    pub(super) fn paint_filter(&mut self, pen: Pen<'_, '_>, f: Rect, typing: bool) {
        let Pen { layer, text, icons, ds } = pen;
        self.hits.push((f, Hit::Field));
        self.filter_shown = true;
        self.tip(Hit::Field, f, ("relations.tip_filter", Some("database.diagram_find")));
        self.filter.paint(&mut Pen { layer, text, icons, ds }, (f, typing), &t("relations.filter"));
    }
}
