//! The diagram's bar: its tools, their tooltips and the filter.

use super::*;
use ui_components::ds::ScenePen;

impl RelationsView {
    pub(super) fn paint_toolbar(&mut self, pen: &mut ScenePen<'_, '_>, b: Rect, focused: bool) {
        let ScenePen { scene, text, icons, ds } = pen.lend();
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let layer = scene.push_layer(Some(b));
        let bar = diagram::toolbar((layer, ds), b, TOOLBAR_H);
        self.hits.push((bar, Hit::Bar));
        let mid = bar.min_y() + bar.size.height / 2.0;
        let mut x = bar.min_x() + px(20.0);
        if !self.history.is_empty() {
            let r = ds::square_button(ds, (x - px(6.0), mid), ds::button_size::LARGE);
            diagram::back_button(Pen { layer, text, icons, ds }, r, self.hover == Some(Hit::Back));
            self.hits.push((r, Hit::Back));
            self.tip(Hit::Back, r, ("relations.tip_back", Some("database.diagram_back")));
            x = r.max_x() + px(10.0);
        }
        x = diagram::toolbar_title(
            &mut Pen { layer, text, icons, ds },
            (bar, x),
            &t("relations.title"),
        ) + px(12.0);
        if let Some(request) = &self.request {
            let name = match &request.schema {
                Some(schema) => format!("{} · {schema}", request.access.name()),
                None => request.access.name(),
            };
            let spec =
                ds::BadgeSpec { label: &name, x, mid, align_right: false, tone: Tone::Accent };
            x = ds::badge(&mut Pen { layer, text, icons, ds }, spec).max_x() + px(16.0);
        }

        // The legend, on the right (as room allows): the kinds of lines drawn.
        let small = ds.ui_font(-1.5);
        let mut right = bar.max_x() - px(20.0);
        let legend = t("relations.legend_key");
        let shaped = text.shape_line(&legend, &small);
        let legend_w = shaped.width + px(40.0);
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

        // The filter.
        let field_w = px(230.0);
        if x + field_w + px(200.0) < right {
            let f = Rect::new((x, mid - px(16.0)), (field_w, px(32.0)));
            self.paint_filter(Pen { layer, text, icons, ds }, f, focused && self.typing());
            x = f.max_x() + px(16.0);
        }
        // A table's neighbors: how far, and every table again.
        if let Some(name) = self
            .focus
            .and_then(|f| self.graph.as_ref()?.tables.get(f))
            .map(|t| t.table().name.clone())
        {
            let caption = text.shape_line(&tr!("relations.neighbors_of", table = name), &small);
            if x + caption.width < right - px(220.0) {
                draw_text(
                    layer,
                    (
                        &caption,
                        (x, ds::optical_baseline(bar.min_y(), bar.size.height, &small)),
                        p.text_muted,
                    ),
                );
                x += caption.width + px(10.0);
            }
            let labels: Vec<String> = DEPTHS.iter().map(ToString::to_string).collect();
            let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
            let width = ds::segmented_width(text, ds, &labels);
            let hovered = match self.hover {
                Some(Hit::Depth(d)) => DEPTHS.iter().position(|&x| x == d),
                _ => None,
            };
            let selected = DEPTHS.iter().position(|&d| d == self.depth).unwrap_or(0);
            let spec =
                ds::SegmentedSpec { right: x + width, mid, labels: &labels, selected, hovered };
            for (seg, d) in
                ds::segmented(&mut Pen { layer, text, icons, ds }, spec).into_iter().zip(DEPTHS)
            {
                self.hits.push((seg, Hit::Depth(d)));
                let tip = Tip::new(seg, tr!("relations.tip_depth", count = d));
                self.tips.push((Hit::Depth(d), tip));
            }
            x += width + px(12.0);
            let all = t("relations.show_all");
            let spec = ButtonSpec::new(ButtonKind::Ghost)
                .label(&all)
                .tone(Tone::Accent)
                .hovered(self.hover == Some(Hit::ShowAll));
            let h = px(button_size::LARGE);
            let w = ds::button_width((text, ds), &spec, h);
            let r = Rect::new((x - px(6.0), (mid - h / 2.0).round()), (w, h));
            ds::button(&mut Pen { layer, text, icons, ds }, r, spec);
            self.hits.push((r, Hit::ShowAll));
            x = r.max_x() + px(16.0);
        }
        // The kinds besides the engine's keys, right to left, while they fit.
        let mut room = right - legend_w - x;
        for (label, style, tip) in extra.iter().rev() {
            let item = text.shape_line(label, &small);
            let w = item.width + px(40.0) + px(16.0);
            if room < w {
                break;
            }
            room -= w;
            right -= item.width;
            draw_text(
                layer,
                (
                    &item,
                    (right, ds::optical_baseline(bar.min_y(), bar.size.height, &small)),
                    p.text_muted,
                ),
            );
            let x1 = right - px(8.0);
            diagram::legend_sample((layer, ds), ((x1 - px(26.0), x1), mid), *style);
            let area =
                Rect::new((x1 - px(26.0), mid - px(12.0)), (item.width + px(34.0), px(24.0)));
            self.tips.push((Hit::Bar, Tip::new(area, tip.clone())));
            right = x1 - px(26.0) - px(16.0);
        }
        if right - legend_w > x {
            right -= shaped.width;
            draw_text(
                layer,
                (
                    &shaped,
                    (right, ds::optical_baseline(bar.min_y(), bar.size.height, &small)),
                    p.text_muted,
                ),
            );
            let x1 = right - px(8.0);
            let x0 = x1 - px(26.0);
            let area = Rect::new((x0, mid - px(12.0)), (shaped.width + px(34.0), px(24.0)));
            self.tips.push((Hit::Bar, Tip::new(area, t("relations.tip_legend_key"))));
            let style = EdgeStyle {
                color: p.text_muted,
                dashed: false,
                head: Head::Arrow { hollow: None },
                width: EdgeStyle::LINE,
            };
            diagram::legend_sample((layer, ds), ((x0, x1), mid), style);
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
