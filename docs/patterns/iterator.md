# Iterator

## Intent

Give a way to go through the elements of a collection one at a time without exposing how
the collection is built.

## The problem it solves

A rope stores text in chunks; a line of code is colored piece by piece. Callers want "the
next piece" and may stop early (only the visible part of a long line), without copying the
whole thing into a `Vec` first.

## When not to use it

The language already has it: write a custom iterator only when no adapter over existing
ones (`chars`, `split`, `filter`, `map`) gives the sequence. When every caller needs all of
it at once and more than once, a collected `Vec` can be simpler.

## In Rust

Implement `Iterator` (with `type Item` and `next`) for a struct that holds the position, or
return `impl Iterator<Item = …>` built from adapters. Laziness and early stop come for free.

```rust
/// The words of a text, made one at a time.
pub struct Words<'a> {
    rest: &'a str,
}

impl<'a> Iterator for Words<'a> {
    type Item = &'a str;

    fn next(&mut self) -> Option<&'a str> {
        let trimmed = self.rest.trim_start();
        if trimmed.is_empty() {
            return None;
        }
        let end = trimmed.find(char::is_whitespace).unwrap_or(trimmed.len());
        let (word, rest) = trimmed.split_at(end);
        self.rest = rest;
        Some(word)
    }
}

pub fn words(text: &str) -> Words<'_> {
    Words { rest: text }
}
```

## In this project

- `Tokens` in `crates/platform/ui/components/ui-components/src/code_tokens.rs`: a line's
  colored pieces made as they're asked for; a caller drawing a long line's start stops
  there and the rest is never read.
- `TextBuffer::chunks` and `TextSnapshot::chunks_in` in
  `crates/platform/code/document/domain/src/domain/buffer.rs`: the rope's text as
  `impl Iterator<Item = &str>`, without joining it into one string.

## Related patterns

- [Composite](composite.md): an iterator often walks a tree.
- [Visitor](visitor.md): pushes an operation to the elements; an iterator pulls them.
- [Memento](memento.md): an iterator's position is a small saved state.
