//! The relations drawn: the tables and their rows, the lines between them and their labels placed apart.

use super::*;

/// A relation's wide halo (of its color); a label's room kept from its line (logical pixels);
/// a column that isn't a key (of the text's color).
const WIDE_ALPHA: f32 = 0.25;
const LABEL_CLEARANCE: f32 = 5.0;
const FIELD_INK: f32 = 0.8;

impl RelationsView {
    pub(super) fn paint_diagram(
        &mut self,
        (graph, area): (&SchemaGraph, Rect),
        ds: &Ctx<'_>,
        (text, scene, icons): (&mut TextSystem, &mut render_api::Scene, &icons::Icons),
    ) {
        let p = ds.palette;
        let k = self.view.k();
        let layout = Arc::clone(&self.layout);
        // What of the diagram is in view (a line or a card outside it isn't drawn).
        let (a, z) = (
            self.view.to_diagram(Point::new(area.min_x(), area.min_y())),
            self.view.to_diagram(Point::new(area.max_x(), area.max_y())),
        );
        let seen = Rect::new((a.x - 4.0, a.y - 4.0), (z.x - a.x + 8.0, z.y - a.y + 8.0));
        // The lines asked for: the one selected, the one under the mouse.
        let picked = self.edge.as_ref().and_then(|e| e.find(graph));
        let hovered = match self.hover {
            Some(Hit::Edge(l)) => Some(l),
            _ => None,
        };
        let asked = |l: usize| Some(l) == picked || Some(l) == hovered;

        let edges = scene.push_layer(Some(area));
        let labelled = self.paint_edges((edges, ds), (graph, &layout, seen), (picked, hovered));
        let layer = scene.push_layer(Some(area));
        self.paint_cards(Pen { layer, text, icons, ds }, (graph, &layout), seen);
        // Over the cards: how many rows meet at each end, and what joins them.
        let labels = scene.push_layer(Some(area));
        if k >= 0.45 {
            for &(e, color) in &labelled {
                let edge = &layout.layout.edges[e];
                let Some(link) = graph.links.get(edge.kind) else { continue };
                let points: Vec<Point> =
                    edge.points.iter().map(|&q| self.view.to_screen(q)).collect();
                let pen = Pen { layer: labels, text, icons, ds };
                cardinality(pen, (&points, edge.dir, k), (link.cardinality, color));
            }
        }
        // Labels: the lines asked for whole, the others short; zoomed far out, only those
        // asked for.
        let lines: Vec<(usize, bool)> = labelled
            .iter()
            .map(|&(e, _)| (e, asked(layout.layout.edges[e].kind)))
            .filter(|&(_, whole)| whole || self.view.zoom >= LABEL_ZOOM)
            .collect();
        let font = Font::new(
            p.ui_font.clone(),
            ((p.ui_font_size - LABEL_FONT) * k).round().max((LABEL_MIN * ds.scale).round()),
        );
        self.place_labels((graph, &layout), (lines, &font), (text, ds));
        let colors: std::collections::HashMap<usize, Rgba> = labelled.iter().copied().collect();
        let visible = self.view.visible();
        let mut drawn: Vec<Rect> = Vec::new();
        let items = std::mem::take(&mut self.labels.items);
        // The line whose popover is open: the popover says it.
        let told = self.popover.as_ref().and_then(|(e, _)| e.find(graph));
        for item in items.iter().filter(|i| Some(i.link) != told) {
            let Some(r) = self.label_spot(item, (visible, &drawn), &layout) else { continue };
            let color = colors.get(&item.edge).copied().unwrap_or(p.text_muted);
            label(
                Pen { layer: labels, text, icons, ds },
                (r, &item.text),
                (&font, color, item.whole),
            );
            drawn.push(r);
            self.hits.push((r, Hit::Edge(item.link)));
        }
        self.labels.items = items;
    }

    /// The lines in view (and those lit wherever they are), the ones asked for (`picked`,
    /// `hovered`) thicker under their own. Those lit: their place in the edges and their
    /// color, the lines asked for first.
    fn paint_edges(
        &self,
        (edges, ds): (&mut render_api::Layer, &Ctx<'_>),
        (graph, layout, seen): (&SchemaGraph, &DiagramLayout, Rect),
        (picked, hovered): (Option<usize>, Option<usize>),
    ) -> Vec<(usize, Rgba)> {
        let p = ds.palette;
        let k = self.view.k();
        let lit = self.lit();
        let asked = |l: usize| Some(l) == picked || Some(l) == hovered;
        let touches = |l: &Link| lit.iter().flatten().any(|&t| l.from == t || l.to == t);
        let mut labelled: Vec<(usize, Rgba)> = Vec::new();
        for (e, edge) in layout.layout.edges.iter().enumerate() {
            let Some(link) = graph.links.get(edge.kind) else { continue };
            let hot = touches(link) || asked(edge.kind);
            if !hot && edge.bounds().intersect(&seen).is_none() {
                continue;
            }
            let style = edge_style(link.origin, hot, p);
            let color = style.color;
            let points: Vec<Point> = edge.points.iter().map(|&q| self.view.to_screen(q)).collect();
            let mut wide = style;
            if asked(edge.kind) {
                // The line asked for, thicker under its own.
                wide.color = color.with_alpha(WIDE_ALPHA);
                wide.dashed = false;
                wide.head = Head::None;
                let w = (5.0 * k).max(3.0 * self.view.scale);
                for pair in points.windows(2) {
                    diagram::segment(edges, (pair[0], pair[1]), (w, false, wide.color));
                }
            }
            diagram::edge(edges, (&points, edge.dir), (k, style));
            if hot && (asked(edge.kind) || labelled.len() < LABELS) {
                labelled.push((e, color));
            }
        }
        labelled.sort_by_key(|&(e, _)| {
            let link = layout.layout.edges[e].kind;
            (Some(link) != picked, Some(link) != hovered)
        });

        labelled
    }

    /// The tables in view: each card's frame and header, its rows when zoomed in enough, how
    /// many more there are.
    fn paint_cards(
        &mut self,
        pen: Pen<'_, '_>,
        (graph, layout): (&SchemaGraph, &DiagramLayout),
        seen: Rect,
    ) {
        let ds = pen.ds;
        let p = ds.palette;
        let k = self.view.k();
        let fonts = CardFonts::new(p, k);
        let rows = self.view.zoom >= ROWS_FROM;
        for (c, card) in layout.layout.cards.iter().enumerate() {
            if card.rect.intersect(&seen).is_none() {
                continue;
            }
            let Some(table) = graph.tables.get(card.node) else { continue };
            let r = self.view.rect_to_screen(card.rect);
            let t = card.node;
            let hovered = self.hover.and_then(Hit::table) == Some(t);
            let look = CardLook { focus: self.selected == Some(t), hovered, muted: table.external };
            diagram::card_frame(
                (&mut *pen.layer, ds),
                (r, look),
                ((k, self.view.zoom), self.view.scale),
            );
            let header = card_header(
                Pen { layer: &mut *pen.layer, text: &mut *pen.text, icons: pen.icons, ds },
                (&fonts, self.several_schemas, table),
                (r, k),
            );
            self.hits.push((header, Hit::Card(t)));
            if !rows || card.shown + card.more == 0 {
                continue;
            }
            diagram::header_divider((&mut *pen.layer, ds), r, header);
            let row_h = ROW_H * k;
            let mut y = header.max_y() + 4.0 * k;
            for &column in &layout.rows[c] {
                let hit = Hit::Row(t, column);
                let rect = self.paint_row(
                    (
                        Pen { layer: &mut *pen.layer, text: &mut *pen.text, icons: pen.icons, ds },
                        &fonts,
                    ),
                    (graph, t, column),
                    ((r, y, row_h, k), self.hover == Some(hit)),
                );
                self.hits.push((rect, hit));
                y += row_h;
            }
            if card.more > 0 {
                let more = tr!("relations.more", count = card.more);
                diagram::more_row(
                    Pen { layer: &mut *pen.layer, text: &mut *pen.text, icons: pen.icons, ds },
                    (&fonts.sub, &more),
                    (r, (y, row_h), k),
                );
            }
        }
    }

    /// Where `item`'s label goes in `visible`, clear of those `drawn`: its spot; out of view,
    /// another of its spots in it, else kept in view near its line; the line asked for shown
    /// whatever it covers. `None`: not shown.
    fn label_spot(
        &self,
        item: &Label,
        (visible, drawn): (Rect, &[Rect]),
        layout: &DiagramLayout,
    ) -> Option<Rect> {
        let screen = |r: Rect| self.view.rect_to_screen(r);
        let free = |r: Rect, drawn: &[Rect]| contains_rect(visible, r) && clear_of(r, drawn);
        let mut at = item.chosen.map(|i| screen(item.spots[i])).filter(|&r| free(r, drawn));
        if at.is_none() && item.chosen.is_some() {
            // Out of view: another of its spots that is in it, else kept in view.
            at = item
                .spots
                .iter()
                .zip(&item.clear)
                .filter(|(_, clear)| **clear)
                .map(|(&r, _)| screen(r))
                .find(|&r| free(r, drawn));
            if at.is_none() {
                let r = clamp_into(screen(item.spots[item.chosen.unwrap_or(0)]), visible);
                let (a, z) = (
                    self.view.to_diagram(Point::new(r.min_x(), r.min_y())),
                    self.view.to_diagram(Point::new(r.max_x(), r.max_y())),
                );
                let back = Rect::new((a.x, a.y), (z.x - a.x, z.y - a.y));
                let edge = layout.layout.edges[item.edge].bounds();
                let near = diagram::inflate(edge, 40.0).intersect(&back).is_some();
                if near && clear_of(back, &self.labels.cards) && clear_of(r, drawn) {
                    at = Some(r);
                }
            }
        }
        // The line asked for: its label shown whatever it covers.
        if at.is_none() && item.whole {
            let best = item.chosen.or_else(|| item.clear.iter().position(|c| *c));
            let r = screen(item.spots[best.unwrap_or(0)]);
            at = Some(clamp_into(r, visible));
        }
        at
    }

    /// The labels of `lines` placed (diagram space) unless they were for the same layout,
    /// lines and zoom.
    pub(super) fn place_labels(
        &mut self,
        (graph, layout): (&SchemaGraph, &DiagramLayout),
        (lines, font): (Vec<(usize, bool)>, &Font),
        (text, ds): (&mut TextSystem, &Ctx<'_>),
    ) {
        let k = self.view.k();
        let key = LabelKey {
            layout: self.layout_generation,
            lines,
            font: font.size.to_bits(),
            k: k.to_bits(),
        };
        if self.labels.key.as_ref() == Some(&key) {
            return;
        }
        // A card's margin: a label never touches it.
        let margin = 4.0;
        if self.labels.key.as_ref().is_none_or(|old| old.layout != key.layout) {
            self.labels.cards =
                layout.layout.cards.iter().map(|c| diagram::inflate(c.rect, margin)).collect();
        }
        let mut items = Vec::with_capacity(key.lines.len());
        for &(e, whole) in &key.lines {
            let edge = &layout.layout.edges[e];
            let Some(link) = graph.links.get(edge.kind) else { continue };
            let label = if whole { whole_label(graph, link) } else { short_label(graph, link) };
            let shaped = text.shape_line(&label, font);
            let (w, h) = (shaped.width + font.size * 1.1, (font.size * 1.75).round());
            let spots =
                diagram::label_spots(&edge.points, (w / k, h / k), ds.px(LABEL_CLEARANCE) / k);
            let clear = spots.iter().map(|&r| clear_of(r, &self.labels.cards)).collect();
            items.push(Label {
                edge: e,
                link: edge.kind,
                text: label,
                whole,
                spots,
                clear,
                chosen: None,
            });
        }
        let spots: Vec<Vec<Rect>> = items.iter().map(|i| i.spots.clone()).collect();
        for (item, chosen) in
            items.iter_mut().zip(diagram::place_labels(&spots, &self.labels.cards))
        {
            item.chosen = chosen;
        }
        self.labels.items = items;
        self.labels.key = Some(key);
    }

    /// A column's row: its key's mark (the primary key's, a foreign key's), its name, its
    /// type (or the table it points to). Returns its rectangle.
    pub(super) fn paint_row(
        &self,
        (pen, fonts): (Pen<'_, '_>, &CardFonts),
        (graph, t, column): (&SchemaGraph, usize, usize),
        ((r, y, row_h, k), hovered): ((Rect, f32, f32, f32), bool),
    ) -> Rect {
        let Pen { layer, text, icons, ds } = pen;
        let p = ds.palette;
        let table = &graph.tables[t];
        let Some(c) = table.structure.columns.get(column) else { return Rect::default() };
        // The link it starts (among those shown), its color its kind's.
        let link = self
            .row_links
            .get(&t)
            .and_then(|columns| columns.get(c.name.as_str()))
            .and_then(|&l| graph.links.get(l));
        let points_to = link.and_then(|l| graph.tables.get(l.to));
        let tint = link.map_or(p.accent, |l| match l.origin {
            Origin::Real => p.accent,
            _ => edge_style(l.origin, true, p).color,
        });
        let target = points_to.map(|to| format!("→ {}", to.table().name));
        let declared = c.declared_type.to_lowercase();
        let detail = match &target {
            Some(target) => Some((target.as_str(), tint)),
            None if declared.is_empty() => None,
            None => Some((declared.as_str(), p.text_muted)),
        };
        let keyed = c.in_key || points_to.is_some();
        let row = Row {
            mark: "",
            mark_color: p.text_muted,
            label: &c.name,
            color: if keyed { p.text } else { p.text.with_alpha(FIELD_INK) },
            detail,
            hovered,
        };
        let (rect, _) = diagram::card_row(
            Pen { layer, text, icons, ds },
            (&fonts.row, row),
            (r, (y, row_h), k),
        );
        let icon = if c.in_key {
            Some(("key", p.terminal_ansi[3]))
        } else if points_to.is_some() {
            Some(("key-foreign", tint))
        } else {
            None
        };
        if let Some((name, color)) = icon
            && let Some(id) = icons.id(name)
        {
            let size = (11.0 * k).round().max(4.0);
            let at = Rect::new((r.min_x() + 11.0 * k, y + (row_h - size) / 2.0), (size, size));
            draw_icon((layer, icons), (id, at, color));
        }
        rect
    }

    /// The tables touched by the lines shown with their labels: the one selected, the one
    /// under the mouse.
    pub(super) fn lit(&self) -> [Option<usize>; 2] {
        [self.selected, self.hover.and_then(Hit::table)]
    }
}
