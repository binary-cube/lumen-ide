//! The resources in the status bar: their pills and rows (memory, CPU, the engine), pinned or not.

use super::*;

impl Workbench {
    /// The resources pinned: small, as pills in the window's bottom-right corner, over their
    /// meter in the bar (whether the bar shows it or not).
    pub(super) fn paint_resource_pills(&mut self, text: &mut TextSystem, scene: &mut Scene) {
        let pills = self.resource_pills();
        if pills.is_empty() {
            return;
        }
        // In the cards' corner (their meter's right edge, when it's left of it), over
        // whatever is there (the editor, a bottom window): where their window opens too,
        // never moved by the panels' sizes.
        let mut corner = self.cards_corner();
        if let Some(item) = self.status_popover_anchor(RESOURCES) {
            corner.x = corner.x.min(item.max_x());
        }
        self.resource_pills.paint_pills(
            (scene, text),
            ui_workbench::PopoverLook {
                icons: &self.icons,
                palette: &self.palette,
                scale: self.scale,
            },
            (corner, &pills),
        );
    }

    /// What answers the tab's language now, as the servers' port names it (`None`: no
    /// server of it can answer — nothing to switch between).
    pub(in crate::workbench) fn engine_label(&self, tab: &Tab) -> Option<String> {
        self.project.as_ref()?;
        let servers = self.servers()?;
        servers.engine_label(self.data.id, tab.syntax.language().as_str())
    }

    /// What the app costs (CPU, RAM, GPU) as a meter of three small bars, gliding as they
    /// change: over it, its window with the last minute's graphs; a click pins it (the pills
    /// in the editor's corner) or unpins it.
    pub(super) fn push_resource_items(&self, right: &mut Vec<StatusItem>) {
        let Some((sample, gpu)) = &self.resources else { return };
        let palette = &self.palette;
        let color = |s| ui_workbench::charts::spark::series_color(palette, s);
        let trail = &self.resource_trail;
        let mut bars = vec![
            ((sample.cpu / 100.0).clamp(0.0, 1.0), color(Series::Cpu)),
            (level(sample.ram_bytes as f32, &trail.ram), color(Series::Memory)),
        ];
        if let Some(gpu) = gpu {
            bars.push((level(gpu.total() as f32, &trail.gpu), color(Series::Gpu)));
        }
        let (cpu, ram, gpu) = resource_texts(sample, gpu.as_ref());
        right.push(
            StatusItem { menu_icon: Some("cpu"), ..StatusItem::meter(bars) }
                .clickable(RESOURCES)
                .grouped()
                .menu_label(tr!("status.resources_now", cpu = cpu, ram = ram, gpu = gpu)),
        );
    }

    /// The resources window's rows: the last minute of each, as a graph, and its value now.
    pub(super) fn resource_rows(&self) -> Vec<PopoverRow> {
        let Some((sample, gpu)) = &self.resources else { return Vec::new() };
        let palette = &self.palette;
        let columns = (150.0 * self.scale) as usize;
        let (cpu, ram, gpu_text) = resource_texts(sample, gpu.as_ref());
        let series = |label: &str,
                      values: &VecDeque<f32>,
                      (reduce, format): (Reduce, fn(f32) -> String),
                      s,
                      value: String,
                      floor: f32| {
            let peak = values.iter().copied().fold(0.0_f32, f32::max);
            let icon = match s {
                Series::Cpu => "cpu",
                Series::Memory => "memory",
                Series::Gpu => "gpu",
                Series::Network => "globe",
                Series::Disk => "hard-drive",
            };
            PopoverRow::Series {
                label: tr!(label),
                plot: Plot::build(
                    Samples::from_slices(values.as_slices()),
                    (TRAIL, columns),
                    reduce,
                ),
                max: (peak * 1.2).max(floor),
                color: ui_workbench::charts::spark::series_color(palette, s),
                value,
                icon: Some(icon),
                format,
                step: 1,
            }
        };
        let trail = &self.resource_trail;
        let mb = 1_048_576.0;
        let mut rows = vec![
            series("status.cpu", &trail.cpu, (Reduce::Max, percent_text), Series::Cpu, cpu, 5.0),
            series("status.ram", &trail.ram, (Reduce::Last, bytes_text), Series::Memory, ram, mb),
        ];
        if gpu.is_some() {
            rows.push(series(
                "status.gpu",
                &trail.gpu,
                (Reduce::Last, bytes_text),
                Series::Gpu,
                gpu_text,
                mb,
            ));
        }
        // What the system's monitor adds to the app's figure: the programs it started (the
        // terminals' shells and what runs in them, language servers, agents). A click: the
        // Task Manager, each one there. Shown even while none runs (`0`), so the window
        // keeps its shape.
        rows.push(PopoverRow::Value {
            label: tr!("status.programs"),
            value: tr!(
                "status.programs_value",
                count = sample.programs,
                memory = memory_text(sample.programs_bytes)
            ),
            action: Some(workbench_model::SHOW_RESOURCES.0),
            icon: Some("app-window"),
        });
        // The sum the system's monitor shows for the app (its own memory and its
        // programs'): the two rows above, added, so nothing looks hidden.
        rows.push(PopoverRow::Value {
            label: tr!("status.total"),
            value: memory_text(sample.ram_bytes.saturating_add(sample.programs_bytes)),
            action: None,
            icon: Some("layers"),
        });
        rows
    }

    /// The resources as the pinned pills say them: each value in its series' color.
    pub(in crate::workbench) fn resource_pills(&self) -> Vec<ui_workbench::status_popover::Pill> {
        let Some((sample, gpu)) = &self.resources else { return Vec::new() };
        let (cpu, ram, gpu_text) = resource_texts(sample, gpu.as_ref());
        let color = |s| ui_workbench::charts::spark::series_color(&self.palette, s);
        let pill = |label: &str, value: String, s| ui_workbench::status_popover::Pill {
            label: tr!(label),
            value,
            color: color(s),
            more: None,
        };
        // The RAM: the app's, then the total the system shows for it (its programs' added).
        let total = memory_text(sample.ram_bytes.saturating_add(sample.programs_bytes));
        let ram = ui_workbench::status_popover::Pill {
            more: Some(total),
            ..pill("status.ram", ram, Series::Memory)
        };
        let mut pills = vec![pill("status.cpu", cpu, Series::Cpu), ram];
        if gpu.is_some() {
            pills.push(pill("status.gpu", gpu_text, Series::Gpu));
        }
        pills
    }

    /// The resources window pinned (the setting, read once).
    pub(in crate::workbench) fn resources_pinned(&mut self) -> bool {
        *self.resources_pinned.get_or_insert_with(|| {
            crate::config::settings().get(&crate::settings::RESOURCES_PINNED)
        })
    }

    /// The resources window pinned or not, kept for the next start.
    pub(in crate::workbench) fn pin_resources(&mut self, pinned: bool) {
        self.resources_pinned = Some(pinned);
        if let Err(e) = crate::config::settings().set(&crate::settings::RESOURCES_PINNED, pinned) {
            tracing::warn!(error = %e, "the resources window's pin wasn't saved");
        }
    }

    /// Where the bar's windows and the resources' pills end (bottom-right, physical): the
    /// bar's popover gap above it, and as far from the cards' right edge (the editor's, a
    /// side or bottom window's: left of the side's buttons) as from their bottom — so they
    /// seem to belong to the cards.
    pub(in crate::workbench) fn cards_corner(&self) -> kernel::Point {
        let gap = (ui_workbench::ds::POPOVER_GAP * self.scale).round();
        let bottom = self.status.bounds().min_y() - gap;
        let cards = std::iter::once(self.card)
            .chain(std::iter::once(self.tools.bottom_bounds))
            .chain(self.tools.sides.iter().map(|s| s.bounds))
            .filter(|r| r.size.width > 0.0 && r.size.height > 0.0);
        let (right, low) = cards.fold((self.card.max_x(), self.card.max_y()), |(r, b), c| {
            (r.max(c.max_x()), b.max(c.max_y()))
        });
        let inset = (low - bottom).max(gap);
        kernel::Point::new((right - inset).round(), bottom)
    }

    /// The resources' meter clicked: pinned if they weren't, unpinned if they were (what
    /// their window's pin and the pills' pin do), their window closed either way.
    pub(in crate::workbench) fn toggle_resources_pin(&mut self) {
        let pinned = !self.resources_pinned();
        self.status_popover.close();
        if !pinned {
            self.resource_pills.close();
        } else if self.resources.is_some() && !self.resource_pills.is_open() {
            // Their pills at once (not at the next frame: the mouse moving meanwhile would
            // open their window over the meter as well).
            self.resource_pills.open(RESOURCES, Rect::default());
            self.resource_pills.set_pinned(true);
        }
        self.pin_resources(pinned);
    }
}
