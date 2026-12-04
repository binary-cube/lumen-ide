//! A view showing a web page, asleep (plan 101f, shared by every such view: a diagram's page, a
//! page's preview): the page's picture asked for as it falls asleep ([`crate::WebPage::freeze`]),
//! the page let go once the picture's copy of its frame is made, the picture drawn dimmed with
//! the card over it while it sleeps, and, woken, a page made anew with the picture shown until
//! it's drawn. What keeps the view awake, how quiet it is and how its page is made again are
//! the view's own: it tells them ([`SleepPart::set_veto`], [`PageSleep::page_shown`]) and makes
//! its new page when [`PageSleep::wake`] or [`PageSleep::take_orders`] say it's woken.

use std::sync::Arc;

use super::{Quiet, SleepKind, SleepPart, SleepPlace, SleepWhy};
use crate::ds::Ctx;
use crate::{ViewMenuEntry, ViewerPaint};

/// Where its page stands as it sleeps.
#[derive(Debug, Default)]
pub enum Slumber {
    #[default]
    Awake,
    /// Its picture asked for, for this sleep.
    Freezing(SleepWhy),
    /// Asleep, its picture (`None`: none could be taken).
    Asleep { picture: Option<render_api::ImageData> },
    /// Coming back: the picture shown until the new page is drawn.
    Waking(Option<render_api::ImageData>),
}

/// What its orders asked, taken at the view's poll.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Taken {
    /// Nothing.
    Nothing,
    /// Falling asleep: its page asked for its picture.
    Falling,
    /// Woken: the view makes its page anew.
    Woken,
}

/// What "Put to Sleep" / "Wake Up" did.
#[derive(Debug, Clone, PartialEq)]
pub enum SleepCommand {
    /// Woken (the view makes its page anew) or not asleep after all.
    Woke(bool),
    /// Falling asleep (or nothing changed).
    Sleeps(bool),
    /// It can't now: why, to tell.
    Refused(workbench_model::Notification),
}

/// A web page's view's sleeping (see the module's doc).
#[derive(Debug)]
pub struct PageSleep {
    part: SleepPart,
    slumber: Slumber,
}

impl PageSleep {
    /// A view of `kind` known by `key`, opened in `project`, its tab at `place`.
    pub fn new(
        kind: &'static SleepKind,
        (key, project): (String, Option<kernel::ProjectId>),
        place: SleepPlace,
    ) -> Self {
        Self { part: SleepPart::new(kind, (key, project), place), slumber: Slumber::Awake }
    }

    /// Its part of the sleeping (its slot, its veto, its waker, its focus).
    pub fn part(&self) -> &SleepPart {
        &self.part
    }

    /// Where its page stands as it sleeps.
    pub fn slumber(&self) -> &Slumber {
        &self.slumber
    }

    /// Asleep or on its way (no page of its own to show, or the one going).
    pub fn sleeping(&self) -> bool {
        !matches!(self.slumber, Slumber::Awake)
    }

    /// Asleep now (its keys and clicks wake it).
    pub fn asleep(&self) -> bool {
        matches!(self.slumber, Slumber::Asleep { .. })
    }

    /// Its page as the sleeping wants it: asked for its picture while it falls asleep; kept
    /// once asleep until its picture's copy of its frame is made (the renderer's next frame);
    /// then none (`None`).
    pub fn page_wanted(&self) -> Option<bool> {
        match &self.slumber {
            Slumber::Awake | Slumber::Waking(_) => Some(false),
            Slumber::Freezing(_) => Some(true),
            Slumber::Asleep { picture } => {
                picture.as_ref().is_some_and(|p| p.copy_source().is_some()).then_some(false)
            }
        }
    }

    /// Asleep, its picture's copy of its page's frame not made yet (its page kept till then).
    pub fn copy_waits(&self) -> bool {
        matches!(&self.slumber, Slumber::Asleep { picture: Some(p) } if p.copy_source().is_some())
    }

    /// Its page drawn: coming back, it's back; and whenever the sleeping doesn't know yet how
    /// quiet it is (its first page, a page after a sleep), it started, its quiet measured by
    /// `quiet`.
    pub fn page_shown(&mut self, quiet: &Arc<dyn Quiet>) {
        self.page_failed();
        if self.part.slot().lock().quiet.is_none() {
            self.part.started(Some(Arc::clone(quiet)));
        }
    }

    /// Its page couldn't be made: coming back, no longer shown as coming back (else as it
    /// was).
    pub fn page_failed(&mut self) {
        if !matches!(self.slumber, Slumber::Waking(_)) {
            return;
        }
        if let Slumber::Waking(Some(picture)) = std::mem::take(&mut self.slumber) {
            picture.release();
        }
        self.part.waking(false);
    }

    /// Its page made anew by the view (another id) while it was falling asleep (a theme
    /// changed): it stays awake (the picture asked of the old page would never come).
    pub fn page_remade(&mut self) {
        if matches!(self.slumber, Slumber::Freezing(_)) {
            self.slumber = Slumber::Awake;
        }
    }

    /// The orders waiting (a wake, a sleep), taken at the view's poll.
    pub fn take_orders(&mut self) -> Taken {
        if self.part.take_wake() {
            return if self.wake() { Taken::Woken } else { Taken::Nothing };
        }
        let Some(why) = self.part.take_order() else { return Taken::Nothing };
        tracing::debug!(
            by_hand = why == SleepWhy::ByHand,
            "a page falls asleep: its picture asked"
        );
        self.slumber = Slumber::Freezing(why);
        Taken::Falling
    }

    /// Its page's picture come (`None`: none could be taken): asleep from now on.
    pub fn got_picture(&mut self, picture: Option<render_api::ImageData>) {
        let Slumber::Freezing(why) = self.slumber else {
            // Not asked for (or not any more): let go.
            if let Some(picture) = picture {
                picture.release();
            }
            return;
        };
        self.slumber = Slumber::Asleep { picture };
        self.part.fell_asleep(why);
    }

    /// Asleep and acted on by the user (a key, a click, "Wake Up"): coming back, the picture
    /// shown till the new page is drawn. `true` if it was asleep: the view makes its page anew.
    pub fn wake(&mut self) -> bool {
        let Slumber::Asleep { picture } = std::mem::take(&mut self.slumber) else {
            return false;
        };
        self.slumber = Slumber::Waking(picture);
        self.part.waking(true);
        true
    }

    /// Acted on by the user now: it sleeps only once left alone long enough.
    pub fn touch(&self) {
        self.part.touch();
    }

    /// Asleep or coming back: its picture, dimmed, and the card over it, in `ctx.bounds`.
    /// `true` if drawn (nothing else is then).
    pub fn paint(&mut self, ctx: &mut ViewerPaint<'_>) -> bool {
        let (picture, resuming) = match &self.slumber {
            Slumber::Asleep { picture } => (picture.clone(), false),
            Slumber::Waking(picture) => (picture.clone(), true),
            Slumber::Awake | Slumber::Freezing(_) => return false,
        };
        let bounds = ctx.bounds;
        let layer = ctx.scene.push_layer(Some(bounds));
        super::paint_picture(layer, bounds, (picture.as_ref(), ctx.palette.editor_background));
        let over = ctx.scene.push_layer(Some(bounds));
        let ds = Ctx::new(ctx.palette, ctx.scale);
        self.part.paint_card((over, &ds), (ctx.text, ctx.icons), (bounds, resuming));
        true
    }

    /// Its tab's sleeping rows (read from memory).
    pub fn tab_menu(&self) -> Vec<ViewMenuEntry> {
        self.part.tab_menu()
    }

    /// Its tab's icon while asleep (the moon), else `None` (its own).
    pub fn tab_icon(&self) -> Option<&'static str> {
        self.asleep().then_some(super::ASLEEP_ICON)
    }

    /// "Put to Sleep" / "Wake Up" (its tab's menu, the commands): `None` if `id` is neither.
    pub fn command(&mut self, id: &str) -> Option<SleepCommand> {
        let sleeping = SleepPart::action(id)?;
        self.touch();
        if !sleeping {
            return Some(SleepCommand::Woke(self.wake()));
        }
        Some(match self.part.sleep_by_hand() {
            Ok(()) => SleepCommand::Sleeps(self.take_orders() != Taken::Nothing),
            Err(can) => SleepCommand::Refused(self.part.refusal(can)),
        })
    }

    /// Whether it can be put to sleep by hand now (tests).
    pub fn can_sleep(&self) -> super::CanSleep {
        self.part.can_sleep()
    }
}

impl Drop for PageSleep {
    /// Its picture (kept on the GPU till it's let go), let go with it.
    fn drop(&mut self) {
        if let Slumber::Asleep { picture: Some(picture) } | Slumber::Waking(Some(picture)) =
            &self.slumber
        {
            picture.release();
        }
    }
}
