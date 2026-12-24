//! One effect's card: drawn with its controls, dragged to another place, its menu, turned on or off, its colors changed, removed.

use super::*;
use ui_components::ds::Pen;
use ui_components::ds::space;

impl Studio {
    /// Effect `i`'s card: its header, and (opened) its options in sections; returns the `y`
    /// after it.
    pub(super) fn paint_effect(
        &mut self,
        (pen, col): (&mut Pen<'_, '_>, &Column<'_>),
        (draft, base): (&ThemeDraft, &ThemeDraft),
        (top, i): (f32, usize),
    ) -> f32 {
        let ds = col.ds;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let Some(deco) = draft.decorations.layers.get(i) else { return top };
        let kind = deco.spec.kind();
        let card_at = pen.layer.quads.len();
        let open = self.layer_open(i);
        let hovered = match &self.hover {
            Some(Hit::Fold(h)) if *h == i => Some(FoldPart::Header),
            Some(Hit::Handle(h)) if *h == i => Some(FoldPart::Handle),
            Some(Hit::Toggle(h)) if *h == i => Some(FoldPart::Toggle),
            Some(Hit::Menu(h)) if *h == i => Some(FoldPart::Menu),
            _ => None,
        };
        let title = effect_title(deco, draft);
        let summary = summary(deco);
        let area = form::fold_card_head(
            &mut Pen { layer: pen.layer, text: pen.text, icons: pen.icons, ds: &ds },
            form::FoldCardSpec {
                x: col.x0,
                y: top,
                width: col.w,
                icon: kind_icon(kind),
                tint: p.accent,
                title: &title,
                summary: &summary,
                expanded: open,
                enabled: deco.enabled,
                hovered,
            },
        );
        // The cost, after the title.
        self.push_list_hit(area.header, Hit::Fold(i));
        self.push_list_hit(area.handle, Hit::Handle(i));
        self.push_list_hit(area.toggle, Hit::Toggle(i));
        self.push_list_hit(area.menu, Hit::Menu(i));
        self.rows_at.push((SettingId::Layer(i), area.header));
        let mut y = area.header.max_y();
        if open {
            let inner = Column { ds, x0: col.x0 + px(space::MD), w: col.w - px(space::XL) };
            y = self.paint_effect_sections((pen, &inner), (draft, base), (i, y)) + px(space::SM);
        }
        let card = Rect::new((col.x0, top), (col.w, y - top));
        let dragging = self.drag.is_some_and(|d| d.layer == i);
        pen.layer.quads.insert(
            card_at,
            form::fold_card_quad(
                &ds,
                card,
                form::CardState { hovered: hovered.is_some(), dragging },
            ),
        );
        self.cards_at.push((i, card));
        y
    }

    /// An opened effect's options in their sections (each folded or open), from `y`. Where
    /// they end.
    fn paint_effect_sections(
        &mut self,
        (pen, inner): (&mut Pen<'_, '_>, &Column<'_>),
        (draft, base): (&ThemeDraft, &ThemeDraft),
        (i, mut y): (usize, f32),
    ) -> f32 {
        let Some(deco) = draft.decorations.layers.get(i) else { return y };
        let kind = deco.spec.kind();
        let icon_style = matches!(&deco.spec, LayerSpec::Corners(c) if c.style == theming::decorations::CornerStyle::Icon);
        for sec in Sec::ALL {
            let fields: Vec<(usize, &'static theming::decorations::Field)> = kind
                .fields()
                .iter()
                .enumerate()
                .filter(|(_, f)| Sec::of(f.key) == sec && (f.kind != FieldKind::Text || icon_style))
                .collect();
            if fields.is_empty() {
                continue;
            }
            let sec_open = self.section_open(i, sec);
            let hovered = self.hover == Some(Hit::Section(i, sec));
            let r = form::fold_section(
                pen,
                (inner.x0, y, inner.w),
                (&t(&format!("studio.sec_{}", sec.id())), sec_open, hovered),
            );
            self.push_list_hit(r, Hit::Section(i, sec));
            y = r.max_y();
            if !sec_open {
                continue;
            }
            for (field_at, field) in fields {
                let row = Row::Field { layer: i, field: field_at };
                let control = match field.kind {
                    FieldKind::Choice(ids) if ids.len() <= 3 => Control::Segmented(row),
                    FieldKind::Choice(_) => Control::Pills(row),
                    FieldKind::Amount(_) => Control::Slider(row),
                    FieldKind::Color | FieldKind::Colors { .. } => Control::Swatches(i, field.key),
                    FieldKind::Text => Control::Icons(Row::Icon(i)),
                };
                let label = if matches!(field.kind, FieldKind::Color | FieldKind::Colors { .. }) {
                    colors_label(draft, i, field.key)
                } else {
                    row.label(draft)
                };
                y = self.paint_setting(
                    pen,
                    draft,
                    RowAt {
                        col: inner,
                        y,
                        id: None,
                        label,
                        detail: row.detail(draft),
                        control,
                        reset: rows::differs(row, draft, base).then_some(Hit::ResetRow(row)),
                    },
                );
            }
        }
        y
    }

    /// The place an effect dragged to `y` goes (its index among the cards).
    pub(crate) fn drop_index(&self, y: f32) -> Option<usize> {
        if self.cards_at.is_empty() {
            return None;
        }
        Some(
            self.cards_at
                .iter()
                .position(|(_, r)| y < r.min_y() + r.size.height / 2.0)
                .unwrap_or(self.cards_at.len()),
        )
    }

    /// The effect dragged dropped where the mouse is: moved there (the open cards follow).
    pub(crate) fn finish_drag(&mut self) -> bool {
        let Some(drag) = self.drag.take() else { return false };
        let Some(to) = self.drop_index(drag.y) else { return true };
        let Some(draft) = self.draft() else { return true };
        let from = drag.layer;
        let n = draft.decorations.layers.len();
        if from >= n || to == from || to == from + 1 {
            return true;
        }
        let at = if to > from { to - 1 } else { to };
        self.change(move |draft, _| {
            let layer = draft.decorations.layers.remove(from);
            draft.decorations.layers.insert(at, layer);
            draft.decorations.merge = Merge::Replace;
        });
        if self.open_layers.len() < n {
            self.open_layers.resize(n, false);
        }
        let open = self.open_layers.remove(from);
        self.open_layers.insert(at, open);
        self.sections.clear();
        self.preview();
        true
    }

    /// An effect's menu chose `item`.
    pub(crate) fn menu_item(&mut self, i: usize, item: MenuItem) {
        match item {
            MenuItem::Remove => {
                self.remove_layer(i);
                if i < self.open_layers.len() {
                    self.open_layers.remove(i);
                }
                self.sections.clear();
            }
            MenuItem::Duplicate => {
                let Some(draft) = self.draft() else { return };
                if draft.decorations.layers.len() >= MAX_LAYERS {
                    return;
                }
                let Some(copy) = draft.decorations.layers.get(i).cloned() else { return };
                self.change(move |draft, _| {
                    draft.decorations.layers.insert(i + 1, copy);
                    draft.decorations.merge = Merge::Replace;
                });
                if self.open_layers.len() > i {
                    self.open_layers.insert(i + 1, true);
                }
                self.sections.clear();
                self.preview();
            }
            MenuItem::Reset => {
                if self.draft().as_ref().is_none_or(|d| d.decorations.layers.get(i).is_none()) {
                    return;
                }
                self.change(move |draft, base| {
                    let Some(layer) = draft.decorations.layers.get_mut(i) else { return };
                    let kind = layer.spec.kind();
                    *layer = match base.decorations.layers.get(i).filter(|b| b.spec.kind() == kind)
                    {
                        Some(b) => b.clone(),
                        None => theming::decorations::DecorationLayer::plain(LayerSpec::new(kind)),
                    };
                    draft.decorations.merge = Merge::Replace;
                });
                self.preview();
            }
        }
    }

    /// Effect `i` switched on or off.
    pub(crate) fn toggle_effect(&mut self, i: usize) {
        if self.draft().as_ref().is_none_or(|d| d.decorations.layers.get(i).is_none()) {
            return;
        }
        self.change(move |draft, _| {
            let Some(layer) = draft.decorations.layers.get_mut(i) else { return };
            layer.enabled = !layer.enabled;
            draft.decorations.merge = Merge::Replace;
        });
        self.preview();
    }

    /// Layer `i` removed.
    pub(crate) fn remove_layer(&mut self, i: usize) {
        let Some(draft) = self.draft() else { return };
        if i < draft.decorations.layers.len() {
            self.change(move |draft, _| {
                draft.decorations.layers.remove(i);
                draft.decorations.merge = Merge::Replace;
            });
            self.preview();
        }
    }

    /// One color more in layer `i`'s list `key` (its last again), or one fewer.
    pub(crate) fn change_colors(&mut self, i: usize, key: &str, more: bool) {
        let Some(draft) = self.draft() else { return };
        let Some(deco) = draft.decorations.layers.get(i) else { return };
        let Some(FieldValue::Colors(mut list)) = deco.spec.get(key) else { return };
        if more {
            list.push(list.last().copied().unwrap_or(Rgba::WHITE));
        } else {
            list.pop();
        }
        let len = list.len();
        // Said only if the layer takes it (a list past its bounds isn't).
        if deco.spec.clone().set(key, &FieldValue::Colors(list.clone())).is_err() {
            return;
        }
        let key = key.to_owned();
        self.change(move |draft, _| {
            let Some(deco) = draft.decorations.layers.get_mut(i) else { return };
            if deco.spec.set(&key, &FieldValue::Colors(list)).is_ok() {
                deco.bindings.retain(|b| b.key != key || b.index < len);
                draft.decorations.merge = Merge::Replace;
            }
        });
        self.preview();
    }
}

/// An effect's title: its kind, and the option it's drawn under (`when`), named as the
/// theme names it.
fn effect_title(deco: &theming::decorations::DecorationLayer, draft: &ThemeDraft) -> String {
    let title = rows::kind_label(deco.spec.kind());
    let Some(when) = &deco.when else { return title };
    let locale = i18n::locale();
    let name = draft
        .options
        .iter()
        .find(|o| o.id == when.option)
        .map_or_else(|| when.option.clone(), |o| o.label.get(&locale).to_owned());
    format!("{title} · {}", i18n::tr!("studio.deco_when", option = name.as_str()))
}
