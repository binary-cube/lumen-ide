//! Painting the log: the commits with their graph, the selected commit's details and files, the
//! wrapped message.

use super::*;
use ui_components::ds::Pen;
use ui_components::ds::space;
use ui_components::ds::type_scale;

/// A commit row's highlight alphas: chosen, and under the mouse (edge to edge, square).
const ROW_CHOSEN_ALPHA: f32 = 0.16;
const ROW_HOVER_ALPHA: f32 = 0.04;
/// The heading's start, the room kept for its title before the buttons give way, half the
/// divider between their groups (logical pixels).
const HEADING_X: f32 = 20.0;
const TITLE_ROOM: f32 = 160.0;
const DIVIDER_HALF: f32 = 11.0;
/// The commits' graph (logical pixels): a lane, its start, its end's room, a lane's line, a
/// commit's node and its ring.
const LANE_W: f32 = 14.0;
const GRAPH_X: f32 = 14.0;
const GRAPH_END: f32 = 10.0;
const LANE_LINE: f32 = 1.6;
const NODE_R: f32 = 4.5;
const NODE_RING: f32 = 2.0;
/// The columns (logical pixels): a list narrower than this shows a narrow date, the date's
/// width otherwise, the author's at most; the room the summary keeps from the references,
/// between two references, the date's end.
const NARROW_LIST: f32 = 560.0;
const DATE_NARROW_W: f32 = 96.0;
const DATE_W: f32 = 120.0;
const AUTHOR_MAX_W: f32 = 150.0;
const SUMMARY_KEEP: f32 = 200.0;
const BADGE_GAP: f32 = 6.0;
const DATE_END: f32 = 14.0;
/// A summary not chosen, a little quieter (of the text's color).
const SUMMARY_INK: f32 = 0.92;

impl LogView {
    /// The toolbar: the title and what the log shows, then its buttons on the right.
    pub(super) fn paint_toolbar(&mut self, pen: &mut Pen<'_, '_>, bar: Rect) {
        let ds = pen.ds;
        pen.layer.quad(Quad::filled(
            Rect::new((bar.min_x(), bar.max_y()), (bar.size.width, ds.line())),
            ds.palette.card_border,
        ));
        let x = self.paint_heading(pen, bar);
        let x = self.paint_where(pen, bar, x);
        self.paint_buttons(pen, bar, x);
    }

    /// The toolbar's title and a loader while reading (a refresh, the next page). Returns
    /// where they end.
    pub(super) fn paint_heading(&mut self, pen: &mut Pen<'_, '_>, bar: Rect) -> f32 {
        let ds = pen.ds;
        let px = |v: f32| ds.px(v);
        let mid = bar.min_y() + bar.size.height / 2.0;
        let title_font = ds.ui_font(type_scale::HEADING_LG).with_weight(Font::SEMIBOLD);
        let heading = if self.path.is_some() { t("git.history_title") } else { t("git.log_title") };
        let title = pen.text.shape_line(&heading, &title_font);
        let mut x = bar.min_x() + px(HEADING_X);
        draw_text(
            pen.layer,
            (
                &title,
                (x, ds::optical_baseline(bar.min_y(), bar.size.height, &title_font)),
                ds.palette.text,
            ),
        );
        x += title.width + px(space::MD);
        // Reading (a refresh, the next page): a small loader by the title.
        if self.reading() {
            let spinner = ds::Loader { size: 14.0, ..ds::Loader::default() };
            let r = ds::loader(pen, (x, mid), &spinner);
            x = r.max_x() + px(space::MD);
        }
        x
    }

    /// From `x`: the file whose history this is, or the branch and how it stands against
    /// its upstream. Returns where they end.
    pub(super) fn paint_where(&self, pen: &mut Pen<'_, '_>, bar: Rect, mut x: f32) -> f32 {
        let ds = pen.ds;
        let px = |v: f32| ds.px(v);
        let mid = bar.min_y() + bar.size.height / 2.0;
        if let Some(path) = &self.path {
            let r = ds::Badge::new(path).tone(Tone::Accent).paint(pen, x, mid);
            x = r.max_x();
        } else if let Some(sync) = &self.sync {
            let branch = ds::Badge::new(&sync.branch).tone(Tone::Accent).paint(pen, x, mid);
            x = branch.max_x() + px(space::SM);
            let badge = crate::sync::sync_badge(sync);
            let label = match (&sync.upstream, badge.is_empty()) {
                (None, _) => t("git.no_upstream"),
                (Some(up), true) => tr!("git.in_sync", upstream = up.as_str()),
                (Some(up), false) => format!("{badge} · {up}"),
            };
            ds::Badge::new(&label).tone(Tone::Neutral).paint(pen, x, mid);
        }
        x
    }

    /// Buttons on the right: Refresh, Fetch, Pull, Push — an icon and a label; Push
    /// stands out when there are commits to send, Pull when there are some to bring.
    /// Those that would come too close to `x` are left out.
    pub(super) fn paint_buttons(&mut self, pen: &mut Pen<'_, '_>, bar: Rect, x: f32) {
        let ds = pen.ds;
        let px = |v: f32| ds.px(v);
        let mid = bar.min_y() + bar.size.height / 2.0;
        let mut right = bar.max_x() - px(space::LG);
        let (ahead, behind) = self.sync.as_ref().map_or((0, 0), |s| (s.ahead, s.behind));
        // From the right: the remote's (Push, Pull, Fetch, Refresh), a separator, Commit.
        let buttons = [
            Some((t("git.push"), "arrow-up", Hit::Command(crate::PUSH.0), ahead > 0)),
            Some((t("git.pull"), "arrow-down", Hit::Command(crate::PULL.0), behind > 0)),
            Some((t("git.fetch"), "download", Hit::Command(crate::FETCH.0), false)),
            Some((t("git.refresh"), "refresh", Hit::Refresh, false)),
            None,
            Some((t("git.commit_button"), "git-commit", Hit::Command(crate::COMMIT.0), false)),
        ];
        let h = px(ds::TOOLBAR_BUTTON_H);
        for button in buttons {
            let Some((label, icon, hit, lit)) = button else {
                if right - px(space::LG) < x + px(TITLE_ROOM) {
                    break;
                }
                ds::Divider::down(
                    (right - px(space::XS)).round(),
                    (mid - px(DIVIDER_HALF), mid + px(DIVIDER_HALF)),
                )
                .paint((pen.layer, ds));
                right -= px(space::LG);
                continue;
            };
            let w = ds::toolbar_button_width(pen.text, ds, &label);
            let r = Rect::new(((right - w).round(), (mid - h / 2.0).round()), (w, h));
            if r.min_x() < x + px(TITLE_ROOM) {
                break;
            }
            let hovered = self.hover == Some(hit);
            let spec = ds::ToolbarButton { label: &label, icon, accent: lit, hovered };
            ds::toolbar_button(pen, r, spec);
            self.hits.push((r, hit));
            right = r.min_x() - px(space::SM);
        }
    }

    pub(super) fn paint_rows(&mut self, pen: &mut Pen<'_, '_>, font: &Font) {
        let ds = pen.ds;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let row_h = self.row_h;
        let lane_w = px(LANE_W);
        let widest = self.rows().iter().map(|r| r.graph.width).max().unwrap_or(1).min(MAX_LANES);
        let graph_x = self.list.min_x() + px(GRAPH_X);
        let graph_w = widest as f32 * lane_w + px(GRAPH_END);
        let date_w =
            if self.list.size.width < px(NARROW_LIST) { px(DATE_NARROW_W) } else { px(DATE_W) };
        // A narrow list keeps the summary: no author column.
        let author_w = if self.list.size.width < px(NARROW_LIST) {
            0.0
        } else {
            px(AUTHOR_MAX_W).min(self.list.size.width * 0.2)
        };
        let first = (self.scroll / row_h).floor() as usize;
        let visible = (self.list.size.height / row_h).ceil() as usize + 2;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64);
        let lane_x = |lane: usize| graph_x + lane.min(MAX_LANES - 1) as f32 * lane_w + lane_w / 2.0;
        let line_w = px(LANE_LINE).max(1.0);
        for i in first..(first + visible).min(self.rows().len()) {
            let top = (self.list.min_y() + i as f32 * row_h - self.scroll).round();
            let row = Rect::new((self.list.min_x(), top), (self.list.size.width, row_h));
            let selected = self.chosen.contains(&i);
            ds::RowHighlight::new(selected, self.hover == Some(Hit::Row(i)))
                .radius(0.0)
                .selected_alpha(ROW_CHOSEN_ALPHA)
                .hover(ds::HoverFill::Faint(ROW_HOVER_ALPHA))
                .paint(pen.layer, ds, row);
            // Only the visible part: a row under the header must not take its clicks.
            if let Some(hit) = row.intersect(&self.list) {
                self.hits.push((hit, Hit::Row(i)));
            }
            let LogRow { entry, graph } = &self.rows()[i];
            let mid = top + row_h / 2.0;
            paint_graph(pen.layer, (graph, &lane_x, p), (top, row_h, line_w));
            // The commit: a dot (HEAD: a ring).
            let head = entry.refs.iter().any(|r| r.kind == RefKind::Head);
            let node = Point::new(lane_x(graph.column), mid);
            paint_node(pen.layer, (node, lane_color(p, graph.column), head), ds);
            // References, then the summary; author and age in right-aligned columns.
            let cols = LogColumns {
                x: graph_x + graph_w,
                right: self.list.max_x(),
                author_w,
                date_w,
                now,
            };
            paint_entry_text(pen, (entry, (top, row_h), selected), (cols, font));
        }
    }
}

/// A commit's dot on the graph at `node` in its lane's color (HEAD: a ring).
fn paint_node(
    layer: &mut render_api::Layer,
    (node, color, head): (Point, Rgba, bool),
    ds: &Ctx<'_>,
) {
    let (p, px) = (ds.palette, |v: f32| ds.px(v));
    let r = px(NODE_R);
    layer.quad(
        Quad::filled(Rect::new((node.x - r, node.y - r), (r * 2.0, r * 2.0)), color).rounded(r),
    );
    if head {
        let inner = r - px(NODE_RING);
        layer.quad(
            Quad::filled(
                Rect::new((node.x - inner, node.y - inner), (inner * 2.0, inner * 2.0)),
                p.editor_background,
            )
            .rounded(inner),
        );
    }
}

/// Where a log row's words go: the text from `x`, the list's right edge, the author's and
/// the age's columns (no author: 0), the time the ages count from.
#[derive(Clone, Copy)]
struct LogColumns {
    x: f32,
    right: f32,
    author_w: f32,
    date_w: f32,
    now: i64,
}

/// A commit's words on its row (`top`, `row_h` tall): its references (giving way to the
/// summary), its summary (plain when chosen), its author and its age in right-aligned
/// columns.
fn paint_entry_text(
    pen: &mut Pen<'_, '_>,
    (entry, (top, row_h), selected): (&version_control::LogEntry, (f32, f32), bool),
    (cols, font): (LogColumns, &Font),
) {
    let ds = pen.ds;
    let (p, px) = (ds.palette, |v: f32| ds.px(v));
    let small = ds.ui_font(type_scale::LABEL);
    let LogColumns { author_w, date_w, now, .. } = cols;
    let mid = top + row_h / 2.0;
    let mut x = cols.x;
    let text_right = cols.right - date_w - author_w - px(space::MD);
    for label in entry.refs.iter().filter(|r| r.kind != RefKind::Head) {
        // The summary keeps room: the references give way.
        if x > text_right - px(SUMMARY_KEEP) {
            break;
        }
        let tone = match label.kind {
            RefKind::Branch => Tone::Accent,
            _ => Tone::Neutral,
        };
        let name = label.name.clone();
        let badge = ds::Badge::new(&name).tone(tone).paint(pen, x, mid);
        x = badge.max_x() + px(BADGE_GAP);
    }
    let summary = ds::ellipsize(pen.text, (&entry.commit.summary, font), (text_right - x).max(0.0));
    let shaped = pen.text.shape_line(&summary, font);
    let base = ds::optical_baseline(top, row_h, font);
    draw_text(
        pen.layer,
        (
            &shaped,
            (x.round(), base),
            if selected { p.text } else { p.text.with_alpha(SUMMARY_INK) },
        ),
    );

    // Author and age, right-aligned columns.
    let small_base = ds::optical_baseline(top, row_h, &small);
    if author_w > 0.0 {
        let author =
            ds::ellipsize(pen.text, (&entry.commit.author, &small), author_w - px(space::MD));
        let shaped = pen.text.shape_line(&author, &small);
        draw_text(
            pen.layer,
            (&shaped, ((cols.right - date_w - author_w).round(), small_base), p.text_muted),
        );
    }
    let age = i18n::ago(now - entry.commit.time);
    let shaped = pen.text.shape_line(&age, &small);
    draw_text(
        pen.layer,
        (&shaped, ((cols.right - px(DATE_END) - shaped.width).round(), small_base), p.text_muted),
    );
}

/// The lanes' colors (a lane keeps its color: lines are easy to follow).
pub(super) fn lane_color(p: &Palette, lane: usize) -> Rgba {
    let colors = [
        p.accent,
        p.terminal_ansi[2],
        p.terminal_ansi[3],
        p.terminal_ansi[5],
        p.terminal_ansi[6],
        p.terminal_ansi[1],
        p.terminal_ansi[4],
    ];
    colors[lane % colors.len()]
}

/// A line `a → b`, `w` thick, as round dots (any angle, crisp enough at row scale).
pub(super) fn stroke(layer: &mut Layer, (a, b): (Point, Point), (w, color): (f32, Rgba)) {
    if (a.x - b.x).abs() < 0.5 {
        let (y0, y1) = (a.y.min(b.y), a.y.max(b.y));
        layer.quad(Quad::filled(Rect::new((a.x - w / 2.0, y0), (w, y1 - y0)), color));
        return;
    }
    let len = (b.x - a.x).hypot(b.y - a.y);
    let steps = (len / (w * 0.45).max(0.5)).ceil() as usize;
    for s in 0..=steps {
        let t = s as f32 / steps.max(1) as f32;
        // Eased across: the line leaves and arrives vertically (a soft S).
        let e = t * t * (3.0 - 2.0 * t);
        let q = Point::new(a.x + (b.x - a.x) * e, a.y + (b.y - a.y) * t);
        layer.quad(
            Quad::filled(Rect::new((q.x - w / 2.0, q.y - w / 2.0), (w, w)), color).rounded(w / 2.0),
        );
    }
}

/// `message` wrapped at words to `width` (a word longer than the line is cut); the first
/// paragraph bold. All of it: the details scroll.
pub(super) fn wrap_message(
    text: &mut TextSystem,
    (message, width): (&str, f32),
    (bold, body): (&Font, &Font),
) -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = Vec::new();
    let mut in_title = true;
    for paragraph in message.lines() {
        if paragraph.trim().is_empty() {
            in_title = false;
            if out.last().is_some_and(|(l, _)| !l.is_empty()) {
                out.push((String::new(), false));
            }
            continue;
        }
        let font = if in_title { bold } else { body };
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            let candidate =
                if line.is_empty() { word.to_owned() } else { format!("{line} {word}") };
            if line.is_empty() || text.shape_line(&candidate, font).width <= width {
                line = candidate;
            } else {
                out.push((ds::ellipsize(text, (&line, font), width), in_title));
                line = word.to_owned();
            }
        }
        out.push((ds::ellipsize(text, (&line, font), width), in_title));
    }
    while out.last().is_some_and(|(l, _)| l.is_empty()) {
        out.pop();
    }
    out
}

/// A row's graph: lanes running through, the lines from the commit's children above and to
/// its parents below.
pub(super) fn paint_graph(
    layer: &mut Layer,
    (graph, lane_x, p): (&GraphRow, &dyn Fn(usize) -> f32, &Palette),
    (top, row_h, w): (f32, f32, f32),
) {
    let (mid, bottom) = (top + row_h / 2.0, top + row_h);
    let node = lane_x(graph.column);
    for &lane in &graph.through {
        let x = lane_x(lane);
        stroke(layer, (Point::new(x, top), Point::new(x, bottom)), (w, lane_color(p, lane)));
    }
    for &lane in &graph.from_above {
        stroke(
            layer,
            (Point::new(lane_x(lane), top), Point::new(node, mid)),
            (w, lane_color(p, lane)),
        );
    }
    for &lane in &graph.to_below {
        stroke(
            layer,
            (Point::new(node, mid), Point::new(lane_x(lane), bottom)),
            (w, lane_color(p, lane)),
        );
    }
}
