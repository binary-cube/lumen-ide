//! The open projects' list (a modal of the module's): a field filtering them by name, path
//! or number, and their cards in a grid — each a picture of its window (taken by the app,
//! [`workbench_model::pictures`]; until there's one, its color and initials), its name,
//! where it is, its shortcut; this window's marked. The
//! arrows or the mouse choose, ↵ or a click brings its window to the front (and closes the
//! list), Esc closes it.

use std::path::Path;
use ui_components::ds::Pen;
use ui_components::ds::space;
use ui_components::ds::type_scale;

use kernel::{Point, Rect};
use render_api::{ImageData, Quad};
use text_layout::Font;

use ui_components::control::{Control, Controls, Press};
use ui_components::ds::{self, Ctx, radius};
use ui_components::search_field::SearchField;
use ui_components::{
    AppRequest, KeyReach, Viewer, ViewerAction, ViewerCursor, ViewerKey, ViewerKind, ViewerPaint,
    ViewerProvider,
};
use ui_kit::draw_text;
use workbench_model::ProjectWindow;

/// The extension its view is opened by.
pub const EXTENSION: &str = "view-open-projects";

/// What the list is opened with: the windows' projects (this one's marked).
#[derive(Debug, Clone)]
pub struct SwitcherData {
    pub projects: Vec<ProjectWindow>,
}

#[derive(Debug)]
pub(crate) struct Provider;

impl ViewerProvider for Provider {
    fn id(&self) -> &'static str {
        "open-projects"
    }

    fn kind(&self, path: &Path) -> Option<ViewerKind> {
        path.extension().is_some_and(|e| e == EXTENSION).then_some(ViewerKind::Replace)
    }

    fn open(&self, _path: &Path) -> std::io::Result<Box<dyn Viewer>> {
        Ok(Box::new(SwitcherView::default()))
    }
}

/// Sizes, logical pixels.
const WIDTH: f32 = 820.0;
const PAD: f32 = 24.0;
const FIELD_H: f32 = 40.0;
const GAP: f32 = 16.0;
const COLUMNS: usize = 3;
/// A card's picture's height to its width, and the text under it.
const PICTURE: f32 = 0.56;
const CAPTION_H: f32 = 58.0;
/// The rows shown at once (more scroll).
const ROWS: usize = 2;
/// The "this window" badge's fill: its alpha of the accent.
const CURRENT_FILL: f32 = 0.18;

/// A card's fill (of the text's color), at rest and hovered.
const CARD_FILL: f32 = 0.03;
const CARD_HOVER_FILL: f32 = 0.06;
/// The chosen card's border (logical pixels).
const CHOSEN_EDGE: f32 = 2.0;
/// The picture's ground (of the project's color), under a picture or its initials.
const PICTURE_FILL: f32 = 0.16;
/// The initials' size when there's no picture yet (logical pixels).
const INITIALS_SIZE: f32 = 28.0;
/// The shortcut's and the "this window" badge's middle, below the picture's top (logical
/// pixels).
const CORNER_MID: f32 = 18.0;
/// The name's line and the path's under it (logical pixels).
const NAME_H: f32 = 22.0;
const PATH_H: f32 = 20.0;

#[derive(Debug, Default)]
pub struct SwitcherView {
    projects: Vec<ProjectWindow>,
    /// The filter: the app's search field, with the keys from the start.
    filter: SearchField,
    /// Its controls' state of use (see [`SwitcherView::with_controls`]): sticky, so a press
    /// on a card leaves the keys in the filter.
    controls: Controls,
    /// The projects the filter keeps (their places), and the one chosen among them.
    shown: Vec<usize>,
    selected: usize,
    /// The first row in view.
    first_row: usize,
    cards: Vec<(Rect, usize)>,
    hover: Option<usize>,
    action: Option<ViewerAction>,
    /// The windows' pictures as images (each window's, and when it was taken): made once
    /// per picture, their textures given back when replaced or when the list closes.
    pictures: Vec<(u64, u64, ImageData)>,
}

impl Drop for SwitcherView {
    fn drop(&mut self) {
        for (_, _, image) in &self.pictures {
            image.release();
        }
    }
}

/// The filter as the list's control: the app's search field (a press puts the caret, a
/// drag selects, × empties it; what's typed, ⌘A / ⌘X / ⌘Z), of whose keys it keeps only the
/// erasing ones (⌫, Delete): the others (the arrows, Tab among them) choose the cards, so it
/// keeps Tab and leaves them. `edited`: its text changed (the list is filtered again).
struct FilterPart<'a> {
    filter: &'a mut SearchField,
    edited: &'a mut bool,
}

impl FilterPart<'_> {
    /// `edit` done, `edited` told when it changed the text.
    fn editing(&mut self, edit: impl FnOnce(&mut SearchField) -> bool) -> bool {
        let done = edit(self.filter);
        *self.edited |= self.filter.take_edited();
        done
    }
}

impl Control for FilterPart<'_> {
    fn area(&self) -> Option<Rect> {
        Control::area(self.filter)
    }

    fn press(&mut self, p: Point, clicks: u32) -> Press {
        let pressed = Control::press(self.filter, p, clicks);
        *self.edited |= self.filter.take_cleared() | self.filter.take_edited();
        pressed
    }

    fn drag(&mut self, p: Point) -> bool {
        Control::drag(self.filter, p)
    }

    fn hover(&mut self, p: Option<Point>) -> bool {
        Control::hover(self.filter, p)
    }

    fn cursor(&self, p: Point) -> Option<ViewerCursor> {
        Control::cursor(self.filter, p)
    }

    fn focusable(&self) -> bool {
        true
    }

    fn keeps_tab(&self) -> bool {
        true
    }

    fn key(&mut self, key: ViewerKey, reach: KeyReach) -> bool {
        if !matches!(key, ViewerKey::Backspace | ViewerKey::Delete) {
            return false;
        }
        self.editing(|filter| Control::key(filter, key, reach))
    }

    fn text(&mut self, typed: &str) -> bool {
        if !typed.chars().any(|c| !c.is_control()) {
            return false;
        }
        self.editing(|filter| Control::text(filter, typed))
    }

    fn selected_text(&self) -> Option<String> {
        Control::selected_text(self.filter)
    }

    fn command(&mut self, id: &str) -> bool {
        self.editing(|filter| Control::command(filter, id))
    }
}

/// The filter's place among the list's controls.
const FILTER: usize = 0;

impl SwitcherView {
    /// Its controls (the filter), with their state of use; the list is filtered again when
    /// the filter's text changed.
    fn with_controls<R>(
        &mut self,
        f: impl FnOnce(&mut Controls, &mut [&mut dyn Control]) -> R,
    ) -> R {
        let mut edited = false;
        let mut filter = FilterPart { filter: &mut self.filter, edited: &mut edited };
        let mut parts: [&mut dyn Control; 1] = [&mut filter];
        let answer = f(&mut self.controls, &mut parts);
        if edited {
            self.refilter();
        }
        answer
    }

    /// The projects the filter keeps: by name, path or number; when nothing's typed, this
    /// window's chosen (the frame where you are; the arrows go to the others).
    fn refilter(&mut self) {
        let typed = self.filter.text().trim().to_lowercase();
        self.shown = (0..self.projects.len())
            .filter(|&i| {
                let p = &self.projects[i];
                typed.is_empty()
                    || p.name.to_lowercase().contains(&typed)
                    || p.path.to_string_lossy().to_lowercase().contains(&typed)
                    || p.number.is_some_and(|n| n.to_string() == typed)
            })
            .collect();
        let current = self.shown.iter().position(|&i| self.projects[i].current);
        self.selected = match current {
            Some(at) if typed.is_empty() => at,
            _ => 0,
        };
        self.first_row = 0;
    }

    /// Each project's picture as the app keeps it, the images made for new ones; `true`:
    /// one changed (drawn again).
    fn sync_pictures(&mut self) -> bool {
        let mut changed = false;
        for project in &self.projects {
            let Some(picture) = workbench_model::pictures::of(project.window) else { continue };
            let made = self.pictures.iter().position(|(w, ..)| *w == project.window);
            if made.is_some_and(|at| self.pictures[at].1 == picture.taken) {
                continue;
            }
            let image = ImageData::gpu_only(picture.width, picture.height, picture.rgba.to_vec());
            match made {
                Some(at) => {
                    self.pictures[at].2.release();
                    self.pictures[at] = (project.window, picture.taken, image);
                }
                None => self.pictures.push((project.window, picture.taken, image)),
            }
            changed = true;
        }
        changed
    }

    /// The image of window `window`'s picture, once there is one.
    fn picture(&self, window: u64) -> Option<&ImageData> {
        self.pictures.iter().find(|(w, ..)| *w == window).map(|(.., image)| image)
    }

    /// The chosen card's project.
    pub fn chosen(&self) -> Option<&ProjectWindow> {
        self.shown.get(self.selected).map(|&i| &self.projects[i])
    }

    /// The projects shown, in order.
    pub fn shown(&self) -> Vec<&ProjectWindow> {
        self.shown.iter().map(|&i| &self.projects[i]).collect()
    }

    /// The chosen one's window to the front (this window's: the list just closes).
    fn take_chosen(&mut self) {
        self.action = Some(match self.chosen() {
            Some(p) if !p.current => ViewerAction::Request(AppRequest::FocusProject(p.window)),
            _ => ViewerAction::Close,
        });
    }

    /// The choice moved by `delta` cards (wrapping), its row brought into view.
    fn step(&mut self, delta: isize) {
        let len = self.shown.len();
        if len == 0 {
            return;
        }
        self.selected = ui_kit::step_index(self.selected, delta, len);
        let row = self.selected / COLUMNS;
        if row < self.first_row {
            self.first_row = row;
        } else if row >= self.first_row + ROWS {
            self.first_row = row + 1 - ROWS;
        }
    }

    /// The rows the cards take.
    fn rows(&self) -> usize {
        self.shown.len().div_ceil(COLUMNS).clamp(1, ROWS)
    }

    /// A card's height for a width of `card_w`.
    fn card_height(card_w: f32) -> f32 {
        (card_w * PICTURE).round() + CAPTION_H
    }

    fn paint_card(
        &self,
        pen: &mut Pen<'_, '_>,
        r: Rect,
        (project, lit): (&ProjectWindow, (bool, bool)),
    ) {
        let ds = pen.ds;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let (selected, hovered) = lit;
        let fill =
            if hovered { p.text.with_alpha(CARD_HOVER_FILL) } else { p.text.with_alpha(CARD_FILL) };
        let (border, width) =
            if selected { (p.accent, px(CHOSEN_EDGE)) } else { (p.card_border, ds.line()) };
        pen.layer.quad(Quad::filled(r, fill).rounded(px(radius::LG)).bordered(width, border));
        // Its picture: its window's, whole, on its color; none yet: its initials.
        let inset = px(space::SM);
        let picture_h = ((r.size.width) * PICTURE).round() - inset;
        let pic = Rect::new(
            (r.min_x() + inset, r.min_y() + inset),
            (r.size.width - 2.0 * inset, picture_h),
        );
        let color = ui_components::tag_colors::project(&project.name);
        pen.layer.quad(Quad::filled(pic, color.with_alpha(PICTURE_FILL)).rounded(px(radius::MD)));
        if let Some(image) = self.picture(project.window) {
            pen.layer.image(image, fitted(pic, image.width, image.height));
        } else {
            let big = Font::new(p.ui_font.clone(), px(INITIALS_SIZE)).with_weight(Font::SEMIBOLD);
            let initials = pen.text.shape_line(&ds::initials(&project.name), &big);
            let base = ds::optical_baseline(pic.min_y(), pic.size.height, &big);
            draw_text(
                pen.layer,
                (
                    &initials,
                    ((pic.min_x() + (pic.size.width - initials.width) / 2.0).round(), base),
                    color,
                ),
            );
        }
        // Its shortcut, in the picture's corner; this window's said.
        let right = pic.max_x() - px(space::SM);
        let mid = pic.min_y() + px(CORNER_MID);
        if let Some(keys) = project.number.and_then(crate::shortcut_of) {
            ds::keycap(pen, (&keys, false), (right, mid));
        }
        if project.current {
            let label = i18n::t("projects.this_window");
            ds::Badge::new(&label).color(p.accent).fill_alpha(CURRENT_FILL).paint(
                pen,
                pic.min_x() + px(space::SM),
                mid,
            );
        }
        // Its name and where it is.
        let room = r.size.width - 2.0 * px(space::MD);
        let x = r.min_x() + px(space::MD);
        let name_font = ds.ui_font(type_scale::BODY).with_weight(Font::SEMIBOLD);
        let name = ds::ellipsize_file(pen.text, (&project.name, &name_font), room);
        let shaped = pen.text.shape_line(&name, &name_font);
        let top = pic.max_y() + px(space::SM);
        draw_text(
            pen.layer,
            (&shaped, (x, ds::optical_baseline(top, px(NAME_H), &name_font)), p.text),
        );
        let small = ds.ui_font(type_scale::SECONDARY);
        let path = home_relative(&project.path);
        let path = ds::ellipsize_path(pen.text, (&path, &small), room);
        let shaped = pen.text.shape_line(&path, &small);
        draw_text(
            pen.layer,
            (
                &shaped,
                (x, ds::optical_baseline(top + px(NAME_H), px(PATH_H), &small)),
                p.text_muted,
            ),
        );
    }
}

/// A picture of `width` × `height` pixels made as large as fits in `area`, centered (the
/// whole window seen), on whole pixels.
fn fitted(area: Rect, width: u32, height: u32) -> Rect {
    let (w, h) = (width.max(1) as f32, height.max(1) as f32);
    let scale = (area.size.width / w).min(area.size.height / h);
    let (fit_w, fit_h) = ((w * scale).round(), (h * scale).round());
    Rect::new(
        (
            (area.min_x() + (area.size.width - fit_w) / 2.0).round(),
            (area.min_y() + (area.size.height - fit_h) / 2.0).round(),
        ),
        (fit_w, fit_h),
    )
}

/// `path` with the home folder as `~`.
fn home_relative(path: &Path) -> String {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"));
    match home.and_then(|h| path.strip_prefix(h).ok().map(Path::to_path_buf)) {
        Some(rest) => format!("~/{}", rest.to_string_lossy()),
        None => path.to_string_lossy().into_owned(),
    }
}

impl Viewer for SwitcherView {
    fn text_editing(&self) -> Option<&dyn ui_components::TextEditing> {
        Some(self)
    }

    fn text_editing_mut(&mut self) -> Option<&mut dyn ui_components::TextEditing> {
        Some(self)
    }

    fn modal(&self) -> Option<&dyn ui_components::ModalView> {
        Some(self)
    }

    fn set_data(&mut self, data: &dyn std::any::Any) {
        if let Some(data) = data.downcast_ref::<SwitcherData>() {
            self.projects = data.projects.clone();
            self.refilter();
            self.sync_pictures();
            // The keyboard in the filter from the start, kept there by a press on a card.
            self.controls = Controls::sticky();
            self.with_controls(|c, parts| c.focus(parts, Some(FILTER)));
        }
    }

    fn paint(&mut self, ctx: ViewerPaint<'_>) {
        self.paint_view(ctx);
    }

    fn command(&mut self, id: &str) -> bool {
        self.with_controls(|c, parts| c.command(parts, id)).is_some()
    }

    fn click(&mut self, p: Point) -> Option<ViewerAction> {
        self.press(p, 1)
    }

    /// The filter first (its caret, its ×), then a card.
    fn press(&mut self, p: Point, clicks: u32) -> Option<ViewerAction> {
        if self.with_controls(|c, parts| c.press(parts, p, clicks)).is_some() {
            return None;
        }
        let (_, at) = *self.cards.iter().find(|(r, _)| r.contains(p))?;
        self.selected = at;
        self.take_chosen();
        self.action.take()
    }

    fn drag(&mut self, p: Point) -> bool {
        self.with_controls(|c, parts| c.drag(parts, p)).is_some_and(|(_, moved)| moved)
    }

    fn release(&mut self) -> bool {
        self.with_controls(|c, parts| c.release(parts)).is_some_and(|(_, changed)| changed)
    }

    fn hover(&mut self, p: Point) -> bool {
        let field = self.with_controls(|c, parts| c.hover(parts, Some(p)));
        let hover = self.cards.iter().find(|(r, _)| r.contains(p)).map(|(_, at)| *at);
        let changed = field || hover != self.hover;
        self.hover = hover;
        changed
    }

    fn scroll(&mut self, _dx: f32, dy: f32) -> bool {
        let rows = self.shown.len().div_ceil(COLUMNS);
        let before = self.first_row;
        if dy > 0.0 && self.first_row + ROWS < rows {
            self.first_row += 1;
        } else if dy < 0.0 && self.first_row > 0 {
            self.first_row -= 1;
        }
        self.first_row != before
    }

    fn poll(&mut self) -> bool {
        // A picture taken since (this window's, asked for as the list opened).
        self.sync_pictures()
    }

    fn take_action(&mut self) -> Option<ViewerAction> {
        self.action.take()
    }

    fn modal_mut(&mut self) -> Option<&mut dyn ui_components::ModalView> {
        Some(self)
    }

    fn selecting(&self) -> Option<&dyn ui_components::Selecting> {
        Some(self)
    }

    fn selecting_mut(&mut self) -> Option<&mut dyn ui_components::Selecting> {
        Some(self)
    }

    fn pointing(&self) -> Option<&dyn ui_components::Pointing> {
        Some(self)
    }

    fn pointing_mut(&mut self) -> Option<&mut dyn ui_components::Pointing> {
        Some(self)
    }
}

mod capabilities;
mod paint;
#[cfg(test)]
#[path = "../../tests/unit/views/view.rs"]
mod tests;
