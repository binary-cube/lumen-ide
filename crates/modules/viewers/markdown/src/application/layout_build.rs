//! A preview's layout as a model (the component rule): the caches the layout looks up (here,
//! or away with a build), the text system builds shape with, the build going (what for),
//! what a build that fell was for (not tried again for the same), and the layout built last.
//!
//! A build is its effect, on the module's layout pool: the caches go with it and come back
//! with the layout; one at a time (what changed meanwhile is built next, from the latest
//! text). A purge lets the build on its way go (its answer is old). One that falls leaves
//! the caches anew. A build the view does right away (nothing shown yet, a small text;
//! tests) borrows the caches and gives them back.

use kernel::work::Work;
use reactive::{Effects, Handoff, Model, Tracked, Write};
use ui_components::Palette;

use crate::build::{self, Built, Input, LAYOUT_THREAD, LayoutText, Want};
use crate::layout::{Caches, Layout};

/// The caches lent, with the text system the builds shape with.
pub type Lent = (Caches, Option<LayoutText>);

/// The model's state.
pub struct LayoutBuild {
    caches: Option<Caches>,
    /// What the caches held when they left (the memory shown meanwhile).
    caches_ram: u64,
    text: Option<LayoutText>,
    wake: Option<kernel::Wake>,
    asked: Option<(Want, Input)>,
    /// The build going: what for.
    pub building: Option<Want>,
    /// What a build was for when it fell.
    pub failed: Option<Want>,
    builds: u64,
    /// The layout built last, with the palette it was built with (taken once).
    pub built: Tracked<Option<Handoff<(Layout, Palette)>>>,
    /// The caches lent for a build right here (taken once, given back).
    pub lent: Tracked<Option<Handoff<Lent>>>,
    /// The caches' own work came in (an image's size, a diagram): the layout is built again.
    pub news: Tracked<u64>,
    asks: Tracked<u64>,
}

impl Default for LayoutBuild {
    fn default() -> Self {
        Self::with(Caches::default())
    }
}

impl std::fmt::Debug for LayoutBuild {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LayoutBuild")
            .field("building", &self.building.is_some())
            .finish_non_exhaustive()
    }
}

/// What changes it.
pub enum LayoutMessage {
    /// The caches' work taken in (each paint), `wake` woken for theirs.
    Poll(Option<kernel::Wake>),
    /// A layout built for `want` on the pool.
    Build(Box<(Want, Input)>),
    /// Build `n`'s answer (`None`: it fell).
    Built(u64, Option<Box<Built>>),
    /// The caches lent (for a build right here).
    Lend,
    /// The caches given (back, or anew: a test's).
    Give(Box<Lent>),
    /// The caches emptied, a build on its way let go.
    Purge,
}

impl LayoutBuild {
    /// A model with these caches.
    pub fn with(caches: Caches) -> Self {
        Self {
            caches: Some(caches),
            caches_ram: 0,
            text: None,
            wake: None,
            asked: None,
            building: None,
            failed: None,
            builds: 0,
            built: Tracked::default(),
            lent: Tracked::default(),
            news: Tracked::default(),
            asks: Tracked::default(),
        }
    }

    /// The caches are here (not away with a build, not lent).
    pub fn home(&self) -> bool {
        self.caches.is_some()
    }

    /// Everything is worked out right away, the layout too (tests).
    pub fn inline(&self) -> bool {
        self.caches.as_ref().is_some_and(Caches::is_inline)
    }

    /// What the caches hold (or held when they left).
    pub fn memory(&self) -> u64 {
        self.caches.as_ref().map_or(self.caches_ram, Caches::memory)
    }

    /// The caches' own work is still coming.
    pub fn loading(&self) -> bool {
        self.building.is_some() || self.caches.as_ref().is_some_and(Caches::loading)
    }

    fn fresh_caches(&self) -> Caches {
        let mut caches = Caches::default();
        caches.set_waker(self.wake.clone());
        caches
    }
}

impl Model for LayoutBuild {
    type Message = LayoutMessage;
    const NAME: &'static str = "markdown-layout";

    fn apply(&mut self, message: LayoutMessage, write: &mut Write) {
        match message {
            LayoutMessage::Poll(wake) => {
                self.wake = wake;
                if let Some(caches) = &mut self.caches {
                    caches.set_waker(self.wake.clone());
                    if caches.poll() {
                        self.news.update(write, |n| *n += 1);
                    }
                }
            }
            LayoutMessage::Build(asked) => {
                let (want, input) = *asked;
                let Some(caches) = &self.caches else { return };
                self.caches_ram = caches.memory();
                self.building = Some(want.clone());
                self.asked = Some((want, input));
                self.builds += 1;
                self.asks.update(write, |n| *n += 1);
            }
            LayoutMessage::Built(n, built) => {
                if n != self.builds {
                    return;
                }
                let Some(want) = self.building.take() else { return };
                match built {
                    Some(built) => {
                        let Built { layout, caches, text } = *built;
                        self.caches = Some(caches);
                        self.text = text;
                        self.failed = None;
                        self.built.set(write, Some(Handoff::new((layout, want.palette))));
                    }
                    None => {
                        tracing::warn!("a markdown layout could not be built");
                        self.caches = Some(self.fresh_caches());
                        self.failed = Some(want);
                        self.asks.update(write, |n| *n += 1);
                    }
                }
            }
            LayoutMessage::Lend => {
                if let Some(caches) = self.caches.take() {
                    let lent = (caches, self.text.take());
                    self.lent.set(write, Some(Handoff::new(lent)));
                }
            }
            LayoutMessage::Give(given) => {
                let (caches, text) = *given;
                self.caches = Some(caches);
                if text.is_some() {
                    self.text = text;
                }
                self.failed = None;
            }
            LayoutMessage::Purge => {
                // A build on its way took the caches: they're made anew; its answer is old.
                match &mut self.caches {
                    Some(caches) => caches.clear(),
                    None => self.caches = Some(self.fresh_caches()),
                }
                self.builds += 1;
                self.building = None;
                self.asked = None;
                self.text = None;
                self.asks.update(write, |n| *n += 1);
            }
        }
    }

    fn effects(&mut self, run: &mut Effects<'_, LayoutMessage>) {
        let Some((want, input)) = self.asked.take() else { return };
        let Some(caches) = self.caches.take() else { return };
        let (text, n) = (self.text.clone(), self.builds);
        let job = move || {
            LayoutMessage::Built(n, Some(Box::new(build::run((&want, &input), caches, text))))
        };
        run.start_or(Work::on(LAYOUT_THREAD), ("build", n), (job, LayoutMessage::Built(n, None)));
    }
}

#[cfg(test)]
#[path = "../../tests/unit/application/layout_build.rs"]
mod tests;
