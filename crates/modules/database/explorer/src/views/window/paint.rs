//! The "Database" window drawn: the filter field, then the tree's rows, drawn by the shared
//! tree (`super::nodes`: the project tree's row height, indentation, chevrons, guides,
//! highlights and folds sliding).

use kernel::Rgba;
use render_api::Quad;
use ui_components::ds::Pen;
use ui_components::ds::ScenePen;
use ui_components::ds::{self, Ctx};
use ui_components::{Palette, ViewerPaint};

use super::nodes::NodeRows;
use super::{DatabaseWindow, FIELD_HEIGHT, FIELD_TOP, LIST_TOP, PADDING};
use crate::catalog::Listed;
use crate::tree::{Group, NodeKey, Row, RowKind};
use kernel::Rect;

/// A row's icon and its color (`source`: its source's icon and tone).
pub(super) fn icon_of(
    row: &Row,
    source: (&'static str, database::IconTone),
    p: &Palette,
) -> (&'static str, Rgba) {
    match &row.kind {
        RowKind::Folder => ("folder", p.folder_icon),
        RowKind::Source => {
            (source.0, crate::engine_icon::color((source.0, source.1), (p, p.accent)))
        }
        RowKind::Database => ("database", p.text_muted),
        RowKind::Schema => ("schema", p.text_muted),
        RowKind::Group(Group::Tables) | RowKind::Group(Group::Views) | RowKind::Part(_) => {
            ("folder", p.folder_icon)
        }
        RowKind::Table(database::TableKind::Table) => ("table", p.accent),
        RowKind::Table(database::TableKind::View) => ("view", p.vcs_modified),
        RowKind::Column { key: true, .. } => ("key", p.warning),
        RowKind::Column { foreign: true, .. } => ("key-foreign", p.accent),
        RowKind::Column { .. } => ("column", p.text_muted),
        RowKind::Index { unique: true } => ("index-unique", p.text_muted),
        RowKind::Index { unique: false } => ("index", p.text_muted),
        RowKind::Key => ("key-foreign", p.text_muted),
        RowKind::Loading => ("clock", p.text_muted),
        RowKind::Error => ("alert", p.danger),
        RowKind::Hint => ("alert", p.warning),
    }
}

/// The mark a source's session puts on its icon: green while open, red after it failed to
/// open; none while closed.
pub(super) fn link_color(link: crate::tree::Link, p: &Palette) -> Option<Rgba> {
    match link {
        crate::tree::Link::Closed => None,
        crate::tree::Link::Open => Some(p.vcs_added),
        crate::tree::Link::Failed => Some(p.danger),
    }
}

impl DatabaseWindow {
    /// What row `row`'s icon stands for (a key, a foreign key and where it points, an
    /// index, a table or a view, a source's driver); `None`: nothing more than its name.
    pub(super) fn icon_tip(&self, row: &Row) -> Option<String> {
        let t = i18n::t;
        Some(match (&row.kind, &row.key) {
            (RowKind::Source, NodeKey::Source(id)) => {
                let source = self.tree.source(*id)?;
                let key = match source.link {
                    crate::tree::Link::Closed => "datasources.tip_source",
                    crate::tree::Link::Open => "datasources.tip_source_open",
                    crate::tree::Link::Failed => "datasources.tip_source_failed",
                };
                i18n::tr!(key, driver = source.driver_name.as_str())
            }
            (RowKind::Schema, _) => t("datasources.tip_schema"),
            (RowKind::Table(database::TableKind::Table), _) => t("datasources.tip_table"),
            (RowKind::Table(database::TableKind::View), _) => t("datasources.tip_view"),
            (RowKind::Column { key: true, .. }, _) => t("datasources.tip_primary"),
            (RowKind::Column { foreign: true, .. }, NodeKey::Column(id, table, column)) => {
                let target = self.tree.structure(*id, table).and_then(|s| {
                    let key = s.foreign_keys.iter().find(|k| k.columns.contains(column))?;
                    let at = key.columns.iter().position(|c| c == column)?;
                    let to = key.references.get(at).map_or("", String::as_str);
                    Some(format!("{}.{to}", key.table))
                });
                match target {
                    Some(target) => {
                        i18n::tr!("datasources.tip_foreign_to", target = target.as_str())
                    }
                    None => t("datasources.tip_foreign"),
                }
            }
            (RowKind::Column { .. }, _) => t("datasources.tip_column"),
            (RowKind::Index { unique: true }, _) => t("datasources.tip_unique_index"),
            (RowKind::Index { unique: false }, _) => t("datasources.tip_index"),
            (RowKind::Key, _) => t("datasources.tip_foreign"),
            _ => return None,
        })
    }

    pub(super) fn paint_window(&mut self, ctx: ViewerPaint<'_>) {
        let ds = Ctx::new(ctx.palette, ctx.scale);
        let p = ctx.palette;
        let px = |v: f32| ds.px(v);
        let b = ctx.bounds;
        self.bounds = b;
        self.scale = ctx.scale;
        let base = ctx.scene.push_layer(Some(b));
        base.quad(Quad::filled(b, p.sidebar_background));
        let inset = px(PADDING);
        self.field = Rect::new(
            (b.min_x() + inset, b.min_y() + px(FIELD_TOP)),
            ((b.size.width - 2.0 * inset).max(0.0), px(FIELD_HEIGHT)),
        );
        self.paint_field(
            &mut Pen { layer: base, text: ctx.text, icons: ctx.icons, ds: &ds },
            ctx.focused,
        );
        let top = b.min_y() + px(LIST_TOP);
        self.list = Rect::new((b.min_x(), top), (b.size.width, (b.max_y() - top).max(0.0)));
        if self.rows.is_empty() {
            self.paint_empty(&mut Pen { layer: base, text: ctx.text, icons: ctx.icons, ds: &ds });
            return;
        }
        // The rows have the keys while the window has them and the filter doesn't.
        self.nodes.follow_focus(ctx.focused && !self.typing());
        self.sync_choice();
        let source = NodeRows {
            tree: &self.tree,
            rows: &self.rows,
            texts: &self.texts,
            look: Some(ui_components::list_view::RowLook { icons: ctx.icons, palette: p }),
            generation: self.generation,
        };
        let pen = &mut ScenePen { scene: ctx.scene, text: ctx.text, icons: ctx.icons, ds: &ds };
        self.nodes.paint(pen, (self.list, &source));
    }

    /// The filter: the app's search field (the magnifier, its text or placeholder, × with
    /// text, the caret while it has the keys).
    fn paint_field(&mut self, pen: &mut Pen<'_, '_>, focused: bool) {
        let Pen { layer, text, icons, ds } = pen.lend();
        let f = self.field;
        if f.size.width <= 0.0 {
            return;
        }
        let typing = self.typing() && focused;
        let placeholder = i18n::t("datasources.filter");
        self.filter.paint(&mut Pen { layer, text, icons, ds }, (f, typing), &placeholder);
    }

    /// No rows: the lists being read, or no source yet (how to add one).
    fn paint_empty(&self, pen: &mut Pen<'_, '_>) {
        let Pen { layer, text, icons, ds } = pen.lend();
        let loading = self
            .sessions
            .as_ref()
            .is_some_and(|s| s.catalog().list(database::Scope::Project) == Listed::Loading);
        let area = Rect::new(
            (self.list.min_x(), self.list.min_y()),
            (self.list.size.width, (self.list.size.height * 0.6).max(0.0)),
        );
        if !self.filter.text().trim().is_empty() {
            ds::empty_state(
                &mut Pen { layer, text, icons, ds },
                area,
                (&i18n::t("datasources.no_match"), None),
            );
        } else if loading {
            ds::empty_state(
                &mut Pen { layer, text, icons, ds },
                area,
                (&i18n::t("datasources.loading"), None),
            );
        } else {
            ds::empty_state(
                &mut Pen { layer, text, icons, ds },
                area,
                (&i18n::t("datasources.empty"), Some(&i18n::t("datasources.empty_hint"))),
            );
        }
    }
}
