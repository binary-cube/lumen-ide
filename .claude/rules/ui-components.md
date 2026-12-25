# UI components: use what we have

Part of the project's rules: [index](project-conventions.md). Related: [modals](modals.md),
[writing code](code.md), [performance](performance.md), [modules](modules.md).

**How a component is built and how it behaves is written in the UI guide, `docs/ui/`**
(tokens, anatomy, interaction, recipes, a page per component): read it before making or
changing one, and keep its page current.

**A view is assembled from `ui-components`, never drawn by hand.** Before painting a
scrollbar, a list, a field, a menu or a table, look here (and in `ds`): the one component
everyone uses gives the same look, keys, hover, focus ring and accessibility for free, and a
fix in it reaches every place. What a component lacks is **added to the component** (an
option, a default method on its trait), never copied into a module. A custom drawing found
where a component exists is replaced by it (as the scrollbars were).

**Every control (checkbox, switch, radio, scrollbar, slider, progress, spinner, keycap,
badge, chevron, tabs, row highlight, divider) comes from its component; what a place needs
is added to the component as an option, defaults unchanged.** The defaults are the look
every caller has today: a new option never moves a pixel where it isn't asked for.

## What there is

| Need | Component |
|---|---|
| Tokens, surfaces, focus ring (a control's; an area having the keyboard: `FocusRing::AREA`, drawn by the app around a panel; a view's Tab ring, only around a part that shows nothing of its own — a row's edge, a field's border show it themselves: `KeysRing`) | `ds` (`ds::surface`, `ds::focus_ring`, `ds::FocusRing`, `ds::KeysRing`, `space`, `radius`) |
| Dividers (across or down, the border, the cards' border `.card()`, a color of the caller's `.color(…)`, faded `.fade(Fade::BothEnds / ToEnd)`) | `ds::Divider` |
| A row's highlight (chosen, hovered, chosen in a list without the keys; its corners, its hover token: faint, `hover_background`, `tree_hover`; its alpha; the keys on it: their ring as its edge, `.keyed`, never a ring drawn over a row) | `ds::row_highlight` / `ds::RowHighlight` |
| Buttons (primary, secondary, danger, with a key, busy), choices (pills), segmented, stepper, radio card, search field | `ds::controls` |
| A switch (small, off limits: `switch_enabled`), a checkbox (`Checkbox`: sizes, hover), a bare radio (`Radio`, `ds::radio`) | `ds::controls` |
| A field showing a choice, its list opened by a click | `ds::dropdown` + `picker::Picker` (settings: `SettingsRow::Dropdown`) |
| Every button (primary, danger, secondary, a header's, a ghost icon or toggle, a soft action, raised over content, round, with a tone, a key, a menu's ▾, busy, disabled) | `ds::button` + `ButtonSpec` (`button_width`, `square_button`, `button_size`, `button_label_font`) |
| A pill with a × of its own (a filter) | `ds::chip` (`ChipRects { body, clear }`) |
| A chip with an icon, a muted run before its value (`rows 1 204`), an outline, a label pill of a given size | `ds::Badge` (`.icon`, `.icon_size`, `.icon_color`, `.lead`, `.lead_font`, `.border`, `.min_width`) |
| A color's field (swatch, value, pipette) opening the picker; a color's swatch alone (edge ring, or ringed around when chosen among a few) | `ds::ColorField`, `ds::ColorSwatch` (`.ringed_around`) |
| Segments (height, place, disabled ones, icons); a choice with a color dot; a dropdown with a prefix, a dot or an icon | `ds::segmented_styled`, `ds::choice_with_dot`, `ds::dropdown_styled` / `dropdown_with_icon` |
| A row with a ✓ (its corners, hover token, under the keys, ✓ size, chosen untinted) | `ds::check_row` + `CheckRowSpec::new(…)` |
| A search or filter field (pill, magnifier, × to empty, ⌘A, one caret) | `search_field::SearchField` |
| A list to choose from, with search (one or many) | `picker::Picker` |
| A dropdown's list asked by an editor bar (it has no keys of its own) | `ToolbarAction::List` (the app shows the shared picker under the field) |
| Badges (named sizes 15/16/18/20, a color, a fill's alpha, a count centered, corners, bold, a font, a baseline, a zoom) | `ds::Badge` (`Badge::new(label).tone(…).paint(pen, x, mid)`: the only way) |
| A name's avatar (its initials: tinted round, or solid square with white letters), a dot, a dot cut out of what it stands on | `ds::Avatar`, `ds::dot`, `ds::ringed_dot` |
| Key caps: a field's corner (`ds::keycap`, `ds::Keycap`: from either side, sizes, `keycap_width`), a footer's hints, a key in a button — one drawing, named looks | `ui_kit::paint_keycap` + `KeycapLook` (`hint`, `flat`; `ds::inline_key_look`) |
| A dot on a button, a file's row; a sign's badge (an icon in a tinted square: a file's change) | `ds::badges` (`ds::Sign`, `ds::sign_badge`, `change_badge`) |
| A colored mark down a row's or a card's left (a source's color, a finding's severity) | `ds::side_mark` + `SideMark` |
| A window's header sign (an icon in a tile of the accent) | `ds::icon_tile` |
| The ground of a band saying something can't be undone or has gone (rows deleted, a production write, a process ended); one in another tone (a change waiting to be applied) | `ds::danger_band`, `ds::tone_band` |
| Text that fits (ellipsized, wrapped), a section title | `ds::text` |
| Loader and spinner (by the clock or the caller's `elapsed`; `loader_spinner` alone), empty state, tooltip pill, keys' footer, modal footer and its buttons | `ds::feedback` |
| A line of information over an area (centered at its bottom or top, a tone, a margin), and a note passing over it ("Saved": holds, fades) or staying (a failure) | `ds::info_pill` (`InfoPill`, `PassingNote`; `info_pill_moving` + `PillMotion`: its width gliding to a new text) |
| Progress (a fill's color and alpha, a track's or none, on dark, least fill, corners, whole pixels, split in parts, a sweep gliding at the caller's clock); a meter of small vertical bars | `ds::ProgressBar`, `ds::Meter` |
| Scrollbars (always this one: thumb drag; a lane of its own: `paint_lane` + `LaneLook`) | `scrollbar::{Scrollbar, EdgeScrollbar}` |
| A row wider than its room (a path, chips) scrolled sideways by the wheel, no bar: its end shown first, the hidden edges faded with a chip (`ds::scroll_hints`) | `side_scroll::SideScroll` |
| Pill tabs (icon, label, × / pin slot, in force and lit / in force / hovered) and their strip's border | `tab_strip` (`PillTab`, `pill_tab`, `strip_border`) |
| The projects sharing a window, as squares with their initials (four seen, the rest scrolled with arrows, a "+", dragged to reorder or out); what their menu offers is a module's | `project_rail::{ProjectRail, ProjectRailProvider}` |
| A resizable separator between panels | `splitter::Splitter` |
| A bar's row of small icon buttons in groups (a text's formats, its inserts), lit while on, each its tooltip | `button_row` (`ButtonRow`, `Item`) |
| A floating bar of icon buttons in an area's top-right (a preview's Editor / Split / Preview, a view's own buttons, a module's button over a file's text) | `corner_bar` (`CornerButton`, `CornerItem`, `paint`); a view's: `InTab::corner` / `corner_menu`; a module's file button (with a menu or not): `FileCornerContribution` |
| Rows a module lists in a context menu ("Open In ›", "Compare with ›"), each with its own icon or the list's | `ListedMenuItems` + `MenuList` (`ListedRow::icon`) |
| A preview offered only when asked (nothing made when its file opens) | `ViewerProvider::on_request` + `WorkbenchHost::show_preview` |
| A web page asking for an engine (the app's own, the system's, either) | `WebPage::engine` (`WebEngine`); what's here: `WorkbenchHost::web_engines()` |
| The parts every table shares: header band, a column's name and subtitle, the edges between headers (lit when held), the lines between columns, alternating rows | `table` (`header_band`, `header_cell`, `header_edge`, `header_rule`, `column_lines`, `stripe`, `HEADER_H`) |
| Every tabular listing (rows from a source, lazy, filter WHERE / ORDER, paging, resizable columns, zebra rows, a cell's icon) | `data_grid` (`GridSource`) |
| A list or a tree of rows, of any size (icons, label and detail, aligned decorations — badges, counts —, guides, folds, keys, mouse, scroll, a drop target, a row edited; only the rows in view drawn) | `list_view::ListView` + `ListSource` (titles `Row::header`, pinned rows, the current item), `tree_view::TreeView` + `TreeSource` (reveal, fold all, a filter and its field); titles holding their rows and notes (`Row::header`, `Row::note`), a row's color mark and flag, its label's own color, a dot on its icon (`icon_dot`) or before it (`lead`: a dot, a chart's swatch), the icon or a decoration under the mouse (`icon_at`, `decoration_at`: a tooltip's anchor), a row lit for what's in force (`lit`), a decoration colored (`Tinted`), a pill in a color of the user's (`Colored`: a label), an action on the row (`Decoration::Button`, found with `decoration_at`), a state's icon or spinner (`Decoration::Icon`, `Decoration::Busy`), an icon's button keeping its column even hidden (`Decoration::Ghost`), a dot (`Decoration::Dot`), a bar of a share (`Decoration::Bar`), a row tinted by a color of its own (`Row::tint`) or kept empty (`Empty`: the next ones line up), its scrollbar as a view's part (`control::ListBar`), its keys when the view routes its clicks (`control::RowsLane`: focused when a row is clicked, the keys and letters handed to `TreeView::key` / `typed` — never left to a field or a list beside; `LaneLook` for flat lists that keep Tab and take any text), a fold its owner routes itself still sliding (`TreeView::folding`, a click `click_with`, the list's too), a tree made one way said once (`tree_view::Preset` + `TreePreset`), a tree whose owner filters its rows itself by more than names (`Filter::by_owner`) and writes its field (`set_field_text`), keys compared in place while painting (`ListSource::is_key`), what a row is drawn with (`RowLook`), the rows' sizes (`ROW_HEIGHT`, `ROOMY_ROW_HEIGHT`, `INDENT`, `NARROW_INDENT`); a label cut where its kind says (`cut`: `LabelCut::FileName` in its middle, `Path`, `Start`; `file_name`) and the cut ones found (`cut_at`), a search's letters lit (`found`), a label struck through (`struck`), a detail's color (`detail_color`), a sign's badge as a decoration or an icon (`Decoration::Sign`, `RowIcon::Sign`: `ds::Sign`, a file's change `Sign::of_change` / `RowLook::change`), a checkbox on a row (`Row::check` → `ListEvent::Checked`, `check_at`; locked by a folder above it: `check_locked`), many chosen at once (`select_also`), a row revealed by its owner (`reveal`), an icon after the label (`after`, `after_at`), a dimmed icon (`dimmed`), a label quieter unless chosen (`quiet`), a name refused, red with why in a tip under its field (`set_edit_error(Some(why))`: never a toast, never in silence) and a new row's hint (`NewItem::hint`), a drop target lit from elsewhere (`set_drop_target`); options off by default: a folder folded only by its chevron (`fold_by_chevron`), before / after drops (`ListLook::reorder`), a folder opening under a drag (`spring_open`), several rows chosen (`multi`), a new row named in its place (`begin_new`), details lined up in a column (`aligned_details`), decorations yielding to the label (`label_room`), a scrollbar hidden at rest (`bar_hides`) or beside the rows, in a lane of its own (`bar_beside`), a field fitted to its row (`snug_field`), rows as cards at rest (`rest_fill`) with room between them (`row_gap`), plain rows without an icon's room (`icon_room`), rows of their own heights (`own_heights` + `Row::height`), a second line under a label (`Row::subtitle`), a name's avatar as a row's icon with a sign on its corner (`RowIcon::Avatar`, `ds::AvatarMark`), a kind's letter as its icon (`RowIcon::Glyph`) or a short word in its place (`RowIcon::Word`: a request's method) and a label in the code font (`Row::code`), rows scrolled by their owner with more above them, no bar of their own (`bar_by_owner`, `content_height`), titles that are chosen, fold with their chevron always shown and hold actions (`ListLook::headers`: `HeaderLook`), details kept apart from short labels (`detail_from`); badges right after a row's text (`Row::tags`; before its detail: `tags_first`), a subtitle in the code font (`subtitle_code`), a list at its owner's opacity (`set_opacity`) and a new list's rows appearing one after another (`appear_rows`); the card's ring says the card has the keys, the chosen row's fill says which row — `ListLook::keys_edge` (the chosen row's edge) is off unless an owner turns it on, and never under a field being renamed (plan 116: the zones move onto them one by one) |
| A tree (project tree, a remote's), every fold's chevron | `tree` (`TreeList`, `tree::chevron`, guides) |
| Moving through rows with the keys (↑ ↓, Home / End, Page Up / Down, → / ← on folders, ↵, letters jumping to a name); the row chosen, the keys had, handed on after ↵, its highlight; a row scrolled to | `row_keys` (`Rows`, `step`, `Cursor`, `scrolled_to`, `List`, `TypeAhead`, `is_row_key`, `tab_between`) |
| A tree on columns (rows with depth, folded / opened) | `tree_table::TreeTable` |
| Columns fitted to a width by priority | `columns` |
| Every chart (bars, lines, areas, points, bubbles, a pie, a histogram; hover, legend, zoom; theme colors): data prepared by `charts-model`, drawn by `charts::Chart` + `ChartLook` (`ChartParts::bare()` for a widget) | `charts` (`charts::spark::sparkline` for a cell's, a card's, a widget's: quads, no state) |
| A pane a module offers over another's tabular rows (a chart under a query's result) | `result_pane` (`ResultPaneProvider` contributed, `Lent` rows) |
| An icicle (flame graph), a ring | `icicle`, `progress_ring` |
| A metric's card | `metric_card` |
| A text to read (release notes, details: headings, paragraphs, points), its selection and its right-click menu (`ReadText::menu` / `copied`: Copy, Copy All) | `read_text` (`Block`) |
| A log's lines (Output) | `log_view` |
| A list's rows when its lines wrap (the editor, a comparison, a diff, a response): estimated at a new width (nothing read), only the lines shown wrapped for real, the top line kept in place | `wrapped::WrappedRows` |
| Tooltips (one manager; wide items show by the mouse) | `tooltip::{Tip, Tooltips}` |
| The small triangle on a floating card's edge pointing at what it's about (a tooltip's arrow, a hint's notch): whole-pixel rows, one outline with the card | `ds::notch` |
| Toasts | `toast` (a view returns `Notification`s, never draws them) |
| A hint (coach mark) or a tour pointing at a part of the window; where a part is, by an id | `hint_card` + `anchors` (a module contributes a `HintContribution` and asks `host.show_hint`, never draws it) |
| A bar whose items may not fit (an "…" menu) | `overflow` |
| A slider over stops, a color picker, a date range, a multi-line field | `slider`, `color_picker`, `date_range`, `multiline` |
| Work prepared off the UI thread for a click | `deferred::Deferred` |
| What a view is given (`set_data`) read by its type, a line per type | `Given` (`Given::of(data).on(\|x: &X\| …)`) |
| A question asked over and over while the user moves or types (a path under the mouse is a file, a destination typed is taken): answered on a worker, kept by key, bounded | `asked::Asked` |
| Everything that moves: curves (`Ease`), one movement described fluently (`Motion::from(0.).to(1.).like(look::APPEAR).delay(…)`), a target followed (`Tween`, `Spring`), an appearance (`Appear`), shows-holds-goes (`Fade`), drawing the eye (`Attention`), the motion tokens (`look::*`) — never a curve or a fade of a module's own | `anim` (`kernel::anim`, a file per idea; `docs/ui/components/anim.md`) |
| A tab tinted to draw the eye (a theme's tone, animated) | `WorkbenchHost::tint_tab` (the app's tabs: never drawn over by a module) |
| A settings form inside a panel | `form` |
| Side panels and their buttons | `tools::{window, panel}` (registered, never hard-coded) |
| A heavy view put to sleep when left alone (its slot, the orders at its poll, its menu rows, the moon, the asleep card); its module only stops and brings back what it holds | `sleep::SleepPart` + a `SleepKind` (the timer is the `sleep` module's) |
| A view showing a web page put to sleep (its picture asked, its page let go, the picture and card, woken with a page made anew) | `sleep::PageSleep` (never a copy of its states in a module) |
| A kind's "falls asleep after" settings block | `sleep::SleepSettings` (a `static`, contributed as `&'static`) |

Menus are the app's (`ViewMenuEntry`), modals and overlays the app's frame
([modals](modals.md)), the status bar the app's (below).

## Generic and agnostic: interaction goes through contracts

- **Agnostic of components, never hard-coded (asked again and again: a rule).** A feature
  that joins two parts (a chart of a table's selection, a pane over any rows) goes through
  contracts only:
  - the part that has the data gives it in a neutral form, knowing nothing of who uses it
    (the grid's selection as a `charts_model::Tabular`: `DataGrid::picked`);
  - the part that offers the feature lists what's registered and names none of it
    (`PaneHost::menu` builds "{pane}: from the selection" for every `ResultPaneProvider`);
  - the view between them only hands one to the other (`menu_command`), never names a
    pane, a module, a chart or a column;
  - a new provider (another pane kind) or a new host (another table) works without a
    line changed in the others. A `match` on another part's id, a string naming another
    module, an `if` for one kind of component: a bug, moved behind the contract.
- **How text is shown is one value, told to every view** (`ui_components::TextOptions`:
  word wrap, and what comes next as new fields): the app tells each view and panel at its
  first frame and on each change (`Placed::set_text_options`, `ToolPanel::set_text_options`);
  a view drawing text follows it with the shared helpers (`text_options::wrap_rows`,
  `char_columns`), never a setting read by itself or a wrap of its own. A view that holds
  other views (the Services panel, a console's results tab) hands the options on, to the
  ones it makes later too. A line drawn wrapped keeps its colors whole
  (`draw_code_part`), and a wrapped row's end shows the wrap's mark `↩`.
- **Code that routes doesn't name what it routes to.** Whoever passes input on (the app to
  its windows over the editor, a view to its parts, a panel to its rows) walks a list of
  parts that answer one contract — never a chain of `if self.completion… if self.dialog…
  if self.settings…`. A new part is added to the list and answers the contract; nothing
  else changes.
- **A field having the keys takes every key that types** (asked 2026-12-08): a letter, a
  digit, a sign (with ⇧ or not) typed in any field — a window's, the find bar, a panel's
  search, a view's — is text there, never a shortcut of what's around it (an image's `b`);
  the app checks it once, for all (`Workbench::typing_in_field`), and a field says it's
  focused through `wants_text`. Only ⌘ / Ctrl shortcuts pass a field.
- **One caret in the window** (asked 2026-12-10): a field draws its caret only while it has
  the keys *and* its area has the keyboard (`ViewerPaint::focused`: `typing && ctx.focused`),
  so a panel's search never blinks beside a terminal or an editor that has them; a row's name
  typed in a tree takes the keys from its filter field. A name typed in place (a new row, a
  rename) left by a click elsewhere, a drag or the keyboard going away is kept as ↵ would
  (`ListView::take_left_edit`); only Esc gives it up, an empty one makes nothing.
- **Every interaction is in the contract, not only the mouse**: a press and what follows
  it (drag, release: whoever took the press holds the pointer until it's let go), hover
  and the cursor, the wheel, the keys and the text typed (whoever has the focus), a
  selection and its copy, a tooltip, a right-click's menu. A part implements what it uses;
  the rest has defaults.
- **The windows over the editor answer `OverlaySlot`**:
  - what it answers: `click`, `drag`, `release`, `held`, `scroll`, `hover`, `key`, `text`,
    `input`, `selected_text`, `edit_command`, `paste`, `rest_deadline`,
    `press_elsewhere`… (its frames it says while it's drawn, never asked);
  - the stack is walked in `Overlay::ALL`'s order, and the editor's cards (hover,
    completion, the parameters' hint) are floating slots too;
  - what it wants of the frames it says while drawn, by its name, so a profile says whose it is.
- **A view's parts are a form's controls** (`ui_components::control`):
  - **The contract:** each part answers `Control`. The view keeps one `Controls` (who holds
    the pointer, who has the focus, what's under the mouse) and hands its parts as a list
    each time, from a `with_controls` that builds a fixed array, never a `Vec` per event.
  - **The meaning stays the view's:** a part that answered is known by its place in the
    list, or by what it wrote (`take_event`, an `action` / `answer` field). The view's own
    hit table (a rect → its action) is its meaning, not routing.
  - **Ready-made parts:**
    - fields and lists: `TextInput`, `MultilineField`, `Picker`, `DataGrid`, `ReadText`,
      `Icicle`, `changed_files::TreePart`, `date_range::RangePart`,
      `color_picker::ColorPart`;
    - bars and dividers: `Thumb` (an `EdgeScrollbar` with its offset), `ScrollThumb` (with
      a `ScrollState`), `BarThumb` (a `Scrollbar` with its own metrics), `Scrolled` (a bar
      plus the wheel over an area), `Divider` (a splitter);
    - views and wrappers: `Embedded` / `TabView` (a view inside a view), `Shown` (a part
      shown only sometimes), `Option<C>` / `Absent` (a part that may be missing),
      `OneClick`, `ReadOnly` (a field chosen and copied but never changed while `locked`).
  - **What the contract says:**
    - `press_with` carries ⇧ / ⌘;
    - `captures_keys` is a part over everything (an open list, a picker): what it doesn't
      use (keys, text, paste, commands) goes on to the focused part;
    - `keeps_tab` / `in_tab_order` give a part its own Tab, or keep it out of the Tab
      order (the view moves the focus);
    - `Controls::sticky()` keeps the focus on a press beside the parts; `hold` holds a part
      from code.
  - **Asked from `&self`:** cursor and tooltip come from the last hover
    (`Controls::cursor_at` / `tooltip_at`: the app hovers before it asks); animation and
    the next frame come from `settle`, called while painting; the selection comes from
    `selected_text_with`, the view lending its parts read-only.
  - **A field with behavior of its own** (its key set, its Tab order, a password never
    copied) is a control of its module that does exactly that. It is never a `typing`
    bool routed by hand, and never the generic field if that would change the behavior.
- **Every button is `ds::button`**, described by a `ButtonSpec`:
  - its kind: primary, danger, secondary, toolbar, ghost (transparent, lit under the
    mouse: a bar's icon, a toggle like `.*`, a link), soft (a faint fill and border),
    raised (floating over content);
  - its shape (box or round), its icon (or an `avatar`) and / or label (in its own `font`
    if given), its tone (or a color of its own: `tone_color`), `outlined`, its content
    from the left (`start`), a key, a menu's ▾, `on`, `busy` (or `busy_amount`, a spinner
    on every kind), `enabled`, `hovered` (or `hover_amount`), a hover's tone, a theme's
    colors, a fixed surface;
  - its size from `button_size` (named, never a raw number).

  Never a rounded quad, an icon and a hit drawn by hand, never a module's own
  `icon_button` helper. What the button lacks is added to it, for everyone.
- **Every search or filter field is `SearchField`**, never a pill, a ×, a caret drawn by
  hand: the same look (magnifier, × once there's text), the same keys (⌘A, ⌘X, ⌘Z,
  copy, paste) everywhere. It is a part of its view's `Controls`, so only the focused
  field shows a caret. The field the app edits for the clipboard (`input` / `input_mut`)
  is the focused one: asking for it never moves the focus from one field to another (with
  none focused, the view's default field takes it). `take_cleared` tells the
  view × emptied it.
- **A field with a button inside it** (× in a URL, Send in a chat box) is the shared field
  (`TextInputStyle`, e.g. `ds::field_style`) with room kept on its right (`trail`; `lead`
  on its left) and the shared button drawn there: never a frame drawn by hand around a
  frameless field.
- **A component's own menus are the app's**: a part embedded in a view (the data grid's
  "…" and page sizes) asks for its menu under its button (`take_menu` on the part), and
  the view hosting it hands it on from its own `Viewer::take_menu`; its rows come back as
  the view's commands.
- **Nothing generic names a module, a language or a view**: no `"php"`, `"terminal"`,
  `"database"` in the app or in components; what differs is said by whoever it belongs to
  (a field on its contribution, a default method it overrides).
- Found a chain that names its parts: it's a bug of the same kind as a hardcoded tool
  window — moved behind the contract.

## Accessibility: every component tells what it is (plan 93d)

- **A shared component describes itself where it paints**, through `ui_kit::access`, so a
  view built from components is read by the system's screen reader without a line of its
  own:
  - a control whose texts are its name (a button, a tab, a list's row, a menu row, a
    notification): `access::group(|| Described::new(role, name, rect), || paint…)`; its
    texts that say its name aren't read again, its other texts (a row's detail) are, under
    it;
  - a control whose label is drawn beside it by whoever uses it (a switch, a checkbox, a
    dropdown, a tree's fold): `access::node(|| Described::new(role, "", rect))`; it takes
    the text on its line;
  - a list's or a table's rows carry `.key(index)`, so their identities hold when their
    names change, and `.index(i)` under a parent saying `.count(n)` (`Role::List`,
    `Menu`, `Table`: "3 of 10", the rows scrolled away counted);
  - a tree's row is told whole with `tree::item(tree::Item { name, bounds, level,
    expanded, selected })`, the guard held while the row paints (its chevron then adds
    nothing); a paint too long for a closure holds `access::open(…)` the same way;
  - a field tells its text with `.lines(TextLines { lines, anchor, focus, caret })`, so the
    screen reader follows its caret; a code editor tells only the lines it shows;
  - a drawing made of letters (an avatar's initials, code tokens told otherwise):
    `access::silent`.
- **Checked by the snapshots:** `SNAPSHOT_ACCESS=1 scripts/ui-snapshots.sh record|compare`
  keeps each screen's tree as text and lists the screens whose tree changed.
- **Nothing costs while no screen reader runs:** the description is a closure, never built
  then. **Never in the tree:** a secret field's text (not even its length), an icon's id as
  a name, anything the user doesn't see.

## Scrolling (it went wrong each time: check it every time)

- **A scrollbar is wired whole, never only drawn**: `paint` with the content's height and
  the offset, `hover` (it widens), and its thumb taken and followed — `press` first in the
  view's `click` (a tab and a modal both reach `click`), then `drag` and `release` (the
  `Viewer`'s own). A bar that shows but can't be dragged is a bug.
- **A test drags its thumb** (press on the bar, drag down, the offset grew), beside the one
  for the wheel.
- **An open list takes the pointer**: while a picker or a menu is open over a view, the
  cursor is the list's (`Picker::cursor_at`: a hand on its rows, the text's in its search,
  the arrow elsewhere), never what's under it.

## Dropdowns

- **A dropdown is always the field (`ds::dropdown`) and the shared picker under it**: the
  tinted surface, a search on top once there are enough rows, the ✓ on the chosen one,
  the keys' footer (`↑ ↓ · ↵ · esc`). Never a context menu opened from a dropdown's field
  (white, no keys): a view or a panel holds a `Picker` of its own; an editor bar asks the
  app for one (`ToolbarAction::List`). Rows that act instead of choosing ("Add an
  environment…") go at the end, each with its icon.
- A context menu is for a right-click and a row's "⋮" only.
- **What a user reads can be copied**: a view showing a `ReadText` offers its menu on a
  right-click over it (`ReadText::menu`, the row told to `ReadText::copied`).

## Tables

- **One look for every table**: the header with the column's name and, under it, a muted
  subtitle (its type, its meaning); thin separators between columns; an edge dragged to
  resize, double-clicked to fit; rows alternating (odd / even) with the hover and the
  selection over them; a row clicked shows its details where the view has room (under
  the table), the table's cells cut short with `…`.
- These parts are `ui_components::table`: the data grid and the Task Manager both draw
  with them. A table that has its own structure (the Task Manager's groups, its tree, an
  operation's progress) keeps it and takes the header, the edges, the column lines and
  the stripes from there; rows that span the table (a group's header, a progress) get no
  stripe nor column lines.
- **Of the same look as the cards around it**: a table standing among cards (the Task
  Manager's) has a rounded surface without an edge, its header's top corners following it
  (`table::header_band_rounded`); its rows' hover, selection, group band and keyboard ring
  keep their small rounded corners.
- **What a row shows can be copied**: a right-click on its details offers Copy (what's
  selected), the message, the line as written.

## Menus

- **Settings before Properties**: where a menu offers both (a connection's settings, an
  entry's properties), "… Settings…" comes first and "Properties…" right after it, last in
  its group — the same in every menu.
- **Menus are the app's one component** (`ViewMenuEntry` → the context menu); what a menu
  needs that it lacks is added to it (a greyed-out row, a ✓ at the end, a color dot, a
  removal in the danger color: `RowLook`), never drawn by a module. A choice among
  several commands (a length, a mode) is one `MenuRow::Choices`: a submenu whose rows are
  the choices, a ✓ on the one in force — never a switch on each. A row shown greyed out
  is one the user should know exists but can't use here (an agent not hosted yet, one not installed); a row with no
  partner at all stays hidden (`presence`).
- **A menu under a view's own button** ("Export ▾", a card's "⋮"): the view keeps it and
  gives it to the app with `Viewer::take_menu` (the anchor and the rows) after the press or
  the command; the app shows it under the button, the row chosen coming back as a command
  (a panel: `ToolPanelAction::MenuUnder`). A host that embeds views forwards `take_menu`
  (the Services panel, `control::{Embedded, TabView}`'s `menu`).

## The status bar

- **Every item has a priority** (`StatusItem::essential` / `spare`, normal by default):
  what doesn't fit goes under `…` by it, the farthest from the corner first; items that
  belong together are `joined`. Never an item the bar draws over another.
- **An item with more to say gets a window, not more items**: the bar's
  `status_popover` (label / value rows, a row running its command, graphs, a pin), floating,
  its rows made at its paint from what's already in memory.

## Settings

- A module's settings are a `SettingsContribution`; its rows are the shared ones
  (`SettingsRow::Choices`, `Segmented`, `Slider`, `Toggle`, `Text`, `Dropdown`,
  `Actions`, `Cards`…). Many values to pick from (a level for each module): a
  `Dropdown` per row, never a text to type `a=b, c=d` into.
- A settings button that runs a command returns it from `command()`; the app runs it
  whether it's a module's or its own.
