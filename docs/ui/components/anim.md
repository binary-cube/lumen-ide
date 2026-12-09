# Motion (`kernel::anim`, offered as `ui_components::anim`)

**For:** everything that moves on screen — a hover's fill, a window appearing, a drawer
sliding, a scrollbar fading, a notification arriving, a glow breathing — through one module,
so every movement in the app has the same curves and the same timing, and a change of feel
is one line.

**Where it lives:** `crates/kernel/kernel/src/anim/`, a file per idea; pure (numbers and
instants, no drawing), so a component, a module's scene and a view all use it.

| File | What |
|---|---|
| `ease.rs` | `Ease`: the curves (`Linear`, quad, cubic, quart, expo, sine; `OutBack` overshoots, `OutElastic` wobbles, `OutBounce` bounces); `lerp`, `smoothstep`, `progress` |
| `motion.rs` | `Motion`: one movement, described fluently, asked its value at an instant |
| `tween.rs` | `Tween`: a value moving toward a target that may change midway (no jump) |
| `appear.rs` | `Appear`: a window's appearance, 0 to 1 once it opens |
| `fade.rs` | `Fade`: shows, holds, goes (a scrollbar left alone) |
| `attention.rs` | `Attention`: draws the eye a moment (fades in, pulses, holds still, fades out) |
| `spring.rs` | `Spring`: follows a moving target smoothly, never past it |
| `stagger.rs` | `Stagger`: a new list's rows appearing one after another (the first 12) |
| `still.rs` | `set_still` / `still`: motion off for the whole app (Settings → Appearance → Animations, or the system asking for less motion) |
| `look.rs` | the motion tokens: `INSTANT`, `HOVER`, `STANDARD`, `APPEAR`, `ARRIVE`, `SLIDE`, `LAYOUT`, `FADE` |

## Anatomy

```
 value ▲            ╭──────── to
       │         ╭──╯
       │      ╭──╯          along `ease` over `over`, after `delay`
       │ ╭────╯
  from ┼─╯────────────────▶ time
```

## The fluent motion

```rust
use kernel::anim::{Ease, Motion, look};

// A card arriving with a bit of life, a moment after the one before it:
let shown = Motion::from(0.0).to(1.0).like(look::ARRIVE).delay(row * STAGGER).start(now);
// A glow breathing until let go:
let glow = Motion::from(0.4).to(1.0).over(ms(650)).ease(Ease::InOutSine).yoyo().forever().start(now);

paint(shown.value(now));
if let Some(at) = shown.next_frame(now) { ask_frame_at(at) } // none at rest
```

| Step | Default | Effect |
|---|---|---|
| `Motion::from(v)` | stays at `v` | where it starts |
| `.to(v)` | — | where it goes |
| `.over(d)` / `.ease(e)` / `.like(look)` | `look::STANDARD` | its time, its curve, or both from a token |
| `.delay(d)` | none | begins later (a list's rows one after another) |
| `.repeat(n)` / `.forever()` / `.yoyo()` | once | runs again; never rests; there and back |
| `.start(now)` | not started | from when |
| `value(now)` / `animating(now)` / `done(now)` / `next_frame(now)` | — | where it is; frames wanted; resting; when to draw next |

## The others

| Option | Effect |
|---|---|
| `Tween::new(value, d)`, `.ease(e)`, `retarget(to)`, `set(v)`, `value()`, `animating()` | toward a target, from where it is |
| `Appear::start(d)`, `value()`, `animating()` | 0 → 1 once opened (1 before) |
| `Fade::new(in, hold, out)`, `.eased(in, out)`, `touch(now)`, `value(now, held)`, `fading_in(now)`, `next_frame(now, held)` | shows, holds after the last touch, goes; straight fades unless eased |
| `Attention::new(look, now)`, `release(now)`, `value(now)`, `gone(now)` | fades in, pulses, holds still with no frames, fades out |
| `Spring::new(v)`, `.stiffness(k)`, `to(target, now)`, `value(now)`, `animating()` | follows smoothly, keeps its speed when the target moves |

## Rules

- **Every movement goes through here**: no `1.0 - (1.0 - t).powi(3)`, no `smoothstep` of a
  module's own. A curve or a kind of movement it lacks is added here, for everyone.
- **Times and curves by token** (`look::*`) where a kind of movement has one; a component's own
  time (a caret's blink) is a named `const` beside it.
- **What the user sees stays**: moving a hand-made animation here keeps its curve and its
  time exactly (the scrollbars' straight fades are `Fade`'s default).
- **Zero is instant**: any time may be `Duration::ZERO` (or `look::INSTANT`): at the end at
  once, no frame asked. A zone that wants no animation says so with a zero; nothing else in it
  changes.
- **Motion can be off** (`still`): every movement is then at its end at once; a part needs
  nothing of its own for it, as long as it moves through this module.
- **No frames at rest**: ask only while `animating` / at `next_frame`; a hidden part starts no
  movement (`.claude/rules/performance.md`).
- **A component asks for its own frames while it's drawn**: `scene.want_frame(at, "name")`
  in its `paint` (`at`: now while it moves, its `next_frame` for a fade), so it never depends
  on the view holding it to ask; one drawing in a layer only (a `Pen`) says it there,
  `layer.want_frame(at, "name")`. The scene keeps each name once with its soonest frame
  (`render_api::FrameWish`, its layers' joined), emptied with each frame; the app reads it in
  `each_frame_asker`. Every component that moves by itself does so: the lists and trees (a
  fold, a drag at an edge, rows appearing), the scrollbars (showing, fading), the separators,
  the list of choices, the color and level pickers, the tooltip, a chart, an information
  pill gliding. Its owner never asks for them again: one ask for each frame. A view says
  what moves of its own the same way, at its paint's end (`ui_components::Frames`). Work
  going on (a progress sweeping, a spinner) is not motion: `Scene::want_loader`, a loader's
  pace (the spinner and the sweep say it themselves).

## Accessibility

None: it's a value. What it moves is described by its owner.

## Cost

- `Copy`, no allocation; a value is a few float operations; times are given (`now`), so a
  test asks any moment without waiting.
