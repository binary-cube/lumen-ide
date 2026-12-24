//! The sources' list painted: the filter and the toolbar, the rows by list (the project's,
//! then every project's) drawn by the shared tree.

use super::*;
use crate::views::sources::rows::{RowKey, SourceRows};
use ui_components::ds::space;

/// The sources' list (logical pixels): below its field, the room it leaves above the
/// toolbar, a tool's place below the toolbar's top.
const LIST_GAP: f32 = 10.0;
const LIST_FOOT: f32 = 14.0;
const TOOL_TOP: f32 = 6.0;

impl SourcesView {
    /// The filter and the toolbar; the rows' area between them.
    pub(super) fn paint_list(&mut self, pen: &mut Pen<'_, '_>, r: Rect) -> Rect {
        let ds = pen.ds;
        let px = |v: f32| ds.px(v);
        // The filter: the app's search field (× with text, the caret while it has the keys).
        let field = Rect::new((r.min_x(), r.min_y()), (r.size.width, px(FIELD_H)));
        let focused = self.focus == Some(Field::Filter);
        let Some(editor) = &mut self.editor else { return Rect::default() };
        let placeholder = t("datasources.filter_sources");
        editor.filter.paint(
            &mut Pen { layer: pen.layer, text: pen.text, icons: pen.icons, ds },
            (field, focused),
            &placeholder,
        );
        let Some(editor) = &self.editor else { return Rect::default() };
        self.hits.push((field, Hit::Field(Field::Filter)));
        // The rows, by list.
        let toolbar =
            Rect::new((r.min_x(), r.max_y() - px(TOOLBAR_H)), (r.size.width, px(TOOLBAR_H)));
        let list = Rect::new(
            (r.min_x(), field.max_y() + px(LIST_GAP)),
            (r.size.width, toolbar.min_y() - field.max_y() - px(LIST_FOOT)),
        );
        self.list_area = list;
        // The toolbar: add, remove, duplicate, move to the other list.
        ds::Divider::across((r.min_x(), r.max_x()), toolbar.min_y()).card().paint((pen.layer, ds));
        let has = editor.current().is_some();
        let folder = editor.current_folder().is_some();
        let move_label = match editor.scope() {
            Some(Scope::Global) => t("datasources.tool_to_project"),
            _ => t("datasources.tool_to_global"),
        };
        let tools = [
            (Tool::Add, "plus", t("datasources.tool_add"), true),
            (Tool::Folder, "folder-plus", t("datasources.tool_folder"), true),
            (Tool::Remove, "minus", t("datasources.tool_remove"), has || folder),
            (Tool::Duplicate, "copy", t("datasources.tool_duplicate"), has),
            (
                Tool::Move,
                if editor.scope() == Some(Scope::Global) { "folder" } else { "globe" },
                move_label,
                has,
            ),
        ];
        let size = px(button_size::LARGE);
        let mut x = r.min_x();
        let mid = toolbar.min_y() + px(TOOL_TOP) + size / 2.0;
        for (tool, icon, tip, enabled) in tools {
            let button = Rect::new((x, (mid - size / 2.0).round()), (size, size));
            let hovered = self.hover == Some(Hit::Tool(tool))
                || (tool == Tool::Add && self.popup == Some(Choice::AddDriver));
            let spec =
                ButtonSpec::new(ButtonKind::Ghost).icon(icon).enabled(enabled).hovered(hovered);
            ds::button(
                &mut Pen { layer: pen.layer, text: pen.text, icons: pen.icons, ds },
                button,
                spec,
            );
            if enabled {
                self.hits.push((button, Hit::Tool(tool)));
            }
            self.tips.push((button, tip));
            if tool == Tool::Add {
                self.anchors.insert(Choice::AddDriver, button);
            }
            x += size + px(space::XS);
        }
        list
    }

    /// The rows, by list (the project's, then every project's) and folder, in `list` (the
    /// shared tree: see `super::super::rows`); then the window's hits on them, for its menus.
    pub(super) fn paint_rows(&mut self, pen: &mut ScenePen<'_, '_>, list: Rect) {
        self.fresh_rows();
        let Some(editor) = &self.editor else { return };
        let look =
            Some(ui_components::list_view::RowLook { icons: pen.icons, palette: pen.ds.palette });
        let (stamp, rows) = (self.rows.0, &self.rows.1);
        let source = SourceRows::new(editor, ((stamp, rows), &self.texts), look);
        match super::super::rows::chosen(editor) {
            Some(key) if self.tree.list().chosen() != Some(&key) => {
                self.tree.list_mut().choose(key);
            }
            None => self.tree.list_mut().cursor_mut().forget(),
            Some(_) => {}
        }
        // The rows have the keys while nothing or the filter does (the arrows are theirs).
        let keyed = self.focus.is_none() || self.focus == Some(Field::Filter);
        self.tree.follow_focus(keyed);
        self.tree.paint(pen, (list, &source));
        for &(rect, _) in self.tree.list().drawn() {
            let hit = match self.tree.key_at(rect.center(), &source) {
                Some(RowKey::Section(scope)) => Hit::Section(scope),
                Some(RowKey::Folder(id)) => Hit::Folder(id, false),
                Some(RowKey::Source(id)) => {
                    let Some(at) = editor.entries.iter().position(|e| e.source.id == id) else {
                        continue;
                    };
                    Hit::Row(at)
                }
                Some(RowKey::Empty(_)) | None => continue,
            };
            self.hits.push((rect, hit));
        }
    }
}
