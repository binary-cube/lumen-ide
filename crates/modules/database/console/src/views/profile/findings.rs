//! "What can be optimized": a card per finding, the worst first (as the analysis sorts them:
//! the hot spot, then by severity and impact) — its severity's icon and color, its title,
//! the share of the time it touches, why (its figures written in), the step it's about (a
//! link), what to do, and the SQL it suggests colored, with Copy and Insert into console
//! (appended, selected, never run), and "Ignore in this console". A click on a card chooses
//! its step and lights its place in the console. Without findings, "Nothing to report" and
//! what was checked; on a plan only estimated, "Run Explain Analyze for more advice".
//!
//! The cards are laid out once per width and set of findings ([`kernel::Memo`]); only those
//! in view are drawn.

use database::profile::derive::ProfileReport;
use database::profile::rules::Finding;
use kernel::{Memo, Point, Rect};
use render_api::{Quad, Scene};
use text_layout::{Font, TextSystem};
use ui_components::ds::Pen;
use ui_components::ds::space;
use ui_components::ds::type_scale;
use ui_components::ds::{self, ButtonKind, ButtonSpec, Ctx, Tone, button_size, radius};
use ui_components::{EdgeScrollbar, Palette};
use ui_kit::{draw_icon, draw_text};

use crate::profile::analysis;
use crate::profile::figures::{self, level};

/// Where a press on the list falls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FindingHit {
    Card(usize),
    Step(usize),
    Copy(usize),
    Insert(usize),
    Ignore(usize),
    /// "Show ignored (N)".
    ShowIgnored,
}

/// A card's lines, laid out.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Card {
    pub finding: usize,
    pub top: f32,
    pub height: f32,
    pub title: String,
    pub why: Vec<String>,
    pub step: Option<String>,
    pub fix: Vec<String>,
    pub sql: Vec<String>,
}

/// The cards for a width.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Cards {
    pub cards: Vec<Card>,
    pub height: f32,
}

/// Sizes (logical pixels).
const PAD: f32 = 12.0;
const GAP: f32 = 8.0;
const TITLE_H: f32 = 22.0;
const LINE_H: f32 = 17.0;
/// A card's share: its pill's alpha of the heat and the room beside its figure.
const SHARE_FILL: f32 = 0.22;
const SHARE_PAD: f32 = 6.0;
const CODE_H: f32 = 16.0;
const BUTTONS_H: f32 = button_size::MEDIUM;
/// A finding's card, as drawn and as its height is counted (logical pixels): above its title,
/// below the title, before the step's line, before the fix's lines, before the SQL, above the
/// buttons and below them (none: this little room), between buttons; its text's inset, its
/// text's least room; a fix's icon and its place; a line's baseline nudged down; the SQL's
/// block (its top inset, its text's inset).
const CARD_TOP: f32 = 8.0;
const TITLE_GAP: f32 = 2.0;
const STEP_GAP: f32 = 3.0;
const FIX_GAP: f32 = 4.0;
const SQL_GAP: f32 = 8.0;
const BUTTONS_GAP: f32 = 6.0;
const CARD_FOOT: f32 = 10.0;
const CARD_FOOT_BARE: f32 = 4.0;
const BUTTON_GAP: f32 = 6.0;
const CARD_PAD_X: f32 = 14.0;
const INNER_LEAST: f32 = 40.0;
const FIX_ICON: f32 = 12.0;
const FIX_ICON_X: f32 = 17.0;
const BASE_NUDGE: f32 = 2.0;
const SQL_TOP: f32 = 6.0;
const SQL_TEXT_X: f32 = 10.0;
/// The list (logical pixels): the cards' least width, the room "ignored" takes at the foot, a
/// severity's icon and its badge below the card's top; nothing found (its least height, its
/// text's room).
const CARDS_LEAST_W: f32 = 80.0;
const IGNORED_FOOT: f32 = 30.0;
const SEVERITY_ICON: f32 = 15.0;
const BADGE_TOP: f32 = 3.0;
const NOTHING_LEAST: f32 = 60.0;
const NOTHING_TEXT_ROOM: f32 = 32.0;
/// The tints: a reason's text (of the text's color), a fix (of the accent), a card chosen (of
/// its color: its ground, its border), hovered and at rest (of the text's color), the SQL's
/// block (its ground, its border).
const WHY_INK: f32 = 0.86;
const FIX_INK: f32 = 0.85;
const CARD_ON_FILL: f32 = 0.10;
const CARD_ON_EDGE: f32 = 0.9;
const CARD_HOVER_FILL: f32 = 0.05;
const CARD_FILL: f32 = 0.025;
const SQL_FILL: f32 = 0.05;
const SQL_EDGE: f32 = 0.6;

/// The findings' list (see the module's doc).
#[derive(Debug, Default)]
pub struct FindingsList {
    layout: Memo<(u32, u32, u64), Cards>,
    pub scroll: f32,
    bar: EdgeScrollbar,
    hits: Vec<(Rect, FindingHit)>,
    tips: Vec<(Rect, String)>,
    pub hover: Option<FindingHit>,
    area: Rect,
    content: f32,
}

/// What the list draws.
pub struct ListPaint<'a> {
    pub area: Rect,
    pub scale: f32,
    pub text: &'a mut TextSystem,
    pub scene: &'a mut Scene,
    pub palette: &'a Palette,
    pub icons: &'a icons::Icons,
    pub report: &'a ProfileReport,
    pub findings: &'a [&'a Finding],
    /// Bumped when the findings shown change (ignored, filtered).
    pub generation: u64,
    pub selected: Option<usize>,
    pub ignored: usize,
    /// The console is there to insert into.
    pub can_insert: bool,
}

impl std::fmt::Debug for ListPaint<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListPaint").field("area", &self.area).finish_non_exhaustive()
    }
}

impl FindingsList {
    /// The cards of `findings` at `width` (physical pixels).
    pub fn cards(
        &mut self,
        (text, ds): (&mut TextSystem, &Ctx<'_>),
        (width, generation): (f32, u64),
        (findings, report): (&[&Finding], &ProfileReport),
    ) -> &Cards {
        let key = (width.to_bits(), ds.scale.to_bits(), generation);
        self.layout.get_or_update(key, || lay_out((text, ds), width, (findings, report)))
    }

    /// How many times the cards were laid out (tests: once per width).
    pub fn laid_out(&self) -> bool {
        self.layout.value().is_some()
    }

    pub fn hit(&self, p: Point) -> Option<FindingHit> {
        if !self.area.contains(p) {
            return None;
        }
        // The buttons before the cards they're in.
        self.hits.iter().rev().find(|(r, _)| r.contains(p)).map(|(_, h)| *h)
    }

    /// The tooltip of a button under `p`.
    pub fn tooltip_at(&self, p: Point) -> Option<ui_components::Tip> {
        if !self.area.contains(p) {
            return None;
        }
        let (r, tip) = self.tips.iter().rev().find(|(r, _)| r.contains(p))?;
        Some(ui_components::Tip::new(*r, tip.clone()))
    }

    /// Its scrollbar and the offset it moves, as a control of the view's.
    pub fn thumb(&mut self) -> ui_components::control::Thumb<'_> {
        ui_components::control::Thumb { bar: &mut self.bar, offset: &mut self.scroll }
    }

    /// The mouse at `p`: the row under it lit (its scrollbar is the view's control).
    pub fn hover(&mut self, p: Point) -> bool {
        let hit = self.hit(p);
        let changed = hit != self.hover;
        self.hover = hit;
        changed
    }

    pub fn scroll_by(&mut self, dy: f32) -> bool {
        let before = self.scroll;
        let max = (self.content - self.area.size.height).max(0.0);
        self.scroll = (self.scroll + dy).clamp(0.0, max);
        self.scroll != before
    }

    /// Card `i` brought into view (once laid out).
    pub fn reveal(&mut self, i: usize) {
        let Some(cards) = self.layout.value() else { return };
        let Some(card) = cards.cards.iter().find(|c| c.finding == i) else { return };
        let (top, bottom) = (card.top, card.top + card.height);
        if top < self.scroll || card.height > self.area.size.height {
            self.scroll = top;
        } else if bottom > self.scroll + self.area.size.height {
            self.scroll = bottom - self.area.size.height;
        }
    }

    /// The list in `area`: the cards in view, or what's said when there are none.
    pub fn paint(&mut self, ctx: ListPaint<'_>) {
        let ListPaint {
            area,
            scale,
            text,
            scene,
            palette: p,
            icons,
            report,
            findings,
            generation,
            selected,
            ignored,
            can_insert,
        } = ctx;
        let ds = Ctx::new(p, scale);
        let px = |v: f32| ds.px(v);
        self.area = area;
        self.hits.clear();
        self.tips.clear();
        let width = (area.size.width - px(PAD) * 2.0).max(px(CARDS_LEAST_W));
        let cards = self.cards((text, &ds), (width, generation), (findings, report)).clone();
        let footer = if ignored > 0 { px(IGNORED_FOOT) } else { 0.0 };
        self.content = cards.height + footer + px(PAD);
        self.scroll = self.scroll.clamp(0.0, (self.content - area.size.height).max(0.0));
        let layer = scene.push_layer(Some(area));
        if cards.cards.is_empty() {
            paint_nothing(&mut Pen { layer, text, icons, ds: &ds }, (area, footer), report);
        }
        let left = area.min_x() + px(PAD);
        for card in &cards.cards {
            let top = area.min_y() + px(PAD) + card.top - self.scroll;
            if top > area.max_y() || top + card.height < area.min_y() {
                continue;
            }
            let Some(f) = findings.get(card.finding) else { continue };
            let lvl = level(f.severity);
            let color = if f.is_problem() { lvl.color(p) } else { p.heat(f.impact as f32) };
            let r = Rect::new((left, top.round()), (width, card.height));
            let on = selected == Some(card.finding);
            let hovered = matches!(self.hover, Some(FindingHit::Card(i)) if i == card.finding);
            paint_card_frame((layer, &ds), r, (color, on, hovered));
            self.hits.push((r, FindingHit::Card(card.finding)));
            let x = r.min_x() + px(CARD_PAD_X);
            let right = r.max_x() - px(space::MD);
            let y = paint_card_head(
                &mut Pen { layer, text, icons, ds: &ds },
                (card, f, color),
                (r, x, right),
            );
            let tx = x + px(TEXT_INDENT);
            let mut y = self.paint_card_lines(
                &mut Pen { layer, text, icons, ds: &ds },
                card,
                (tx, right, y),
            );
            if !card.sql.is_empty() {
                y = paint_card_sql(
                    &mut Pen { layer, text, icons, ds: &ds },
                    &card.sql,
                    (tx, right, y),
                );
            }
            self.paint_card_buttons(
                &mut Pen { layer, text, icons, ds: &ds },
                (card, f, can_insert),
                (tx, right, y),
            );
        }
        if ignored > 0 {
            let y = area.min_y() + px(PAD) + cards.height - self.scroll + px(space::XS);
            self.paint_show_ignored(&mut Pen { layer, text, icons, ds: &ds }, (left, y), ignored);
        }
        self.bar.paint(scene, (p, scale), (area, self.content, self.scroll));
    }

    /// "Show the ignored ones (n)", under the cards at (`left`, `y`).
    fn paint_show_ignored(&mut self, pen: &mut Pen<'_, '_>, (left, y): (f32, f32), ignored: usize) {
        let px = |v: f32| pen.ds.px(v);
        let label = i18n::tr!("profile.view.show_ignored", count = ignored as i64);
        let spec = ButtonSpec::new(ButtonKind::Ghost)
            .label(&label)
            .rest_tone(Tone::Neutral)
            .hovered(self.hover == Some(FindingHit::ShowIgnored));
        let h = px(button_size::SMALL);
        let r = Rect::new((left, y), (ds::button_width((pen.text, pen.ds), &spec, h), h));
        ds::button(pen, r, spec);
        self.hits.push((r, FindingHit::ShowIgnored));
    }

    /// A card's lines under its title (from `y`): why, the step it's about (a link, lit
    /// under the mouse), what fixes it. Where they end.
    fn paint_card_lines(
        &mut self,
        pen: &mut Pen<'_, '_>,
        card: &Card,
        (tx, right, mut y): (f32, f32, f32),
    ) -> f32 {
        let p = pen.ds.palette;
        let px = |v: f32| pen.ds.px(v);
        let body = pen.ds.ui_font(type_scale::SECONDARY);
        for line in &card.why {
            let shaped = pen.text.shape_line(line, &body);
            draw_text(
                pen.layer,
                (
                    &shaped,
                    (tx.round(), ds::optical_baseline(y, px(LINE_H), &body)),
                    p.text.with_alpha(WHY_INK),
                ),
            );
            y += px(LINE_H);
        }
        if let Some(step) = &card.step {
            y += px(STEP_GAP);
            let hit = matches!(self.hover, Some(FindingHit::Step(i)) if i == card.finding);
            let label = ds::ellipsize(pen.text, (&format!("→ {step}"), &body), right - tx);
            let shaped = pen.text.shape_line(&label, &body);
            let c = if hit { p.accent } else { p.accent.with_alpha(FIX_INK) };
            draw_text(
                pen.layer,
                (&shaped, (tx.round(), ds::optical_baseline(y, px(LINE_H), &body)), c),
            );
            if hit {
                let base = ds::optical_baseline(y, px(LINE_H), &body) + px(BASE_NUDGE);
                pen.layer.quad(Quad::filled(
                    Rect::new((tx.round(), base), (shaped.width, pen.ds.line())),
                    c,
                ));
            }
            self.hits.push((
                Rect::new((tx, y), (shaped.width, px(LINE_H))),
                FindingHit::Step(card.finding),
            ));
            y += px(LINE_H);
        }
        if !card.fix.is_empty() {
            y += px(FIX_GAP);
            if let Some(id) = pen.icons.id("lightbulb") {
                let s = px(FIX_ICON);
                draw_icon(
                    (pen.layer, pen.icons),
                    (
                        id,
                        Rect::new(
                            ((tx - px(FIX_ICON_X)).round(), (y + (px(LINE_H) - s) / 2.0).round()),
                            (s, s),
                        ),
                        p.text_muted,
                    ),
                );
            }
            for line in &card.fix {
                let shaped = pen.text.shape_line(line, &body);
                draw_text(
                    pen.layer,
                    (
                        &shaped,
                        (tx.round(), ds::optical_baseline(y, px(LINE_H), &body)),
                        p.text_muted,
                    ),
                );
                y += px(LINE_H);
            }
        }
        y
    }

    /// A card's buttons at `y`: Copy, Insert into console (a suggestion's SQL), and Ignore
    /// (a problem's rule, for this console) at the right.
    fn paint_card_buttons(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (card, f, can_insert): (&Card, &Finding, bool),
        (tx, right, mut y): (f32, f32, f32),
    ) {
        let px = |v: f32| pen.ds.px(v);
        // The buttons: Copy, Insert into console (a suggestion's SQL); Ignore.
        y += px(BUTTONS_GAP);
        let mut bx = tx;
        let row = Rect::new((tx, y), (right - tx, px(BUTTONS_H)));
        if !card.sql.is_empty() {
            for (hit, icon, label, enabled) in [
                (FindingHit::Copy(card.finding), "copy", i18n::t("profile.view.copy_sql"), true),
                (
                    FindingHit::Insert(card.finding),
                    "arrow-down-to-line",
                    i18n::t("profile.view.insert"),
                    can_insert,
                ),
            ] {
                let spec = ButtonSpec::new(ButtonKind::Soft)
                    .icon(icon)
                    .label(&label)
                    .enabled(enabled)
                    .hovered(self.hover == Some(hit));
                let w = ds::button_width((pen.text, pen.ds), &spec, row.size.height);
                let r = Rect::new((bx.round(), row.min_y().round()), (w, row.size.height.round()));
                ds::button(pen, r, spec);
                if enabled {
                    self.hits.push((r, hit));
                }
                bx = r.max_x() + px(BUTTON_GAP);
            }
        }
        if !card.sql.is_empty() {
            self.tips.push((
                Rect::new((tx, row.min_y()), (bx - tx, row.size.height)),
                i18n::t("profile.view.insert_tip"),
            ));
        }
        // Ignore (a problem's rule, for this console): an icon at the right.
        if f.is_problem() {
            let ignore = FindingHit::Ignore(card.finding);
            let ir = Rect::new(
                ((right - row.size.height).round(), row.min_y()),
                (row.size.height, row.size.height),
            );
            let spec = ButtonSpec::new(ButtonKind::Ghost)
                .icon("eye-off")
                .hovered(self.hover == Some(ignore));
            ds::button(pen, ir, spec);
            self.hits.push((ir, ignore));
            self.tips.push((ir, i18n::t("profile.view.ignore")));
        }
    }
}

/// A card's frame: lit in its color while chosen, faintly under the mouse; the severity's
/// strip down its left.
fn paint_card_frame(
    (layer, ds): (&mut render_api::Layer, &Ctx<'_>),
    r: Rect,
    (color, on, hovered): (kernel::Rgba, bool, bool),
) {
    let p = ds.palette;
    let px = |v: f32| ds.px(v);
    let fill = if on {
        color.with_alpha(CARD_ON_FILL)
    } else if hovered {
        p.text.with_alpha(CARD_HOVER_FILL)
    } else {
        p.text.with_alpha(CARD_FILL)
    };
    let border = if on { color.with_alpha(CARD_ON_EDGE) } else { p.border };
    layer.quad(Quad::filled(r, fill).rounded(px(radius::MD)).bordered(ds.line(), border));
    ds::side_mark((layer, ds), r, (color, ds::SideMark { left: 1.0, inset: 8.0 }));
}

/// No findings: said, and why (an estimate: run it with Analyze; else the rules checked).
fn paint_nothing(pen: &mut Pen<'_, '_>, (area, footer): (Rect, f32), report: &ProfileReport) {
    let px = |v: f32| pen.ds.px(v);
    let estimated = !report.profile.depth.runs();
    let (title, detail) = if estimated {
        (i18n::t("profile.view.nothing"), i18n::t("profile.view.run_analyze"))
    } else {
        (
            i18n::t("profile.view.nothing"),
            i18n::tr!(
                "profile.view.checked",
                count = database::profile::rules::rules().len() as i64
            ),
        )
    };
    let room = Rect::new(
        (area.min_x(), area.min_y()),
        (area.size.width, (area.size.height - footer).max(px(NOTHING_LEAST))),
    );
    let detail = ds::wrap(
        pen.text,
        (&detail, &pen.ds.ui_font(type_scale::SECONDARY)),
        (area.size.width - px(NOTHING_TEXT_ROOM), 3),
    )
    .join(" ");
    ds::empty_state(pen, room, (&title, Some(&detail)));
}

/// A card's head: its icon and title, the share it touches at the right. Where its lines
/// start.
fn paint_card_head(
    pen: &mut Pen<'_, '_>,
    (card, f, color): (&Card, &Finding, kernel::Rgba),
    (r, x, right): (Rect, f32, f32),
) -> f32 {
    let p = pen.ds.palette;
    let px = |v: f32| pen.ds.px(v);
    let lvl = level(f.severity);
    let title_font = pen.ds.ui_font(type_scale::FIELD).with_weight(Font::SEMIBOLD);
    let small = pen.ds.ui_font(type_scale::LABEL);
    let mut y = r.min_y() + px(space::SM);
    // The icon and the title; the share it touches at the right.
    let icon = if f.is_problem() { lvl.icon() } else { "flame" };
    if let Some(id) = pen.icons.id(icon) {
        let s = px(SEVERITY_ICON);
        draw_icon(
            (pen.layer, pen.icons),
            (id, Rect::new((x.round(), (y + (px(TITLE_H) - s) / 2.0).round()), (s, s)), color),
        );
    }
    let share = figures::share(f.impact);
    let pill = ds::Badge::new(&share)
        .color(p.text)
        .fill(p.heat(f.impact as f32).with_alpha(SHARE_FILL))
        .size(ds::BadgeSize::Small)
        .pad(SHARE_PAD)
        .font(&small)
        .paint_right(pen, right, y + px(BADGE_TOP) + px(ds::BadgeSize::Small.height()) / 2.0);
    let tx = x + px(TEXT_INDENT);
    let title = ds::ellipsize(
        pen.text,
        (&card.title, &title_font),
        (pill.min_x() - px(space::SM) - tx).max(0.0),
    );
    let shaped = pen.text.shape_line(&title, &title_font);
    draw_text(
        pen.layer,
        (&shaped, (tx.round(), ds::optical_baseline(y, px(TITLE_H), &title_font)), p.text),
    );
    y += px(TITLE_H) + px(TITLE_GAP);
    y
}

/// A suggestion's SQL from `y`, in its block, colored. Where it ends.
fn paint_card_sql(
    pen: &mut Pen<'_, '_>,
    sql: &[String],
    (tx, right, mut y): (f32, f32, f32),
) -> f32 {
    let p = pen.ds.palette;
    let px = |v: f32| pen.ds.px(v);
    let code = pen.ds.code_font(-1.5);
    y += px(SQL_GAP);
    let h = px(CODE_H) * sql.len() as f32 + px(space::MD);
    let block = Rect::new((tx.round(), y.round()), ((right - tx).round(), h.round()));
    pen.layer.quad(
        Quad::filled(block, p.text.with_alpha(SQL_FILL))
            .rounded(px(radius::SM))
            .bordered(pen.ds.line(), p.border.with_alpha(SQL_EDGE)),
    );
    let metrics = pen.text.metrics(&code);
    let mut ly = block.min_y() + px(SQL_TOP);
    for line in sql {
        ui_components::code_tokens::draw_code(
            pen.layer,
            pen.text,
            ui_components::CodeLine {
                source: line,
                extension: "sql",
                font: &code,
                x: block.min_x() + px(SQL_TEXT_X),
                baseline: ui_kit::centered_baseline(ly, px(CODE_H), &metrics),
                palette: p,
                max_x: block.max_x() - px(space::SM),
            },
        );
        ly += px(CODE_H);
    }
    y += h;
    y
}

/// The cards of `findings` for `width` (physical pixels): their lines wrapped.
pub fn lay_out(
    (text, ds): (&mut TextSystem, &Ctx<'_>),
    width: f32,
    (findings, report): (&[&Finding], &ProfileReport),
) -> Cards {
    let px = |v: f32| ds.px(v);
    let body = ds.ui_font(type_scale::SECONDARY);
    let inner = (width - px(CARD_PAD_X) - px(TEXT_INDENT) - px(space::MD)).max(px(INNER_LEAST));
    let mut out = Cards::default();
    let mut y = 0.0;
    for (i, f) in findings.iter().enumerate() {
        let t = analysis::texts(f);
        let why = ds::wrap(text, (&t.why, &body), (inner, 6));
        let fix =
            if t.fix.is_empty() { Vec::new() } else { ds::wrap(text, (&t.fix, &body), (inner, 4)) };
        let step = f
            .nodes
            .first()
            .and_then(|id| report.profile.get(*id))
            .map(database::profile::export::head);
        let sql: Vec<String> = f
            .suggestion
            .as_ref()
            .and_then(|s| s.sql())
            .map(|s| {
                let code = ds.code_font(-1.5);
                s.lines()
                    .flat_map(|line| {
                        let wrapped =
                            ds::wrap(text, (line, &code), (inner - px(SQL_TEXT_X * 2.0), 12));
                        if wrapped.is_empty() { vec![String::new()] } else { wrapped }
                    })
                    .collect()
            })
            .unwrap_or_default();
        let mut h = px(CARD_TOP) + px(TITLE_H) + px(TITLE_GAP) + px(LINE_H) * why.len() as f32;
        if step.is_some() {
            h += px(STEP_GAP) + px(LINE_H);
        }
        if !fix.is_empty() {
            h += px(FIX_GAP) + px(LINE_H) * fix.len() as f32;
        }
        if !sql.is_empty() {
            h += px(SQL_GAP) + px(CODE_H) * sql.len() as f32 + px(space::MD);
        }
        h += if sql.is_empty() && !f.is_problem() {
            px(CARD_FOOT_BARE)
        } else {
            px(BUTTONS_GAP) + px(BUTTONS_H) + px(CARD_FOOT)
        };
        out.cards.push(Card {
            finding: i,
            top: y,
            height: h.round(),
            title: t.title,
            why,
            step,
            fix,
            sql,
        });
        y += h.round() + px(GAP);
    }
    out.height = (y - px(GAP)).max(0.0);
    out
}

#[cfg(test)]
#[path = "../../../tests/unit/views/profile/findings.rs"]
mod tests;

/// Where a card's texts start after its icon (logical pixels).
const TEXT_INDENT: f32 = 22.0;
