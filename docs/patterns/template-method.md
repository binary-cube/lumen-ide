# Template Method

## Intent

Write the outline of an algorithm once and let each implementation supply only the steps
that differ. The fixed part calls the steps; the steps don't call the outline.

## The problem it solves

Every text field must do select all, cut, undo, redo and case changes the same way; every
view must answer dozens of questions (cursor, tooltip, keys) most of which don't concern it.
Written in each implementation, the shared logic drifts apart; a fix reaches one place.

## When not to use it

When implementations share nothing but a name, a plain trait without defaults is clearer.
Deep layers of defaults overriding defaults are hard to follow; if a step is overridden
everywhere, it shouldn't have a default.

## In Rust

A trait with a few required methods (the steps) and default methods (the outline) written
in terms of them. Implementors write the steps and override a default only where they
differ. There is no inheritance; defaults are the template.

```rust
pub trait Report {
    // The steps: what each report provides.
    fn title(&self) -> String;
    fn rows(&self) -> Vec<String>;

    // A step with a default, overridden only where needed.
    fn footer(&self) -> Option<String> {
        None
    }

    // The template: written once, for every report.
    fn render(&self) -> String {
        let mut out = format!("# {}\n", self.title());
        for row in self.rows() {
            out.push_str(&format!("- {row}\n"));
        }
        if let Some(footer) = self.footer() {
            out.push_str(&footer);
        }
        out
    }
}
```

## In this project

- `EditableText` in `crates/platform/ui/components/ui-kit/src/editable.rs`: a field
  implements a few operations (`editable_text`, `ends`, `set_ends`, `replace`,
  `undo_step`, `redo_step`) and gets `edit_command` and `transform` from the trait's
  defaults.
- `Viewer` in `crates/platform/ui/components/ui-components/src/viewer/mod.rs`: a view
  implements what it draws and overrides the defaults it uses; everything else has a
  default answer.
- `Control` in `crates/platform/ui/components/ui-components/src/control/mod.rs`, and
  `OverlaySlot` in `crates/app/app/src/workbench/overlays/stack.rs`: "the common behavior
  is the default, each overrides what differs".

## Related patterns

- [Strategy](strategy.md): passes the varying part in instead of overriding it.
- [Factory Method](factory-method.md): often one of the steps.
- [Chain of Responsibility](chain-of-responsibility.md): defaults returning `None` pass the
  request on.
