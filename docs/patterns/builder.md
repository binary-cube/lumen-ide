# Builder

## Intent

Separate how an object with many optional parts is put together from what it finally is,
so the caller names only what differs from the defaults, step by step.

## The problem it solves

A value has a few required fields and many optional ones. A constructor with every
argument is unreadable and breaks every caller when a field is added; a builder starts from
sensible defaults and each call says one thing.

## When not to use it

For a struct with two or three fields, a struct literal (with `..Default::default()`) is
clearer. A builder that only forwards to fields duplicates the struct; it earns its place
when defaults, validation, or derived values are involved.

## In Rust

A consuming builder: methods take `self` and return `Self`, marked `#[must_use]`, so calls
chain and the value is moved, never cloned. Often the type is its own builder (no separate
`…Builder` struct) when every intermediate state is valid.

```rust
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct Request {
    pub path: String,
    pub timeout: Duration,
    pub retries: u8,
}

impl Request {
    pub fn new(path: impl Into<String>) -> Self {
        Self { path: path.into(), timeout: Duration::from_secs(30), retries: 0 }
    }

    #[must_use]
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    #[must_use]
    pub fn retries(mut self, retries: u8) -> Self {
        self.retries = retries;
        self
    }
}

// let r = Request::new("/report").timeout(Duration::from_secs(5)).retries(2);
```

## In this project

- `kernel::anim::Motion` (`crates/kernel/kernel/src/anim/motion.rs`): a movement described
  step by step — `Motion::from(0.0).to(1.0).like(look::ARRIVE).delay(…).yoyo()` — then asked
  its value at an instant; and `kernel::eventually::Wait` (`Wait::up_to(…).saying(|| …)
  .surely(…)`), a test's wait described the same way.
- `kernel::Text` (`crates/kernel/kernel/src/string.rs`): a fluent interface over the changes
  code makes to strings — `Text::of(title).one_line().without_controls().limit_marked(80)`.
  Each step takes the text and gives it back (`self -> Self`), so a chain is a value; the
  menu's text transforms (`kernel::transforms`) and the modules' titles, slugs and names are
  made of its steps.

- `ButtonSpec` in `crates/platform/ui/components/ui-components/src/ds/button/spec.rs`:
  `ButtonSpec::new(kind)` then `.icon(…)`, `.label(…)`, `.tone(…)`, `.busy(…)`…; every
  button is described this way, the defaults being the look every caller has.
- `Run` in `crates/platform/system/process/infra/process/src/lib.rs`: a program to run,
  built with `Run::new(…)` and `.dir(…)`, `.env(…)`, `.stdin(…)`, `.timeout(…)`,
  `.owner(…)`.
- `Work` in `crates/kernel/kernel/src/work.rs`: `Work::on(pool).priority(…)` (or
  `.in_background()`) describes a job for a named pool.
- `ContextMenuItem::new(…).label(…).needs(…)` in
  `crates/modules/project/folder-sizes/src/lib.rs`: a menu row contributed by a module.

## Related patterns

- [Abstract Factory](abstract-factory.md): makes families; a builder makes one complex value.
- [Composite](composite.md): builders often assemble trees.
- [Prototype](prototype.md): a configured value cloned and adjusted is an alternative.
