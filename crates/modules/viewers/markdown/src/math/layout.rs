//! The formula's structures set: fractions, roots, fences and their stretched delimiters, matrices, big operators and their limits, scripts.

use super::*;

/// The delimiters around a fenced part of a formula (`(` and `)`, `\left[` and `\right.`).
#[derive(Debug, Clone, Copy)]
pub(super) struct Fences<'a> {
    pub left: &'a str,
    pub right: &'a str,
}

impl Typesetter<'_> {
    pub(super) fn fraction(
        &mut self,
        (num, den): (&Node, &Node),
        (bar, parens, display): (bool, bool, Option<bool>),
        (style, base): (Style, f32),
    ) -> Box_ {
        let style = match display {
            Some(true) => Style::Display,
            Some(false) if style == Style::Display => Style::Text,
            _ => style,
        };
        let size = style.shrink(base);
        let inner = style.fraction();
        let n = self.node(num, inner, base);
        let d = self.node(den, inner, base);
        let t = if bar { rule(size) } else { 0.0 };
        let gap = size * if style == Style::Display { 0.2 } else { 0.12 };
        let w = n.w.max(d.w) + size * 0.24;
        let a = axis(size);
        let mut out = Box_ { w, ..Box_::default() };
        let (nw, dw) = (n.w, d.w);
        let num_y = a + t / 2.0 + gap + n.desc;
        let den_y = a - t / 2.0 - gap - d.asc;
        out.add(n, (w - nw) / 2.0, num_y);
        out.add(d, (w - dw) / 2.0, den_y);
        if bar {
            out.items.push(Item::Rule {
                x: size * 0.06,
                y: a - t / 2.0,
                w: w - size * 0.12,
                h: t,
                color: self.color,
            });
        }
        if parens {
            return self.fenced(out, Fences { left: "(", right: ")" }, size);
        }
        out
    }

    pub(super) fn sqrt(
        &mut self,
        index: Option<&Node>,
        body: &Node,
        (style, base): (Style, f32),
    ) -> Box_ {
        let size = style.shrink(base);
        let b = self.node(body, style, base);
        let t = rule(size);
        let gap = size * 0.12;
        let top = b.asc + gap + t;
        let bottom = b.desc + size * 0.08;
        let surd = size * 0.55;
        let mut out =
            Box_ { w: surd + b.w + size * 0.12, asc: top + t, desc: bottom, items: Vec::new() };
        let p = Point::new;
        // The radical: a tick, down to the bottom, up to the top, along over the body (y
        // down in paths: the box's baseline is 0).
        let segs = vec![
            Seg::Move(p(0.0, -axis(size) * 0.6)),
            Seg::Line(p(surd * 0.22, -axis(size) * 0.9)),
            Seg::Line(p(surd * 0.5, bottom)),
            Seg::Line(p(surd * 0.92, -top + t / 2.0)),
            Seg::Line(p(out.w, -top + t / 2.0)),
        ];
        out.items.push(Item::Path {
            x: 0.0,
            y: 0.0,
            segs,
            width: t,
            color: self.color,
            fill: false,
        });
        let bw = b.w;
        out.add(b, surd, 0.0);
        let _ = bw;
        if let Some(index) = index {
            let i = self.node(index, Style::ScriptScript, base);
            let iw = i.w;
            let dy = axis(size) * 0.9 + i.desc + size * 0.1;
            let shift = (surd * 0.5 - iw).min(0.0);
            if shift < 0.0 {
                out.items = out.items.into_iter().map(|it| it.moved(-shift, 0.0)).collect();
                out.w -= shift;
            }
            out.add(i, (surd * 0.5 - iw).max(0.0), dy);
        }
        out
    }

    /// `inner` between delimiters grown to its height.
    pub(super) fn fenced(
        &mut self,
        inner: Box_,
        Fences { left, right }: Fences<'_>,
        size: f32,
    ) -> Box_ {
        let a = axis(size);
        let half = (inner.asc - a).max(inner.desc + a).max(size * 0.5) + size * 0.1;
        let mut out = Box_::default();
        let lw = self.delimiter(&mut out, (left, true), ((0.0, a, half), size));
        let iw = inner.w;
        out.add(inner, lw, 0.0);
        let rw = self.delimiter(&mut out, (right, false), ((lw + iw, a, half), size));
        out.w = lw + iw + rw;
        out.asc = out.asc.max(a + half);
        out.desc = out.desc.max(half - a);
        out
    }

    /// A delimiter drawn at `x`, `half` above and below the axis `a`: its width.
    pub(super) fn delimiter(
        &mut self,
        out: &mut Box_,
        (d, left): (&str, bool),
        ((x, a, half), size): ((f32, f32, f32), f32),
    ) -> f32 {
        if d.is_empty() || d == "." {
            return size * 0.1;
        }
        let t = rule(size) * 1.15;
        let (top, bottom) = (-(a + half), half - a);
        let mid = -a;
        let p = Point::new;
        let w = match d {
            "{" | "}" => size * 0.5,
            "|" | "‖" => size * 0.3,
            _ => size * 0.38,
        };
        let (x0, x1) = (x + size * 0.08, x + w - size * 0.08);
        let (near, far) = if left { (x1, x0) } else { (x0, x1) };
        let segs = match d {
            "(" | ")" => {
                let k = (far - near) * 1.3;
                vec![
                    Seg::Move(p(near, top)),
                    Seg::Cubic(
                        p(near + k, top + (bottom - top) * 0.25),
                        p(near + k, bottom - (bottom - top) * 0.25),
                        p(near, bottom),
                    ),
                ]
            }
            "[" | "]" | "⌊" | "⌋" | "⌈" | "⌉" => bracket(d, (near, far), (top, bottom)),
            "{" | "}" => brace((near, far), (top, mid, bottom)),
            "|" => vec![Seg::Move(p(x + w / 2.0, top)), Seg::Line(p(x + w / 2.0, bottom))],
            "‖" => {
                out.items.push(Item::Path {
                    x: 0.0,
                    y: 0.0,
                    segs: vec![Seg::Move(p(x + w * 0.3, top)), Seg::Line(p(x + w * 0.3, bottom))],
                    width: t * 0.8,
                    color: self.color,
                    fill: false,
                });
                vec![Seg::Move(p(x + w * 0.7, top)), Seg::Line(p(x + w * 0.7, bottom))]
            }
            "⟨" | "⟩" | "<" | ">" => {
                vec![Seg::Move(p(near, top)), Seg::Line(p(far, mid)), Seg::Line(p(near, bottom))]
            }
            other => {
                // A delimiter not drawn: its glyph.
                let g = self.glyphs((other, size), (false, false), self.color);
                let gw = g.w;
                out.add(g, x, 0.0);
                return gw;
            }
        };
        out.items.push(Item::Path {
            x: 0.0,
            y: 0.0,
            segs,
            width: if matches!(d, "(" | ")" | "{" | "}") { t * 1.1 } else { t * 0.9 },
            color: self.color,
            fill: false,
        });
        w
    }

    pub(super) fn matrix(
        &mut self,
        env: Env,
        (rows, align): (&[Vec<Vec<Node>>], &[char]),
        (style, base): (Style, f32),
    ) -> Box_ {
        let size = style.shrink(base);
        let cell_style = if env == Env::Aligned {
            style
        } else if style == Style::Display {
            Style::Text
        } else {
            style
        };
        let cells: Vec<Vec<Box_>> = rows
            .iter()
            .map(|r| r.iter().map(|c| self.list(c, cell_style, base)).collect())
            .collect();
        let cols = cells.iter().map(Vec::len).max().unwrap_or(0);
        let mut widths = vec![0.0f32; cols];
        for row in &cells {
            for (c, b) in row.iter().enumerate() {
                widths[c] = widths[c].max(b.w);
            }
        }
        let gap = |c: usize| column_gap(env, c, size);
        let row_gap = size * 0.3;
        let mut out = Box_::default();
        // Rows from the top: their baselines.
        let heights: Vec<(f32, f32)> = cells
            .iter()
            .map(|r| {
                (
                    r.iter().map(|b| b.asc).fold(size * 0.7, f32::max),
                    r.iter().map(|b| b.desc).fold(size * 0.2, f32::max),
                )
            })
            .collect();
        let total: f32 = heights.iter().map(|(a, d)| a + d).sum::<f32>()
            + row_gap * heights.len().saturating_sub(1) as f32;
        let mut y = total / 2.0 + axis(size);
        for (r, row) in cells.into_iter().enumerate() {
            let (asc, desc) = heights[r];
            y -= asc;
            let mut x = 0.0;
            for (c, b) in row.into_iter().enumerate() {
                let how = cell_align(env, align, c);
                let bw = b.w;
                let dx = match how {
                    'l' => 0.0,
                    'r' => widths[c] - bw,
                    _ => (widths[c] - bw) / 2.0,
                };
                out.add(b, x + dx, y);
                x += widths[c] + if c + 1 < cols { gap(c) } else { 0.0 };
            }
            out.w = out.w.max(x);
            y -= desc + row_gap;
        }
        out.w = widths.iter().sum::<f32>() + (0..cols.saturating_sub(1)).map(gap).sum::<f32>();
        out.asc = out.asc.max(total / 2.0 + axis(size));
        out.desc = out.desc.max(total / 2.0 - axis(size));
        let (l, r) = fences_of(env);
        if l.is_empty() && r.is_empty() {
            return out;
        }
        let padded = Box_ { w: out.w + size * 0.2, ..out };
        let shifted = Box_ {
            items: padded.items.into_iter().map(|i| i.moved(size * 0.1, 0.0)).collect(),
            ..padded
        };
        self.fenced(shifted, Fences { left: l, right: r }, size)
    }

    pub(super) fn big_op(&mut self, text: &str, symbol: bool, (style, base): (Style, f32)) -> Box_ {
        let size = style.shrink(base);
        if !symbol {
            let mut b = self.glyphs((text, size), (false, false), self.color);
            b.asc = b.asc.max(size * 0.72);
            return b;
        }
        let integral = text.chars().next().is_some_and(|c| ('\u{222b}'..='\u{2233}').contains(&c));
        let k = match (style, integral) {
            (Style::Display, true) => 2.3,
            (Style::Display, false) => 2.0,
            (_, true) => 1.5,
            _ => 1.35,
        };
        let big = size * k;
        let w = self.width(text, big, super::Face::default());
        // Centered on the axis: the glyph's middle (about 0.3 of its size above its
        // baseline for these) on it.
        let lift = axis(size) - big * 0.3;
        let item = Item::Glyph {
            x: 0.0,
            y: lift,
            text: text.to_owned(),
            size: big,
            italic: false,
            bold: false,
            color: self.color,
            ui: false,
        };
        Box_ {
            w,
            asc: axis(size) + big * 0.5,
            desc: (big * 0.56 - axis(size)).max(0.0),
            items: vec![item],
        }
    }

    pub(super) fn scripts(
        &mut self,
        nucleus: &Node,
        (sub, sup): (Option<&Node>, Option<&Node>),
        (style, base): (Style, f32),
    ) -> Box_ {
        let size = style.shrink(base);
        let limits = matches!(nucleus, Node::BigOp { limits: true, .. }) && style == Style::Display;
        let mut b = self.node(nucleus, style, base);
        let script = style.script();
        let sup_box = sup.map(|n| self.node(n, script, base));
        let sub_box = sub.map(|n| self.node(n, script, base));
        if limits {
            // Above and below, centered.
            let w =
                b.w.max(sup_box.as_ref().map_or(0.0, |s| s.w))
                    .max(sub_box.as_ref().map_or(0.0, |s| s.w));
            let mut out = Box_ { w, ..Box_::default() };
            let (asc, desc) = (b.asc, b.desc);
            let bw = b.w;
            out.add(b, (w - bw) / 2.0, 0.0);
            if let Some(s) = sup_box {
                let dy = asc + size * 0.12 + s.desc;
                let sw = s.w;
                out.add(s, (w - sw) / 2.0, dy);
            }
            if let Some(s) = sub_box {
                let dy = -(desc + size * 0.12 + s.asc);
                let sw = s.w;
                out.add(s, (w - sw) / 2.0, dy);
            }
            return out;
        }
        let x = b.w
            + if matches!(nucleus, Node::BigOp { symbol: true, .. }) {
                size * 0.05
            } else {
                size * 0.03
            };
        let mut up = (b.asc - size * 0.3).max(size * 0.38);
        let mut down = (b.desc + size * 0.05).max(size * 0.18);
        if let (Some(p), Some(s)) = (&sup_box, &sub_box) {
            // Apart by a little at least.
            let gap = (up - p.desc) - (s.asc - down);
            if gap < size * 0.2 {
                down += size * 0.2 - gap;
            }
        } else if sub_box.is_some() && sup_box.is_none() {
            up = 0.0;
        }
        let mut w = b.w;
        if let Some(p) = sup_box {
            w = w.max(x + p.w);
            b.add(p, x, up);
        }
        if let Some(s) = sub_box {
            w = w.max(x + s.w);
            b.add(s, x, -down);
        }
        b.w = w + size * 0.04;
        b
    }
}

/// A bracket's strokes, `near` to `far` across (the floor's and the ceiling's without their
/// other end).
fn bracket(d: &str, (near, far): (f32, f32), (top, bottom): (f32, f32)) -> Vec<Seg> {
    let p = Point::new;
    let (has_top, has_bottom) = match d {
        "⌊" | "⌋" => (false, true),
        "⌈" | "⌉" => (true, false),
        _ => (true, true),
    };
    let mut s = Vec::new();
    if has_top {
        s.push(Seg::Move(p(near, top)));
        s.push(Seg::Line(p(far, top)));
    } else {
        s.push(Seg::Move(p(far, top)));
    }
    s.push(Seg::Line(p(far, bottom)));
    if has_bottom {
        s.push(Seg::Line(p(near, bottom)));
    }
    s
}

/// A brace's stroke, its point at `far` on the axis (`mid`).
fn brace((near, far): (f32, f32), (top, mid, bottom): (f32, f32, f32)) -> Vec<Seg> {
    let p = Point::new;
    let m = (far + near) / 2.0;
    let q = (bottom - top) / 4.0;
    vec![
        Seg::Move(p(near, top)),
        Seg::Cubic(p(m, top), p(m, top), p(m, top + q * 0.5)),
        Seg::Line(p(m, mid - q * 0.5)),
        Seg::Cubic(p(m, mid), p(m, mid), p(far, mid)),
        Seg::Cubic(p(m, mid), p(m, mid), p(m, mid + q * 0.5)),
        Seg::Line(p(m, bottom - q * 0.5)),
        Seg::Cubic(p(m, bottom), p(m, bottom), p(near, bottom)),
    ]
}

/// The room after column `c` of a matrix: an aligned pair's halves close, its pairs apart.
fn column_gap(env: Env, c: usize, size: f32) -> f32 {
    match env {
        Env::Aligned => {
            if c % 2 == 1 {
                size * 0.25
            } else {
                size * 1.0
            }
        }
        Env::Cases => size * 1.0,
        _ => size * 0.8,
    }
}

/// How column `c`'s cells are aligned: an aligned pair right then left, cases left, an array
/// as written, the others centered.
fn cell_align(env: Env, align: &[char], c: usize) -> char {
    match env {
        Env::Aligned => {
            if c.is_multiple_of(2) {
                'r'
            } else {
                'l'
            }
        }
        Env::Cases => 'l',
        Env::Array => align.get(c).copied().unwrap_or('c'),
        _ => 'c',
    }
}

/// A matrix's fences by its kind (cases: a brace on the left only).
fn fences_of(env: Env) -> (&'static str, &'static str) {
    match env {
        Env::PMatrix => ("(", ")"),
        Env::BMatrix => ("[", "]"),
        Env::BraceMatrix => ("{", "}"),
        Env::VMatrix => ("|", "|"),
        Env::DoubleVMatrix => ("‖", "‖"),
        Env::Cases => ("{", ""),
        _ => ("", ""),
    }
}
