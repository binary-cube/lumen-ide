# Mediator

## Intent

Make objects talk through one central object instead of to each other, so that each knows
only the mediator and can be changed, added or removed without touching the others.

## The problem it solves

Many features need something of another: a panel runs a command in a terminal, a menu row
needs to know if anyone can answer. If each feature called the others directly, removing
one would break the rest and every pair would be a dependency.

## When not to use it

With two parts that always come together, a direct call is clearer. A mediator that grows
logic of its own becomes the place everything depends on; keep it a router, with the
behavior in the parts.

## In Rust

A central registry keyed by type (`TypeId`) or by id, holding boxed handlers; parts
register what they answer and ask by type, getting `Option<Answer>` back. The request
types live in a shared crate both sides depend on; neither depends on the other.

```rust
use std::any::{Any, TypeId};
use std::collections::HashMap;

pub trait Request: 'static { type Answer: 'static; }

type Handler = Box<dyn Fn(Box<dyn Any>) -> Box<dyn Any>>;

#[derive(Default)]
pub struct Book { answers: HashMap<TypeId, Handler> }

impl Book {
    pub fn answer<R: Request>(&mut self, f: impl Fn(R) -> R::Answer + 'static) {
        let handler: Handler = Box::new(move |r| match r.downcast::<R>() {
            Ok(r) => Box::new(f(*r)),
            Err(other) => other,
        });
        self.answers.insert(TypeId::of::<R>(), handler);
    }

    /// `None`: nobody answers; the asker handles it.
    pub fn ask<R: Request>(&self, request: R) -> Option<R::Answer> {
        let handler = self.answers.get(&TypeId::of::<R>())?;
        handler(Box::new(request)).downcast::<R::Answer>().ok().map(|a| *a)
    }
}
```

## In this project

Modules never know each other; they meet only through four mechanisms, each mediated by the
app (`.claude/rules/modules.md`, `docs/plan/69-comunicare-module.md`):

- contribution: `ModuleContext::contribute` in `crates/kernel/extensions/src/lib.rs`;
- event: the project's `EventBus` (`crates/kernel/kernel/src/event.rs`);
- request: `Answers::of` and `ask` in
  `crates/platform/workbench/model/domain/src/answers.rs`, with request types such as
  `RunInTerminal` in `crates/platform/workbench/contracts/domain/src/terminal.rs`;
  `None` means nobody answers;
- host: `WorkbenchHost` (`crates/platform/workbench/model/domain/src/host.rs`) for what
  only the app can do.

`cargo xtask check-deps` refuses a module that depends on another's crate or names its
commands or views.

## Related patterns

- [Observer](observer.md): the event mechanism; one-to-many, no answer.
- [Facade](facade.md): the host is the facade modules see.
- [Chain of Responsibility](chain-of-responsibility.md): asks in turn instead of by type.
- [Command](command.md): requests are often commands as data.
