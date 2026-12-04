//! What a button is told: its kind and shape, its icon and label, its tone and colors, its states (on, busy, hovered, enabled), its key and menu.

use super::*;

/// A button described (see the module's doc). Built with [`ButtonSpec::new`] and its
/// setters; what's left out has its default (pressable, not lit, not on, not busy).
#[derive(Debug, Clone, Copy)]
pub struct ButtonSpec<'a> {
    pub kind: ButtonKind,
    pub shape: ButtonShape,
    pub icon: Option<&'a str>,
    /// An icon already looked up (a registered window's): drawn instead of `icon`.
    pub icon_id: Option<IconId>,
    pub label: Option<&'a str>,
    /// Its icon and label in this tone (a Run in green, a Stop in red); `None`: the kind's.
    pub tone: Option<Tone>,
    /// Its tone given as a color (a palette of its own, as the severities' that stay apart
    /// for every eye): wins over [`Self::tone`].
    pub tone_color: Option<Rgba>,
    /// Its icon and label in this tone only while at rest (not lit, not on): a bar's quiet
    /// icon, muted until the mouse is on it.
    pub rest_tone: Option<Tone>,
    /// Turned on (a toggle's state, a header's main action): shown in the accent, a little
    /// stronger under the mouse.
    pub on: bool,
    /// A toggle (two states, `on` its own): told so to a screen reader, on or off.
    pub toggle: bool,
    /// Its action running: a spinner in its icon's place (or before its label), not lit.
    pub busy: bool,
    /// It opens a menu ("Export ▾"): a chevron after its content, counted by
    /// [`button_width`].
    pub menu: bool,
    pub enabled: bool,
    pub hovered: bool,
    /// The key that presses it (`↵`, `esc`), in a small cap after its label, counted by
    /// [`button_width`].
    pub key: Option<&'a str>,
    /// Under the mouse its back is filled in this tone (a window's close ×: solid, its icon
    /// on it in white; a dialog's destructive link: faint, see `hover_solid`).
    pub hover_tone: Option<Tone>,
    /// `hover_tone` fills the back solid (else faint, its content keeping its color).
    pub hover_solid: bool,
    /// How lit it is (0..=1, eased by its caller: an animated hover); `None`: `hovered`'s
    /// all or nothing.
    pub hover_amount: Option<f32>,
    /// Its icon in its own color (a file's tinted icon), its label keeping the kind's.
    pub icon_color: Option<Rgba>,
    /// Its icon's size (logical pixels); `None`: about half its height.
    pub icon_size: Option<f32>,
    /// Its corners' radius (logical pixels); `None`: the kind's.
    pub corner: Option<f32>,
    /// A faint back in its tone's color (the accent when it has none), stronger under the
    /// mouse: a toast's main action.
    pub tinted: bool,
    /// A theme's own colors (a ghost or soft one): they replace the kind's.
    pub colors: Option<ButtonColors>,
    /// The surface it stands on (a fixed dark bar over a canvas): its content in what
    /// reads on it, lit in that color.
    pub surface: Option<Rgba>,
    /// Its label in the dialogs' font ([`button_font`]), beside their filled buttons.
    pub strong: bool,
    /// A × of its own after its content (a filter's pill, see [`chip`]), lit by
    /// `clear_hovered`.
    pub clearable: bool,
    pub clear_hovered: bool,
    /// How far it is on its way to busy (0..=1, eased by its caller): its spinner grows and
    /// fades in, the mouse's light fades out; `None`: `busy`'s all or nothing.
    pub busy_amount: Option<f32>,
    /// Its content in this tone only under the mouse (a delete × turning red), its back as
    /// its kind's.
    pub hover_content_tone: Option<Tone>,
    /// A border in its content's color, faint (a settings row's action, outlined in the
    /// accent or, destructive, in the danger color).
    pub outlined: bool,
    /// Its label in this font (a light button among a bar's texts: the bar's own), over
    /// its kind's.
    pub font: Option<&'a Font>,
    /// Its content from its left edge after this room (logical pixels), not centered: an
    /// item whose value changes in a slot kept for its widest.
    pub start: Option<f32>,
    /// A name's avatar in its icon's place (a project's), as big as an icon would be.
    pub avatar: Option<Avatar<'a>>,
    /// As wide as its label with the usual padding (a filled or bordered one in a small
    /// card's footer), not the dialogs' wider minimum.
    pub compact: bool,
    /// Its name to a screen reader when it shows no label (its icon alone, the label its
    /// tooltip); `None`: the label, or the text on its line.
    pub name: Option<&'a str>,
}

impl<'a> ButtonSpec<'a> {
    pub fn new(kind: ButtonKind) -> Self {
        Self {
            kind,
            shape: ButtonShape::Box,
            icon: None,
            icon_id: None,
            label: None,
            tone: None,
            rest_tone: None,
            on: false,
            toggle: false,
            busy: false,
            menu: false,
            enabled: true,
            hovered: false,
            key: None,
            hover_tone: None,
            hover_solid: false,
            hover_amount: None,
            icon_color: None,
            icon_size: None,
            corner: None,
            tinted: false,
            tone_color: None,
            colors: None,
            surface: None,
            strong: false,
            clearable: false,
            clear_hovered: false,
            busy_amount: None,
            hover_content_tone: None,
            outlined: false,
            font: None,
            start: None,
            compact: false,
            avatar: None,
            name: None,
        }
    }

    /// Named so to a screen reader while it shows no label.
    pub fn name(mut self, name: &'a str) -> Self {
        self.name = Some(name);
        self
    }

    pub fn icon(mut self, icon: &'a str) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn icon_id(mut self, icon: IconId) -> Self {
        self.icon_id = Some(icon);
        self
    }

    pub fn label(mut self, label: &'a str) -> Self {
        self.label = Some(label);
        self
    }

    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    pub fn tone_color(mut self, color: Rgba) -> Self {
        self.tone_color = Some(color);
        self
    }

    /// Its tone's color, if it has one.
    pub(super) fn tone_rgba(&self, p: &Palette) -> Option<Rgba> {
        self.tone_color.or_else(|| self.tone.map(|t| t.color(p)))
    }

    pub fn rest_tone(mut self, tone: Tone) -> Self {
        self.rest_tone = Some(tone);
        self
    }

    pub fn round(mut self) -> Self {
        self.shape = ButtonShape::Round;
        self
    }

    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }

    /// A toggle in state `on` (shown as [`Self::on`]; to a screen reader a toggle button,
    /// pressed or not).
    pub fn toggle(mut self, on: bool) -> Self {
        self.on = on;
        self.toggle = true;
        self
    }

    pub fn busy(mut self, busy: bool) -> Self {
        self.busy = busy;
        self
    }

    pub fn menu(mut self, menu: bool) -> Self {
        self.menu = menu;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn hovered(mut self, hovered: bool) -> Self {
        self.hovered = hovered;
        self
    }

    /// As wide as its label with the usual padding ([`Self::compact`]).
    pub fn compact(mut self) -> Self {
        self.compact = true;
        self
    }

    pub fn key(mut self, key: &'a str) -> Self {
        self.key = Some(key);
        self
    }

    /// Its back filled solid in `tone` under the mouse, its content on it in what reads.
    pub fn hover_tone(mut self, tone: Tone) -> Self {
        self.hover_tone = Some(tone);
        self.hover_solid = true;
        self
    }

    /// Its back faintly in `tone` under the mouse, its content keeping its color.
    pub fn hover_tint(mut self, tone: Tone) -> Self {
        self.hover_tone = Some(tone);
        self.hover_solid = false;
        self
    }

    pub fn hover_amount(mut self, amount: f32) -> Self {
        self.hover_amount = Some(amount.clamp(0.0, 1.0));
        self
    }

    pub fn icon_color(mut self, color: Rgba) -> Self {
        self.icon_color = Some(color);
        self
    }

    pub fn icon_size(mut self, size: f32) -> Self {
        self.icon_size = Some(size);
        self
    }

    pub fn corner(mut self, radius: f32) -> Self {
        self.corner = Some(radius);
        self
    }

    pub fn tinted(mut self) -> Self {
        self.tinted = true;
        self
    }

    pub fn colors(mut self, colors: ButtonColors) -> Self {
        self.colors = Some(colors);
        self
    }

    pub fn on_surface(mut self, surface: Rgba) -> Self {
        self.surface = Some(surface);
        self
    }

    pub fn strong(mut self) -> Self {
        self.strong = true;
        self
    }

    /// A × of its own after its content, lit when `hovered` (its hit: [`clear_rect`]).
    pub fn clearable(mut self, hovered: bool) -> Self {
        self.clearable = true;
        self.clear_hovered = hovered;
        self
    }

    pub fn busy_amount(mut self, amount: f32) -> Self {
        self.busy_amount = Some(amount.clamp(0.0, 1.0));
        self
    }

    pub fn hover_content_tone(mut self, tone: Tone) -> Self {
        self.hover_content_tone = Some(tone);
        self
    }

    /// Outlined in its content's color (see [`Self::outlined`]).
    pub fn outlined(mut self) -> Self {
        self.outlined = true;
        self
    }

    /// Its label in `font` (see [`Self::font`]).
    pub fn font(mut self, font: &'a Font) -> Self {
        self.font = Some(font);
        self
    }

    /// Its content from its left edge after `pad` logical pixels (see [`Self::start`]).
    pub fn start(mut self, pad: f32) -> Self {
        self.start = Some(pad);
        self
    }

    /// `avatar` in its icon's place (see [`Self::avatar`]).
    pub fn avatar(mut self, avatar: Avatar<'a>) -> Self {
        self.avatar = Some(avatar);
        self
    }

    /// How busy it is now (0..=1).
    pub(super) fn busy_now(&self) -> f32 {
        self.busy_amount.unwrap_or(if self.busy { 1.0 } else { 0.0 })
    }

    /// Busy enough for its spinner to show.
    pub(super) fn spinning(&self) -> bool {
        self.busy_now() > SPINNER_FROM
    }

    /// How lit it is now (0..=1): never while disabled, fading out as it gets busy.
    pub(super) fn lit_amount(&self) -> f32 {
        if !self.enabled {
            return 0.0;
        }
        let hover = self.hover_amount.unwrap_or(if self.hovered { 1.0 } else { 0.0 });
        hover * (1.0 - self.busy_now())
    }

    /// Lit enough for its content to take its lit color.
    pub(super) fn lit(&self) -> bool {
        self.lit_amount() >= LIT_AT
    }

    pub(in crate::ds) fn has_icon(&self) -> bool {
        self.icon.is_some() || self.icon_id.is_some() || self.avatar.is_some()
    }
}

/// Draws the button `spec` describes in `rect`.
impl ButtonSpec<'_> {
    /// What it is to a screen reader: a button named by its label (an icon alone: by its
    /// [`Self::name`], else the text on its line, never the icon's own id), greyed out while
    /// it can't be used; one opening a menu says its list is closed.
    pub(super) fn described(&self, rect: Rect) -> ui_kit::access::Described {
        use ui_kit::access::{Described, Role};
        let name = self.label.or(self.name).unwrap_or_default();
        let role = if self.toggle { Role::ToggleButton } else { Role::Button };
        let mut node = Described::new(role, name, rect).disabled(!self.enabled);
        if self.toggle {
            node = node.checked(self.on);
        } else {
            node.state.selected = self.on;
        }
        // The key in its cap is said with it, not read after it as a text.
        if let Some(key) = self.key {
            node = node.shortcut(key);
        }
        if self.menu {
            node.state.expanded = Some(false);
        }
        node
    }
}
