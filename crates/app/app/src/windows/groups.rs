//! The system windows and the projects sitting in each: one alone (as a window opens), or
//! several sharing it, one on screen at a time. Only who sits where: what each project's
//! app does as it comes and goes is [`super::switching`]'s.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use platform_api::{Modifiers, PlatformEvent, Window, WindowId};

use super::seat::{Common, SeatWindow};

/// What the system last said of a window: told to the project shown next.
#[derive(Debug, Clone, Copy, Default)]
pub struct Heard {
    pub cursor: Option<kernel::Point>,
    pub modifiers: Modifiers,
    pub unfocused: bool,
    pub occluded: bool,
}

/// A window closing with its projects: those done, kept (their tabs closed) until all are.
#[derive(Debug, Default)]
pub struct ClosingGroup {
    pub done: Vec<WindowId>,
    /// The one closing now (its questions may be on screen).
    pub asked: Option<WindowId>,
}

/// A system window and its projects' seats, in order (never empty).
#[derive(Debug)]
pub struct Group {
    pub window: Arc<dyn Window>,
    seats: Vec<Arc<SeatWindow>>,
    shown: WindowId,
    pub heard: Heard,
    /// The wakes meant for every window, as last handed to its seats.
    everyone: u64,
    pub closing: Option<ClosingGroup>,
}

impl Group {
    pub fn seats(&self) -> impl Iterator<Item = WindowId> + '_ {
        self.seats.iter().map(|s| s.id())
    }

    pub fn len(&self) -> usize {
        self.seats.len()
    }

    /// The seat on screen.
    pub fn shown(&self) -> WindowId {
        self.shown
    }

    /// The seat that comes on screen when `id` leaves: the one after it, else before it.
    pub fn neighbour(&self, id: WindowId) -> Option<WindowId> {
        let at = self.seats.iter().position(|s| s.id() == id)?;
        let next = self.seats.get(at + 1).or_else(|| self.seats.get(at.checked_sub(1)?))?;
        Some(next.id())
    }

    /// What `event` says of the window, kept for the project shown next.
    fn hear(&mut self, event: &PlatformEvent) {
        match event {
            PlatformEvent::CursorMoved(p) => self.heard.cursor = Some(*p),
            PlatformEvent::CursorLeft => self.heard.cursor = None,
            PlatformEvent::ModifiersChanged(m) => self.heard.modifiers = *m,
            PlatformEvent::Focused(on) => self.heard.unfocused = !on,
            PlatformEvent::Occluded(on) => self.heard.occluded = *on,
            _ => {}
        }
    }

    /// The seats a wake of the window is for: each whose work woke it; all, when the wake
    /// was for every window, or the window's own (a system page's: nobody marked).
    fn woken(&mut self, everyone: u64) -> Vec<WindowId> {
        let all = std::mem::replace(&mut self.everyone, everyone) != everyone;
        let woken: Vec<WindowId> =
            self.seats.iter().filter(|s| s.take_woken()).map(|s| s.id()).collect();
        if all || woken.is_empty() { self.seats().collect() } else { woken }
    }
}

/// Every system window of the app.
#[derive(Debug, Default)]
pub struct Groups {
    list: Vec<Group>,
    /// The seats made so far: the next one's identity.
    made: u64,
    pub common: Common,
}

/// A seat out of its group, and its system window if that's left empty.
type Taken = (Arc<SeatWindow>, Option<Arc<dyn Window>>);

impl Groups {
    /// A seat in `window`, off screen, in no group yet.
    #[expect(clippy::arc_with_non_send_sync, reason = "the UI thread's, as every `dyn Window`")]
    fn seat(&mut self, window: &Arc<dyn Window>) -> Arc<SeatWindow> {
        self.made += 1;
        Arc::new(SeatWindow::new(WindowId(self.made), Arc::clone(window), self.common.clone()))
    }

    /// A new system window: a group of one seat, on screen.
    pub fn open(&mut self, window: Arc<dyn Window>) -> Arc<SeatWindow> {
        let seat = self.seat(&window);
        self.open_with(window, Arc::clone(&seat));
        seat
    }

    /// A new system window with `seat` (in no group), on screen.
    fn open_with(&mut self, window: Arc<dyn Window>, seat: Arc<SeatWindow>) {
        seat.set_shown(true);
        self.list.push(Group {
            window,
            shown: seat.id(),
            seats: vec![seat],
            heard: Heard::default(),
            everyone: self.common.everyone.load(Ordering::Acquire),
            closing: None,
        });
    }

    /// A seat added at the end of the group `beside` sits in, off screen.
    pub fn add(&mut self, beside: WindowId) -> Option<Arc<SeatWindow>> {
        let window = Arc::clone(&self.of(beside)?.window);
        let seat = self.seat(&window);
        self.of_mut(beside)?.seats.push(Arc::clone(&seat));
        Some(seat)
    }

    pub fn iter(&self) -> impl Iterator<Item = &Group> {
        self.list.iter()
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }

    /// The group seat `id` sits in.
    pub fn of(&self, id: WindowId) -> Option<&Group> {
        self.list.iter().find(|g| g.seats().any(|s| s == id))
    }

    pub fn of_mut(&mut self, id: WindowId) -> Option<&mut Group> {
        self.list.iter_mut().find(|g| g.seats().any(|s| s == id))
    }

    /// The group of the system window `window`.
    pub fn at(&self, window: WindowId) -> Option<&Group> {
        self.list.iter().find(|g| g.window.id() == window)
    }

    pub fn at_mut(&mut self, window: WindowId) -> Option<&mut Group> {
        self.list.iter_mut().find(|g| g.window.id() == window)
    }

    /// Whether seat `id` is on screen (one in no group is: nothing covers it).
    pub fn is_shown(&self, id: WindowId) -> bool {
        self.of(id).is_none_or(|g| g.shown == id)
    }

    /// The seats `event`, come to the system window `window`, is for: the one on screen; a
    /// change of the system's look, all; a wake, those it's meant for.
    pub fn route(&mut self, window: WindowId, event: &PlatformEvent) -> Vec<WindowId> {
        let everyone = self.common.everyone.load(Ordering::Acquire);
        let Some(group) = self.at_mut(window) else { return Vec::new() };
        group.hear(event);
        match event {
            PlatformEvent::Wake => group.woken(everyone),
            PlatformEvent::SystemAppearanceChanged(_) => group.seats().collect(),
            _ => vec![group.shown],
        }
    }

    /// Seat `id` on screen instead of the one there.
    pub fn show(&mut self, id: WindowId) {
        let Some(group) = self.of_mut(id) else { return };
        for seat in &group.seats {
            if seat.id() != id {
                seat.set_shown(false);
            }
        }
        group.shown = id;
        if let Some(seat) = group.seats.iter().find(|s| s.id() == id) {
            seat.set_shown(true);
        }
    }

    /// Seat `id` taken out of its group (another put on screen before): the system window
    /// left empty by it, if it is.
    pub fn remove(&mut self, id: WindowId) -> Option<Arc<dyn Window>> {
        self.take(id)?.1
    }

    fn take(&mut self, id: WindowId) -> Option<Taken> {
        let g = self.list.iter().position(|g| g.seats().any(|s| s == id))?;
        let group = &mut self.list[g];
        let at = group.seats.iter().position(|s| s.id() == id)?;
        let neighbour = group.neighbour(id);
        let seat = group.seats.remove(at);
        seat.set_shown(false);
        match neighbour {
            Some(next) if group.shown == id => {
                self.show(next);
                Some((seat, None))
            }
            Some(_) => Some((seat, None)),
            None => Some((seat, Some(self.list.remove(g).window))),
        }
    }

    /// Seat `id` moved, off screen, to the end of the group `beside` sits in: the system
    /// window left empty by it, if it is. Nothing when they share one already.
    pub fn host(&mut self, id: WindowId, beside: WindowId) -> Option<Arc<dyn Window>> {
        let target = self.of(beside)?.window.id();
        if self.of(id).is_none_or(|g| g.window.id() == target) {
            return None;
        }
        let (seat, emptied) = self.take(id)?;
        let group = self.at_mut(target)?;
        seat.move_to(Arc::clone(&group.window));
        group.seats.push(seat);
        emptied
    }

    /// Seat `id` moved to the system window `window`, just opened, alone and on screen: the
    /// one left empty by it, if it is.
    pub fn detach(&mut self, id: WindowId, window: Arc<dyn Window>) -> Option<Arc<dyn Window>> {
        let (seat, emptied) = self.take(id)?;
        seat.move_to(Arc::clone(&window));
        self.open_with(window, seat);
        emptied
    }

    /// Seat `id` put at `place` in its group (past the end: last).
    pub fn place(&mut self, id: WindowId, place: usize) {
        let Some(group) = self.of_mut(id) else { return };
        let Some(at) = group.seats.iter().position(|s| s.id() == id) else { return };
        let seat = group.seats.remove(at);
        group.seats.insert(place.min(group.seats.len()), seat);
    }
}

#[cfg(test)]
#[path = "../../tests/unit/windows/groups.rs"]
mod tests;
