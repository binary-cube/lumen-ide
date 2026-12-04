# State

## Intent

Let an object change its behavior when its internal state changes, by making the state an
explicit value with a fixed set of cases rather than a scatter of flags.

## The problem it solves

A background read is idle, waiting for things to calm down, or running; a write is idle,
running, done or failed. With separate booleans, impossible combinations ("running and
failed") creep in, and each method re-derives where things are.

## When not to use it

Two states are a `bool` with a good name. When each state needs a lot of behavior of its
own, a trait per state can be clearer than a large `match`, but in most cases an `enum`
is enough.

## In Rust

An `enum` whose variants carry the data valid only in that state, `match` for behavior,
transitions as functions from one variant to another. The type system then rules out the
impossible combinations. (A trait object per state, as in class-based designs, is rarely
needed.)

```rust
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Upload {
    #[default]
    Idle,
    Sending { sent: u64, total: u64 },
    Done,
    Failed(String),
}

impl Upload {
    pub fn progress(&self) -> Option<f32> {
        match self {
            Upload::Sending { sent, total } if *total > 0 => Some(*sent as f32 / *total as f32),
            Upload::Done => Some(1.0),
            _ => None,
        }
    }

    pub fn on_error(self, why: String) -> Self {
        match self {
            Upload::Sending { .. } => Upload::Failed(why),
            other => other,
        }
    }
}
```

## In this project

- `Phase` in `crates/modules/vcs/git/src/application/changes.rs`: a read of the changes is
  `Idle`, `Quiet` (waiting for the asks to calm down) or `Reading`; the model's messages
  move it from one to the next.
- `Phase<T>` in `crates/modules/vcs/git/src/application/write.rs`: a write is `Idle`,
  `Running`, `Done(T)` or `Failed(String)`, held in a `Tracked` the view reads.
- Other models keep their phases the same way, for example `Phase` in
  `crates/modules/system/updates/src/state.rs`.

## Related patterns

- [Strategy](strategy.md): same shape; a strategy is chosen from outside, a state changes itself.
- [Memento](memento.md): a state value is easy to save.
- [Observer](observer.md): views follow the state's changes.
- [Proxy](proxy.md): "not made yet / made" is a small state machine.
