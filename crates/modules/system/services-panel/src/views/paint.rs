//! The panel drawn: the filter and the tree's rows in view on the left (as the "Database"
//! window draws its own: the same rows, chevrons, guides, highlights and color marks), the
//! node's tabs and the active one's view, then the splitter over both; empty states where
//! there's nothing to show.

use kernel::Rect;
use render_api::Quad;
use ui_components::ds::Pen;
use ui_components::ds::ScenePen;
use ui_components::ds::{self, Ctx};
use ui_components::tab_strip::{self, PillTab, TabSlot};
use ui_components::{ServiceState, SplitterStyle, ViewerPaint};
use ui_kit::draw_icon;

use crate::views::panel::{
    FIELD_HEIGHT, FIELD_TOP, GAP, Hover, LIST_TOP, PADDING, ServicesPanel, TABS_HEIGHT, TabHit,
};

/// The room before the first tab (logical pixels).
const STRIP_INSET: f32 = 6.0;

/// The empty panel's sign (logical pixels): its icon in a ring, the ring above the middle,
/// then the text's room under it.
const HERO_ICON: f32 = 40.0;
const HERO_RING: f32 = 64.0;
const HERO_UP: f32 = 18.0;
const HERO_GAP: f32 = 10.0;
const HERO_TEXT_H: f32 = 60.0;
/// The ring's fill (of the accent).
const HERO_FILL: f32 = 0.1;

impl ServicesPanel {
    pub(crate) fn paint_panel(&mut self, ctx: ViewerPaint<'_>) {
        let ds = Ctx::new(ctx.palette, ctx.scale);
        let p = ctx.palette;
        let px = |v: f32| ds.px(v);
        let b = ctx.bounds;
        self.bounds = b;
        self.scale = ctx.scale;
        let base = ctx.scene.push_layer(Some(b));
        base.quad(Quad::filled(b, p.editor_background));
        if self.rows.is_empty() && self.filter.text().trim().is_empty() {
            // Nothing contributed yet: what shows here, said in the middle.
            self.place_nothing(ctx.scale);
            paint_empty_hero(
                &mut Pen { layer: base, text: ctx.text, icons: ctx.icons, ds: &ds },
                b,
            );
            return;
        }
        let right = self.place_tree(&ds, b);
        self.paint_field(
            &mut Pen { layer: base, text: ctx.text, icons: ctx.icons, ds: &ds },
            ctx.focused && !self.in_view_focus(),
        );
        if self.rows.is_empty() {
            let area = Rect::new(
                (self.list.min_x(), self.list.min_y()),
                (self.list.size.width, (self.list.size.height * 0.6).max(0.0)),
            );
            ds::empty_state(
                &mut Pen { layer: base, text: ctx.text, icons: ctx.icons, ds: &ds },
                area,
                (&i18n::t("services.no_match"), None),
            );
        } else {
            self.paint_rows(&mut ScenePen {
                scene: ctx.scene,
                text: ctx.text,
                icons: ctx.icons,
                ds: &ds,
            });
        }
        // The node's tabs, the active one's view.
        let bar_h = px(TABS_HEIGHT);
        self.tabs_bar = Rect::new((right.min_x(), right.min_y()), (right.size.width, bar_h));
        self.view_area = Rect::new(
            (right.min_x(), right.min_y() + bar_h + ds.line()),
            (right.size.width, (right.size.height - bar_h - ds.line()).max(0.0)),
        );
        let layer = ctx.scene.push_layer(Some(right));
        self.paint_tabs(&mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds });
        if self.tabs.is_empty() {
            self.view_area = Rect::default();
            self.paint_no_tabs(
                &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
                right,
            );
            // Over both panes: its handle reaches into each.
            self.splitter.paint(ctx.scene);
            return;
        }
        let focused = ctx.focused && self.in_view_focus();
        let view_area = self.view_area;
        let (text, scene, palette, icons, waker) =
            (ctx.text, ctx.scene, ctx.palette, ctx.icons, ctx.waker);
        if let Some(view) = self.active_view() {
            view.paint(ViewerPaint {
                bounds: view_area,
                scale: ds.scale,
                text,
                scene: &mut *scene,
                palette,
                icons,
                focused,
                waker,
            });
        }
        // Over both panes: its handle reaches into each.
        self.splitter.paint(scene);
    }

    /// Nothing contributed yet: no part placed.
    fn place_nothing(&mut self, scale: f32) {
        self.tree_area = Rect::default();
        self.field = Rect::default();
        self.list = Rect::default();
        self.tabs_bar = Rect::default();
        self.view_area = Rect::default();
        self.tab_hits.clear();
        self.splitter.set_bounds(Rect::default(), scale);
    }

    /// The tree on the left of `b` (its filter, its list), the splitter after it. Where the
    /// node's tabs and view go: the rest, on the right.
    fn place_tree(&mut self, ds: &Ctx<'_>, b: Rect) -> Rect {
        let px = |v: f32| ds.px(v);
        let tree_w = self.tree_px(b.size.width);
        self.tree_area = Rect::new((b.min_x(), b.min_y()), (tree_w, b.size.height));
        let gap = px(GAP);
        self.splitter.set_style(SplitterStyle::from_palette(ds.palette));
        self.splitter.set_bounds(
            Rect::new((self.tree_area.max_x(), b.min_y()), (gap, b.size.height)),
            ds.scale,
        );
        let right_x = self.tree_area.max_x() + gap;
        let inset = px(PADDING);
        self.field = Rect::new(
            (b.min_x() + inset, b.min_y() + px(FIELD_TOP)),
            ((tree_w - 2.0 * inset).max(0.0), px(FIELD_HEIGHT)),
        );
        let top = b.min_y() + px(LIST_TOP);
        self.list = Rect::new((b.min_x(), top), (tree_w, (b.max_y() - top).max(0.0)));
        Rect::new((right_x, b.min_y()), ((b.max_x() - right_x).max(0.0), b.size.height))
    }

    /// No tab for the node chosen (or none chosen): what to do, said in `right`.
    fn paint_no_tabs(&self, pen: &mut Pen<'_, '_>, right: Rect) {
        let name = self
            .selected
            .and_then(|k| self.rows.iter().find(|r| r.key == k))
            .map(|r| r.label.clone());
        let (title, detail) = match name {
            Some(name) => (i18n::tr!("services.no_tabs", name = name.as_str()), None),
            None => (i18n::t("services.choose"), Some(i18n::t("services.choose_hint"))),
        };
        let area = Rect::new(
            (right.min_x(), right.min_y()),
            (right.size.width, (right.size.height * 0.85).max(0.0)),
        );
        ds::empty_state(pen, area, (&title, detail.as_deref()));
    }

    /// The filter: the app's search field (the magnifier, its text or placeholder, × with
    /// text, the caret while it has the keys).
    fn paint_field(&mut self, pen: &mut Pen<'_, '_>, focused: bool) {
        let f = self.field;
        if f.size.width <= 0.0 {
            return;
        }
        let typing = self.typing && focused;
        let placeholder = i18n::t("services.filter");
        self.filter.paint(pen, (f, typing), &placeholder);
    }

    /// The rows in view, as the shared tree draws them (the row chosen, its keys' state, the
    /// folds sliding, its scrollbar).
    fn paint_rows(&mut self, pen: &mut ScenePen<'_, '_>) {
        let ScenePen { scene, text, icons, ds } = pen.lend();
        if let Some(chosen) = self.selected {
            self.tree.0.list_mut().choose(chosen);
        }
        let tx = self.tx_label.get_or_update(i18n::locale(), || i18n::t("services.tx"));
        let look = ui_components::list_view::RowLook { icons, palette: ds.palette };
        let source = crate::views::rows::ServiceRows {
            rows: &self.rows,
            generation: self.rows_generation,
            look: Some(look),
            tx,
        };
        let mut pen = ScenePen { scene, text, icons, ds };
        self.tree.0.paint(&mut pen, (self.list, &source));
    }

    /// The node's tabs as pills (the active one in the accent; × on it and under the mouse,
    /// a pin on the pinned ones), and the line under them.
    fn paint_tabs(&mut self, pen: &mut Pen<'_, '_>) {
        let ds = pen.ds;
        let px = |v: f32| ds.px(v);
        let bar = self.tabs_bar;
        let mid = bar.min_y() + bar.size.height / 2.0;
        self.tab_hits.clear();
        tab_strip::strip_border((pen.layer, ds), (bar.min_x(), bar.max_x()), bar.max_y());
        let active = self.active_tab();
        let mut x = bar.min_x() + px(STRIP_INSET);
        for (i, tab) in self.tabs.iter().enumerate() {
            if x > bar.max_x() {
                break;
            }
            let on = active == Some(tab.id);
            let hovered =
                matches!(self.hover, Some(Hover::Tab(TabHit::Tab(h) | TabHit::Close(h))) if h == i);
            let slot = if tab.pinned {
                TabSlot::Pin
            } else if tab.closable {
                let lit = self.hover == Some(Hover::Tab(TabHit::Close(i)));
                TabSlot::Close { shown: on || hovered, lit }
            } else {
                TabSlot::None
            };
            let pill =
                PillTab::new(&tab.title).icon(tab.icon).slot(slot).on(on, true).hovered(hovered);
            let drawn = tab_strip::pill_tab(pen, (x, mid), &pill);
            self.tab_hits.push((drawn.pill, TabHit::Tab(i)));
            if let Some(close) = drawn.close {
                self.tab_hits.push((close, TabHit::Close(i)));
            }
            x = drawn.pill.max_x() + px(tab_strip::TAB_GAP);
        }
    }

    /// The keys are the view's (clicked into).
    pub(crate) fn in_view_focus(&self) -> bool {
        self.in_view
    }

    /// What a row's state mark means, under the mouse.
    pub(crate) fn state_tip(&self, p: kernel::Point) -> Option<ui_components::tooltip::Tip> {
        let (_, _, anchor) = self.tree.0.list().decoration_at(p)?;
        let i = self.row_at(anchor.center())?;
        let key = match self.rows[i].state {
            ServiceState::Running => "services.running",
            ServiceState::Error => "services.failed",
            ServiceState::TxOpen => "services.tx_open",
            ServiceState::Idle => return None,
        };
        Some(ui_components::tooltip::Tip::new(anchor, i18n::t(key)))
    }
}

/// Nothing contributed: the window's icon, what shows here and where it comes from.
fn paint_empty_hero(pen: &mut Pen<'_, '_>, b: Rect) {
    let (icons, ds) = (pen.icons, pen.ds);
    let p = ds.palette;
    let px = |v: f32| ds.px(v);
    let size = px(HERO_ICON);
    let circle = px(HERO_RING);
    let cy = b.min_y() + b.size.height * 0.42;
    let ring = Rect::new(
        (
            (b.min_x() + (b.size.width - circle) / 2.0).round(),
            (cy - circle / 2.0 - px(HERO_UP)).round(),
        ),
        (circle, circle),
    );
    pen.layer.quad(Quad::filled(ring, p.accent.with_alpha(HERO_FILL)).rounded(circle / 2.0));
    if let Some(id) = icons.id("services") {
        let r = Rect::new(
            (
                (ring.min_x() + (circle - size) / 2.0).round(),
                (ring.min_y() + (circle - size) / 2.0).round(),
            ),
            (size, size),
        );
        draw_icon((pen.layer, icons), (id, r, p.accent));
    }
    let area = Rect::new((b.min_x(), ring.max_y() + px(HERO_GAP)), (b.size.width, px(HERO_TEXT_H)));
    ds::empty_state(pen, area, (&i18n::t("services.empty"), Some(&i18n::t("services.empty_hint"))));
}
