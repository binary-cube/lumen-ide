//! The studio's view: what it holds (the theme edited, its filters, its picker, its fields), its parts' places, what it answers.

use crate::*;
use ui_components::ds::type_scale;

/// Which themes the gallery of starting points shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum BaseFilter {
    #[default]
    All,
    Dark,
    Light,
}

impl BaseFilter {
    pub(crate) const ALL: [Self; 3] = [Self::All, Self::Dark, Self::Light];

    pub(crate) fn label(self) -> String {
        t(match self {
            Self::All => "studio.filter_all",
            Self::Dark => "studio.filter_dark",
            Self::Light => "studio.filter_light",
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Hit {
    /// A category chosen (the navigation).
    Category(Category),
    /// A theme to start from (its place in the input).
    Base(usize),
    BaseFilter(BaseFilter),
    /// A row's choice (the caret's, a layer's, the theme's settings', the presets…): the
    /// row, the choice.
    Choice(Row, usize),
    /// A color to pick (its key in the draft).
    Token(String),
    /// A color put back as the starting theme has it.
    ResetToken(String),
    /// A row put back as the starting theme has it.
    ResetRow(Row),
    /// One color more / fewer in a layer's list: the layer, its option.
    AddColor(usize, &'static str),
    DropColor(usize, &'static str),
    /// The decorations used with every theme.
    Overlay,
    Name,
    /// The search field (its × too: the field's own); a found setting (its place in the
    /// results).
    Search,
    Found(usize),
    /// An effect's card: opened / closed (its header), dragged (its handle), switched on /
    /// off, its menu (the app's, under its button); one of its sections opened / closed.
    Fold(usize),
    Handle(usize),
    Toggle(usize),
    Menu(usize),
    Section(usize, effects::Sec),
    /// The gallery of effects opened (`true`) or closed.
    Gallery(bool),
    /// One of the decorations' own settings chosen (its value).
    Global(model::Global, i64),
    /// The preview: moving or still; dark or light (a theme with both); shown (narrow).
    PreviewMoving(bool),
    PreviewLight(bool),
    PreviewOpen,
    Scope(bool),
    Save,
    /// Undoes every change (or, with none, closes the studio).
    Discard,
}

/// The places of the studio's parts among its controls (see [`Studio::with_controls`]).
pub(crate) const PICKER: usize = 0;
pub(crate) const SLIDERS: usize = 2;
pub(crate) const NAME: usize = 4;
pub(crate) const QUERY: usize = 5;
pub(crate) const HANDLE: usize = 6;

#[derive(Debug, Default)]
pub(crate) struct Studio {
    /// The theme edited, where it started, where it's saved (its model).
    pub(crate) edit: Store<ThemeEdit>,
    /// Who draws the themes' decorations (the load's, given by the app), if a module does.
    pub(crate) decorations: Option<Arc<dyn ui_components::decorations::DecorationsProvider>>,
    pub(crate) name: TextInput,
    /// The search across every setting (the app's search field: ×, ⌘A; its focus the
    /// controls').
    pub(crate) query: SearchField,
    /// What a key in the name's or the search's field asked (see [`parts::FieldPart`]).
    pub(crate) name_asked: Option<parts::FieldAsk>,
    pub(crate) query_asked: Option<parts::FieldAsk>,
    pub(crate) category: Category,
    /// Each category's scroll (in the order of [`Category::ALL`]).
    pub(crate) scrolls: [f32; 6],
    /// The settings' scrollbar, hidden at rest (over the panel's right padding).
    pub(crate) bar: ui_components::EdgeScrollbar,
    /// Its controls' state of use (see [`Studio::with_controls`]).
    pub(crate) controls: Controls,
    pub(crate) base_filter: BaseFilter,
    pub(crate) picker: ColorPicker,
    /// The color being edited and its previous value (for "Cancel").
    pub(crate) picking: Option<(String, Rgba)>,
    /// What the picker asked (applied, given up, the eyedropper), and its color changed by a
    /// key or a text: the draft follows.
    pub(crate) picker_asked: Option<PickerAction>,
    pub(crate) picker_recolored: bool,
    pub(crate) hits: Vec<(Rect, Hit)>,
    /// The effect its last right-click menu was opened on (plan 108).
    pub(crate) menu_on: Option<usize>,
    pub(crate) hover: Option<Hit>,
    /// The sliders, where they were drawn, and the one held; the one the keys step.
    pub(crate) sliders: Vec<(ui_components::SliderArea, Row)>,
    pub(crate) slider_held: Option<Row>,
    pub(crate) slider_focused: Option<Row>,
    /// What a slider asked (a stop chosen, a step).
    pub(crate) slider_asked: Option<parts::SliderAsk>,
    /// Where each setting's row was drawn last (a jump from the search goes there).
    pub(crate) rows_at: Vec<(SettingId, Rect)>,
    /// The setting jumped to from the search: scrolled to once drawn, then highlighted.
    pub(crate) jump: Option<SettingId>,
    pub(crate) highlight: Option<SettingId>,
    /// Where the name's field was drawn (its text goes over it).
    pub(crate) name_field: Option<Rect>,
    /// Each section's header as drawn last (its id, where, the space left above it):
    /// `scroll-to:<id>` goes there.
    pub(crate) headers: Vec<(&'static str, Rect, f32)>,
    /// The preview: moving (else a still frame), in the light variant (a theme with both),
    /// shown over the panel (narrow).
    pub(crate) preview_still: bool,
    /// The window is in the background (another program has the keyboard): the preview's
    /// effects stand still, as the window's own decorations do.
    pub(crate) window_away: bool,
    pub(crate) preview_light: bool,
    pub(crate) preview_open: bool,
    /// The preview shows a dialog on the draft's backdrop (while that's being changed).
    pub(crate) backdrop_shown: bool,
    /// The effects' cards: which are open, their sections opened or closed by hand (the
    /// effect, the section, open), where each was drawn, the one dragged; an effect's menu
    /// asked for under its button, for the app to show.
    pub(crate) open_layers: Vec<bool>,
    pub(crate) sections: Vec<(usize, effects::Sec, bool)>,
    pub(crate) cards_at: Vec<(usize, Rect)>,
    pub(crate) drag: Option<effects::Drag>,
    pub(crate) asked_menu: Option<(Rect, Vec<ViewMenuEntry>)>,
    /// The gallery of effects: open, scrolled, how tall its content is, its thumbnails'
    /// painters (kept while it's open), one moving under the mouse.
    pub(crate) gallery_open: bool,
    pub(crate) gallery_scroll: f32,
    pub(crate) gallery_h: f32,
    /// Scroll the gallery to its end once its height is known (`gallery:end`, snapshots).
    pub(crate) gallery_to_end: bool,
    pub(crate) gallery_painters:
        Vec<(String, Box<dyn ui_components::decorations::WindowDecorations>)>,
    pub(crate) gallery_moving: bool,
    /// The preview's decorations, and when they started moving; the last input (they stop
    /// when idle).
    pub(crate) live: Option<effects::Live>,
    pub(crate) anim_start: Option<std::time::Instant>,
    pub(crate) last_input: Option<std::time::Instant>,
    pub(crate) bounds: Rect,
    pub(crate) scale: f32,
    /// The middle panel (what scrolls).
    pub(crate) list: Rect,
    pub(crate) content_h: f32,
    pub(crate) pending: Option<ViewerAction>,
}

impl Studio {
    /// What it was opened with (`None`: not yet).
    pub(crate) fn input(&self) -> &Option<StudioInput> {
        self.edit.model().input.get()
    }

    /// The theme as edited.
    pub(crate) fn draft(&self) -> &Option<ThemeDraft> {
        self.edit.model().draft.get()
    }

    /// The theme it started from, as read.
    pub(crate) fn base_draft(&self) -> &Option<ThemeDraft> {
        self.edit.model().base_draft.get()
    }

    /// The theme it started from (its place in the input's themes).
    pub(crate) fn base(&self) -> usize {
        *self.edit.model().base.get()
    }

    /// Every theme's colors, read once.
    pub(crate) fn thumbs(&self) -> &[Option<ThemeDraft>] {
        self.edit.model().thumbs.get()
    }

    /// Saved for every project.
    pub(crate) fn global(&self) -> bool {
        *self.edit.model().global.get()
    }

    /// The decorations were just handed over to be used with every theme.
    pub(crate) fn overlay_saved(&self) -> bool {
        *self.edit.model().decorations_given.get()
    }

    /// `message` applied to the model now (what's drawn next follows it).
    pub(crate) fn tell(&mut self, message: EditMessage) {
        self.edit.send(message);
        self.edit.drain();
    }

    /// The draft changed by `edit` (with the starting theme beside it).
    pub(crate) fn change(
        &mut self,
        edit: impl FnOnce(&mut ThemeDraft, &ThemeDraft) + Send + 'static,
    ) {
        self.tell(EditMessage::Edit(Box::new(edit)));
    }

    /// The id a saved theme named `name` gets: the edited theme's own when it's one made
    /// here and keeps its name (saving it again), else a new one (UUID v4: two themes
    /// named alike never overwrite each other).
    pub(crate) fn saved_id(&self, name: &str) -> String {
        let base = self.input().as_ref().and_then(|i| i.themes.get(self.base()));
        match base {
            Some(theme) if theme.id.starts_with("custom-") && theme.name == name => {
                theme.id.clone()
            }
            _ => format!("custom-{}", uuid::Uuid::new_v4()),
        }
    }

    pub(crate) fn template(&self) -> Option<&str> {
        self.edit.model().template()
    }

    pub(crate) fn load_base(&mut self, i: usize) {
        self.tell(EditMessage::Base(i));
        self.preview_light = false;
        if self.draft().as_ref().is_some_and(|d| d.options.is_empty())
            && self.category == Category::Options
        {
            self.category = Category::General;
        }
        self.preview();
    }

    /// The work-in-progress theme, applied live in the editor (temporary).
    pub(crate) fn preview(&mut self) {
        let (Some(template), Some(draft)) = (self.template(), self.draft()) else { return };
        let mut draft = draft.clone();
        draft.id = PREVIEW_ID.to_owned();
        draft.name = self.name.text().to_owned();
        if let Some(src) = compose(template, &draft) {
            self.pending = Some(ViewerAction::Request(AppRequest::PreviewTheme(src)));
        }
    }

    pub(crate) fn save(&mut self) {
        let (Some(template), Some(draft)) = (self.template(), self.draft()) else { return };
        let mut draft = draft.clone();
        let name = self.name.text().trim();
        draft.name = if name.is_empty() { t("studio.default_name") } else { name.to_owned() };
        draft.id = self.saved_id(&draft.name);
        if let Some(src) = compose(template, &draft) {
            let request = AppRequest::SaveTheme { source: src, global: self.global() };
            self.pending = Some(ViewerAction::Request(request));
        }
    }

    /// Every setting it shows now.
    pub(crate) fn entries(&self) -> Vec<model::Entry> {
        match (self.draft(), self.input()) {
            (Some(d), Some(i)) => model::catalog(d, i, false),
            _ => Vec::new(),
        }
    }

    /// How many unsaved changes the draft has (the tests').
    #[cfg(test)]
    pub(crate) fn changes(&self) -> usize {
        match (self.draft(), self.base_draft()) {
            (Some(d), Some(b)) => model::changes(&self.entries(), d, b),
            _ => 0,
        }
    }

    /// Every change undone: the draft as the starting theme has it (the name kept).
    pub(crate) fn discard(&mut self) {
        self.tell(EditMessage::Discard);
        self.close_picker();
        self.picking = None;
        self.preview();
    }

    /// Color `key` as the starting theme has it.
    pub(crate) fn reset_token(&mut self, key: &str) {
        let Some(color) = self.base_draft().as_ref().and_then(|b| b.get(key)) else { return };
        let key = key.to_owned();
        self.change(move |draft, _| draft.set(&key, color));
        self.preview();
    }

    /// Row `row` as the starting theme has it (a layer's option: as its layer there has it
    /// when it's of the same kind, else its kind's default).
    pub(crate) fn reset_row(&mut self, row: Row) {
        self.change(move |draft, base| rows::reset(row, draft, base));
        self.preview();
    }

    /// The draft's decorations handed to the decorations module, to be drawn with every
    /// theme (as its settings keep them: one layer a line).
    pub(crate) fn use_everywhere(&mut self) {
        let Some(draft) = self.draft() else { return };
        let value: Vec<String> = draft
            .decorations
            .layers
            .iter()
            .filter(|l| l.enabled)
            .map(|l| theming::decorations::encode(&l.spec))
            .collect();
        self.pending = Some(ViewerAction::Ask(ui_components::Asked::new(
            contracts::decorations::SetOwnDecorations { layers: value.join("\n") },
        )));
        self.tell(EditMessage::DecorationsGiven);
    }

    /// The picker's color, applied to the work-in-progress theme (while dragging).
    pub(crate) fn sync_picker_color(&mut self) {
        let Some((key, _)) = &self.picking else { return };
        let (key, color) = (key.clone(), self.picker.color());
        self.backdrop_shown = key == theming::studio::BACKDROP_COLOR;
        self.change(move |draft, _| draft.set(&key, color));
        self.preview();
    }

    pub(crate) fn picker_action(&mut self, action: PickerAction) {
        // The eyedropper: the app picks from the screen and sends the color back as the
        // `screen-color:<hex>` command; the picker stays open meanwhile.
        if action == PickerAction::Eyedropper {
            self.pending = Some(ViewerAction::Request(AppRequest::SampleScreen));
            return;
        }
        let Some((key, before)) = self.picking.take() else { return };
        let color = match action {
            PickerAction::Apply(color, _) => Some(color),
            PickerAction::Cancel => Some(before),
            PickerAction::Eyedropper => None,
        };
        if let Some(color) = color {
            self.change(move |draft, _| draft.set(&key, color));
        }
        self.close_picker();
        self.preview();
    }

    /// The picker opened at `swatch` on `color`: it takes the keys while it's open (they're
    /// the focused part's again once it closes: the focus stays under it).
    pub(crate) fn open_picker(&mut self, swatch: Rect, color: Rgba) {
        self.picker.open(swatch, (color, ColorFormat::Hex), &Hex);
    }

    /// The picker closed: the keys are the focused part's again.
    pub(crate) fn close_picker(&mut self) {
        self.picker.close();
    }

    /// The part with the keys (under the picker while it's open).
    pub(crate) fn focused_part(&self) -> Option<usize> {
        self.controls.focused()
    }

    /// The keys given to part `to` (`None`: to none); while the picker is open, once it
    /// closes.
    pub(crate) fn focus_part(&mut self, to: Option<usize>) {
        self.with_controls(|c, parts| c.focus(parts, to));
    }

    /// Part `part` lets go of the keys (if it has them).
    pub(crate) fn leave(&mut self, part: usize) {
        if self.focused_part() == Some(part) {
            self.focus_part(None);
        }
    }

    /// The name's field has the keys.
    pub(crate) fn editing_name(&self) -> bool {
        self.focused_part() == Some(NAME)
    }

    /// The search's field has the keys.
    pub(crate) fn editing_query(&self) -> bool {
        self.focused_part() == Some(QUERY)
    }

    /// A slider at `x`: its nearest stop chosen (shown at once). `true` if it changed.
    pub(crate) fn slide(&mut self, area: &ui_components::SliderArea, row: Row, x: f32) -> bool {
        let Some(i) = area.nearest(x) else { return false };
        self.set_stop(row, i)
    }

    /// Row `row` at stop `i` (a slider's); `true` if it changed.
    pub(crate) fn set_stop(&mut self, row: Row, i: usize) -> bool {
        let Some(draft) = self.draft() else { return false };
        if row.current(draft) == i && row.said(draft) {
            return false;
        }
        self.change(move |draft, _| row.choose(draft, i));
        self.backdrop_shown = matches!(row, Row::Backdrop(_) | Row::Floating(_));
        self.preview();
        true
    }

    pub(crate) fn scroll_mut(&mut self) -> &mut f32 {
        let at = Category::ALL.iter().position(|c| *c == self.category).unwrap_or(0);
        &mut self.scrolls[at]
    }

    /// Its controls, the topmost first: the color picker (over everything while it's open),
    /// the settings' scrollbar with the shown category's scroll (not under the gallery), the
    /// sliders, what an open menu or the gallery lets through, the name's and the search's
    /// fields, the effects' handles. Under the open picker, the others aren't shown but the
    /// fields (one may keep the focus under it: the picker over them takes every press).
    pub(crate) fn with_controls<R>(
        &mut self,
        f: impl FnOnce(&mut Controls, &mut [&mut dyn Control]) -> R,
    ) -> R {
        let at = Category::ALL.iter().position(|c| *c == self.category).unwrap_or(0);
        let picking = self.picker.is_open();
        let mut color = ColorPart {
            picker: &mut self.picker,
            colors: &Hex,
            action: &mut self.picker_asked,
            recolored: &mut self.picker_recolored,
        };
        let mut settings = Thumb { bar: &mut self.bar, offset: &mut self.scrolls[at] };
        let mut sliders = parts::SliderPart {
            sliders: &self.sliders,
            list: self.list,
            held: &mut self.slider_held,
            focused: &mut self.slider_focused,
            asked: &mut self.slider_asked,
        };
        let mut catch = parts::Catch { hits: &self.hits, gallery_open: self.gallery_open };
        let mut name = parts::FieldPart {
            input: &mut self.name,
            own: Hit::Name,
            hits: &self.hits,
            asked: &mut self.name_asked,
        };
        let mut query = parts::SearchPart {
            field: &mut self.query,
            hits: &self.hits,
            asked: &mut self.query_asked,
        };
        let mut handle = parts::HandlePart { hits: &self.hits, drag: &mut self.drag };
        let mut parts: [&mut dyn Control; 7] = [
            &mut Shown { part: &mut color, shown: picking },
            &mut Shown { part: &mut settings, shown: !self.gallery_open },
            &mut Shown { part: &mut sliders, shown: !picking },
            &mut Shown { part: &mut catch, shown: !picking },
            &mut name,
            &mut query,
            &mut Shown { part: &mut handle, shown: !picking },
        ];
        f(&mut self.controls, &mut parts)
    }

    pub(crate) fn scrolled(&self) -> f32 {
        let at = Category::ALL.iter().position(|c| *c == self.category).unwrap_or(0);
        self.scrolls[at]
    }

    pub(crate) fn clamp_scroll(&mut self) {
        let max = (self.content_h - self.list.size.height).max(0.0);
        let s = self.scroll_mut();
        *s = s.clamp(0.0, max);
    }

    /// Category `c` shown (a theme without settings of its own has no such category).
    pub(crate) fn show(&mut self, c: Category) -> bool {
        if c == Category::Options && self.draft().as_ref().is_none_or(|d| d.options.is_empty()) {
            return false;
        }
        self.category = c;
        self.leave(SLIDERS);
        true
    }

    /// The category holding `id` (`scroll-to:` / `category:`: a category's id, or a
    /// section's as the first studio named them — `caret`, `decorations`, `options`).
    pub(crate) fn scroll_to(&mut self, id: &str) -> bool {
        let category = match id {
            "decorations" => Some(Category::Effects),
            "name" | "start" => Some(Category::General),
            other => Category::parse(other),
        };
        if let Some(c) = category {
            let shown = self.show(c);
            if shown {
                *self.scroll_mut() = 0.0;
            }
            return shown;
        }
        let Some((_, r, _)) = self.headers.iter().find(|(h, ..)| *h == id) else { return false };
        let to = r.min_y() - self.list.min_y() - 16.0 * self.scale;
        *self.scroll_mut() += to;
        self.clamp_scroll();
        true
    }

    /// A found setting (`n`th of the search's results) shown: its category, scrolled to it
    /// once drawn, highlighted.
    pub(crate) fn jump_to(&mut self, n: usize) {
        let query = self.query.text().to_owned();
        let entries = self.entries();
        let Some(entry) = model::search(&entries, &query).get(n).map(|e| (*e).clone()) else {
            return;
        };
        self.query.set_text("");
        self.leave(QUERY);
        self.show(entry.category);
        self.jump = Some(entry.id.clone());
        self.highlight = Some(entry.id);
    }

    /// After a frame: a jump waiting for its row scrolls there.
    pub(crate) fn finish_jump(&mut self) -> bool {
        let Some(id) = self.jump.take() else { return false };
        let Some((_, r)) = self.rows_at.iter().find(|(i, _)| *i == id).cloned() else {
            return false;
        };
        let to = r.min_y() - self.list.min_y() - 48.0 * self.scale;
        *self.scroll_mut() += to;
        self.clamp_scroll();
        true
    }

    /// A hit in the scrolled panel, only its visible part (one scrolled under the header or
    /// the buttons must not take their clicks).
    pub(crate) fn push_list_hit(&mut self, r: Rect, hit: Hit) {
        if let Some(r) = r.intersect(&self.list) {
            self.hits.push((r, hit));
        }
    }
}

/// The panel's column (or a card's inside it), shared by its parts.
#[derive(Clone, Copy)]
pub(crate) struct Column<'a> {
    pub(crate) ds: Ctx<'a>,
    pub(crate) x0: f32,
    pub(crate) w: f32,
}

/// The name's field: the shared field's look (its frame, lit while it has the keys), with
/// the room the studio's rows give it.
pub(crate) fn name_style(ds: &Ctx<'_>) -> TextInputStyle {
    TextInputStyle {
        padding: ds.px(NAME_PADDING),
        ..ds::field_style(ds, ds.ui_font(type_scale::FIELD), false)
    }
}

/// The room inside the name's field, on each side (logical pixels).
pub(crate) const NAME_PADDING: f32 = 12.0;
