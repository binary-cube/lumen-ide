# Answers asked of a worker (`ui_components::asked`)

**For:** a question a view asks over and over while the user moves or types — whether a path
named under the mouse is a file, whether a destination typed is taken — that needs the disk.
The view never asks the disk on the UI thread: it reads what's known, asks for what isn't,
and takes the answer at its next paint. A proxy with a memo: each key is asked once.

**Where it's used:** the terminal (a path in its text is a link once it's known to be a
file), the move refactoring (a destination typed that's taken).

## Anatomy

```
 hover / typing ──▶ get(key)? ── known ──▶ use it
                        │
                        └── unknown ──▶ ask(key, answer) ──▶ worker ──▶ wake()
                                                                         │
 paint ◀── poll() → true (kept) ◀────────────────────────────────────────┘
```

One question asked at a time (the latest key wins); at most `most` answers kept, the oldest
let go. Without a waker (tests, snapshots) the question is answered at once.

## Options

| Option | Default | Effect |
|---|---|---|
| `Asked::new(pool, most)` | — | asked on `kernel::work`'s pool `pool`, `most` answers kept |
| `set_wake(&ctx.waker)` | none | how the app is woken when an answer comes (the view's paint has it) |
| `get(&key)` | `None` | the answer, when it's known |
| `ask(key, answer)` | — | `answer(&key)` (a `fn`) on the worker, unless known or being asked |
| `poll()` | `false` | the answer come back since kept: `true` when there was one |

## States and interaction

- Unknown → asked at `ask` → known at the `poll` that takes the answer.
- Until it's known, the view shows nothing it would decide from it (no link underlined, the
  Apply button waits): never a guess.

## Accessibility

None: it isn't drawn.

## Cost

- One job per new key, nothing per frame but a `try_recv` in `poll`; the answers are a
  bounded map.

## Example

```rust
// in the view: taken: Asked<PathBuf, bool> = Asked::new("refactor-destination", 64)
fn paint(&mut self, ctx: ViewerPaint<'_>) {
    self.taken.set_wake(&ctx.waker);
    self.taken.poll();
    if let Some(to) = self.destination() {
        self.taken.ask(to, |to| to.exists());
    }
    // …
}
fn problem(&self) -> Option<Problem> {
    let to = self.destination()?;
    self.taken.get(&to).copied().unwrap_or(false).then_some(Problem::Exists)
}
```

## Don't

- Ask the disk in a hover, a key or a `problem()` read on the UI thread: ask it here.
- Decide from an answer not known yet: wait for it (a disabled button, nothing underlined).
- Forget `set_wake`: without it the answer waits for the next frame something else asks for.
