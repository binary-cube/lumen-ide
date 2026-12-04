//! Accents over and under a formula, and the boxes emitted as glyphs and rules.

use super::*;

impl Typesetter<'_> {
    pub(super) fn accent(
        &mut self,
        accent: Accent,
        body: &Node,
        (style, base): (Style, f32),
    ) -> Box_ {
        let size = style.shrink(base);
        let mut b = self.node(body, style, base);
        let t = rule(size);
        let w = b.w;
        let p = Point::new;
        let top = -(b.asc + size * 0.08);
        let narrow = matches!(
            accent,
            Accent::Hat
                | Accent::Tilde
                | Accent::Dot
                | Accent::Ddot
                | Accent::Acute
                | Accent::Grave
                | Accent::Breve
                | Accent::Check
                | Accent::Bar
                | Accent::Vec
        );
        let span = if narrow { (w * 0.8).min(size * 0.5).max(size * 0.3) } else { w };
        let (x0, x1) = (
            (w - span) / 2.0 + if narrow { size * 0.05 } else { 0.0 },
            (w + span) / 2.0 + if narrow { size * 0.05 } else { 0.0 },
        );
        let h = size * 0.16;
        let color = self.color;
        let stroke = |segs: Vec<Seg>, width: f32| Item::Path {
            x: 0.0,
            y: 0.0,
            segs,
            width,
            color,
            fill: false,
        };
        let (item, grow_up, grow_down) = match accent {
            Accent::Hat | Accent::WideHat => (
                stroke(
                    vec![
                        Seg::Move(p(x0, top)),
                        Seg::Line(p((x0 + x1) / 2.0, top - h)),
                        Seg::Line(p(x1, top)),
                    ],
                    t,
                ),
                h + t,
                0.0,
            ),
            Accent::Check => (
                stroke(
                    vec![
                        Seg::Move(p(x0, top - h)),
                        Seg::Line(p((x0 + x1) / 2.0, top)),
                        Seg::Line(p(x1, top - h)),
                    ],
                    t,
                ),
                h + t,
                0.0,
            ),
            Accent::Bar | Accent::Overline => (
                stroke(vec![Seg::Move(p(x0, top - t)), Seg::Line(p(x1, top - t))], t),
                2.0 * t,
                0.0,
            ),
            Accent::Underline => {
                let y = b.desc + size * 0.1;
                (stroke(vec![Seg::Move(p(x0, y)), Seg::Line(p(x1, y))], t), 0.0, size * 0.1 + t)
            }
            Accent::Vec => {
                let y = top - h * 0.6;
                let segs = vec![
                    Seg::Move(p(x0, y)),
                    Seg::Line(p(x1, y)),
                    Seg::Move(p(x1 - h * 0.8, y - h * 0.6)),
                    Seg::Line(p(x1, y)),
                    Seg::Line(p(x1 - h * 0.8, y + h * 0.6)),
                ];
                (stroke(segs, t), h + t, 0.0)
            }
            Accent::Tilde | Accent::WideTilde => {
                let y = top - h * 0.5;
                let q = (x1 - x0) / 3.0;
                (
                    stroke(
                        vec![
                            Seg::Move(p(x0, y + h * 0.3)),
                            Seg::Cubic(
                                p(x0 + q, y - h * 0.9),
                                p(x1 - q, y + h * 0.9),
                                p(x1, y - h * 0.3),
                            ),
                        ],
                        t,
                    ),
                    h + t,
                    0.0,
                )
            }
            Accent::Dot | Accent::Ddot => {
                let r = size * 0.055;
                let c = (x0 + x1) / 2.0;
                let mut segs = scene::ellipse(Rect::new(
                    (c - r - if accent == Accent::Ddot { size * 0.1 } else { 0.0 }, top - h),
                    (2.0 * r, 2.0 * r),
                ));
                if accent == Accent::Ddot {
                    segs.extend(scene::ellipse(Rect::new(
                        (c - r + size * 0.1, top - h),
                        (2.0 * r, 2.0 * r),
                    )));
                }
                (Item::Path { x: 0.0, y: 0.0, segs, width: 0.0, color, fill: true }, h + t, 0.0)
            }
            Accent::Acute => (
                stroke(vec![Seg::Move(p(x0 + span * 0.3, top)), Seg::Line(p(x1, top - h))], t),
                h + t,
                0.0,
            ),
            Accent::Grave => (
                stroke(vec![Seg::Move(p(x0, top - h)), Seg::Line(p(x1 - span * 0.3, top))], t),
                h + t,
                0.0,
            ),
            Accent::Breve => (
                stroke(
                    vec![
                        Seg::Move(p(x0, top - h)),
                        Seg::Cubic(p(x0, top), p(x1, top), p(x1, top - h)),
                    ],
                    t,
                ),
                h + t,
                0.0,
            ),
            Accent::OverBrace | Accent::UnderBrace => {
                let over = accent == Accent::OverBrace;
                let y0 = if over { top } else { b.desc + size * 0.1 };
                let dir = if over { -1.0 } else { 1.0 };
                let m = (x0 + x1) / 2.0;
                let hh = size * 0.25 * dir;
                let segs = vec![
                    Seg::Move(p(x0, y0)),
                    Seg::Cubic(
                        p(x0, y0 + hh * 0.6),
                        p(x0 + size * 0.1, y0 + hh * 0.5),
                        p(x0 + size * 0.3, y0 + hh * 0.5),
                    ),
                    Seg::Line(p(m - size * 0.25, y0 + hh * 0.5)),
                    Seg::Cubic(
                        p(m - size * 0.05, y0 + hh * 0.5),
                        p(m, y0 + hh * 0.7),
                        p(m, y0 + hh),
                    ),
                    Seg::Cubic(
                        p(m, y0 + hh * 0.7),
                        p(m + size * 0.05, y0 + hh * 0.5),
                        p(m + size * 0.25, y0 + hh * 0.5),
                    ),
                    Seg::Line(p(x1 - size * 0.3, y0 + hh * 0.5)),
                    Seg::Cubic(p(x1 - size * 0.1, y0 + hh * 0.5), p(x1, y0 + hh * 0.6), p(x1, y0)),
                ];
                let grow = size * 0.3;
                (
                    stroke(segs, t),
                    if over { grow } else { 0.0 },
                    if over { 0.0 } else { grow + size * 0.1 },
                )
            }
        };
        b.items.push(item);
        b.asc += grow_up + size * 0.06;
        b.desc += grow_down;
        b
    }

    /// An item into the scene (`ascent`: where the baseline is from the top).
    pub(super) fn emit(&mut self, scene: &mut Scene, item: Item, (_k, ascent): (f32, f32)) {
        match item {
            Item::Glyph { x, y, text, size, italic, bold, color, ui } => {
                let font = self.font(size, (italic, bold, ui));
                let m = self.text.metrics(&font);
                let (a, d) = (m.ascent / 4.0, m.descent / 4.0);
                let baseline = ascent - y;
                scene.text(Text {
                    at: Point::new(x + 1.0, baseline - (a - d) / 2.0),
                    text,
                    size,
                    bold,
                    italic,
                    mono: false,
                    math: !ui,
                    color,
                    anchor: Anchor::Start,
                });
            }
            Item::Rule { x, y, w, h, color } => {
                let r = Rect::new((x + 1.0, ascent - y - h), (w, h));
                scene.rect((r, 0.0), (Some(color), None));
            }
            Item::Path { x, y, segs, width, color, fill } => {
                let dx = x + 1.0;
                let dy = ascent - y;
                let m = |p: Point| Point::new(p.x + dx, p.y + dy);
                let segs = segs
                    .into_iter()
                    .map(|s| match s {
                        Seg::Move(p) => Seg::Move(m(p)),
                        Seg::Line(p) => Seg::Line(m(p)),
                        Seg::Cubic(a, b, c) => Seg::Cubic(m(a), m(b), m(c)),
                        Seg::Close => Seg::Close,
                    })
                    .collect();
                if fill {
                    scene.path(segs, Some(color), None);
                } else {
                    scene.path(segs, None, Some(Line::solid(color, width)));
                }
            }
        }
    }
}
