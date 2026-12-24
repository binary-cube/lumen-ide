//! A hover card's parameters: their columns and labels, chips and docs.

use super::*;

/// The parameters' columns (logical pixels): the gap after the labels, a value's least room,
/// a chip's row, below the list; a parameter's note (its least room, nudged after its chips).
const LABEL_GAP: f32 = 12.0;
const VALUE_LEAST: f32 = 160.0;
const CHIP_ROW_H: f32 = 22.0;
const PARAMS_FOOT: f32 = 6.0;
const DOC_LEAST: f32 = 40.0;
const DOC_NUDGE: f32 = 2.0;

impl<'a> Builder<'a> {
    /// Parameters and source, in two columns: the labels, then the values. Returns where
    /// the separator above them goes.
    pub(super) fn columns(&mut self, card: &HoverCard, ts: &mut TextSystem) -> f32 {
        let (pad, ui_h) = (self.pad, self.ui_h);
        self.y += self.px(space::MD);
        let separator_y = self.y;
        self.y += self.px(space::MD);
        let label_w = [&card.labels.0, &card.labels.1]
            .iter()
            .map(|l| ts.shape_line(l, &self.ui).width)
            .fold(0.0, f32::max);
        let vx = pad + label_w + self.px(LABEL_GAP);
        let value_w = (self.inner - (vx - pad)).max(self.px(VALUE_LEAST));
        let chip_h = self.px(CHIP_ROW_H);
        let cols = Columns { vx, value_w, chip_h, row_h: chip_h.max(ui_h) + self.px(space::XS) };
        if !card.params.is_empty() {
            self.row_label(ts, &card.labels.0, cols);
            for param in &card.params {
                let x = self.param_chips(ts, (param, &card.extension), cols);
                if let Some(doc) = param.doc.as_deref() {
                    self.param_doc(ts, (doc, x), cols);
                }
                self.y += cols.row_h;
            }
            self.y += self.px(PARAMS_FOOT);
        }
        if let Some(source) = &card.source {
            self.row_label(ts, &card.labels.1, cols);
            self.source(ts, source, cols);
        }
        separator_y
    }

    /// A row's label, in the first column.
    pub(super) fn row_label(&mut self, ts: &mut TextSystem, text: &str, cols: Columns) {
        let shaped = ts.shape_line(text, &self.ui);
        self.ops.push(Op::Text {
            x: self.pad,
            baseline: centered_baseline(self.y, cols.row_h, &self.um),
            line: shaped,
            color: self.palette.text_muted,
        });
    }

    /// A parameter's `Type` and `$name` as chips. Returns where they end.
    pub(super) fn param_chips(
        &mut self,
        ts: &mut TextSystem,
        (param, extension): (&CardParam, &str),
        cols: Columns,
    ) -> f32 {
        let (palette, y, Columns { vx, chip_h, row_h, .. }) = (self.palette, self.y, cols);
        let mut x = vx;
        // The code's colors: built-in types as keywords, names as variables.
        let (keyword, variable) =
            palette.syntax.map_or((palette.terminal_ansi[5], palette.terminal_ansi[1]), |c| {
                (c.keyword, c.variable)
            });
        let ty_color = match param.ty.as_deref() {
            Some(ty) if crate::code_tokens::is_keyword(extension, ty.trim_start_matches('?')) => {
                keyword
            }
            _ => palette.code_text,
        };
        let chips = [(param.ty.as_deref(), ty_color), (Some(param.name.as_str()), variable)];
        for (chip, color) in chips {
            let Some(chip) = chip else { continue };
            let badge = CardBadge {
                label: one_line(chip).into_owned(),
                color,
                fill: Some(palette.text.with_alpha(CODE_FILL)),
                font: self.chip_font.clone(),
                height: chip_h / self.scale,
                radius: Some(CODE_RADIUS),
                pad: CODE_PAD,
            };
            let w = badge.badge().width(ts, &Ctx::new(palette, self.scale));
            self.ops.push(Op::Badge { x, mid: y + row_h / 2.0, badge });
            x += w + self.px(space::XS);
        }
        self.widest = self.widest.max(x - self.pad);
        x
    }

    /// A parameter's `– description`, beside its chips (ending at `x`), then under them.
    pub(super) fn param_doc(&mut self, ts: &mut TextSystem, (doc, x): (&str, f32), cols: Columns) {
        let Columns { vx, value_w, row_h, .. } = cols;
        let first = (vx + value_w - x - self.px(space::XS)).max(self.px(DOC_LEAST));
        let lines = flow((&format!("– {doc}"), first, value_w), (&self.ui, ts));
        for (i, line) in lines.iter().enumerate() {
            // Continuation lines hang under the description's start (unless the chips take
            // most of the row).
            let hang = if x - vx < value_w * 0.5 { x + self.px(DOC_NUDGE) } else { vx };
            let lx = if i == 0 { x + self.px(DOC_NUDGE) } else { hang };
            let shaped = ts.shape_line(line, &self.ui);
            self.widest = self.widest.max(lx + shaped.width - self.pad);
            self.ops.push(Op::Text {
                x: lx,
                baseline: centered_baseline(self.y, row_h, &self.um),
                line: shaped,
                color: self.palette.text,
            });
            if i + 1 < lines.len() {
                self.y += self.ui_h;
            }
        }
    }
}
