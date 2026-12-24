//! Painting a tool window: its header, tabs and buttons.

use super::*;
use ui_workbench::ds::Pen;
use ui_workbench::ds::space;
use ui_workbench::ds::type_scale;
use ui_workbench::tab_strip::{self, PillTab, TabSlot};

/// A tool window's header (logical pixels): its title's start and icon, a button's side, the
/// gap before "+", after the last button.
const TITLE_X: f32 = 14.0;
const TITLE_ICON: f32 = 15.0;
const TOOL_BUTTON: f32 = 24.0;
const PLUS_GAP: f32 = 2.0;
const BUTTONS_END: f32 = 10.0;

impl Workbench {
    /// The window's card: each group's header (the window's name on the first, the views
    /// as tabs, "+", hide on the top right one) and its view, the separators between them.
    pub(in crate::workbench) fn paint_tool_window(
        &mut self,
        text: &mut TextSystem,
        scene: &mut Scene,
    ) {
        self.paint_tool_header(text, scene);
        let b = self.tools.bottom_bounds;
        let palette = self.palette.clone();
        let waker = self.from_app.waker.as_ref().map(|w| Arc::clone(&w.0));
        let icons = self.look.icons.clone();
        let scale = self.scale;
        let focused = self.focus.owner == Focus::Panel && !self.keyboard_in_overlay();
        let Some(window) = self.tools.window() else { return };
        let places: Vec<Rect> =
            window.groups.iter().map(|g| self.tool_group_view_bounds(g.bounds)).collect();
        let current = window.current;
        let top = places.iter().map(|r| r.min_y()).fold(f32::MAX, f32::min);
        for (g, bounds) in places.into_iter().enumerate() {
            let Some(window) = self.tools.window_mut() else { return };
            if let Some(view) = window.groups[g].active_view_mut() {
                let _busy = kernel::probe::time(view.provider, "paint");
                view.viewer.paint(ui_workbench::ViewerPaint {
                    bounds,
                    scale,
                    text,
                    scene,
                    palette: &palette,
                    icons: &icons,
                    focused: focused && g == current,
                    waker: waker.clone(),
                });
            }
        }
        // What the views drew past the card's rounded corners cut back.
        self.round_card_corners(scene, b, top.min(b.max_y()));
    }

    /// A tab dragged out of its strip: where it would go (an insertion line among another
    /// group's tabs, the part of a view it would take) and its pill by the pointer.
    pub(in crate::workbench) fn paint_tool_tab_drop(
        &self,
        text: &mut TextSystem,
        scene: &mut Scene,
    ) {
        let Some(drag) =
            self.tools.tab_drag.as_ref().filter(|d| d.state == TabDragState::Moving && !d.in_strip)
        else {
            return;
        };
        let Some(window) = self.tools.window() else { return };
        let Some(view) = window.views().find(|v| v.id == drag.view) else { return };
        let palette = &self.palette;
        {
            let layer = scene.push_layer(None);
            match drag.target {
                Some(ToolDrop::Strip { marker, .. }) => {
                    layer.quad(
                        Quad::filled(marker, palette.accent).rounded(marker.size.width / 2.0),
                    );
                }
                Some(ToolDrop::Into { zone, .. } | ToolDrop::Edge { zone, .. }) => {
                    super::splits::paint_drop_zone(layer, zone, (self.scale, palette));
                }
                None => {}
            }
        }
        let icon = self
            .tools
            .bottom
            .as_deref()
            .and_then(|id| self.tool(id))
            .and_then(|t| self.look.icons.id(t.icon()))
            .map(|icon| (icon, palette.accent));
        let title = view.viewer.live_title().unwrap_or(&view.title);
        self.paint_drag_pill((text, scene), (title, icon), drag.at);
    }

    /// The window's card and its groups' headers (the name, the views as tabs, the
    /// buttons) and separators, their places kept for the clicks.
    pub(in crate::workbench) fn paint_tool_header(
        &mut self,
        text: &mut TextSystem,
        scene: &mut Scene,
    ) {
        let b = self.tools.bottom_bounds;
        let header_h = self.tool_header_height();
        let palette = self.palette.clone();
        let ctx = ds::Ctx::new(&palette, self.scale);
        let id = self.tools.bottom.clone().unwrap_or_default();
        let mut hits = Vec::new();
        {
            let layer = scene.push_layer(Some(b));
            // Effects shown behind the panels: the card lets them through, faintly.
            let glass = self.chrome.decorations.glass.map_or(1.0, |g| g.panels);
            layer.quad(
                Quad::filled(b, palette.editor_background.with_alpha(glass))
                    .rounded(ctx.px(radius::CARD))
                    .bordered(ctx.line(), palette.card_border),
            );
            let groups: Vec<Rect> = self
                .tools
                .window()
                .map(|w| w.groups.iter().map(|g| g.bounds).collect())
                .unwrap_or_default();
            // Hide: on the top right group's header.
            let hide = groups
                .iter()
                .enumerate()
                .filter(|(_, r)| r.min_y() <= b.min_y() + 0.5)
                .max_by(|(_, a), (_, r)| a.max_x().total_cmp(&r.max_x()))
                .map_or(0, |(g, _)| g);
            for (g, bounds) in groups.into_iter().enumerate() {
                let header = ToolHeader {
                    ctx,
                    bounds,
                    height: header_h,
                    mid: bounds.min_y() + header_h / 2.0,
                    hover: self.tools.hover,
                };
                let x = if g == 0 {
                    self.paint_tool_title((layer, text), &header, &id)
                } else {
                    bounds.min_x() + ctx.px(space::SM)
                };
                let x = self.paint_tool_tabs((layer, text), (&header, g, x), &mut hits);
                self.paint_tool_buttons((layer, text), (&header, (g, x, g == hide)), &mut hits);
            }
        }
        if let Some(window) = self.tools.window() {
            window.split.paint(scene);
        }
        self.tools.hits = hits;
    }

    /// The header's title and icon, as registered (the icon in the accent). Returns where
    /// the views' tabs start.
    pub(super) fn paint_tool_title(
        &self,
        (layer, text): (&mut render_api::Layer, &mut TextSystem),
        header: &ToolHeader,
        id: &str,
    ) -> f32 {
        let (ctx, b, palette) = (header.ctx, header.bounds, header.ctx.palette);
        let px = |v: f32| ctx.px(v);
        let strong = ctx.ui_font(type_scale::FIELD).with_weight(text_layout::Font::SEMIBOLD);
        let tool = self.tool(id);
        let name = tool.map(|t| t.title()).unwrap_or_default();
        let shaped = text.shape_line(&name, &strong);
        let mut x = b.min_x() + px(TITLE_X);
        if let Some(icon) = tool.and_then(|t| self.look.icons.id(t.icon())) {
            let s = px(TITLE_ICON);
            let at = Rect::new((x, (header.mid - s / 2.0).round()), (s, s));
            draw_icon((layer, &self.look.icons), (icon, at, palette.accent));
            x += s + px(space::SM);
        }
        draw_text(
            layer,
            (&shaped, (x, ds::optical_baseline(b.min_y(), header.height, &strong)), palette.text),
        );
        x + shaped.width + px(space::MD)
    }

    /// Group `g`'s views as tabs from `x` (the active one in the accent — softer in a group
    /// that isn't the current one; × on it and under the mouse, a pin on the pinned ones). A
    /// tab being dragged leaves its place empty and is drawn under the pointer, over the
    /// others. Returns where they end.
    pub(super) fn paint_tool_tabs(
        &self,
        (layer, text): (&mut render_api::Layer, &mut TextSystem),
        (header, g, mut x): (&ToolHeader, usize, f32),
        hits: &mut Vec<(Rect, ToolHit)>,
    ) -> f32 {
        let Some(window) = self.tools.window() else { return x };
        let Some(group) = window.groups.get(g) else { return x };
        let lit = g == window.current || window.groups.len() == 1;
        let dragged = self
            .tools
            .tab_drag
            .as_ref()
            .filter(|d| d.state == TabDragState::Moving && d.in_strip && d.group == g)
            .and_then(|d| Some((group.views.iter().position(|v| v.id == d.view)?, d)));
        let gap = header.ctx.px(tab_strip::TAB_GAP);
        let pill = |x: f32, width: f32| tab_strip::pill(&header.ctx, (x, header.mid), width);
        for i in 0..group.views.len() {
            if let Some((at, drag)) = dragged
                && at == i
            {
                // Its place, kept empty (its width as when pressed).
                let slot = pill(x, drag.widths.get(at).copied().unwrap_or(0.0));
                hits.push((slot, ToolHit::View(g, i)));
                x = slot.max_x() + gap;
                continue;
            }
            let tab =
                self.paint_tool_tab((layer, text), (header, (g, group, lit), (i, x)), Some(hits));
            x = tab.max_x() + gap;
        }
        if let Some((at, drag)) = dragged {
            let left = drag.floating_left(at);
            let lifted = pill(left, drag.widths.get(at).copied().unwrap_or(0.0));
            ds::surface((layer, &header.ctx), lifted, (ds::Elevation::Low, radius::MD));
            self.paint_tool_tab((layer, text), (header, (g, group, lit), (at, left)), None);
        }
        x
    }

    /// Tab `i` of group `g` from `x` (`lit`: its group is the current one); its hits
    /// (itself, its ×) added to `hits` when given. Returns its pill.
    pub(super) fn paint_tool_tab(
        &self,
        (layer, text): (&mut render_api::Layer, &mut TextSystem),
        (header, (g, group, lit), (i, x)): (&ToolHeader, (usize, &ToolGroup, bool), (usize, f32)),
        hits: Option<&mut Vec<(Rect, ToolHit)>>,
    ) -> Rect {
        let (ctx, mid, hover) = (header.ctx, header.mid, header.hover);
        let view = &group.views[i];
        // The name it goes by now (a terminal's program), else the one it was opened with.
        let title = view.viewer.live_title().unwrap_or(&view.title);
        let on = i == group.active;
        let hovered = matches!(hover, Some(ToolHit::View(hg, h) | ToolHit::CloseView(hg, h)) if hg == g && h == i);
        // A fixed tab (neither pinned nor closable) has no room for a × (nor a pin); a pinned
        // one shows a pin instead (no stray click closes it; its menu does); the × shows on
        // the active one and under the mouse.
        let slot = if view.pinned {
            TabSlot::Pin
        } else if view.closable() {
            let lit = hover == Some(ToolHit::CloseView(g, i));
            TabSlot::Close { shown: on || hovered, lit }
        } else {
            TabSlot::None
        };
        let tab =
            PillTab::new(title).slot(slot).on(on, lit).hovered(hover == Some(ToolHit::View(g, i)));
        let drawn = tab_strip::pill_tab(
            &mut Pen { layer, text, icons: &self.look.icons, ds: &ctx },
            (x, mid),
            &tab,
        );
        if let Some(hits) = hits {
            hits.push((drawn.pill, ToolHit::View(g, i)));
            if let Some(close) = drawn.close {
                hits.push((close, ToolHit::CloseView(g, i)));
            }
        }
        drawn.pill
    }

    /// A group's header buttons: "+" after its tabs (from `x`), if the window makes views
    /// (the terminal: a shell); on the right (`hide`: this group's header has them) half the
    /// height, all of it, the window's options ("⋮"), hide; then the line under the header.
    pub(super) fn paint_tool_buttons(
        &self,
        (layer, text): (&mut render_api::Layer, &mut TextSystem),
        (header, (g, x, hide)): (&ToolHeader, (usize, f32, bool)),
        hits: &mut Vec<(Rect, ToolHit)>,
    ) {
        let (ctx, b, mid) = (header.ctx, header.bounds, header.mid);
        let px = |v: f32| ctx.px(v);
        // A ghost icon button, lit while it's in effect.
        let mut lit_button =
            |layer: &mut render_api::Layer, at: Rect, hit: ToolHit, icon: &str, on: bool| {
                let spec = ds::ButtonSpec::new(ds::ButtonKind::Ghost)
                    .icon(icon)
                    .rest_tone(ds::Tone::Neutral)
                    .on(on)
                    .hovered(header.hover == Some(hit));
                ds::button(&mut Pen { layer, text, icons: &self.look.icons, ds: &ctx }, at, spec);
            };
        let size = px(TOOL_BUTTON);
        if self.tool_new_command().is_some() {
            let plus = Rect::new((x + px(PLUS_GAP), mid - size / 2.0), (size, size));
            lit_button(layer, plus, ToolHit::New(g), "plus", false);
            hits.push((plus, ToolHit::New(g)));
        }
        if hide {
            let at =
                Rect::new((b.max_x() - px(BUTTONS_END) - size, mid - size / 2.0), (size, size));
            lit_button(layer, at, ToolHit::Hide, "minus", false);
            hits.push((at, ToolHit::Hide));
            // Before it: the window's options, all the height (its icon says which way a
            // press goes), half of it.
            let more = Rect::new((at.min_x() - px(space::XS) - size, at.min_y()), (size, size));
            lit_button(layer, more, ToolHit::More, "more-vertical", false);
            hits.push((more, ToolHit::More));
            let now = self.tools.bottom_size;
            let full = Rect::new((more.min_x() - px(space::XS) - size, at.min_y()), (size, size));
            let icon = if now == BottomSize::Full { "minimize-2" } else { "maximize-2" };
            lit_button(layer, full, ToolHit::Full, icon, false);
            hits.push((full, ToolHit::Full));
            let half = Rect::new((full.min_x() - px(space::XS) - size, at.min_y()), (size, size));
            lit_button(layer, half, ToolHit::Half, "view-split-down", now == BottomSize::Half);
            hits.push((half, ToolHit::Half));
        }
        tab_strip::strip_border((layer, &ctx), (b.min_x(), b.max_x()), b.min_y() + header.height);
    }
}
