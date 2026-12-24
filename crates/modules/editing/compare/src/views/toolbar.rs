//! The comparison's toolbar: the files' names and the count on the left, the steps after them,
//! and on the right the groups the mode asks for (Save, the mode, where to write, "all
//! from…"). The groups are measured before they're drawn: when they don't fit beside the
//! title, they go on rows under it (as many as a narrow tab needs), never over it; a title
//! still too long is cut with "…".

use crate::*;
use text_layout::TextSystem;
use ui_components::ds::type_scale;
use ui_components::ds::{ButtonKind, ButtonSpec, SegmentedSpec, button_size};

/// The toolbar's height on one row (logical pixels).
pub(crate) const ONE_ROW_H: f32 = 48.0;
/// Under the title: the title's row, then each of the groups' rows (logical pixels).
const TITLE_ROW_H: f32 = 40.0;
const GROUPS_ROW_H: f32 = 44.0;
/// The room at the bar's two ends (logical pixels).
const EDGE: f32 = 16.0;
/// How far one step button is from the next (logical pixels): its 26 and a 2 apart.
const STEP_ADVANCE: f32 = 28.0;
/// The room between two groups of the toolbar (logical pixels).
const GROUP_GAP: f32 = 12.0;
/// The room between two action buttons of one group (logical pixels).
const ACTION_GAP: f32 = 4.0;
/// The room after a name, and after the count (logical pixels).
const NAME_GAP: f32 = 8.0;
const TITLE_END: f32 = 12.0;
/// The least a file's name is cut to before the count gives way (logical pixels).
const NAME_LEAST: f32 = 60.0;

/// A group of the toolbar's right side, from the right.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Group {
    /// "Save to …  ⌘S".
    Save,
    /// Differences | Compose.
    Mode,
    /// Write to left | right.
    Target,
    /// Write by Hand (resolving).
    ByHand,
    /// All from left, All from right.
    TakeAll,
}

impl Compare {
    /// The toolbar's height at `width`: one row, or the title's row and the groups' rows
    /// under it when they don't fit beside the title.
    pub(crate) fn toolbar_height(
        &self,
        (text, ds): (&mut TextSystem, &Ctx<'_>),
        width: f32,
    ) -> f32 {
        let rows = self.groups_placed((text, ds), width).iter().filter_map(|g| g.1).max();
        match rows {
            Some(last) if self.toolbar_two_rows((text, ds), width) => {
                ds.px(TITLE_ROW_H) + (last + 1) as f32 * ds.px(GROUPS_ROW_H)
            }
            _ => ds.px(ONE_ROW_H),
        }
    }

    /// Whether the groups go under the title at `width`.
    fn toolbar_two_rows(&self, (text, ds): (&mut TextSystem, &Ctx<'_>), width: f32) -> bool {
        let groups = self.groups_width((text, ds));
        if groups <= 0.0 {
            return false;
        }
        let title = self.title_width(text, ds);
        let lead = ds.px(EDGE) + title + 2.0 * ds.px(STEP_ADVANCE) + ds.px(GROUP_GAP);
        lead + groups + ds.px(EDGE) > width
    }

    /// The shown groups, each with its row under the title (`None`: hidden): from the right,
    /// a group that doesn't fit in what its row has left starts the next row.
    fn groups_placed(
        &self,
        (text, ds): (&mut TextSystem, &Ctx<'_>),
        width: f32,
    ) -> [(Group, Option<usize>); 5] {
        let room = width - 2.0 * ds.px(EDGE);
        let (mut row, mut used) = (0, 0.0);
        self.groups().map(|(group, shown)| {
            if !shown {
                return (group, None);
            }
            let w = self.group_width((text, ds), group);
            if used > 0.0 && used + w > room {
                row += 1;
                used = 0.0;
            }
            used += w + ds.px(GROUP_GAP);
            (group, Some(row))
        })
    }

    pub(crate) fn paint_toolbar(&mut self, pen: &mut Pen<'_, '_>, bar: Rect) {
        let (icons, ds) = (pen.icons, pen.ds);
        ds::Divider::across((bar.min_x(), bar.max_x()), bar.max_y()).paint((pen.layer, ds));
        let two_rows = bar.size.height > ds.px(ONE_ROW_H) + 0.5;
        let title_row = if two_rows {
            Rect::new((bar.min_x(), bar.min_y()), (bar.size.width, ds.px(TITLE_ROW_H)))
        } else {
            bar
        };
        // The groups first: the title takes what they leave.
        let start = bar.max_x() - ds.px(EDGE);
        let (mut right, mut on_row) = (start, 0);
        for (group, row) in self.groups_placed((pen.text, ds), bar.size.width) {
            let Some(row) = row else { continue };
            let mid = if two_rows {
                title_row.max_y() + (row as f32 + 0.5) * ds.px(GROUPS_ROW_H)
            } else {
                bar.min_y() + bar.size.height / 2.0
            };
            if two_rows && row != on_row {
                (right, on_row) = (start, row);
            }
            self.paint_group(
                Pen { layer: pen.layer, text: pen.text, icons, ds },
                (mid, &mut right),
                group,
            );
        }
        let end = if two_rows { start } else { right + ds.px(GROUP_GAP) };
        let room = end - bar.min_x() - ds.px(EDGE) - 2.0 * ds.px(STEP_ADVANCE);
        let x = self
            .paint_title(Pen { layer: pen.layer, text: pen.text, icons, ds }, (title_row, room));
        let title_mid = title_row.min_y() + title_row.size.height / 2.0;
        self.paint_steps(Pen { layer: pen.layer, text: pen.text, icons, ds }, x, title_mid);
    }

    /// The groups the mode asks for, from the right, each with whether it's shown.
    fn groups(&self) -> [(Group, bool); 5] {
        let by_hand = self.resolving.as_ref().is_some_and(|r| r.by_hand.is_some());
        [
            // Composing: the result saved into its file (⌘S).
            (Group::Save, self.merge && self.writable()),
            (Group::Mode, self.writable() && self.resolving.is_none()),
            // With a read-only side there is only one file to write to: no choice shown.
            (Group::Target, self.merge && !self.read_only.contains(&true)),
            (Group::ByHand, self.resolving.is_some()),
            (Group::TakeAll, self.merge && !by_hand),
        ]
    }

    /// The shown groups' width, from the first's right edge to the last's left one.
    fn groups_width(&self, (text, ds): (&mut TextSystem, &Ctx<'_>)) -> f32 {
        let total: f32 = self
            .groups()
            .into_iter()
            .filter(|(_, shown)| *shown)
            .map(|(group, _)| self.group_width((text, ds), group) + ds.px(GROUP_GAP))
            .sum();
        (total - ds.px(GROUP_GAP)).max(0.0)
    }

    fn group_width(&self, (text, ds): (&mut TextSystem, &Ctx<'_>), group: Group) -> f32 {
        let h = ds.px(button_size::LARGE);
        let actions = |text: &mut TextSystem, items: &[(String, Hit, bool)]| {
            let widths: f32 = items
                .iter()
                .map(|(label, _, on)| {
                    let spec = ButtonSpec::new(ButtonKind::Soft).label(label).toggle(*on);
                    ds::button_width((text, ds), &spec, h)
                })
                .sum();
            widths + ds.px(ACTION_GAP) * items.len().saturating_sub(1) as f32
        };
        let segmented = |text: &mut TextSystem, items: &[(String, Hit); 2]| {
            ds::segmented_width(text, ds, &[items[0].0.as_str(), items[1].0.as_str()])
        };
        match group {
            Group::Save => {
                let label = self.save_label();
                let spec = ButtonSpec::new(ButtonKind::Primary).label(&label);
                ds::button_width((text, ds), &spec, h)
            }
            Group::Mode => segmented(text, &mode_items()),
            Group::Target => segmented(text, &target_items()),
            Group::ByHand => actions(text, &self.by_hand_items()),
            Group::TakeAll => actions(text, &take_all_items()),
        }
    }

    fn paint_group(&mut self, pen: Pen<'_, '_>, (mid, right): (f32, &mut f32), group: Group) {
        match group {
            Group::Save => self.paint_save(pen, mid, right),
            Group::Mode => self.paint_segmented(pen, (mid, right), (&mode_items(), self.merge)),
            Group::Target => {
                let right_chosen = self.target() == Side::Right;
                self.paint_segmented(pen, (mid, right), (&target_items(), right_chosen));
            }
            Group::ByHand => {
                let items = self.by_hand_items();
                self.paint_actions(pen, (mid, right), &items);
            }
            Group::TakeAll => self.paint_actions(pen, (mid, right), &take_all_items()),
        }
    }

    /// "Write by Hand", on while the result is written by hand.
    fn by_hand_items(&self) -> [(String, Hit, bool); 1] {
        let writing = self.resolving.as_ref().is_some_and(|r| r.by_hand.is_some());
        [(t("compare.by_hand"), Hit::ByHand, writing)]
    }

    /// "Save to …  ⌘S": the file the result goes to.
    fn save_label(&self) -> String {
        let path = match (&self.resolving, self.target()) {
            (Some(resolving), _) => &resolving.result,
            (None, Side::Left) => &self.left_path,
            (None, Side::Right) => &self.right_path,
        };
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        format!("{}  ⌘S", tr!("compare.save_to", name = name))
    }

    /// The two files' names and the count.
    fn title_parts(&self) -> ([String; 2], String) {
        let names = [0, 1].map(|i| {
            let path = if i == 0 { &self.left_path } else { &self.right_path };
            self.labels[i].clone().unwrap_or_else(|| file_name(path))
        });
        let summary = match &self.resolving {
            Some(resolving) => resolving_status(resolving),
            None => tr!("compare.changes", count = self.changes() as i64),
        };
        (names, format!("· {summary}"))
    }

    /// How wide the title is uncut, its room after it included.
    fn title_width(&self, text: &mut TextSystem, ds: &Ctx<'_>) -> f32 {
        let font = ds.ui_font(type_scale::FIELD);
        let strong = font.clone().with_weight(Font::SEMIBOLD);
        let (names, summary) = self.title_parts();
        let names: f32 = names.iter().map(|n| text.shape_line(n, &strong).width).sum();
        let arrow = text.shape_line("↔", &font).width;
        let summary = text.shape_line(&summary, &font).width;
        names + arrow + summary + 3.0 * ds.px(NAME_GAP) + ds.px(TITLE_END)
    }

    /// `a.php ↔ b.php · 3 differences`, from the row's left, in `room` at most (the names
    /// cut with "…", then the count left out); returns where it ends.
    pub(crate) fn paint_title(&self, pen: Pen<'_, '_>, (row, room): (Rect, f32)) -> f32 {
        let Pen { layer, text, ds, .. } = pen;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let font = ds.ui_font(type_scale::FIELD);
        let strong = font.clone().with_weight(Font::SEMIBOLD);
        let (mut names, summary) = self.title_parts();
        let arrow = text.shape_line("↔", &font);
        let mut count = Some(text.shape_line(&summary, &font));
        let fixed = |count: Option<f32>| {
            arrow.width
                + 2.0 * px(NAME_GAP)
                + count.map_or(0.0, |w| w + px(NAME_GAP) + px(TITLE_END))
        };
        let widths = names.each_ref().map(|n| text.shape_line(n, &strong).width);
        let mut budget = room - fixed(count.as_ref().map(|c| c.width));
        if widths[0] + widths[1] > budget {
            if budget < 2.0 * px(NAME_LEAST) {
                count = None;
                budget = room - fixed(None);
            }
            // The shorter name keeps what it needs (half at most); the other takes the rest.
            let budget = budget.max(0.0);
            let short = usize::from(widths[1] < widths[0]);
            let mut caps = [0.0; 2];
            caps[short] = widths[short].min(budget / 2.0);
            caps[1 - short] = budget - caps[short];
            for (name, cap) in names.iter_mut().zip(caps) {
                *name = ds::ellipsize_file(text, (name, &strong), cap);
            }
        }
        let mut x = row.min_x() + px(EDGE);
        for (i, label) in names.iter().enumerate() {
            if i == 1 {
                let at = (x, ds::optical_baseline(row.min_y(), row.size.height, &font));
                draw_text(layer, (&arrow, at, p.text_muted));
                x += arrow.width + px(NAME_GAP);
            }
            let name = text.shape_line(label, &strong);
            let at = (x, ds::optical_baseline(row.min_y(), row.size.height, &strong));
            draw_text(layer, (&name, at, p.text));
            x += name.width + px(NAME_GAP);
        }
        let Some(count) = count else { return x + px(TITLE_END) - px(NAME_GAP) };
        let at = (x, ds::optical_baseline(row.min_y(), row.size.height, &font));
        draw_text(layer, (&count, at, p.text_muted));
        x + count.width + px(TITLE_END)
    }

    /// Previous / next difference, from `x`.
    pub(crate) fn paint_steps(&mut self, pen: Pen<'_, '_>, mut x: f32, mid: f32) {
        let Pen { layer, text, icons, ds } = pen;
        for (label, hit) in [("↑", Hit::Prev), ("↓", Hit::Next)] {
            let r = ds::square_button(ds, (x, mid), button_size::MEDIUM);
            let spec =
                ButtonSpec::new(ButtonKind::Ghost).label(label).hovered(self.hover == Some(hit));
            ds::button(&mut Pen { layer, text, icons, ds }, r, spec);
            self.hits.push((r, hit));
            x += ds.px(STEP_ADVANCE);
        }
    }

    /// "Save to …  ⌘S", left of `right` (moved past it): lit once something was chosen
    /// (resolving: once no conflict is left).
    pub(crate) fn paint_save(&mut self, pen: Pen<'_, '_>, mid: f32, right: &mut f32) {
        let Pen { layer, text, icons, ds } = pen;
        let label = self.save_label();
        let dirty = self.can_save();
        let spec = ButtonSpec::new(ButtonKind::Primary)
            .label(&label)
            .enabled(dirty)
            .hovered(self.hover == Some(Hit::Save));
        let h = ds.px(button_size::LARGE);
        let w = ds::button_width((text, ds), &spec, h);
        let button = Rect::new((*right - w, mid - h / 2.0), (w, h));
        ds::button(&mut Pen { layer, text, icons, ds }, button, spec);
        if dirty {
            self.hits.push((button, Hit::Save));
        }
        *right = button.min_x() - ds.px(GROUP_GAP);
    }

    /// The shared segmented control ending at `right` (moved past it): its items (label,
    /// what a click does), the second chosen when `second`.
    pub(crate) fn paint_segmented(
        &mut self,
        pen: Pen<'_, '_>,
        (mid, right): (f32, &mut f32),
        (items, second): (&[(String, Hit); 2], bool),
    ) {
        let Pen { layer, text, icons, ds } = pen;
        let labels = [items[0].0.as_str(), items[1].0.as_str()];
        let hovered = items.iter().position(|(_, hit)| self.hover == Some(*hit));
        let spec = SegmentedSpec {
            right: *right,
            mid,
            labels: &labels,
            selected: usize::from(second),
            hovered,
        };
        let width = ds::segmented_width(text, ds, &labels);
        let hits = &mut self.hits;
        ds::segmented_with(&mut Pen { layer, text, icons, ds }, spec, |i, r| {
            hits.push((r, items[i].1))
        });
        *right -= width + ds.px(GROUP_GAP);
    }

    /// Soft buttons side by side ending at `right` (moved past them): their label, what a
    /// click does, turned on.
    pub(crate) fn paint_actions(
        &mut self,
        pen: Pen<'_, '_>,
        (mid, right): (f32, &mut f32),
        items: &[(String, Hit, bool)],
    ) {
        let Pen { layer, text, icons, ds } = pen;
        let h = ds.px(button_size::LARGE);
        let gap = ds.px(ACTION_GAP);
        let mut x = *right;
        for (label, hit, on) in items.iter().rev() {
            let spec = ButtonSpec::new(ButtonKind::Soft)
                .label(label)
                .toggle(*on)
                .hovered(self.hover == Some(*hit));
            let w = ds::button_width((text, ds), &spec, h);
            let r = Rect::new((x - w, mid - h / 2.0), (w, h));
            ds::button(&mut Pen { layer, text, icons, ds }, r, spec);
            self.hits.push((r, *hit));
            x = r.min_x() - gap;
        }
        *right = x + gap - ds.px(GROUP_GAP);
    }
}

/// Differences | Compose.
fn mode_items() -> [(String, Hit); 2] {
    [(t("compare.diff"), Hit::Mode(false)), (t("compare.merge"), Hit::Mode(true))]
}

/// Write to left | right.
fn target_items() -> [(String, Hit); 2] {
    [
        (format!("{} {}", t("compare.write_to"), t("compare.left")), Hit::Target(Side::Left)),
        (t("compare.right"), Hit::Target(Side::Right)),
    ]
}

/// All from left, All from right.
fn take_all_items() -> [(String, Hit, bool); 2] {
    [(t("compare.all_left"), Hit::AllLeft, false), (t("compare.all_right"), Hit::AllRight, false)]
}
