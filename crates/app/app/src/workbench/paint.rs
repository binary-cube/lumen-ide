//! Painting the screen and the editor groups.

mod groups;
mod keyed;
mod marks;
mod panels;
use super::*;
use ui_workbench::Painter;

impl Workbench {
    /// Everything into `scene` (the snapshots', the tests').
    #[cfg_attr(not(any(test, feature = "snapshot")), allow(dead_code))]
    pub fn paint(&mut self, text: &mut TextSystem, scene: &mut Scene) {
        self.paint_with_floating(text, scene, None);
    }

    /// [`Self::paint`], what floats (the overlays, the tooltips) drawn into `floating` when
    /// given: the window's layer over the pages, drawn over them. What the parts drawn wished
    /// (their own frames) is kept for [`Self::each_frame_asker`].
    pub fn paint_with_floating(
        &mut self,
        text: &mut TextSystem,
        scene: &mut Scene,
        mut floating: Option<&mut Scene>,
    ) {
        // The disk answered about the links' candidates: the link under the mouse shown.
        self.follow_link_answers(text);
        // The carets drawn ask for their blink's frames only while this window has the keys
        // (told for this paint, then back to the default).
        ui_kit::caret::set_still(!self.window_focused());
        self.paint_parts(text, scene, floating.as_deref_mut());
        ui_kit::caret::set_still(false);
        let mut wish = scene.frame_wish();
        if let Some(floating) = floating {
            wish.join(&floating.frame_wish());
        }
        // The app's own clocks, said like any part's: a hover card after the mouse rests, an
        // autosave, a language server's grace, a while without input — a redraw when each is
        // due, by its name (never a movement, nothing polled for it, even overdue).
        let clocks = [
            ("hover", self.hover_deadline()),
            ("autosave", self.autosave_deadline()),
            ("served", self.served_deadline()),
            ("idle", self.idle_deadline()),
        ];
        for (by, at) in clocks {
            if let Some(at) = at {
                wish.redraw(at, by);
            }
        }
        self.painted.wish = wish;
        self.painted.at = Some(kernel::time::now());
    }

    /// What a part drawn after the window's own wished (the diagnostic overlay's tooltip),
    /// joined to theirs.
    pub fn join_wish(&mut self, wish: render_api::FrameWish) {
        self.painted.wish.join(&wish);
    }

    /// The frames the last frame's parts wished for later (a scrollbar's hold ending, a row
    /// rested on), each by its name: those wished for now, while drawing, are movements
    /// ([`Self::each_frame_asker`]), never scheduled here.
    pub fn later_wishes(&self) -> impl Iterator<Item = (&'static str, std::time::Instant)> + '_ {
        self.later_told().map(|w| (w.by, w.at))
    }

    /// The wishes for later with their kinds: a redraw only (a blink, a clock), whatever its
    /// time, or a part's wish after the paint's end.
    fn later_told(&self) -> impl Iterator<Item = render_api::Wished> + '_ {
        let painted = self.painted.at;
        self.painted.wish.told().filter(move |w| w.redraw || painted.is_some_and(|p| w.at > p))
    }

    /// When a part waiting on something wished its frame for later (a save due after typing, a
    /// row rested on): the views are polled then for what it brings. A redraw only (a blink,
    /// a clock) polls nothing.
    pub fn poll_due(&self) -> Option<std::time::Instant> {
        self.later_told().filter(|w| !w.redraw).map(|w| w.at).min()
    }

    /// A side panel narrower than its header needs (a width kept from before, its title known
    /// since the last frame): laid out again, wide enough — once for each width they need (a
    /// window too narrow to give it isn't laid out again at every frame). A dock opening or
    /// closing: the editors' room follows it at each frame.
    fn fit_side_headers(&mut self) {
        let needs: Vec<f32> = self.tools.sides.iter().map(|s| s.header.min_width()).collect();
        let narrow = self
            .tools
            .sides
            .iter()
            .any(|side| side.header.min_width() * self.scale > side.bounds.size.width + 0.5);
        if narrow && needs != self.memos.header_widths {
            self.memos.header_widths = needs;
            self.layout();
        } else if self.tools.reveal.moved() {
            // A dock opening or closing: the editors' room follows it at each frame.
            self.layout();
        }
    }

    /// What's over the whole window, bottom up: the overlays (the stack's order, the one input
    /// follows), a tab being dragged (its pill, where it would go: an editor's or a bottom
    /// window's, over the side panels, the separators, the pages), and the tooltips.
    fn paint_over_window(&mut self, text: &mut TextSystem, top: &mut Scene) {
        for o in Overlay::ALL.into_iter().rev() {
            o.slot().paint(self, text, top);
        }
        self.paint_tab_drag(text, top);
        self.paint_tool_tab_drop(text, top);
        self.paint_side_drop(text, top);
        let window = Rect::new((0.0, 0.0), (self.size.width as f32, self.size.height as f32));
        let ds = ui_workbench::ds::Ctx::new(&self.palette, self.scale);
        let icons = &self.look.icons;
        let mut pen = ui_workbench::ds::ScenePen { scene: top, text, icons, ds: &ds };
        self.tools.rail.paint_dragged(&mut pen);
        self.tips.tooltips.paint(&mut pen, window);
    }

    /// A view drawing the whole window (a full-window scene): nothing under it is drawn.
    fn paint_covered(&mut self, text: &mut TextSystem, scene: &mut Scene) {
        // The theme's effects too: suspended until it closes.
        self.suspend_theme_decorations();
        // Only what's over it (a toast, a dialog it asked for): the settings, About or
        // the projects under it aren't drawn either.
        let at = Overlay::ALL.iter().position(|o| *o == Overlay::ModalView).unwrap_or(0);
        for o in Overlay::ALL[..=at].iter().rev() {
            o.slot().paint(self, text, scene);
        }
        self.save_session_soon();
    }

    /// The editors' groups (or the empty screen, nothing open), where the active tab is said
    /// (a hint points at it), and the tab a hint is about (by its name, only while one is
    /// shown: in whichever group).
    fn paint_editors(&mut self, text: &mut TextSystem, scene: &mut Scene) {
        if self.tabs.is_empty() && self.editors.groups.len() <= 1 {
            self.paint_empty_state(text, scene);
        } else {
            self.paint_groups(text, scene);
        }
        if let Some(tab) = self.tab_strip.bar.visible_tab_rect(self.active) {
            ui_workbench::anchors::report(workbench_model::hints::ANCHOR_ACTIVE_TAB, tab);
        }
        self.report_hint_tab();
    }

    fn paint_parts(
        &mut self,
        text: &mut TextSystem,
        scene: &mut Scene,
        floating: Option<&mut Scene>,
    ) {
        // This window's caret (its theme's: windows can have different ones).
        ui_kit::caret::configure(self.caret_look());
        // What this frame draws says where it is (a hint points at it).
        ui_workbench::anchors::begin();
        // The installed PHP (…) found in the background since: the levels take it.
        self.refresh_levels_if_warmed();
        self.paint_phases.mark("levels");
        self.sync_before_paint(text);
        self.fit_side_headers();
        // The views told whether they're visible (the Task Manager samples only then).
        self.sync_shown();
        self.sync_text_options();
        self.paint_phases.mark("shown");
        // A view drawing the whole window (a full-window scene): nothing under it is drawn.
        if self.modal_view_covers() {
            self.paint_covered(text, scene);
            return;
        }
        // What a module asks of the region being worked in (Focus mode): the theme's
        // effects stand still meanwhile, if it says so.
        // A dock opening or closing, a tab's tint changing in sight: their frames, asked while
        // they're drawn.
        let now = kernel::time::now();
        if self.tools.reveal.animating() {
            scene.want_frame(now, "docks");
        }
        if self.tints_moving_in_sight() {
            scene.want_frame(now, "tab-tints");
        }
        let emphasis = self.emphasis_request();
        self.chrome.decorations.paused = emphasis.is_some_and(|e| e.pause_effects);
        let keyboard_in_overlay = self.paint_frame(text, scene);
        self.paint_phases.mark("frame");
        self.paint_editors(text, scene);
        self.paint_phases.mark("editors");
        self.paint_side_panels(text, scene, keyboard_in_overlay);
        self.paint_phases.mark("side_panels");
        if self.tool_window_shown() {
            let first = scene.layers().len();
            self.paint_tool_window(text, scene);
            let all = self.tools.bottom_bounds;
            if let Some(shown) = self.tools.reveal.clip(tools::reveal::Side::Bottom, all) {
                scene.clip_from(first, shown);
            }
        }
        self.paint_phases.mark("tool_window");
        // The one card having the keyboard outlined, over every area, under what floats.
        self.paint_keyed_card(scene);
        self.paint_splitters(scene);
        self.paint_status(text, scene);
        self.paint_phases.mark("status");
        let ds = ui_workbench::ds::Ctx::new(&self.palette, self.scale);
        let mut pen = ui_workbench::ds::ScenePen { scene, text, icons: &self.look.icons, ds: &ds };
        self.completion.popup.paint(&mut pen);
        self.paint_top_bar(text, scene);
        self.paint_phases.mark("top_bar");
        // The pages a window is open over: their pictures in their place, under it.
        self.paint_page_pictures(scene);
        // The content muted but where the work is; the overlays over it never are.
        self.emphasize(scene, emphasis);
        // The overlays, bottom up: the stack's order, the one input follows — on the layer
        // over the pages when there's one.
        self.window_state.overlays_floating = floating.is_some();
        let top = match floating {
            Some(floating) => floating,
            None => scene,
        };
        self.paint_over_window(text, top);
        self.save_session_soon();
        self.release_unseen_syntax();
        self.paint_phases.mark("overlays");
    }

    /// The tab the shown hint is about (its identity), reported as an anchor where it's
    /// drawn in sight — in the current group or another; nothing while no hint is about one.
    fn report_hint_tab(&self) {
        let Some(id) = self.cards.hint.tab else { return };
        let at = |tabs: &[Tab], bar: &TabBar| {
            tabs.iter().position(|t| t.id == id).and_then(|i| bar.visible_tab_rect(i))
        };
        let other = || {
            self.editors
                .groups
                .iter()
                .enumerate()
                .filter(|(g, _)| *g != self.editors.current)
                .find_map(|(_, group)| at(&group.tabs, &group.tab_bar))
        };
        if let Some(rect) = at(&self.tabs, &self.tab_strip.bar).or_else(other) {
            ui_workbench::anchors::report_identified(workbench_model::hints::ANCHOR_TAB, id, rect);
        }
    }

    /// What must be up to date before a frame: a pending jump, the syntax, the version
    /// control, the symbols, the hover, the index and the side panels.
    fn sync_before_paint(&mut self, text: &mut TextSystem) {
        if let Some((line, column)) = self.going_to.line.take() {
            self.goto_position(text, line as usize, column as usize);
        }
        self.go_to_pending_place(text);
        self.paint_phases.mark("jump");
        self.poll_insight();
        self.paint_phases.mark("insight");
        self.show_waited_actions();
        self.run_chosen_action(text);
        self.paint_phases.mark("actions");
        self.sync_syntax();
        self.paint_phases.mark("syntax");
        self.sync_decorations();
        self.paint_phases.mark("decorations");
        self.poll_symbols();
        self.paint_phases.mark("symbols");
        // The project's files as its language servers should have them, and what they said.
        self.announce_documents();
        self.paint_phases.mark("announce");
        // The files open outside the project heard on their own.
        self.watch_outside_files();
        self.use_server_answers(text);
        self.paint_phases.mark("server_answers");
        self.refresh_assisted_completion(text);
        self.paint_phases.mark("completion");
        self.resolve_code_hover();
        self.paint_phases.mark("hover");
        self.release_idle_index();
        self.paint_phases.mark("idle_index");
        self.refresh_symbols_after_parse();
        self.paint_phases.mark("symbols_after_parse");
        self.sync_side_panel();
        self.paint_phases.mark("side_panel_sync");
    }

    /// The window's frame: the tint, the tool strips and the editor's card. Returns whether
    /// a modal / an overlay's field has the keyboard.
    fn paint_frame(&mut self, text: &mut TextSystem, scene: &mut Scene) -> bool {
        let window = Rect::new((0.0, 0.0), (self.size.width as f32, self.size.height as f32));
        let name = self
            .project
            .as_ref()
            .and_then(|p| p.root_path().file_name())
            .map(|n| n.to_string_lossy());
        self.chrome.tint.paint((window, name.as_deref(), self.scale), (scene, &self.palette));
        self.sync_rail();
        // The theme's decorations: over the window's background, behind everything else.
        self.paint_theme_decorations(scene);
        let palette = &self.palette;
        // The registered tool windows: at the bottom of the left strip (Git last, in its
        // corner);
        // on the right strip.
        let mut buttons: Vec<ToolButton> = self
            .docked(ui_workbench::Dock::Left)
            .iter()
            // The projects' squares stand in its place: the one on screen shows it.
            .filter(|t| !(self.tools.rail.is_shown() && t.id() == PROJECT_TOOL))
            .map(|t| self.tool_button_of(t, false))
            .collect();
        buttons.extend(
            self.docked(ui_workbench::Dock::Bottom).iter().map(|t| self.tool_button_of(t, true)),
        );
        self.tools.strip.paint(&buttons, Painter { text, scene, palette, icons: &self.look.icons });
        let ds = ui_workbench::ds::Ctx::new(palette, self.scale);
        let icons = &self.look.icons;
        self.tools.rail.paint(&mut ui_workbench::ds::ScenePen { scene, text, icons, ds: &ds });
        // The right strip: its top group, then those asking for its bottom (the Task Manager).
        let panels: Vec<ToolButton> = self
            .docked(ui_workbench::Dock::Right)
            .iter()
            .map(|t| self.tool_button_of(t, t.strip_end()))
            .collect();
        self.tools
            .right_strip
            .paint(&panels, Painter { text, scene, palette, icons: &self.look.icons });
        let keyboard_in_overlay = self.keyboard_in_overlay();
        let card = scene.push_layer(None);
        let line = self.scale.round().max(1.0);
        // Effects shown behind the editor too: its card lets them through, faintly.
        let editor_alpha = self.chrome.decorations.glass.and_then(|g| g.editor).unwrap_or(1.0);
        card.quad(
            Quad::filled(self.card, palette.editor_background.with_alpha(editor_alpha))
                .rounded((CARD_RADIUS * self.scale).round())
                .bordered(line, palette.card_border),
        );
        keyboard_in_overlay
    }

    /// The separators between the editor's card and the side panels / the bottom window:
    /// after all of them, their handles reaching into both sides.
    fn paint_splitters(&self, scene: &mut Scene) {
        // The left panel's separator (the project panel, or one in its place).
        if self.tools.side_on(ui_workbench::Dock::Left).is_some() {
            self.tools.splitter.paint(scene);
        }
        if self.tools.side_on(ui_workbench::Dock::Right).is_some() {
            self.tools.side_splitter.paint(scene);
        }
        if self.tool_window_shown() || self.tools.bottom_panel().is_some() {
            self.tools.terminal_splitter.paint(scene);
        }
    }

    /// The editor groups: the unfocused ones (with their state swapped in temporarily),
    /// then the current one and the dividers (a tab being dragged: over everything, last).
    fn paint_groups(&mut self, text: &mut TextSystem, scene: &mut Scene) {
        for g in 0..self.editors.groups.len() {
            if g != self.editors.current {
                self.swap_group(g);
                self.sync_mirrors(g);
                self.sync_syntax();
                self.sync_decorations();
                self.paint_group(text, scene, false);
                self.swap_group(g);
            }
        }
        self.paint_group(text, scene, true);
        // The editor's card: what its views drew past its bottom corners cut back (the top
        // ones are the tabs' header, the app's, under the window's tint).
        let card = self.card;
        self.round_card_corners(scene, card, card.min_y() + card.size.height / 2.0);
        self.paint_group_dividers(scene);
    }

    // ─── The empty screen ───
}

/// The longest line looked at for a color (bytes): longer ones are data, not styles.
const SWATCH_LINE: usize = 2000;

/// The colors written on the tab's visible lines (`visible`): the first literal of each
/// line (lines over 2000 bytes are skipped), in the language at its first character.
fn find_swatches(
    support: &LanguageSupport,
    tab: &Tab,
    visible: &std::ops::Range<usize>,
) -> Swatches {
    let mut found = Swatches::default();
    let Some(provider) = support.colors.first() else { return found };
    let buffer = tab.doc.buffer();
    let first = buffer.line_of(visible.start.min(buffer.len()));
    let last = buffer.line_of(visible.end.min(buffer.len()));
    for line in first..=last {
        // Its length from the index first: a long line (a minified file's) is never copied.
        if buffer.line_len(line) > SWATCH_LINE {
            continue;
        }
        let start = buffer.line_start(line);
        let source = buffer.slice(start..buffer.line_end(line));
        let indent = source.len() - source.trim_start().len();
        let language = tab.syntax.snapshot().map_or_else(
            || tab.syntax.language().clone(),
            |s| s.language_at(start + indent).clone(),
        );
        if let Some(mut literal) = provider.find(language.as_str(), &source).into_iter().next() {
            found.lines.push((line as u32, literal.color));
            literal.range = start + literal.range.start..start + literal.range.end;
            found.literals.push(literal);
        }
    }
    found
}

/// "Unused element", with the name as the code fragment.
fn unused_message(u: &code_intelligence::Unused) -> (String, Option<String>) {
    (i18n::t(&format!("unused.{}", u.kind)), Some(u.name.clone()))
}

/// "Unknown class", "Too few arguments: 2 required, 1 given", with what it's about as the
/// code fragment.
fn problem_message(p: &code_intelligence::Problem) -> (String, Option<String>) {
    let key = format!("problem.{}", p.kind);
    let message = match p.arguments {
        Some((expected, given)) => tr!(&key, expected = expected as i64, given = given as i64),
        None => i18n::t(&key),
    };
    (message, Some(p.name.clone()))
}

/// "Deprecated element", with the name as the code fragment.
fn deprecated_message(d: &code_intelligence::Deprecated) -> (String, Option<String>) {
    (i18n::t(&format!("deprecated.{}", d.kind)), Some(d.name.clone()))
}

/// "Match expressions require PHP 8.0", with the construct as code (`match`, `??`,
/// `str_contains()`) when it has one.
fn level_message(issue: &code_intelligence::LevelIssue) -> (String, Option<String>) {
    let code = issue.code.clone();
    // Removed or deprecated by the level: its own message (`level.removed_class`…).
    if issue.feature.starts_with("removed_") || issue.is_warning() {
        let name = issue.name.clone().unwrap_or_default();
        let key = format!("level.{}", issue.feature);
        return (i18n::tr!(&key, name = name, version = issue.since), code);
    }
    let feature = i18n::t(&format!("level.feature.{}", issue.feature));
    (i18n::tr!("level.requires", feature = feature, version = issue.since), code)
}

/// Tab `tab`'s icon: the one its view asks for (an agent's session: the agent's), else its
/// file's (`file`), or the one its bar names (a console's driver's: a server's) in the muted
/// text's color.
fn tab_icon(
    file: (IconId, Rgba),
    tab: &Tab,
    (icons, palette): (&Icons, &Palette),
) -> (IconId, Rgba) {
    if let Some(id) =
        tab.viewer.as_ref().and_then(|v| v.viewer.tab_icon()).and_then(|i| icons.id(i))
    {
        return (id, palette.text_muted);
    }
    tab.toolbar
        .as_ref()
        .and_then(|t| t.bar.icon())
        .and_then(|name| icons.id(name))
        .map_or(file, |id| (id, palette.text_muted))
}

/// A file that isn't the open project's (dropped in, opened from elsewhere); with no project
/// open, or a tab that isn't a file, nothing is.
pub(super) fn outside_project(path: &std::path::Path, root: Option<&std::path::Path>) -> bool {
    root.is_some_and(|root| !path.starts_with(root)) && !super::files::disk::is_virtual(path)
}
