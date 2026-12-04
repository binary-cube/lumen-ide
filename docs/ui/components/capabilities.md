# View capabilities (`ui_components::capabilities`)

**For:** what a view does beyond what every view does. `Viewer` keeps what every view
answers (painting, input, its title, its poll, saving); a capability is a trait of its own,
asked of the view through `Viewer` (`None`: it doesn't have it). A view implements only those it
has; the app asks each through it, never the view's type. Plan 102g.

| Capability | Asked by | A view says | Who has it |
|---|---|---|---|
| `BesideText` | `Viewer::beside_text` / `beside_text_mut` | shown beside its file's text (Split): it takes the keys once clicked, Select All and Copy, follows the text's scroll | the Markdown preview, a CSV's grid |
| `WebView` | `Viewer::web` / `web_mut` | the web page it shows over part of it, what the page told it, what it has for the page | draw.io's tab, the HTTP client's response, preview, editor and collection |
| `InTab` | `Viewer::in_tab` / `in_tab_mut` (`tab_menu()`, `tab_icon()`, `closable()`, `restorable()`… on `dyn Viewer`) | what it says of its tab: its menu rows, a rename, its icon, its live name, its breadcrumb, its accent, whether it closes or ended, whether it's reopened (its key, its memento), what a mirror of it is given, the status bar's line, its actions' view kind | the terminal, draw.io's tab, the agent's chat, Git's and Remote's fixed tabs, the data views |
| `Lockable` | `Viewer::lock` / `lock_mut` | it edits what it shows and can be locked like a text | the diagram editor |
| `FileView` | `Viewer::file_view` / `file_view_mut` (`reads_file()`, `tell_unsaved()`, `is_dirty()`, `save()`, `moved()`… on `dyn Viewer`) | a view of a file: given its text, shown alone when it opens, following its moves and changes on disk, its unsaved changes and their saving; a preview that reads its file itself, told whether the text is unsaved | an image, a CSV's grid, the comparison, the diagram editor |
| `TextEditing` | `Viewer::text_editing` / `text_editing_mut` (`wants_text()`, `text_input()`, `edit_key()`, `paste()`… on `dyn Viewer`: `false` where it has none) | it takes typed text and editing keys (its fields, its editor), or the whole keyboard | the dialogs with fields, the terminal, the diagram editor, the grids, the search views (64 views) |
| `ModalView` | `Viewer::modal` / `modal_mut` (`as_modal`, `key_hints()`, `may_close()`… on `dyn Viewer`: the frame's defaults where it says nothing) | as a modal: its size, its icon, its footer drawn by itself, its buttons, its status, its subtitle, its keys, whether × may close it, whether it covers the window, whether it takes the wheel | the dialogs (git, databases, remote projects, updates, the profiler's consent…) |
| `Upkeep` | `Viewer::upkeep` / `upkeep_mut` (`memory()`, `purge()`, `is_loading()`, `is_animating()`, `frame_deadline()`… on `dyn Viewer`) | what it costs and how it moves: the memory it holds and lets go, its work going on, its animations and their frames, what it takes while unseen | the image, the terminal, the grids, the charts, the scenes |
| `Placed` | `Viewer::placed_mut` (`set_shown()`, `set_active()`, `set_window_focused()`, `set_text_options()` on `dyn Viewer`) | told where it stands: shown or hidden, active or not, its window focused, how text is shown | the terminal, the log views, the web pages |
| `Zoomable` | `Viewer::zoomable` / `zoomable_mut` (`zoom()`, `zoom_level()`, `reset_zoom()` on `dyn Viewer`) | it zooms what it shows | an image, a diagram, the canvas |
| `Selecting` | `Viewer::selecting` / `selecting_mut` (`selected_text()`, `select_all()`, `clear_selection()` on `dyn Viewer`) | its text can be selected: Copy takes it, ⌘A selects all it shows | the read-only texts, the grids, the logs, the fields' views |
| `Pointing` | `Viewer::pointing` / `pointing_mut` (`cursor_at()`, `tooltip_at()`, `press_with()`, `link_at()`… on `dyn Viewer`) | under the mouse beyond a press, a drag and a hover: its cursor and tooltips, a press with the modifiers held, the links under ⌘ / Ctrl | most views with parts (61 views) |

`Viewer` itself keeps 39 methods: drawing, the press, drag, release, hover and wheel, the keys
and commands, the poll, what it tells the app (actions, notifications, menus), the data it's
given, and the capabilities' accessors.

## Adding one to a view

```rust
impl Viewer for MyView {
    fn modal(&self) -> Option<&dyn ModalView> {
        Some(self)
    }
    // …
}

impl ModalView for MyView {
    fn modal_icon(&self) -> Option<&'static str> {
        Some("clock")
    }
}
```

A long view's file keeps the capability's `impl` in a child module (`history_view/modal.rs`).

## Adding a capability

- A group of `Viewer` methods that only some views answer, all about one thing, becomes a trait
  here with the same defaults, and `Viewer` gets its accessor (`fn x(&self) -> Option<&dyn X>`,
  a `_mut` one when the app tells it something).
- A wrapper that holds views (the Services panel, a tab inside a view) forwards the accessor:
  `inner.web()?.web_page()`.
- Methods used beyond the capability (`accent`, `may_close`: tabs and bars too) stay in
  `Viewer`.
