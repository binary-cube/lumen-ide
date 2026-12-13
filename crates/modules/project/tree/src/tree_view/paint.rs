//! `ProjectTreeView` drawn: its ground, then the shared tree over the rows (their icons and
//! colors given only here).

use icons::Icons;
use render_api::{Quad, Scene};
use text_layout::TextSystem;
use ui_components::ds;
use workspace::FileTree;

use super::ProjectTreeView;
use super::rows::{FileIconOf, FileRows, FolderColor};

impl ProjectTreeView {
    /// `file_icon(name)` gives a file's icon and color (by language), `folder_color(name)`
    /// a folder's color by what it holds (`None`: the folders' own).
    pub fn paint(
        &mut self,
        tree: &mut FileTree,
        (text, scene): (&mut TextSystem, &mut Scene),
        ((icons, file_icon), folder_color): ((&Icons, FileIconOf<'_>), FolderColor<'_>),
    ) {
        tree.refresh_visible();
        let b = self.bounds;
        scene.push_layer(Some(b)).quad(Quad::filled(b, self.style.background));
        if self.file_icon.is_none() {
            self.file_icon = icons.id("file");
        }
        let error = self.pending.as_ref().and_then(|p| p.error.as_deref());
        if self.nodes.list().edit_error() != error {
            let error = error.map(str::to_owned);
            self.nodes.list_mut().set_edit_error(error);
        }
        let area = self.rows_area();
        let ctx = ds::Ctx::new(&self.palette, self.scale);
        let rows = FileRows {
            tree,
            marking: &self.marking,
            texts: &self.texts,
            style: &self.style,
            look: Some((icons, file_icon, folder_color)),
        };
        let mut pen = ds::ScenePen { scene, text, icons, ds: &ctx };
        self.nodes.paint(&mut pen, (area, &rows));
    }
}
