//! A source's connection tested, as a model (the component rule): how the last test went
//! (running, connected with what it found, failed, cancelled).
//!
//! The test is its effect, on the explorer's runtime: the latest one asked wins (one
//! cancelled, or asked again, is left to end on its own and its answer forgotten). One that
//! falls is said as failed.

use kernel::work::Work;
use reactive::{Effects, Model, Tracked, Write};

use crate::sources::Probe;

/// The pool tests run on (the explorer's runtime places it).
const POOL: &str = "db";

/// A test to run: connects, says how it went.
pub type Test = Box<dyn FnOnce() -> Probe + Send>;

/// The model's state.
#[derive(Default)]
pub struct ConnectionTest {
    asked: Option<Test>,
    tests: u64,
    /// How the last test went.
    pub probe: Tracked<Probe>,
}

impl std::fmt::Debug for ConnectionTest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ConnectionTest").field("probe", self.probe.get()).finish_non_exhaustive()
    }
}

/// What changes it.
pub enum TestMessage {
    Start(Test),
    /// The outcome shown now (a snapshot's, a missing driver's); a test running forgotten.
    Set(Probe),
    /// The test running forgotten (its connection ends on its own).
    Cancel,
    /// Test `n`'s outcome.
    Probed(u64, Probe),
}

impl Model for ConnectionTest {
    type Message = TestMessage;
    const NAME: &'static str = "db-connection-test";

    fn apply(&mut self, message: TestMessage, write: &mut Write) {
        match message {
            TestMessage::Start(test) => {
                self.tests += 1;
                self.asked = Some(test);
                self.probe.set(write, Probe::Running);
            }
            TestMessage::Set(probe) => {
                self.tests += 1;
                self.probe.set(write, probe);
            }
            TestMessage::Cancel => {
                if *self.probe.get() == Probe::Running {
                    self.tests += 1;
                    self.probe.set(write, Probe::Cancelled);
                }
            }
            TestMessage::Probed(n, probe) => {
                if n == self.tests {
                    self.probe.set(write, probe);
                }
            }
        }
    }

    fn effects(&mut self, run: &mut Effects<'_, TestMessage>) {
        let Some(test) = self.asked.take() else { return };
        let n = self.tests;
        let gave = TestMessage::Probed(n, Probe::Failed(i18n::t("datasources.test_stopped")));
        run.start_or(Work::on(POOL), ("test", n), (move || TestMessage::Probed(n, test()), gave));
    }
}

#[cfg(test)]
#[path = "../../tests/unit/application/connection_test.rs"]
mod tests;
