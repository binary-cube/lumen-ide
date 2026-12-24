//! The bar painted: its tools by the layout, the pills, the notes on the right (read-only,
//! limited results) and what the last run did.

use super::*;
use ui_components::ds::Pen;
use ui_components::ds::type_scale;

/// The console's bar (logical pixels): a tool's pill's height, the status's icon, its text's start
/// and the room its icon takes, half a divider's height.
const TOOL_PILL_H: f32 = 28.0;
const STATUS_ICON: f32 = 13.0;
const STATUS_TEXT_X: f32 = 20.0;
const STATUS_ICON_ROOM: f32 = 22.0;
const DIVIDER_HALF: f32 = 9.0;

/// A notice's chip's height, the room on each side, its fill's and its outline's alpha of
/// its color (logical pixels).
const NOTICE_H: f32 = 22.0;
const NOTICE_PAD: f32 = 8.0;
const NOTICE_FILL: f32 = 0.10;
const NOTICE_BORDER: f32 = 0.35;

/// A notice of the bar (limited, read-only, production): its icon and label in `color`, in
/// a pill outlined in it.
fn notice_badge<'a>(
    (label, icon): (&'a str, &'a str),
    (color, font): (Rgba, &'a Font),
    icons: &'a icons::Icons,
) -> ds::Badge<'a> {
    ds::Badge::new(label)
        .color(color)
        .fill_alpha(NOTICE_FILL)
        .border(color.with_alpha(NOTICE_BORDER))
        .size(ds::BadgeSize::Custom(NOTICE_H))
        .pad(NOTICE_PAD)
        .font(font)
        .icon(icons, icon)
}

impl ConsoleBar {
    pub(super) fn paint_bar(&mut self, ctx: ToolbarPaint<'_>) {
        let ToolbarPaint { bounds: b, scale, text, scene, palette: p, icons } = ctx;
        let ds = Ctx::new(p, scale);
        let px = |v: f32| ds.px(v);
        let layer = scene.push_layer(Some(b));
        let mid = (b.min_y() + b.size.height / 2.0).round();
        // The line under it, between the bar and the text.
        ds::Divider::across((b.min_x(), b.max_x()), b.max_y() - ds.line()).paint((layer, &ds));

        let texts = self.bar_texts();
        let tx_value = texts.tx_value();
        let (tx_look, compact) = texts.looks(p);
        let small = ds.ui_font(type_scale::LABEL);
        let bold = small.clone().with_weight(Font::BOLD);
        let notice = |tool: Tool| notice(&texts, (tool, icons), (p, &small, &bold));
        let spec = BarSpec {
            transaction: self.snapshot.in_transaction,
            ..bar_spec((&texts, &notice), (text, &ds), (b, (tx_look, compact)))
        };
        let key = layout_key(&spec);
        let laid = self.layout.get_or_update(key, || layout::layout(&spec)).clone();
        self.hits.clear();
        paint_dividers((layer, &ds), &laid.dividers, mid);
        for &(tool, x, w) in &laid.placed {
            let enabled = self.enabled(tool);
            let hovered = self.hover == Some(tool) && enabled;
            let r = Rect::new((x, (mid - px(TOOL_PILL_H / 2.0)).round()), (w, px(TOOL_PILL_H)));
            match tool {
                Tool::Run
                | Tool::History
                | Tool::Params
                | Tool::Commit
                | Tool::Rollback
                | Tool::Stop
                | Tool::Settings
                | Tool::Services
                | Tool::More
                | Tool::RunMenu => {
                    paint_tool(
                        &mut Pen { layer, text, icons, ds: &ds },
                        (tool, r, mid),
                        (enabled, hovered),
                    );
                }
                Tool::Tx | Tool::Mode | Tool::Place | Tool::Source => {
                    let pills = Pills {
                        tx: (tx_value, tx_look),
                        mode: &texts.mode_label,
                        compact,
                        place: &texts.place_label,
                        source: texts.source_label.as_deref(),
                    };
                    let r = Rect::new((x, (mid - px(PILL_H) / 2.0).round()), (w, px(PILL_H)));
                    let pen = &mut Pen { layer, text, icons, ds: &ds };
                    if self.paint_pill(pen, (tool, r, (enabled, hovered)), &pills) {
                        self.hits.push((r, tool));
                    }
                    continue;
                }
                Tool::Status => {
                    let Some((label, error)) = &texts.status else { continue };
                    let room = laid.status_room - px(STATUS_ICON_ROOM);
                    self.paint_status(
                        &mut Pen { layer, text, icons, ds: &ds },
                        (x, mid, r),
                        (label, *error, room),
                    );
                    self.hits.push((r, tool));
                    continue;
                }
                Tool::Limited | Tool::ReadOnly | Tool::Production => {
                    let r = notice(tool).paint(&mut Pen { layer, text, icons, ds: &ds }, x, mid);
                    self.hits.push((r, tool));
                    continue;
                }
            }
            if enabled || tool == Tool::Params {
                self.hits.push((r, tool));
            }
        }
    }

    /// What the bar says: the transaction's mode (and whether one is open: failed or not),
    /// the run's mode, where it runs, the source attached, what ran last, its notices.
    fn bar_texts(&self) -> BarTexts {
        let tx_dot = match self.snapshot.tx {
            TxState::Failed => Some(true),
            _ if self.snapshot.tx.is_open() => Some(false),
            _ => None,
        };
        BarTexts {
            tx_label: self.tx_label(),
            // `Tx:` muted before the mode; an open transaction's dot (red: failed) before it.
            tx_prefix: i18n::tr!("console.tx_label", mode = "").trim().to_owned(),
            tx_dot,
            mode_label: i18n::t(match self.spec.mode {
                RunMode::Playground => "console.mode_playground",
                RunMode::Script => "console.mode_script",
            }),
            place_label: self.place_label(),
            source_label: self.spec.is_attached().then(|| self.source_label()),
            status: self.status(),
            limited: self.snapshot.limited || self.capabilities().limited,
            read_only: self.brief.as_ref().is_some_and(|s| s.read_only),
            production: self.production(),
            limited_label: i18n::t("console.limited"),
            read_only_label: i18n::t("console.read_only"),
            production_label: i18n::t("console.production_badge"),
        }
    }

    /// A pill `r` of the bar: the transaction's, the mode's (a dropdown), the place's or the
    /// source's (with the driver's icon). `false`: no such pill (no source attached).
    fn paint_pill(
        &self,
        pen: &mut Pen<'_, '_>,
        (tool, r, (enabled, hovered)): (Tool, Rect, (bool, bool)),
        pills: &Pills<'_>,
    ) -> bool {
        match tool {
            Tool::Tx => {
                let (value, look) = pills.tx;
                ds::dropdown_styled(pen, r, (pill_spec(value, hovered, enabled), look));
            }
            Tool::Mode => {
                ds::dropdown_styled(
                    pen,
                    r,
                    (pill_spec(pills.mode, hovered, enabled), pills.compact),
                );
            }
            _ => {
                let value = match (tool, pills.source) {
                    (Tool::Source, Some(label)) => label,
                    (Tool::Source, None) => return false,
                    _ => pills.place,
                };
                // An attached file's source pill has the driver's icon.
                let icon = match tool {
                    Tool::Place if self.spec.is_attached() => "database",
                    _ => self.brief.as_ref().map_or("database", |b| b.icon),
                };
                let field = (pill_spec(value, hovered, enabled), pills.compact);
                ds::dropdown_with_icon(pen, r, (field, icon));
            }
        }
        true
    }

    /// What runs or ran last: a loader while it runs, else its outcome's icon; its words cut
    /// to `room` (in the danger color when it failed).
    fn paint_status(
        &self,
        pen: &mut Pen<'_, '_>,
        (x, mid, r): (f32, f32, Rect),
        (label, error, room): (&str, bool, f32),
    ) {
        let p = pen.ds.palette;
        let px = |v: f32| pen.ds.px(v);
        let green = p.vcs_added;
        let font = pen.ds.ui_font(type_scale::SECONDARY);
        let running = self.snapshot.running.is_some();
        let icon_x = x;
        let s = px(STATUS_ICON);
        if running {
            ds::loader(pen, (icon_x, mid), &ds::Loader { size: 13.0, ..Default::default() });
        } else {
            let (icon, color) = if error {
                ("circle-alert", p.danger)
            } else if self.snapshot.last.as_ref().is_some_and(|l| l.cancelled) {
                ("square", p.text_muted)
            } else {
                ("check", green)
            };
            if let Some(id) = pen.icons.id(icon) {
                let ir = Rect::new((icon_x.round(), (mid - s / 2.0).round()), (s, s));
                draw_icon((pen.layer, pen.icons), (id, ir, color));
            }
        }
        let line = ds::ellipsize(pen.text, (label, &font), room.max(0.0));
        let shaped = pen.text.shape_line(&line, &font);
        let base = ds::optical_baseline(r.min_y(), r.size.height, &font);
        let color = if error { p.danger } else { p.text_muted };
        draw_text(pen.layer, (&shaped, ((x + px(STATUS_TEXT_X)).round(), base), color));
    }
}

/// A tool's icon on the bar, and its tone (running and committing: success, stopping: danger).
fn tool_icon(tool: Tool) -> (&'static str, Option<Tone>) {
    match tool {
        Tool::Run | Tool::Commit => {
            (if tool == Tool::Run { "play" } else { "check" }, Some(Tone::Success))
        }
        Tool::History => ("clock", None),
        Tool::Params => ("parameter", None),
        Tool::Rollback => ("undo", None),
        Tool::Stop => ("stop", Some(Tone::Danger)),
        Tool::Settings => ("gear", None),
        Tool::Services => ("services", None),
        _ => ("more-horizontal", None),
    }
}

/// What the bar's layout is kept by: its room and every part's width.
fn layout_key(spec: &BarSpec) -> LayoutKey {
    (
        spec.min_x.to_bits(),
        spec.max_x.to_bits(),
        spec.transaction,
        spec.tx_w.to_bits(),
        spec.mode_w.to_bits(),
        spec.place_w.to_bits(),
        spec.status_w.map(f32::to_bits),
        spec.limited_w.map(f32::to_bits),
        spec.read_only_w.map(f32::to_bits),
        spec.production_w.map(f32::to_bits),
        spec.source_w.map(f32::to_bits),
    )
}

/// A tool's button: its icon (in its tone), or the run menu's small chevron (a split
/// button's half, its hit the bar's height).
fn paint_tool(
    pen: &mut Pen<'_, '_>,
    (tool, r, mid): (Tool, Rect, f32),
    (enabled, hovered): (bool, bool),
) {
    let px = |v: f32| pen.ds.px(v);
    if tool == Tool::RunMenu {
        let back = Rect::new(
            (r.min_x(), (mid - px(button_size::SMALL) / 2.0).round()),
            (r.size.width, px(button_size::SMALL)),
        );
        let spec = ButtonSpec::new(ButtonKind::Ghost)
            .icon("chevron-down")
            .tone(Tone::Neutral)
            .enabled(enabled)
            .hovered(hovered);
        ds::button(pen, back, spec);
        return;
    }
    let (icon, tone) = tool_icon(tool);
    let mut spec = ButtonSpec::new(ButtonKind::Ghost).icon(icon).enabled(enabled).hovered(hovered);
    if let Some(tone) = tone {
        spec = spec.tone(tone);
    }
    ds::button(pen, r, spec);
}

/// The bar's pills' values and looks: the transaction's, the mode's, the place's, the
/// source's (an attached file's).
struct Pills<'a> {
    tx: (&'a str, ds::DropdownLook<'a>),
    mode: &'a str,
    compact: ds::DropdownLook<'a>,
    place: &'a str,
    source: Option<&'a str>,
}

/// What the bar says (see [`ConsoleBar::bar_texts`]).
struct BarTexts {
    tx_label: String,
    tx_prefix: String,
    /// An open transaction: failed or not.
    tx_dot: Option<bool>,
    mode_label: String,
    place_label: String,
    source_label: Option<String>,
    status: Option<(String, bool)>,
    limited: bool,
    read_only: bool,
    production: bool,
    limited_label: String,
    read_only_label: String,
    production_label: String,
}

impl BarTexts {
    /// The transaction's pill's look (its `Tx:`, an open one's dot: red when it failed), and
    /// the other pills'.
    fn looks(&self, p: &Palette) -> (ds::DropdownLook<'_>, ds::DropdownLook<'static>) {
        let tx = ds::DropdownLook {
            prefix: Some(&self.tx_prefix),
            dot: self.tx_dot.map(|failed| if failed { p.danger } else { p.warning }),
            compact: true,
            ..ds::DropdownLook::default()
        };
        (tx, ds::DropdownLook { compact: true, ..ds::DropdownLook::default() })
    }

    /// The transaction's mode without its `Tx:` (drawn muted before it).
    fn tx_value(&self) -> &str {
        self.tx_label.strip_prefix(self.tx_prefix.as_str()).unwrap_or(&self.tx_label).trim_start()
    }
}

/// A notice of the bar: limited results, production, read-only.
fn notice<'a>(
    texts: &'a BarTexts,
    (tool, icons): (Tool, &'a icons::Icons),
    (p, small, bold): (&Palette, &'a Font, &'a Font),
) -> ds::Badge<'a> {
    match tool {
        Tool::Limited => notice_badge((&texts.limited_label, "info"), (p.warning, small), icons),
        Tool::Production => {
            notice_badge((&texts.production_label, "alert"), (p.danger, bold), icons)
        }
        _ => notice_badge((&texts.read_only_label, "lock"), (p.text_muted, small), icons),
    }
}

/// The bar's parts' widths, for its layout.
fn bar_spec<'n>(
    (texts, notice): (&BarTexts, &dyn Fn(Tool) -> ds::Badge<'n>),
    (text, ds): (&mut text_layout::TextSystem, &Ctx<'_>),
    (b, (tx_look, compact)): (Rect, (ds::DropdownLook<'_>, ds::DropdownLook<'_>)),
) -> BarSpec {
    let px = |v: f32| ds.px(v);
    let font = ds.ui_font(type_scale::SECONDARY);
    let status_w =
        texts.status.as_ref().map(|(s, _)| text.shape_line(s, &font).width + px(STATUS_ICON_ROOM));
    let limited_w = texts.limited.then(|| notice(Tool::Limited).width(text, ds));
    let read_only_w = texts.read_only.then(|| notice(Tool::ReadOnly).width(text, ds));
    let production_w = texts.production.then(|| notice(Tool::Production).width(text, ds));
    let mut with_icon = |value: &str| {
        ds::dropdown_width_with_icon(text, ds, (pill_spec(value, false, true), compact))
    };
    let place_w = with_icon(&texts.place_label);
    let source_w = texts.source_label.as_deref().map(&mut with_icon);
    BarSpec {
        min_x: b.min_x(),
        max_x: b.max_x(),
        metrics: Metrics::new(px),
        transaction: false,
        tx_w: ds::dropdown_width(text, ds, (pill_spec(texts.tx_value(), false, true), tx_look)),
        mode_w: ds::dropdown_width(text, ds, (pill_spec(&texts.mode_label, false, true), compact)),
        place_w,
        status_w,
        limited_w,
        read_only_w,
        production_w,
        source_w,
    }
}

/// The lines between the bar's groups, at `xs`, centered on `mid`.
fn paint_dividers((layer, ds): (&mut render_api::Layer, &Ctx<'_>), xs: &[f32], mid: f32) {
    let px = |v: f32| ds.px(v);
    for x in xs {
        ds::Divider::down(*x, (mid - px(DIVIDER_HALF), mid + px(DIVIDER_HALF))).paint((layer, ds));
    }
}
