//! `ProjectTreeView` drawn: its parts painted on the scene.

use super::*;

/// A file's icon and its color, by its name.
type FileIconOf<'a> = &'a dyn Fn(&str) -> (IconId, Rgba);

/// A folder's color by what it holds (`None`: the folders' own).
type FolderColor<'a> = &'a dyn Fn(&str) -> Option<Rgba>;

impl ProjectTreeView {
    /// `file_icon(name)` gives a file's icon and color (by language), `folder_color(name)`
    /// a folder's color by what it holds (`None`: the folders' own).
    pub fn paint(
        &self,
        tree: &mut FileTree,
        (text, scene): (&mut TextSystem, &mut Scene),
        ((icons, file_icon), folder_color): ((&Icons, FileIconOf<'_>), FolderColor<'_>),
    ) {
        let b = self.bounds;
        let s = &self.style;
        let px = |v: f32| (v * self.scale).round();
        let row_height = self.row_height();
        let inset = px(8.0);
        let font = Font::new(s.font_family.clone(), px(s.font_size));
        let ctx = ds::Ctx::new(&self.palette, self.scale);
        let frame = Frame {
            scale: self.scale,
            layout: tree_row::EntryLayout::new(self.scale, s.row_height, s.indent),
            metrics: text.metrics(&font),
            font,
            content_clip: Rect::new(
                (b.min_x(), b.min_y()),
                ((b.size.width - inset - px(6.0)).max(0.0), b.size.height),
            ),
            icons,
            file_icon,
            folder_color,
        };

        // The pills (selection, hover) span the full width; the content scrolls
        // horizontally in a separate layer, clipped before the pills' edge.
        tree.refresh_visible();
        let pending_slot = self.pending_slot(tree);
        // The rows below the input row move down by one row.
        let shift = |r: usize| r + usize::from(pending_slot.is_some_and(|(at, _)| r >= at));
        let rows = tree.rows();
        // A folder opening or closing: the rows below it slide, its new ones come out from
        // under it (plan 111e).
        let now = kernel::time::now();
        self.follow_unfold(rows, now);
        let unfold = self.unfold.get().filter(|u| u.animating(now));
        let range = TreeList::new(row_height, rows.len()).visible(self.scroll_y, b.size.height);
        let more = unfold.map_or(0, |u| u.rows());
        let range = range.start..(range.end + more).min(rows.len());
        let first = range.start;
        let visible = &rows[range];
        let origin_y = b.min_y() + self.top_padding() - self.scroll_y;
        let slid = |r: usize| unfold.map_or(0.0, |u| u.shift(r, row_height, now));
        let top_of = |i: usize| origin_y + shift(first + i) as f32 * row_height + slid(first + i);
        let pill_at = |i: usize| frame.layout.pill(b, top_of(i));
        let emerging = unfold.and_then(|u| u.emerging());
        let in_block = |i: usize| emerging.as_ref().is_some_and(|e| e.contains(&(first + i)));
        // Where the new rows show from: the top of the first of them, at rest.
        let block_clip = emerging.as_ref().and_then(|e| {
            let top = origin_y + shift(e.start) as f32 * row_height;
            Rect::new((b.min_x(), top), (b.size.width, (b.max_y() - top).max(0.0))).intersect(&b)
        });

        self.cut.borrow_mut().clear();
        self.marks.borrow_mut().clear();
        self.notes.borrow_mut().clear();
        let highlight = |pills: &mut Layer, i: usize, row: &VisibleRow| {
            if self.drop_target == Some(row.id) {
                ds::RowHighlight::new(true, false)
                    .selected_fill(s.selection)
                    .radius(DROP_RADIUS)
                    .outline(s.input_border)
                    .outline_width(DROP_OUTLINE)
                    .paint(pills, &ctx, pill_at(i));
            } else if self.is_selected(row.id) {
                tree_row::highlight(pills, pill_at(i), (s.selection, frame.layout.pill_radius()));
            } else if self.hovered == Some(row.id) {
                tree_row::highlight(pills, pill_at(i), (s.hover, frame.layout.pill_radius()));
            }
        };
        let pills = scene.push_layer(Some(b));
        pills.quad(Quad::filled(b, s.background));
        for (i, row) in visible.iter().enumerate().filter(|(i, _)| !in_block(*i)) {
            highlight(pills, i, row);
        }
        let layer = scene.push_layer(Some(frame.content_clip));
        let mut content_width: f32 = 0.0;
        let renaming = self.pending.as_ref().and_then(|p| p.renaming);
        let mut renamed_row = None;
        for (i, row) in visible.iter().enumerate().filter(|(i, _)| !in_block(*i)) {
            // The row renamed: its field instead of its name.
            if renaming == Some(row.id) {
                renamed_row = Some((top_of(i), row.depth));
                continue;
            }
            let item = tree_row::Item {
                name: tree.name(row.id),
                bounds: Rect::new((b.min_x(), top_of(i)), (b.size.width, row_height)),
                level: usize::from(row.depth),
                expanded: (tree.kind(row.id) == NodeKind::Directory)
                    .then(|| tree.is_expanded(row.id)),
                selected: self.is_selected(row.id),
            };
            let told = tree_row::item(item);
            let right = self.paint_row((layer, text), (tree, &frame), (row, top_of(i)));
            drop(told);
            content_width = content_width.max(right);
        }
        // The new rows, coming out from under their folder: drawn only below where they start.
        if let Some(clip) = block_clip {
            let pills = scene.push_layer(Some(clip));
            for (i, row) in visible.iter().enumerate().filter(|(i, _)| in_block(*i)) {
                highlight(pills, i, row);
            }
            let content = frame.content_clip.intersect(&clip);
            let layer = scene.push_layer(content.or(Some(clip)));
            for (i, row) in visible.iter().enumerate().filter(|(i, _)| in_block(*i)) {
                let right = self.paint_row((layer, text), (tree, &frame), (row, top_of(i)));
                content_width = content_width.max(right);
            }
        }
        self.content_width.set(content_width);

        if let (Some(pending), Some((at, depth))) = (&self.pending, pending_slot) {
            let top = origin_y + at as f32 * row_height;
            self.paint_pending((scene, text), (&frame, pending), (top, depth));
        }
        if let (Some(pending), Some((top, depth))) = (&self.pending, renamed_row) {
            self.paint_pending((scene, text), (&frame, pending), (top, depth));
        }
        // The scrollbar, over the rows' right padding: nothing at rest.
        let content = rows.len() as f32 * row_height + 2.0 * self.top_padding();
        self.bar.borrow_mut().paint(
            scene,
            (&self.palette, self.scale),
            (b, content, self.scroll_y),
        );
    }

    pub(super) fn paint_row(
        &self,
        (layer, text): (&mut Layer, &mut TextSystem),
        (tree, f): (&FileTree, &Frame<'_>),
        (row, top): (&VisibleRow, f32),
    ) -> f32 {
        let b = self.bounds;
        let s = &self.style;
        let (row_height, padding) = (f.layout.row_height, f.layout.padding);
        let px = |v: f32| f.px(v);
        // Indentation guides: one vertical line for each parent level.
        let left = b.min_x() - self.scroll_x;
        f.layout.guides(layer, (left, usize::from(row.depth)), (top, s.indent_guide));

        let baseline = centered_baseline(top, row_height, &f.metrics);
        let x = f.layout.x(left, usize::from(row.depth));
        // Not on disk yet (a remote project's, brought when opened): dimmed, a cloud after.
        let absent = tree.is_absent(row.id);
        let mark = mark_icon(s, tree.mark(row.id), absent);
        // What the user marked it as: an excluded entry stays, faint.
        let marked = self.path_mark(tree, row.id);
        let excluded = marked.is_some_and(|(mark, ..)| mark == PathMark::Excluded);
        let tint = marked.and_then(|(mark, ..)| mark_tint(s, mark));
        let icon_rect =
            self.paint_row_icon(layer, (tree, f), (row.id, (x, top), (absent || excluded, tint)));
        let label_x = f.layout.label_x(icon_rect);
        // On the right: what a module says of it (muted, small), when the name keeps room.
        let mut right = f.content_clip.max_x() - px(6.0);
        let tag = marked.filter(|(_, own, _)| *own).and_then(|(mark, _, found)| match found {
            // Found by the modules, not marked: said so.
            true => Some("marks.tag_library_found"),
            false => mark_tag(mark),
        });
        if let Some(tag) = tag {
            let mut small = f.font.clone();
            small.size *= 0.86;
            let shaped = text.shape_line(&i18n::t(tag), &small);
            let at = right - shaped.width;
            if at - label_x > px(90.0) {
                draw_text(layer, (&shaped, (at, baseline), tint.unwrap_or(s.muted)));
                right = at - px(10.0);
            }
        }
        if let Some(note) = tree.note(row.id) {
            let mut small = f.font.clone();
            small.size *= 0.86;
            let shaped = text.shape_line(&note.text, &small);
            let at = right - shaped.width;
            if at - label_x > px(90.0) {
                let tint = if note.warn { s.warning } else { s.muted };
                draw_text(layer, (&shaped, (at, baseline), tint));
                self.notes
                    .borrow_mut()
                    .push((Rect::new((at, top), (shaped.width, row_height)), row.id));
                right = at - px(10.0);
            }
        }
        // As much of the name as fits; the whole name on hover.
        let name = tree.name(row.id);
        let mark_room = if mark.is_some() { px(18.0) } else { 0.0 };
        let room = (right - label_x - mark_room).max(0.0);
        let fitted = ui_components::ds::ellipsize_file(text, (name, &f.font), room);
        if fitted != name {
            let shown = Rect::new((label_x, top), (room, row_height));
            self.cut.borrow_mut().push((shown, row.id));
        }
        let shaped = text.shape_line(&fitted, &f.font);
        let selected = self.is_selected(row.id);
        let color =
            if selected || row.depth == 0 { s.foreground } else { s.foreground.with_alpha(0.86) };
        let color = match tree.mark(row.id) {
            _ if absent || excluded => s.muted,
            Mark::None => color,
            Mark::Local => s.local,
            Mark::Changed => s.changed,
            Mark::Behind => color,
            Mark::Conflict => s.error,
        };
        draw_text(layer, (&shaped, (label_x, baseline), color));
        if let Some((name, tint)) = mark
            && let Some(id) = f.icons.id(name)
        {
            let size = px(12.0);
            let center = (top + (row_height - size) / 2.0).round();
            let at = Rect::new(((label_x + shaped.width + px(6.0)).round(), center), (size, size));
            draw_icon((layer, f.icons), (id, at, tint));
            let hover = Rect::new((at.min_x() - px(3.0), top), (size + px(6.0), row_height));
            self.marks.borrow_mut().push((hover, row.id));
        }
        label_x + shaped.width + self.scroll_x - b.min_x() + padding
    }

    /// A row's chevron (a directory's) and icon (dimmed when not on disk: `absent`), starting
    /// at `x`; returns where the icon is.
    pub(super) fn paint_row_icon(
        &self,
        layer: &mut Layer,
        (tree, f): (&FileTree, &Frame<'_>),
        (id, (x, top), (absent, tint)): (NodeId, (f32, f32), (bool, Option<Rgba>)),
    ) -> Rect {
        let s = &self.style;
        // A marked folder shows its mark's color whole; so it's the plain folder, not a
        // set's picture for its name (those keep their own colors).
        let marked_folder = tree.kind(id) == NodeKind::Directory && tint.is_some();
        let faint = absent && !marked_folder;
        let dim = |c: Rgba| if faint { c.with_alpha(c.a * 0.5) } else { c };
        let entry = if tree.kind(id) == NodeKind::Directory {
            let name = if marked_folder { "" } else { tree.name(id) };
            // Ours: colored by what it holds (sources, tests, libraries…).
            let color = tint.or_else(|| (f.folder_color)(name)).unwrap_or(s.folder);
            tree_row::EntryIcon::Folder { name, expanded: tree.is_expanded(id), color }
        } else {
            let (icon, color) = (f.file_icon)(tree.name(id));
            tree_row::EntryIcon::File { icon, color }
        };
        tree_row::entry_icon((layer, f.icons), (&f.layout, (x, top)), (entry, (s.muted, &dim)))
    }

    /// The input row of a new file / directory at `top`: its icon and the name field.
    pub(super) fn paint_pending(
        &self,
        (scene, text): (&mut Scene, &mut TextSystem),
        (f, pending): (&Frame<'_>, &PendingEntry),
        (top, depth): (f32, u16),
    ) {
        let b = self.bounds;
        let s = &self.style;
        let px = |v: f32| f.px(v);
        let (row_height, content_clip) = (f.layout.row_height, f.content_clip);
        let x = f.layout.x(b.min_x() - self.scroll_x, usize::from(depth));
        let icon = px(16.0);
        let chevron = px(12.0);
        let icon_rect = Rect::new(
            ((x + chevron + px(4.0)).round(), (top + (row_height - icon) / 2.0).round()),
            (icon, icon),
        );
        let name = if pending.is_dir { "folder" } else { "file" };
        let layer = scene.push_layer(Some(content_clip));
        if let Some(id) = f.icons.id(name) {
            draw_icon(
                (layer, f.icons),
                (id, icon_rect, if pending.is_dir { s.folder } else { s.muted }),
            );
        }
        let field = Rect::new(
            (icon_rect.max_x() + px(5.0), top + px(3.0)),
            (
                (content_clip.max_x() - icon_rect.max_x() - px(10.0)).max(px(40.0)),
                row_height - px(6.0),
            ),
        );
        // The shared field, fitted to a row: smaller corners, less room before the text.
        let ctx = ds::Ctx::new(&self.palette, self.scale);
        let style = TextInputStyle {
            radius: px(FIELD_RADIUS),
            padding: px(FIELD_PADDING),
            ..ds::field_style(&ctx, f.font.clone(), pending.error)
        };
        let placeholder =
            i18n::t(if pending.is_dir { "files.new_folder" } else { "files.new_file" });
        let layer = scene.push_layer(Some(field));
        pending.input.paint((layer, text), (field, true), (&placeholder, &style));
    }
}
