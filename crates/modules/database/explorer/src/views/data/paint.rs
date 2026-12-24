//! Drawing the data view: the tables' list (a SQLite file), the shown table's header (its
//! name, what it is, Data / Structure), the unsaved text's notice (a CSV), then the grid or
//! the structure.

use database::TableKind;
use kernel::Rect;
use render_api::Quad;
use text_layout::{Font, TextSystem};
use ui_components::data_grid::{GridPaint, grouped};
use ui_components::ds::Pen;
use ui_components::ds::ScenePen;
use ui_components::ds::space;
use ui_components::ds::type_scale;
use ui_components::ds::{self, Ctx, Tone, radius};
use ui_components::{SplitterStyle, ViewerPaint};
use ui_kit::draw_text;

use super::{DataView, Hit, Tab};

/// The header's height over the grid (logical pixels).
const HEADER_H: f32 = 52.0;
/// A list row's height.
const ROW_H: f32 = 32.0;
/// The space over the list's first row: centered in the grid toolbar's band beside it.
const LIST_TOP: f32 = (ui_components::data_grid::TOOLBAR_HEIGHT - ROW_H) / 2.0;
/// The strip between the list and the data (logical pixels).
const SEPARATOR_STRIP: f32 = 8.0;
/// The banners above the data (logical pixels): "save first" and an export's heights, their
/// middle nudged up, their icon and its place, their text's start and least room and its line,
/// a button's height, the export's progress along the bottom; their grounds (of the accent, of
/// the warning color).
const SAVE_FIRST_H: f32 = 34.0;
const EXPORT_H: f32 = 40.0;
const BANNER_NUDGE: f32 = 1.0;
const BANNER_ICON: f32 = 14.0;
const BANNER_ICON_X: f32 = 14.0;
const BANNER_TEXT_X: f32 = 38.0;
const BANNER_TEXT_LEAST: f32 = 40.0;
const BANNER_LINE_H: f32 = 20.0;
const BANNER_BUTTON_H: f32 = 26.0;
const SAVE_FIRST_ROOM: f32 = 60.0;
const PROGRESS_H: f32 = 3.0;
const EXPORT_FILL: f32 = 0.07;
const SAVE_FIRST_FILL: f32 = 0.10;
/// The tables' list (logical pixels): its empty text below the top, a row's inset, its icon
/// and place, its text's start and the room it leaves, a count's gap and its right inset; the
/// head (its icon, its text's start and room, its count's inset); its ground (of the text's
/// color).
const EMPTY_TEXT_DOWN: f32 = 22.0;
const ROW_INSET: f32 = 6.0;
const ROW_ICON: f32 = 14.0;
const ROW_ICON_X: f32 = 10.0;
const ROW_TEXT_X: f32 = 32.0;
const ROW_TEXT_ROOM: f32 = 40.0;
const COUNT_GAP: f32 = 10.0;
const COUNT_RIGHT_ROW: f32 = 10.0;
const HEAD_ICON: f32 = 15.0;
const HEAD_TEXT_X: f32 = 40.0;
const HEAD_TEXT_ROOM: f32 = 46.0;
const COUNT_RIGHT: f32 = 14.0;
const LIST_FILL: f32 = 0.015;
/// The table's title (logical pixels): its icon, after it, the least room for the name, the
/// room a badge needs, after the tabs' buttons.
const TITLE_ICON: f32 = 16.0;
const TITLE_GAP: f32 = 10.0;
const TITLE_LEAST: f32 = 24.0;
const BADGE_ROOM: f32 = 80.0;
const TABS_GAP: f32 = 2.0;

impl DataView {
    pub(super) fn paint_view(&mut self, ctx: ViewerPaint<'_>) {
        let ViewerPaint { bounds: b, scale, text, scene, palette: p, icons, .. } = ctx;
        let ds = Ctx::new(p, scale);
        let px = |v: f32| ds.px(v);
        self.last_scale = scale;
        let layer = scene.push_layer(Some(b));
        layer.quad(Quad::filled(b, p.editor_background));

        if let Some(error) = self.error() {
            ds::empty_state(
                &mut Pen { layer, text, icons, ds: &ds },
                b,
                (&i18n::t("database.open_failed"), Some(error)),
            );
            return;
        }

        // The tables' list (a database of several; a CSV is one table).
        let mut right = b;
        if !self.is_text() {
            let width = px(self.list_width).min(b.size.width * 0.5);
            let list = Rect::new((b.min_x(), b.min_y()), (width, b.size.height));
            self.list_area = list;
            self.paint_list((scene, text), (icons, &ds), list);
            let strip = px(SEPARATOR_STRIP);
            self.splitter.set_style(SplitterStyle::from_palette(p));
            self.splitter.set_bounds(
                Rect::new(
                    ((list.max_x() - strip / 2.0).round(), b.min_y()),
                    (strip, b.size.height),
                ),
                scale,
            );
            right = Rect::new((list.max_x(), b.min_y()), (b.max_x() - list.max_x(), b.size.height));
        } else {
            self.list_area = Rect::default();
            self.splitter.set_bounds(Rect::default(), scale);
        }

        // The header: the table, what it is, Data / Structure.
        let header = Rect::new((right.min_x(), right.min_y()), (right.size.width, px(HEADER_H)));
        let layer = scene.push_layer(Some(header));
        self.paint_header((layer, text), (icons, &ds), header);
        let mut top = header.max_y();
        if self.is_text() && self.unsaved {
            let banner = Rect::new((right.min_x(), top), (right.size.width, px(SAVE_FIRST_H)));
            let layer = scene.push_layer(Some(banner));
            paint_save_first((layer, text), (icons, &ds), banner);
            top = banner.max_y();
        }
        // An export running: how far, and its Cancel.
        if self.export.is_some() {
            let banner = Rect::new((right.min_x(), top), (right.size.width, px(EXPORT_H)));
            let layer = scene.push_layer(Some(banner));
            self.paint_export((layer, text), (icons, &ds), banner);
            top = banner.max_y();
        }
        let area =
            Rect::new((right.min_x(), top), (right.size.width, (right.max_y() - top).max(0.0)));
        self.structure_area = area;
        match self.tab {
            Tab::Data => self.paint_data((scene, text), (icons, &ds), area),
            Tab::Structure => {
                self.paint_structure(&mut ScenePen { scene, text, icons, ds: &ds }, area)
            }
        }
        if !self.is_text() {
            self.splitter.paint(scene);
        }
    }

    /// The data tab: the grid (and a pane beside it, a module's over its rows), or the
    /// tables loading, or none.
    fn paint_data(
        &mut self,
        (scene, text): (&mut render_api::Scene, &mut TextSystem),
        (icons, ds): (&icons::Icons, &Ctx<'_>),
        area: Rect,
    ) {
        let (p, scale) = (ds.palette, ds.scale);
        match &mut self.grid {
            Some(grid) => {
                let (grid_area, pane_area) = match &mut self.panes {
                    Some(panes) => {
                        panes.whole = area;
                        panes.host.split(area, scale)
                    }
                    None => (area, None),
                };
                grid.paint(GridPaint { bounds: grid_area, scale, text, scene, palette: p, icons });
                if let (Some(rect), Some(pane)) =
                    (pane_area, self.panes.as_mut().and_then(|panes| panes.host.pane()))
                {
                    let layer = scene.push_layer(Some(rect));
                    layer.quad(Quad::filled(rect, p.editor_background));
                    let waker = self.waker.is_set().then(|| self.waker.waker());
                    pane.paint(ViewerPaint {
                        bounds: rect,
                        scale,
                        text,
                        scene,
                        palette: p,
                        icons,
                        focused: false,
                        waker,
                    });
                }
                if let Some(panes) = &mut self.panes {
                    panes.host.paint_divider(scene, p);
                }
            }
            None => {
                let layer = scene.push_layer(Some(area));
                if self.tables_loading() {
                    let label = i18n::t("grid.loading");
                    let loader = ds::Loader::with_text(&label);
                    let w = loader.width(text, ds);
                    ds::loader(
                        &mut Pen { layer, text, icons, ds },
                        (
                            area.min_x() + (area.size.width - w) / 2.0,
                            area.min_y() + area.size.height / 2.0,
                        ),
                        &loader,
                    );
                } else {
                    ds::empty_state(
                        &mut Pen { layer, text, icons, ds },
                        area,
                        (&i18n::t("database.no_tables"), None),
                    );
                }
            }
        }
    }

    /// The export's strip: its icon, what's written where, the rows so far (of how many),
    /// a progress bar along its bottom, and Cancel.
    fn paint_export(
        &mut self,
        (layer, text): (&mut render_api::Layer, &mut TextSystem),
        (icons, ds): (&icons::Icons, &Ctx<'_>),
        banner: Rect,
    ) {
        let Some(export) = &self.export else { return };
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        layer.quad(Quad::filled(banner, p.accent.with_alpha(EXPORT_FILL)));
        ds::Divider::across((banner.min_x(), banner.max_x()), banner.max_y() - ds.line())
            .paint((layer, ds));
        let mid = banner.min_y() + banner.size.height / 2.0 - px(BANNER_NUDGE);
        let s = px(BANNER_ICON);
        if let Some(id) = icons.id("download") {
            let ir =
                Rect::new((banner.min_x() + px(BANNER_ICON_X), (mid - s / 2.0).round()), (s, s));
            ui_kit::draw_icon((layer, icons), (id, ir, p.accent));
        }
        let request = export.request();
        let rows = export.rows();
        let (line, count) = export_texts(export);
        // Cancel on the right.
        let label = i18n::t("database.export_cancel");
        let bw = (text.shape_line(&label, &ds::button_font(ds)).width + px(space::XL)).round();
        let bh = px(BANNER_BUTTON_H);
        let button =
            Rect::new((banner.max_x() - bw - px(space::MD), (mid - bh / 2.0).round()), (bw, bh));
        let hovered = self.hover == Some(Hit::ExportCancel);
        ds::secondary_button(
            &mut Pen { layer, text, icons, ds },
            (button, &label),
            (true, hovered),
        );
        if !export.cancelling() {
            self.hits.push((button, Hit::ExportCancel));
        }
        let font = ds.ui_font(type_scale::SECONDARY);
        let muted = ds.ui_font(type_scale::LABEL);
        let count_shaped = text.shape_line(&count, &muted);
        let room = button.min_x()
            - px(space::LG)
            - (banner.min_x() + px(BANNER_TEXT_X))
            - count_shaped.width;
        let line = ds::ellipsize(text, (&line, &font), room.max(px(BANNER_TEXT_LEAST)));
        let shaped = text.shape_line(&line, &font);
        let x = banner.min_x() + px(BANNER_TEXT_X);
        draw_text(
            layer,
            (
                &shaped,
                (x, ds::optical_baseline(mid - px(BANNER_LINE_H / 2.0), px(BANNER_LINE_H), &font)),
                p.text,
            ),
        );
        draw_text(
            layer,
            (
                &count_shaped,
                (
                    x + shaped.width + px(COUNT_GAP),
                    ds::optical_baseline(mid - px(BANNER_LINE_H / 2.0), px(BANNER_LINE_H), &muted),
                ),
                p.text_muted,
            ),
        );
        // The bar along the bottom (a sweep while the total isn't known).
        let fraction = request.total.filter(|t| *t > 0).map(|t| rows as f32 / t as f32);
        let bar = Rect::new(
            (banner.min_x(), banner.max_y() - px(PROGRESS_H)),
            (banner.size.width, px(PROGRESS_H)),
        );
        ds::ProgressBar::from(fraction).paint_bar(layer, ds, bar);
    }

    fn paint_list(
        &mut self,
        (scene, text): (&mut render_api::Scene, &mut text_layout::TextSystem),
        (icons, ds): (&icons::Icons, &Ctx<'_>),
        list: Rect,
    ) {
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let layer = scene.push_layer(Some(list));
        layer.quad(Quad::filled(list, p.text.with_alpha(LIST_FILL)));
        // Its title: the file, and how many tables.
        let head = Rect::new((list.min_x(), list.min_y()), (list.size.width, px(HEADER_H)));
        self.paint_list_head((layer, text), (icons, ds), (list, head));

        let rows = Rect::new(
            (list.min_x(), head.max_y()),
            (list.size.width, (list.max_y() - head.max_y()).max(0.0)),
        );
        let row_h = px(ROW_H);
        let content = self.data.model().tables.get().len() as f32 * row_h + px(LIST_TOP * 2.0);
        self.list_max = (content - rows.size.height).max(0.0);
        self.list_scroll = self.list_scroll.clamp(0.0, self.list_max);
        let layer = scene.push_layer(Some(rows));
        if self.tables_loading() && self.data.model().tables.get().is_empty() {
            ds::loader(
                &mut Pen { layer, text, icons, ds },
                (rows.min_x() + px(space::LG), rows.min_y() + px(EMPTY_TEXT_DOWN)),
                &ds::Loader::default(),
            );
        }
        // The first row centered in the band of the grid's toolbar beside it.
        let mut y = rows.min_y() + px(LIST_TOP) - self.list_scroll;
        for (i, info) in self.data.model().tables.get().iter().enumerate() {
            let r = Rect::new(
                (rows.min_x() + px(ROW_INSET), y),
                (rows.size.width - px(space::MD), row_h),
            );
            y += row_h;
            if r.max_y() < rows.min_y() || r.min_y() > rows.max_y() {
                continue;
            }
            let selected = self.selected == Some(i);
            ds::RowHighlight::new(selected, self.hover == Some(Hit::Table(i)))
                .selected_fill(p.tree_selection)
                .hover(ds::HoverFill::Tree)
                .radius(radius::SM)
                .paint(layer, ds, r);
            let count = self.data.model().counts.get().get(i).map(|c| c.label.as_str());
            paint_table_row((layer, text), (icons, ds), (r, info, count, selected));
            if let Some(clip) = r.intersect(&rows) {
                self.hits.push((clip, Hit::Table(i)));
            }
        }
        self.list_bar.paint(scene, (p, ds.scale), (rows, content, self.list_scroll));
        self.list_area = list;
    }

    /// The list's title: the file, and how many tables; its line where the data header
    /// draws its own.
    fn paint_list_head(
        &self,
        (layer, text): (&mut render_api::Layer, &mut text_layout::TextSystem),
        (icons, ds): (&icons::Icons, &Ctx<'_>),
        (list, head): (Rect, Rect),
    ) {
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let title_font = ds.ui_font(type_scale::FIELD).with_weight(Font::SEMIBOLD);
        let s = px(HEAD_ICON);
        if let Some(id) = icons.id("table") {
            ui_kit::draw_icon(
                (layer, icons),
                (
                    id,
                    Rect::new(
                        (
                            head.min_x() + px(space::LG),
                            (head.min_y() + (head.size.height - s) / 2.0).round(),
                        ),
                        (s, s),
                    ),
                    p.accent,
                ),
            );
        }
        let name = self.title();
        let count =
            i18n::tr!("database.tables_count", count = self.data.model().tables.get().len());
        let small = ds.ui_font(type_scale::LABEL);
        let count_shaped = text.shape_line(&count, &small);
        let room = head.size.width - px(HEAD_TEXT_ROOM) - count_shaped.width - px(COUNT_RIGHT);
        let name = ds::ellipsize_middle(text, (&name, &title_font), room.max(0.0));
        let shaped = text.shape_line(&name, &title_font);
        let base = ds::optical_baseline(head.min_y(), head.size.height, &title_font);
        draw_text(layer, (&shaped, (head.min_x() + px(HEAD_TEXT_X), base), p.text));
        if !self.tables_loading() {
            draw_text(
                layer,
                (
                    &count_shaped,
                    ((head.max_x() - px(COUNT_RIGHT) - count_shaped.width).round(), base),
                    p.text_muted,
                ),
            );
        }
        // Its line where the data header draws its own (just above its bottom), so the two
        // read as one across the splitter.
        ds::Divider::across((list.min_x(), list.max_x()), head.max_y() - ds.line())
            .paint((layer, ds));
    }

    fn paint_header(
        &mut self,
        (layer, text): (&mut render_api::Layer, &mut text_layout::TextSystem),
        (icons, ds): (&icons::Icons, &Ctx<'_>),
        header: Rect,
    ) {
        let px = |v: f32| ds.px(v);
        let mid = header.min_y() + header.size.height / 2.0;
        ds::Divider::across((header.min_x(), header.max_x()), header.max_y() - ds.line())
            .paint((layer, ds));
        // Data / Structure, on the right.
        let labels = [i18n::t("database.tab_data"), i18n::t("database.tab_structure")];
        let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
        let hovered = match self.hover {
            Some(Hit::Tab(Tab::Data)) => Some(0),
            Some(Hit::Tab(Tab::Structure)) => Some(1),
            _ => None,
        };
        let selected = usize::from(self.tab == Tab::Structure);
        let segments = ds::segmented(
            &mut Pen { layer, text, icons, ds }, // A text file's view has the app's Editor / Split / Preview switch in its corner.
            ds::SegmentedSpec {
                right: header.max_x() - px(if self.is_text() { 132.0 } else { 12.0 }),
                mid,
                labels: &labels,
                selected,
                hovered,
            },
        );
        let mut left_of_tabs = segments.first().map_or(header.max_x(), |r| r.min_x());
        for (i, r) in segments.into_iter().enumerate() {
            self.hits.push((r, Hit::Tab(if i == 0 { Tab::Data } else { Tab::Structure })));
        }
        // The panes offered over its rows, before Data / Structure (its data shown).
        if self.tab == Tab::Data
            && let Some(panes) = &self.panes
        {
            let hovered = match self.hover {
                Some(Hit::Pane(i)) => Some(i),
                _ => None,
            };
            let mut hits = Vec::new();
            let side = px(ds::button_size::LARGE);
            left_of_tabs = panes.host.paint_buttons(
                (layer, text, icons, ds),
                (left_of_tabs - px(space::SM), mid, side),
                (hovered, &mut hits),
            ) + px(TABS_GAP);
            self.hits.extend(hits.into_iter().map(|(r, i)| (r, Hit::Pane(i))));
        }
        // "Jump to Query Console…", before Data / Structure (a source writing SQL).
        if self.has_console() {
            let size = px(ds::button_size::LARGE);
            let r = Rect::new(
                (left_of_tabs - px(space::SM) - size, (mid - size / 2.0).round()),
                (size, size),
            );
            let spec = ds::ButtonSpec::new(ds::ButtonKind::Ghost)
                .icon("console")
                .hovered(self.hover == Some(Hit::Console));
            ds::button(&mut Pen { layer, text, icons, ds }, r, spec);
            self.hits.push((r, Hit::Console));
            left_of_tabs = r.min_x();
        }
        self.paint_table_title((layer, text), (icons, ds), (header, left_of_tabs));
    }

    /// The table's name and what it is (its badges only where they fit), cut before
    /// `left_of_tabs`.
    fn paint_table_title(
        &mut self,
        (layer, text): (&mut render_api::Layer, &mut text_layout::TextSystem),
        (icons, ds): (&icons::Icons, &Ctx<'_>),
        (header, left_of_tabs): (Rect, f32),
    ) {
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let mid = header.min_y() + header.size.height / 2.0;
        let Some(info) = self.table().cloned() else { return };
        let mut x = header.min_x() + px(space::LG);
        let s = px(TITLE_ICON);
        let icon = if info.kind == TableKind::View { "view" } else { "table" };
        if let Some(id) = icons.id(icon) {
            ui_kit::draw_icon(
                (layer, icons),
                (id, Rect::new((x, (mid - s / 2.0).round()), (s, s)), p.text_muted),
            );
            x += s + px(TITLE_GAP);
        }
        let font = ds.ui_font(type_scale::HEADING_SM).with_weight(Font::SEMIBOLD);
        // The name cut before it reaches Data / Structure (the badges only where they fit
        // after it).
        let room = left_of_tabs - x - px(space::MD);
        if room < px(TITLE_LEAST) {
            return;
        }
        let full = info.table.to_string();
        let name = ds::ellipsize(text, (&full, &font), room);
        let shaped = text.shape_line(&name, &font);
        if name != full {
            self.tips.push((
                Rect::new((x, header.min_y()), (shaped.width, header.size.height)),
                full.clone(),
            ));
        }
        draw_text(
            layer,
            (&shaped, (x, ds::optical_baseline(header.min_y(), header.size.height, &font)), p.text),
        );
        x += shaped.width + px(TITLE_GAP);
        let kind = if self.is_text() {
            i18n::t("database.kind_file")
        } else if info.kind == TableKind::View {
            i18n::t("database.kind_view")
        } else {
            i18n::t("database.kind_table")
        };
        if x + px(BADGE_ROOM) < left_of_tabs {
            let r = ds::Badge::new(&kind).tone(Tone::Neutral).paint(
                &mut Pen { layer, text, icons, ds },
                x,
                mid,
            );
            x = r.max_x() + px(space::SM);
        }
        let read_only = self.data.model().opened().is_some_and(|o| o.worker.source().read_only);
        if read_only && x + px(BADGE_ROOM) < left_of_tabs {
            ds::Badge::new(&i18n::t("database.read_only")).tone(Tone::Accent).paint(
                &mut Pen { layer, text, icons, ds },
                x,
                mid,
            );
        }
    }
}

/// A text file's unsaved changes: the band saying to save it first.
fn paint_save_first(
    (layer, text): (&mut render_api::Layer, &mut TextSystem),
    (icons, ds): (&icons::Icons, &Ctx<'_>),
    banner: Rect,
) {
    let p = ds.palette;
    let px = |v: f32| ds.px(v);
    layer.quad(Quad::filled(banner, p.warning.with_alpha(SAVE_FIRST_FILL)));
    ds::Divider::across((banner.min_x(), banner.max_x()), banner.max_y() - ds.line())
        .paint((layer, ds));
    let s = px(BANNER_ICON);
    if let Some(id) = icons.id("alert") {
        let ir = Rect::new(
            (
                banner.min_x() + px(BANNER_ICON_X),
                (banner.min_y() + (banner.size.height - s) / 2.0).round(),
            ),
            (s, s),
        );
        ui_kit::draw_icon((layer, icons), (id, ir, p.warning));
    }
    let font = ds.ui_font(type_scale::SECONDARY);
    let line = ds::ellipsize(
        text,
        (&i18n::t("database.save_first"), &font),
        banner.size.width - px(SAVE_FIRST_ROOM),
    );
    let shaped = text.shape_line(&line, &font);
    draw_text(
        layer,
        (
            &shaped,
            (
                banner.min_x() + px(BANNER_TEXT_X),
                ds::optical_baseline(banner.min_y(), banner.size.height, &font),
            ),
            p.text,
        ),
    );
}

/// A table's row `r` in the list: its icon (a view's or a table's), its name, its rows'
/// count on the right.
fn paint_table_row(
    (layer, text): (&mut render_api::Layer, &mut text_layout::TextSystem),
    (icons, ds): (&icons::Icons, &Ctx<'_>),
    (r, info, count, selected): (Rect, &database::TableInfo, Option<&str>, bool),
) {
    let p = ds.palette;
    let px = |v: f32| ds.px(v);
    let row_h = r.size.height;
    let font = ds.ui_font(type_scale::FIELD);
    let small = ds.ui_font(type_scale::LABEL);
    let icon = if info.kind == TableKind::View { "view" } else { "table" };
    let s = px(ROW_ICON);
    if let Some(id) = icons.id(icon) {
        let color = if selected { p.accent } else { p.text_muted };
        ui_kit::draw_icon(
            (layer, icons),
            (
                id,
                Rect::new(
                    (r.min_x() + px(ROW_ICON_X), (r.min_y() + (row_h - s) / 2.0).round()),
                    (s, s),
                ),
                color,
            ),
        );
    }
    let count_w = count.map_or(0.0, |c| text.shape_line(c, &small).width + px(COUNT_GAP));
    let room = r.size.width - px(ROW_TEXT_ROOM) - count_w;
    let name = info.table.to_string();
    let name = ds::ellipsize(text, (&name, &font), room.max(0.0));
    let shaped = text.shape_line(&name, &font);
    let base = ds::optical_baseline(r.min_y(), row_h, &font);
    draw_text(layer, (&shaped, (r.min_x() + px(ROW_TEXT_X), base), p.text));
    if let Some(count) = count {
        let shaped = text.shape_line(count, &small);
        draw_text(
            layer,
            (
                &shaped,
                ((r.max_x() - px(COUNT_RIGHT_ROW) - shaped.width).round(), base),
                p.text_muted,
            ),
        );
    }
}

/// What an export running says: what it writes where (or that it's being cancelled), and how
/// many rows it wrote (of how many, when known).
fn export_texts(export: &crate::export::Export) -> (String, String) {
    let request = export.request();
    let rows = export.rows();
    let target = match &request.target {
        crate::export::Target::File(path) => kernel::paths::file_name(path),
        crate::export::Target::Clipboard => i18n::t("database.export_clipboard"),
    };
    let line = if export.cancelling() {
        i18n::t("database.export_cancelling")
    } else {
        i18n::tr!("database.exporting", table = request.table.name.as_str(), file = target.as_str())
    };
    let count = match request.total {
        Some(total) => i18n::tr!(
            "database.export_rows_of",
            done = grouped(rows),
            count = total,
            total = grouped(total)
        ),
        None => i18n::tr!("database.export_rows", count = rows, rows = grouped(rows)),
    };
    (line, count)
}
