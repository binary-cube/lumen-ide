# Data given, read by its type (`ui_components::Given`)

**For:** a view or a panel's `set_data(&dyn Any)` that takes several kinds of data (its
project, the load, the layout's sizes, a command): each type read on one line, the first that
matches running, in place of a chain of `if let Some(x) = data.downcast_ref::<X>() … else if`.
One type only stays a plain `let Some(x) = data.downcast_ref::<X>() else { return };`.

**Where it's used:** the Services panel (seven kinds: its project, the load, the sizes, a
node revealed, its tree's and its tab's commands, its memento).

## Anatomy

```
 set_data(data) ──▶ Given::of(data)
                       .on(|a: &A| …)   tried first
                       .on(|b: &B| …)   tried if A didn't match
                       .taken()          some type matched (optional)
```

## Options

| Option | Default | Effect |
|---|---|---|
| `Given::of(data)` | — | the data to read |
| `on(\|x: &T\| …)` | — | runs when it's a `T` and nothing before matched; what it returns is let go |
| `taken()` | `false` | some type matched |

## States and interaction

- Nothing matched: nothing runs (a view given data it doesn't take ignores it, as before).
- The order is the chain's: the first match wins.

## Accessibility

None: it isn't drawn.

## Cost

- One `type_id` comparison per `on` until a match; nothing kept.

## Example

```rust
fn set_data(&mut self, data: &dyn std::any::Any) {
    ui_components::Given::of(data)
        .on(|view: &ProjectView| self.set_project(view.project, view.events.clone()))
        .on(|sizes: &workbench_model::LayoutSizes| self.sizes = Some(sizes.clone()))
        .on(|TabCommand(id): &TabCommand| self.command(id));
}
```

## Don't

- Chain `downcast_ref`s by hand in `set_data`: `check-deps` counts the ones past the first.
- Hold a value across `on`s: each closure runs on its own (they may all borrow `self`).
