//! The request editor drawn whole: its top row, its tabs and what they hold, its response, the line between them, an open list.
//! Each part is a step of its own, drawing with one [`Pen`] (the scene, the text, the
//! tokens, the hits and tooltips made this frame).

use super::*;
use ui_components::ds::ScenePen;
use ui_components::ds::space;
use ui_components::ds::type_scale;

/// The editor's halves (logical pixels): the least width of either, the seam between them;
/// the top row, below the tabs, a hint above the bottom, the response's tools on its head.
const HALF_LEAST: f32 = 320.0;
const SEAM_W: f32 = 6.0;
const TOP_ROW_H: f32 = 32.0;
const BELOW_TABS: f32 = 10.0;
const HINT_UP: f32 = 10.0;
const RESPONSE_TOOLS_W: f32 = 90.0;

mod tabs;

impl RequestEditor {
    pub(in crate::views::editor) fn paint_editor(&mut self, ctx: ViewerPaint<'_>) {
        let ViewerPaint {
            bounds: b, scale, text, scene, palette: p, icons, waker, focused, ..
        } = ctx;
        let ds = Ctx::new(p, scale);
        let layer = scene.push_layer(Some(b));
        layer.quad(Quad::filled(b, p.editor_background));
        if self.form.is_none() {
            let message = self.file.model().error.get().clone();
            let message = message.unwrap_or_else(|| t("http.loading"));
            ds::empty_state(
                &mut ui_components::ds::Pen { layer, text, icons, ds: &ds },
                b,
                (&message, None),
            );
            self.hits.clear();
            self.tips.clear();
            return;
        }
        let (left, right) = self.halves(b, &ds);
        let mut pen = Pen { scene, text, icons, ds: &ds, hits: Vec::new(), tips: Vec::new() };
        let method_r = self.paint_top_row(&mut pen, left, focused);
        let tabs = self.paint_tab_strip(&mut pen, left);
        let anchor = self.paint_tab_content(&mut pen, (b, left, tabs), focused);
        self.paint_response(&mut pen, right, waker);
        self.paint_seam(pen.scene, &ds, (b, right));
        self.paint_open_list(&mut pen, (b, method_r, anchor));
        self.anchor = anchor;
        self.hits = pen.hits;
        self.tips = pen.tips;
    }

    /// The request on the left, its response on the right, the line between them dragged.
    fn halves(&mut self, b: Rect, ds: &Ctx<'_>) -> (Rect, Rect) {
        let share = if self.share > 0.0 { self.share } else { DEFAULT_SHARE };
        let least = ds.px(HALF_LEAST).min(b.size.width / 2.0);
        let left_w = (b.size.width * share).clamp(least, (b.size.width - least).max(least));
        self.split_area = b;
        let left = Rect::new((b.min_x(), b.min_y()), (left_w, b.size.height));
        let right = Rect::new(
            (left.max_x(), b.min_y()),
            ((b.max_x() - left.max_x()).max(0.0), b.size.height),
        );
        (left, right)
    }

    /// The top row: the method, the URL, Send. The method's field (an open list hangs from it).
    fn paint_top_row(&mut self, pen: &mut Pen<'_, '_>, left: Rect, focused: bool) -> Rect {
        let Pen { scene, text, icons, ds, hits, tips } = pen;
        let (ds, icons) = (*ds, *icons);
        let px = |v: f32| ds.px(v);
        let running = self.running().is_some();
        let code = ds.code_font(-0.5);
        let layer = scene.top_layer();
        let top = Rect::new((left.min_x(), left.min_y()), (left.size.width, px(TOP)));
        let mid = top.min_y() + top.size.height / 2.0;
        let h = px(TOP_ROW_H);
        let (send_label, cancel_label) = (t("http.send"), t("http.cancel"));
        let send_w = ds::primary_width(text, ds, &[send_label.as_str(), cancel_label.as_str()]);
        // Too narrow for every part at its width: Send by its icon, then the method narrower.
        let row = super::super::layout::top_row(
            (top.min_x() + px(PAD), top.max_x() - px(PAD)),
            super::super::layout::TopWidths {
                method: (px(METHOD_W), px(METHOD_LEAST)),
                url: px(URL_LEAST),
                send: (send_w, h),
                gap: px(TOP_GAP),
            },
        );
        let at = |(x, w): (f32, f32)| Rect::new((x, mid - h / 2.0), (w, h));
        let method_r = at(row.method);
        let picking_method =
            self.picker.is_open() && self.picking == Some(super::super::Pick::Method);
        let hover = self.hover;
        let url_focused = focused && self.focus == Some(Focus::Url);
        let Some(form) = self.form.as_mut() else { return method_r };
        paint_method(
            &mut ui_components::ds::Pen { layer, text, icons, ds },
            (&form.method, method_r),
            (picking_method, hover == Some(Hit::Method)),
        );
        hits.push((method_r, Hit::Method));
        // Send, or Cancel while its run goes: by its icon alone when the row is narrow.
        let send_r = at(row.send);
        let (kind, label, icon, hit) = if running {
            (ButtonKind::Danger, &cancel_label, "square", Hit::Cancel)
        } else {
            (ButtonKind::Primary, &send_label, "play", Hit::Send)
        };
        let spec = ButtonSpec::new(kind).hovered(hover == Some(hit));
        let spec = if row.send_labeled {
            spec.label(label)
        } else {
            tips.push((send_r, label.clone()));
            spec.icon(icon).round().name(label)
        };
        ds::button(&mut ui_components::ds::Pen { layer, text, icons, ds }, send_r, spec);
        hits.push((send_r, hit));
        let url_r = at(row.url);
        // The text ends before the × (never under it): the shared field, × in its room; none
        // in a field too narrow to hold it and some text (it would stand over the method).
        let clearing = !form.url.text().is_empty() && url_r.size.width >= 2.0 * px(CLEAR_ROOM);
        let style = TextInputStyle {
            trail: if clearing { px(CLEAR_ROOM) } else { 0.0 },
            ..ds::field_style(ds, code, false)
        };
        form.url.paint((layer, text), (url_r, url_focused), (&t("http.url_placeholder"), &style));
        hits.push((url_r, Hit::Field(Focus::Url)));
        if clearing {
            let hovered = hover == Some(Hit::Clear(Focus::Url));
            let r =
                ds::clear_button((layer, icons, ds), (url_r.max_x() - px(space::LG), mid), hovered);
            hits.push((r, Hit::Clear(Focus::Url)));
        }
        method_r
    }

    /// The tabs under the top row, narrower when the room is short. Their strip's rectangle.
    fn paint_tab_strip(&mut self, pen: &mut Pen<'_, '_>, left: Rect) -> Rect {
        let Pen { scene, text, ds, hits, icons, .. } = pen;
        let ds = *ds;
        let px = |v: f32| ds.px(v);
        let font = ds.ui_font(type_scale::BODY);
        let current = self.tab();
        let layer = scene.top_layer();
        let tabs = Rect::new((left.min_x(), left.min_y() + px(TOP)), (left.size.width, px(TABS)));
        ds::Divider::across((tabs.min_x(), tabs.max_x()), tabs.min_y()).paint((layer, ds));
        ds::Divider::across((tabs.min_x(), tabs.max_x()), tabs.max_y()).paint((layer, ds));
        let Some(form) = self.form.as_ref() else { return tabs };
        let labels: Vec<String> = Tab::ALL
            .iter()
            .map(|tab| {
                let label = t(tab.label_key());
                let count = match tab {
                    Tab::Headers => form
                        .headers
                        .iter()
                        .filter(|r| r.enabled && !r.name.text().is_empty())
                        .count(),
                    Tab::Params => form
                        .params
                        .iter()
                        .filter(|r| r.enabled && !r.name.text().is_empty())
                        .count(),
                    _ => 0,
                };
                if count > 0 { format!("{label}  {count}") } else { label }
            })
            .collect();
        // Narrow: the tabs closer together, then smaller; never past the editor's half.
        let room = tabs.size.width - 2.0 * px(PAD);
        let width_of = |text: &mut text_layout::TextSystem, font: &Font, pad: f32, gap: f32| {
            labels.iter().map(|l| text.shape_line(l, font).width + pad + gap).sum::<f32>()
        };
        // Each tab's room on each side of its label (logical pixels) and the gap after it.
        let (tab_font, tab_pad, tab_gap) =
            if width_of(text, &font, 2.0 * px(TAB_PAD), px(TAB_GAP)) <= room {
                (font, TAB_PAD, px(TAB_GAP))
            } else if width_of(text, &font, 2.0 * px(TAB_PAD_CLOSE), 0.0) <= room {
                (font, TAB_PAD_CLOSE, 0.0)
            } else {
                (ds.ui_font(type_scale::LABEL), TAB_PAD_SMALL, 0.0)
            };
        let mut x = tabs.min_x() + px(PAD);
        for (tab, label) in Tab::ALL.into_iter().zip(&labels) {
            let shown = UnderlineTab::new(label).on(tab == current).pad(tab_pad);
            // What doesn't fit even so isn't drawn over the response beside it.
            if x + shown.width(text, ds, &tab_font) > tabs.max_x() {
                break;
            }
            let at = (x, tabs.min_y(), tabs.size.height);
            let r = tab_strip::underline_tab(
                &mut ui_components::ds::Pen { layer, text, icons, ds },
                (&tab_font, &shown),
                at,
            );
            if let Some(seen) = r.intersect(&tabs) {
                hits.push((seen, Hit::Tab(tab)));
            }
            x = r.max_x() + tab_gap;
        }
        tabs
    }

    /// What the tab holds, then the request's error under it. Where an open list hangs from.
    fn paint_tab_content(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (b, left, tabs): (Rect, Rect, Rect),
        focused: bool,
    ) -> Rect {
        let Pen { scene, text, icons, ds, hits, tips } = pen;
        let ds = *ds;
        let px = |v: f32| ds.px(v);
        let content = Rect::new(
            (left.min_x() + px(PAD), tabs.max_y() + px(BELOW_TABS)),
            (left.size.width - 2.0 * px(PAD), (left.max_y() - tabs.max_y() - px(PAD)).max(0.0)),
        );
        let focus = if focused { self.focus } else { None };
        let mut anchor = Rect::default();
        let tab_pen = TabPen {
            scene,
            text,
            icons,
            ds,
            hits,
            tips,
            anchor: &mut anchor,
            b,
            content,
            focus,
            focused,
            font: ds.ui_font(type_scale::BODY),
            code: ds.code_font(-0.5),
        };
        match self.tab() {
            Tab::Params => self.paint_params(tab_pen),
            Tab::Headers => self.paint_headers(tab_pen),
            Tab::Body => self.paint_body(tab_pen),
            Tab::Auth => self.paint_auth(tab_pen),
            Tab::Scripts => self.paint_scripts(tab_pen),
            Tab::Settings => self.paint_settings(tab_pen),
            Tab::Docs => self.paint_docs(tab_pen),
        }
        if let Some(why) = self.file.model().error.get().clone().as_ref() {
            let shaped = text.shape_line(why, &ds.ui_font(type_scale::SECONDARY));
            let layer = scene.top_layer();
            let at = (left.min_x() + px(PAD), left.max_y() - px(HINT_UP));
            draw_text(layer, (&shaped, (at.0, at.1), ds.palette.danger));
        }
        anchor
    }

    /// The response: its parts (its tests when it has scripts, its page when it's HTML), a
    /// loader while its run goes, then its view (or the empty state before the first run).
    fn paint_response(
        &mut self,
        pen: &mut Pen<'_, '_>,
        right: Rect,
        waker: Option<std::sync::Arc<dyn Fn() + Send + Sync>>,
    ) {
        let Pen { scene, text, icons, ds, hits, .. } = pen;
        let (ds, icons) = (*ds, *icons);
        let px = |v: f32| ds.px(v);
        let font = ds.ui_font(type_scale::BODY);
        let part_shown = self.part();
        let layer = scene.top_layer();
        ds::Divider::down(right.min_x(), (right.min_y(), right.max_y())).paint((layer, ds));
        let head = Rect::new((right.min_x(), right.min_y()), (right.size.width, px(TOP)));
        let parts: Vec<Part> = self.shown_parts();
        let mut x = head.min_x() + px(PAD);
        for part in &parts {
            let title = part.title();
            let shown = UnderlineTab::new(&title).on(*part == part_shown);
            let at = (x, head.min_y(), head.size.height);
            let r = tab_strip::underline_tab(
                &mut ui_components::ds::Pen { layer, text, icons, ds },
                (&font, &shown),
                at,
            );
            hits.push((r, Hit::Part(*part)));
            x = r.max_x();
        }
        ds::Divider::across((head.min_x(), head.max_x()), head.max_y()).paint((layer, ds));
        let response_r = Rect::new(
            (right.min_x() + ds.line(), head.max_y()),
            ((right.size.width - ds.line()).max(0.0), (right.max_y() - head.max_y()).max(0.0)),
        );
        // Its run going: a loader beside the parts.
        if self.running().is_some() {
            let label = t("http.running");
            ds::loader(
                &mut ui_components::ds::Pen { layer, text, icons, ds },
                (
                    head.max_x() - px(PAD) - px(RESPONSE_TOOLS_W),
                    head.min_y() + head.size.height / 2.0,
                ),
                &ds::Loader {
                    text: Some(&label),
                    spinner: true,
                    size: 14.0,
                    ..ds::Loader::default()
                },
            );
        }
        match self.response.as_mut() {
            Some((_, _, view)) => view.paint(ViewerPaint {
                bounds: response_r,
                scale: ds.scale,
                text,
                scene,
                palette: ds.palette,
                icons,
                focused: false,
                waker,
            }),
            None => {
                let layer = scene.push_layer(Some(response_r));
                ds::empty_state(
                    &mut ui_components::ds::Pen { layer, text, icons, ds },
                    response_r,
                    (&t("http.no_response"), Some(&t("http.no_response_detail"))),
                );
            }
        }
    }

    /// The line between the request and its response, dragged (as the other splitters).
    fn paint_seam(
        &mut self,
        scene: &mut render_api::Scene,
        ds: &Ctx<'_>,
        (b, right): (Rect, Rect),
    ) {
        let p = ds.palette;
        let seam = ds.px(SEAM_W);
        let splitter = self.splitter.get_or_insert_with(|| {
            ui_components::Splitter::new(
                ui_components::SplitterStyle::from_palette(p),
                ui_components::Orientation::Vertical,
            )
        });
        splitter.set_style(ui_components::SplitterStyle::from_palette(p));
        splitter.set_bounds(
            Rect::new((right.min_x() - seam / 2.0, b.min_y()), (seam, b.size.height)),
            ds.scale,
        );
        splitter.paint(scene);
    }

    /// The list opened, over everything: under the method, or the field typed in.
    fn paint_open_list(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (b, method_r, anchor): (Rect, Rect, Rect),
    ) {
        if !self.picker.is_open() {
            return;
        }
        let anchor = match self.picking {
            Some(super::super::Pick::Method) => method_r,
            // The field typed in.
            Some(super::super::Pick::Suggest(focus, _)) => {
                pen.hits.iter().find(|(_, h)| *h == Hit::Field(focus)).map_or(anchor, |(r, _)| *r)
            }
            _ => anchor,
        };
        self.picker.paint(
            &mut ScenePen { scene: pen.scene, text: pen.text, icons: pen.icons, ds: pen.ds },
            (anchor, b),
            &t("http.search"),
        );
    }
}

/// What the editor's parts are drawn with: the scene (its top layer the one drawn into), the
/// text, the icons, the tokens, and the hits and tooltips made this frame.
struct Pen<'a, 'p> {
    scene: &'a mut render_api::Scene,
    text: &'a mut text_layout::TextSystem,
    icons: &'a icons::Icons,
    ds: &'a Ctx<'p>,
    hits: Vec<(Rect, Hit)>,
    tips: Vec<(Rect, String)>,
}

/// What a tab's content is drawn with: the scene (its top layer the one drawn into), the
/// text, the icons, the tokens, the hits and tooltips to keep, where an open list hangs
/// from, and the rectangles and fonts the tabs lay out by.
struct TabPen<'a, 'p> {
    scene: &'a mut render_api::Scene,
    text: &'a mut text_layout::TextSystem,
    icons: &'a icons::Icons,
    ds: &'a Ctx<'p>,
    hits: &'a mut Vec<(Rect, Hit)>,
    tips: &'a mut Vec<(Rect, String)>,
    anchor: &'a mut Rect,
    b: Rect,
    content: Rect,
    focus: Option<Focus>,
    focused: bool,
    font: Font,
    code: Font,
}

/// The request's method: the shared dropdown at `r`, its value in the method's color.
fn paint_method(
    pen: &mut ui_components::ds::Pen<'_, '_>,
    (method, r): (&str, Rect),
    (open, hovered): (bool, bool),
) {
    let look = ds::DropdownLook {
        value_color: Some(crate::format::method_color(method, pen.ds.palette)),
        ..ds::DropdownLook::default()
    };
    let spec =
        DropdownSpec { value: method, open, hovered, enabled: true, note: None, placeholder: None };
    ds::dropdown_styled(pen, r, (spec, look));
}
