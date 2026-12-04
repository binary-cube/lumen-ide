use super::*;
use crate::{Derived, Seen, Tracked};
use std::sync::atomic::AtomicUsize;
use std::time::{Duration, Instant};

/// A counter: messages add to it; past a mark, an effect asks for a reset.
#[derive(Default)]
struct Counter {
    total: Tracked<u64>,
    resets: u32,
    /// An effect that sends every time (to show it never holds the poll).
    restless: bool,
    effects_ran: u32,
}

enum Add {
    By(u64),
    Reset,
    Same,
}

impl Model for Counter {
    type Message = Add;
    const NAME: &'static str = "test-counter";

    fn apply(&mut self, message: Add, write: &mut Write) {
        match message {
            Add::By(n) => self.total.update(write, |t| *t += n),
            Add::Reset => {
                self.total.set(write, 0);
                self.resets += 1;
            }
            Add::Same => self.total.set_if_changed(write, *self.total.get()),
        }
    }

    fn effects(&mut self, run: &mut Effects<'_, Add>) {
        self.effects_ran += 1;
        if self.restless {
            run.send(Add::By(1));
        } else if *self.total.get() >= 10 {
            run.send(Add::Reset);
        }
    }
}

/// Every message that came since the last drain is one batch: one generation.
#[test]
fn a_batch_is_one_generation() {
    let mut store = Store::new(Counter::default());
    let inbox = store.inbox();
    store.send(Add::By(1));
    assert!(inbox.send(Add::By(2)) && inbox.send(Add::By(3)));
    let drained = store.drain();
    assert!(drained.changed && !drained.left);
    assert_eq!((*store.model().total.get(), store.generation().get()), (6, 1));
    assert_eq!(store.model().effects_ran, 1, "the effects once, after the batch");
}

/// A batch that writes nothing moves no generation and runs no effects.
#[test]
fn a_batch_that_writes_nothing_moves_nothing() {
    let mut store = Store::new(Counter::default());
    store.send(Add::Same);
    assert_eq!(store.drain(), Drained::default());
    assert_eq!((store.generation(), store.model().effects_ran), (Generation::ZERO, 0));
}

/// What effects send is applied after the batch (another generation), never during it.
#[test]
fn effects_run_after_the_batch() {
    let mut store = Store::new(Counter::default());
    store.send(Add::By(12));
    assert!(store.drain().changed);
    let model = store.model();
    assert_eq!((*model.total.get(), model.resets), (0, 1), "reset by the effect");
    assert_eq!(store.generation().get(), 2, "the batch, then the effect's own");
}

/// An effect that always sends stops after EFFECT_PASSES; the rest waits for the next poll.
#[test]
fn an_effect_that_always_writes_doesn_t_hold_the_poll() {
    let mut store = Store::new(Counter { restless: true, ..Counter::default() });
    store.send(Add::By(1));
    let drained = store.drain();
    assert!(drained.changed && drained.left);
    assert_eq!(*store.model().total.get(), 1 + EFFECT_PASSES as u64);
    assert!(store.drain().left, "the rest at the next poll, capped again");
}

/// A sender is told once the store is gone; the window woken once per batch.
#[test]
fn the_window_is_woken_once_a_batch_and_senders_learn_the_store_is_gone() {
    let woken = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&woken);
    let wake: Wake = Arc::new(move || {
        counted.fetch_add(1, Ordering::SeqCst);
    });
    let mut store = Store::new(Counter::default());
    store.set_waker(&Some(wake));
    let inbox = store.inbox();
    for _ in 0..5 {
        inbox.send(Add::By(1));
    }
    assert_eq!(woken.load(Ordering::SeqCst), 1, "once for the batch");
    store.drain();
    inbox.send(Add::By(1));
    assert_eq!(woken.load(Ordering::SeqCst), 2, "once more for the next");
    drop(store);
    assert!(!inbox.send(Add::By(1)), "the store is gone");
}

/// A view's look: one comparison tells whether what it reads changed.
#[test]
fn a_view_compares_one_stamp() {
    let mut store = Store::new(Counter::default());
    let mut seen = Seen::new();
    assert!(seen.changed(store.model().total.stamp()));
    store.send(Add::By(1));
    store.drain();
    assert!(seen.changed(store.model().total.stamp()));
    assert!(!seen.changed(store.model().total.stamp()));
}

// The short path's costs (plan 104, 3.1): measured, written in the commit.

/// Allocations counted on the measuring thread only.
mod counting {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cell::Cell;

    thread_local! {
        static ALLOCATIONS: Cell<u64> = const { Cell::new(0) };
    }

    pub struct Counting;

    // SAFETY: every call goes to the system's allocator unchanged; only a count is kept.
    #[allow(unsafe_code)]
    unsafe impl GlobalAlloc for Counting {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            let _ = ALLOCATIONS.try_with(|a| a.set(a.get() + 1));
            // SAFETY: the caller's layout, as given.
            unsafe { System.alloc(layout) }
        }

        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            // SAFETY: a pointer this allocator gave, with its layout.
            unsafe { System.dealloc(ptr, layout) }
        }
    }

    /// Allocations made on this thread so far.
    pub fn made() -> u64 {
        ALLOCATIONS.with(Cell::get)
    }
}

#[global_allocator]
static COUNTING: counting::Counting = counting::Counting;

/// The short path allocates nothing: a write, a view's comparison, a drain with nothing new,
/// a derived value unchanged.
#[test]
fn the_short_path_allocates_nothing() {
    let mut store = Store::new(Counter::default());
    let mut write = Write::new(Generation::ZERO.next());
    let mut value = Tracked::new(0u64);
    let mut seen = Seen::new();
    let mut derived: Derived<Generation, u64> = Derived::default();
    let _ = derived.get(value.stamp(), || 1);
    let before = counting::made();
    for n in 0..1000 {
        value.set(&mut write, n);
        let _ = seen.changed(value.stamp());
        let _ = store.drain();
        let _ = derived.get(Generation::ZERO, || 2);
    }
    assert_eq!(counting::made() - before, 0);
}

/// Nanoseconds per operation on the short path (release: the targets of plan 104, 3.1).
#[test]
#[ignore = "a measurement"]
#[allow(clippy::disallowed_methods)] // The measurement reads the clock, not the code measured.
fn the_short_path_costs() {
    const N: u32 = 10_000_000;
    let measure = |name: &str, mut op: Box<dyn FnMut()>| {
        let started = Instant::now();
        for _ in 0..N {
            op();
        }
        let each = started.elapsed() / N;
        println!("{name}: {each:?}");
        each
    };
    let mut write = Write::new(Generation::ZERO.next());
    let mut value = Tracked::new(0u64);
    let set =
        measure("Tracked::set", Box::new(move || value.set(&mut write, std::hint::black_box(1))));
    let mut seen = Seen::new();
    let compare = measure(
        "stamp != seen",
        Box::new(move || {
            std::hint::black_box(seen.changed(std::hint::black_box(Generation::ZERO)));
        }),
    );
    let mut store = Store::new(Counter::default());
    let drain = measure(
        "drain with nothing new",
        Box::new(move || {
            std::hint::black_box(store.drain());
        }),
    );
    let mut derived: Derived<(Generation, Generation), u64> = Derived::default();
    let unchanged = measure(
        "Derived::get unchanged",
        Box::new(move || {
            std::hint::black_box(derived.get((Generation::ZERO, Generation::ZERO), || 1));
        }),
    );
    assert!(drain < Duration::from_nanos(5), "drain {drain:?}");
    for each in [set, compare, unchanged] {
        assert!(each < Duration::from_nanos(5), "{each:?}");
    }
}

// Work started by effects (plan 104h).

use kernel::work::{Job, Manual, Runner};

/// Numbers to sort, sorted on a worker: the work's key is the numbers' stamp.
#[derive(Default)]
struct Sorter {
    numbers: Tracked<Vec<u32>>,
    sorted: Tracked<Vec<u32>>,
    /// Something else, unrelated to the work (its change runs the effects again).
    label: Tracked<u32>,
}

enum Sort {
    Numbers(Vec<u32>),
    Sorted(Vec<u32>),
    Label(u32),
}

/// What the sorter announces once sorted.
struct SortedOnce(usize);
impl kernel::DomainEvent for SortedOnce {}

impl Model for Sorter {
    type Message = Sort;
    const NAME: &'static str = "test-sorter";

    fn apply(&mut self, message: Sort, write: &mut Write) {
        match message {
            Sort::Numbers(n) => self.numbers.set(write, n),
            Sort::Sorted(s) => self.sorted.set(write, s),
            Sort::Label(l) => self.label.set(write, l),
        }
    }

    fn effects(&mut self, run: &mut Effects<'_, Sort>) {
        if self.sorted.stamp() == run.generation() {
            run.publish(SortedOnce(self.sorted.get().len()));
        }
        if self.sorted.stamp() < self.numbers.stamp() {
            let numbers = self.numbers.get().clone();
            run.start(
                kernel::Work::on("test-sort"),
                ("sorted", self.numbers.stamp().get()),
                move || {
                    let mut sorted = numbers;
                    sorted.sort_unstable();
                    Sort::Sorted(sorted)
                },
            );
        }
    }
}

fn manual_store() -> (Store<Sorter>, Arc<Manual>) {
    let manual = Arc::new(Manual::new());
    (Store::run_by(Sorter::default(), Arc::clone(&manual) as Arc<dyn Runner>), manual)
}

/// The work runs on the runner; its result comes back as a message; what follows it (an
/// event) is published on the project's bus.
#[test]
fn work_started_by_an_effect_comes_back_as_a_message() {
    let (mut store, manual) = manual_store();
    let bus = kernel::EventBus::new();
    let heard = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&heard);
    let _listening = bus.subscribe(move |e: &SortedOnce| {
        counted.store(e.0, Ordering::SeqCst);
    });
    store.publish_on(bus);
    store.send(Sort::Numbers(vec![3, 1, 2]));
    store.drain();
    assert_eq!((manual.waiting(), store.running()), (1, 1));
    assert_eq!(manual.run_all(), 1);
    assert!(store.drain().changed);
    assert_eq!(store.model().sorted.get(), &[1, 2, 3]);
    assert_eq!((store.running(), heard.load(Ordering::SeqCst)), (0, 3));
}

/// The same key still running isn't started again (the effects run again for another
/// field's change).
#[test]
fn the_same_key_isn_t_started_twice() {
    let (mut store, manual) = manual_store();
    store.send(Sort::Numbers(vec![2, 1]));
    store.drain();
    store.send(Sort::Label(7));
    store.drain();
    assert_eq!(manual.waiting(), 1, "one job for the one key");
}

/// A runner whose jobs began already: run in the order given, whatever their cancel says
/// (the cancel only stops one that hasn't begun).
#[derive(Default)]
struct Begun {
    jobs: Mutex<Vec<Job>>,
}

impl Runner for Begun {
    fn start(&self, _work: kernel::Work, job: Job) {
        self.jobs.locked().push(job);
    }

    fn after(
        &self,
        _delay: std::time::Duration,
        _work: kernel::Work,
        job: Job,
    ) -> Option<kernel::work::Deadline> {
        self.jobs.locked().push(job);
        None
    }

    #[allow(clippy::disallowed_methods)] // A test's runner reads the clock as the app's does.
    fn now(&self) -> std::time::Instant {
        std::time::Instant::now()
    }
}

/// A newer version replaces the work: the older's result, if it comes, is dropped and
/// counted.
#[test]
fn an_older_version_s_result_is_dropped() {
    let begun = Arc::new(Begun::default());
    let mut store = Store::run_by(Sorter::default(), Arc::clone(&begun) as Arc<dyn Runner>);
    store.send(Sort::Numbers(vec![9, 8]));
    store.drain();
    store.send(Sort::Numbers(vec![2, 1]));
    store.drain();
    let jobs: Vec<Job> = std::mem::take(&mut *begun.jobs.locked());
    assert_eq!(jobs.len(), 2);
    for job in jobs {
        job();
    }
    store.drain();
    assert_eq!(store.model().sorted.get(), &[1, 2], "only the newer one's");
    assert_eq!(store.stale(), 1, "the older one's dropped and counted");
}

/// A store dropped: its work that hasn't begun doesn't run.
#[test]
fn a_dropped_store_s_work_doesn_t_run() {
    let (mut store, manual) = manual_store();
    store.send(Sort::Numbers(vec![2, 1]));
    store.drain();
    drop(store);
    assert_eq!(manual.run_all(), 0);
}

/// Several results in one batch wake the window once.
#[test]
fn results_wake_the_window_once_a_batch() {
    let woken = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&woken);
    let wake: Wake = Arc::new(move || {
        counted.fetch_add(1, Ordering::SeqCst);
    });
    let (mut store, manual) = manual_store();
    store.set_waker(&Some(wake));
    store.send(Sort::Numbers(vec![2, 1]));
    store.drain();
    let inbox = store.inbox();
    inbox.send(Sort::Label(1));
    manual.run_all();
    assert_eq!(woken.load(Ordering::SeqCst), 1, "a message and a result: one wake");
}

/// Several windows following one store each get woken; one gone isn't any more.
#[test]
fn every_window_following_a_store_is_woken() {
    let store = Store::new(Counter::default());
    let (first, second) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    let (a, b) = (Arc::clone(&first), Arc::clone(&second));
    let one = store.add_waker(Arc::new(move || {
        a.fetch_add(1, Ordering::SeqCst);
    }));
    let _two = store.add_waker(Arc::new(move || {
        b.fetch_add(1, Ordering::SeqCst);
    }));
    store.inbox().send(Add::By(1));
    assert_eq!((first.load(Ordering::SeqCst), second.load(Ordering::SeqCst)), (1, 1));
    drop(one);
    let mut store = store;
    store.drain();
    store.inbox().send(Add::By(1));
    assert_eq!(
        (first.load(Ordering::SeqCst), second.load(Ordering::SeqCst)),
        (1, 2),
        "the first window gone"
    );
}

/// Work whose version came back isn't started again when the effects run again (another
/// field's change): the model needn't keep what was done.
#[test]
fn work_done_for_a_version_isn_t_started_again() {
    let (mut store, manual) = manual_store();
    store.send(Sort::Numbers(vec![2, 1]));
    store.drain();
    manual.run_all();
    store.drain();
    store.send(Sort::Label(3));
    store.drain();
    assert_eq!(manual.waiting(), 0, "sorted already for these numbers");
}

/// A model whose effect waits for a quiet before its work.
#[derive(Default)]
struct Quiet {
    asked: Tracked<u64>,
    done: Tracked<u64>,
}

impl Model for Quiet {
    type Message = Option<u64>;
    const NAME: &'static str = "test-quiet";

    fn apply(&mut self, message: Option<u64>, write: &mut Write) {
        match message {
            None => self.asked.update(write, |n| *n += 1),
            Some(asked) => self.done.set(write, asked),
        }
    }

    fn effects(&mut self, run: &mut Effects<'_, Option<u64>>) {
        let asked = *self.asked.get();
        if asked > *self.done.get() {
            let delay = std::time::Duration::from_millis(300);
            let later = crate::Later { delay, work: kernel::Work::on("test") };
            run.start_after(later, ("read", asked), move || Some(asked));
        }
    }
}

/// Work after a quiet: asks close together are one read (a newer one replaces the waiting
/// one, its wait included), run only once the clock passed it.
#[test]
fn work_after_a_quiet_takes_the_asks_close_together_as_one() {
    let manual = Arc::new(kernel::work::Manual::new());
    let mut store = Store::run_by(Quiet::default(), Arc::clone(&manual) as Arc<dyn Runner>);
    for _ in 0..3 {
        store.send(None);
        store.drain();
    }
    assert_eq!(manual.run_all(), 0, "still quiet");
    manual.advance(std::time::Duration::from_millis(300));
    assert_eq!(manual.run_all(), 1, "one read for the three asks");
    store.drain();
    assert_eq!(*store.model().done.get(), 3);
}

/// A model whose job panics.
#[derive(Default)]
struct Falls {
    asked: Tracked<u64>,
}

impl Model for Falls {
    type Message = u64;
    const NAME: &'static str = "test-falls";

    fn apply(&mut self, message: u64, write: &mut Write) {
        self.asked.set(write, message);
    }

    fn effects(&mut self, run: &mut Effects<'_, u64>) {
        let asked = *self.asked.get();
        if asked > 0 {
            run.start(kernel::Work::on("test"), ("job", asked), move || {
                if asked == 1 {
                    std::panic::panic_any("the job fell");
                }
                0
            });
        }
    }
}

/// A job that panics frees its slot (counted no longer running): the same version asked
/// again starts again.
#[test]
fn a_job_that_panics_frees_its_slot() {
    let manual = Arc::new(Manual::new());
    let mut store = Store::run_by(Falls::default(), Arc::clone(&manual) as Arc<dyn Runner>);
    store.send(1);
    store.drain();
    assert_eq!(store.running(), 1);
    let fell = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| manual.run_all()));
    assert!(fell.is_err(), "the test's runner lets the panic through");
    store.drain();
    assert_eq!(store.running(), 0, "its slot free again");
}

/// What the effects publish reaches a listener once the shared store's lock is let go: it
/// may read the store.
#[test]
fn a_shared_store_publishes_once_its_lock_is_let_go() {
    #[derive(Default)]
    struct Says {
        said: Tracked<u64>,
    }
    #[derive(Debug, Clone)]
    struct Said;
    impl kernel::DomainEvent for Said {}
    impl Model for Says {
        type Message = u64;
        const NAME: &'static str = "test-says";
        fn apply(&mut self, message: u64, write: &mut Write) {
            self.said.set(write, message);
        }
        fn effects(&mut self, run: &mut Effects<'_, u64>) {
            run.publish(Said);
        }
    }
    let bus = kernel::EventBus::new();
    let mut store = Store::new(Says::default());
    store.publish_on(bus.clone());
    let shared = crate::Shared::from_store(store);
    let reader = shared.clone();
    let heard = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&heard);
    let _listening = bus.subscribe(move |_: &Said| {
        counted.fetch_add(reader.read(|s| *s.model().said.get()) as usize, Ordering::SeqCst);
    });
    shared.send(7);
    shared.drain();
    assert_eq!(heard.load(Ordering::SeqCst), 7, "heard, the store read: no deadlock");
}

/// A store made by `Default` starts from its model's default and runs its messages.
#[test]
fn a_default_store_starts_from_its_model_s_default() {
    let mut store: Store<Counter> = Store::default();
    assert_eq!(*store.model().total.get(), 0);
    store.send(Add::By(2));
    assert!(store.drain().changed);
    assert_eq!(*store.model().total.get(), 2);
}

/// A write asked by an effect, on its pool, counted when it runs.
#[derive(Default)]
struct Writes {
    asked: Tracked<u64>,
    written: Arc<AtomicUsize>,
    kept: bool,
}

impl Model for Writes {
    type Message = ();
    const NAME: &'static str = "test-writes";

    fn apply(&mut self, (): (), write: &mut Write) {
        self.asked.update(write, |n| *n += 1);
    }

    fn effects(&mut self, run: &mut Effects<'_, ()>) {
        let written = Arc::clone(&self.written);
        let job = move || {
            written.fetch_add(1, Ordering::SeqCst);
        };
        let key = ("write", *self.asked.get());
        if self.kept {
            run.start_kept(kernel::Work::on("test-write"), key, job);
        } else {
            run.start(kernel::Work::on("test-write"), key, job);
        }
    }
}

/// The store gone before its work began: a kept write still runs, other work doesn't.
#[test]
fn a_kept_write_runs_after_its_store_is_gone() {
    for kept in [true, false] {
        let manual = Arc::new(Manual::new());
        let written = Arc::new(AtomicUsize::new(0));
        let model = Writes { kept, written: Arc::clone(&written), ..Writes::default() };
        let mut store = Store::run_by(model, Arc::clone(&manual) as Arc<dyn Runner>);
        store.send(());
        store.drain();
        drop(store);
        manual.run_all();
        assert_eq!(written.load(Ordering::SeqCst), usize::from(kept), "kept: {kept}");
    }
}

/// A model whose job may fall: told what it gave instead (a wait that always ends).
#[derive(Default)]
struct Fallible {
    told: Tracked<Option<&'static str>>,
    asked: bool,
}

enum FellMessage {
    Ask,
    Told(&'static str),
}

impl Model for Fallible {
    type Message = FellMessage;
    const NAME: &'static str = "test-fallible";

    fn apply(&mut self, message: FellMessage, write: &mut Write) {
        match message {
            FellMessage::Ask => {
                self.asked = true;
                self.told.set(write, None);
            }
            FellMessage::Told(said) => self.told.set(write, Some(said)),
        }
    }

    fn effects(&mut self, run: &mut Effects<'_, FellMessage>) {
        if std::mem::take(&mut self.asked) {
            let job = || -> FellMessage { panic!("the job falls") };
            run.start_or(
                kernel::work::Work::on("t"),
                ("job", 1),
                (job, FellMessage::Told("gave up")),
            );
        }
    }
}

/// A job that falls tells its model what it gave instead of nothing.
#[test]
fn a_job_that_falls_says_what_it_gave() {
    let manual = Arc::new(kernel::work::Manual::new());
    let mut store = Store::run_by(Fallible::default(), Arc::clone(&manual) as Arc<dyn Runner>);
    store.send(FellMessage::Ask);
    store.drain();
    let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| manual.run_all()));
    assert!(ran.is_err(), "the job fell");
    store.drain();
    assert_eq!(*store.model().told.get(), Some("gave up"));
}
