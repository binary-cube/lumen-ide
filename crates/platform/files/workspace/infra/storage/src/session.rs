//! `<project dir>/session.toml`: the TOML adapter for [`SessionStore`] (the sizes the user
//! dragged in a `[sizes]` table: `"dock.bottom" = 360.0`).

use std::io;
use std::path::{Path, PathBuf};

use workbench_model::{SavedGroup, SavedTab, SavedToolWindow, SavedView, Session, SessionStore};

use crate::write_project_file;

/// Sessions in `<project>/<project dir>/session.toml`.
#[derive(Debug, Default, Clone, Copy)]
pub struct TomlSessionStore;

fn file(root: &Path) -> PathBuf {
    kernel::paths::project_data(root).join("session.toml")
}

impl SessionStore for TomlSessionStore {
    fn save(&self, root: &Path, session: &Session) -> io::Result<()> {
        let s = session;
        let mut table = toml::Table::new();
        table.insert("group".into(), toml::Value::Integer(s.group as i64));
        table.insert("split".into(), toml::Value::String(s.split.clone()));
        table.insert("zoom".into(), toml::Value::Float(f64::from(s.zoom)));
        if let Some(theme) = &s.theme {
            table.insert("theme".into(), toml::Value::String(theme.clone()));
        }
        let groups = s.groups.iter().map(group_value).collect();
        table.insert("groups".into(), toml::Value::Array(groups));
        let windows = s.tool_windows.iter().map(tool_window_value).collect();
        table.insert("tool_windows".into(), toml::Value::Array(windows));
        if let Some(bottom) = &s.bottom {
            table.insert("bottom".into(), toml::Value::String(bottom.clone()));
        }
        if !s.panels.is_empty() {
            let panels: toml::Table = s
                .panels
                .iter()
                .map(|(id, memento)| (id.clone(), toml::Value::String(memento.clone())))
                .collect();
            table.insert("panels".into(), toml::Value::Table(panels));
        }
        if !s.sizes.is_empty() {
            let sizes: toml::Table = s
                .sizes
                .iter()
                .map(|(key, size)| (key.clone(), toml::Value::Float(f64::from(*size))))
                .collect();
            table.insert("sizes".into(), toml::Value::Table(sizes));
        }
        let text =
            toml::to_string(&table).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        write_project_file(root, &file(root), &text)
    }

    fn load(&self, root: &Path) -> Option<Session> {
        let text = std::fs::read_to_string(file(root)).ok()?;
        let table: toml::Table = text.parse().ok()?;
        let groups = table.get("groups")?.as_array()?.iter().filter_map(saved_group).collect();
        let mut tool_windows: Vec<SavedToolWindow> = table
            .get("tool_windows")
            .and_then(toml::Value::as_array)
            .map(|a| a.iter().filter_map(saved_tool_window).collect())
            .unwrap_or_default();
        let mut bottom = table.get("bottom").and_then(toml::Value::as_str).map(str::to_owned);
        if let Some(t) = table.get("terminal").and_then(toml::Value::as_table)
            && !tool_windows.iter().any(|w| w.id == "terminal")
            && let Some((window, shown)) = old_terminal(t)
        {
            if shown {
                bottom.get_or_insert_with(|| "terminal".to_owned());
            }
            tool_windows.push(window);
        }
        Some(Session {
            groups,
            group: count(table.get("group")),
            split: table.get("split").and_then(toml::Value::as_str).unwrap_or("L0").to_owned(),
            tool_windows,
            bottom,
            zoom: table.get("zoom").and_then(toml::Value::as_float).map_or(1.0, |z| z as f32),
            theme: table.get("theme").and_then(toml::Value::as_str).map(str::to_owned),
            panels: panels_of(&table),
            sizes: sizes_of(&table),
        })
    }
}

/// An editor group as kept: the active tab, its tabs.
fn group_value(g: &SavedGroup) -> toml::Value {
    let mut t = toml::Table::new();
    t.insert("active".into(), toml::Value::Integer(g.active as i64));
    let tabs = g.tabs.iter().map(tab_value).collect();
    t.insert("tabs".into(), toml::Value::Array(tabs));
    toml::Value::Table(t)
}

/// A tab as kept: its file, and what's on of pinned, its split, locked, provisional.
fn tab_value(tab: &SavedTab) -> toml::Value {
    let mut e = toml::Table::new();
    e.insert("path".into(), toml::Value::String(tab.path.to_string_lossy().into_owned()));
    if tab.pinned {
        e.insert("pinned".into(), toml::Value::Boolean(true));
    }
    if let Some(split) = tab.split.filter(|r| r.is_finite()) {
        e.insert("split".into(), toml::Value::Float(f64::from(split)));
    }
    if tab.locked {
        e.insert("locked".into(), toml::Value::Boolean(true));
    }
    if tab.provisional {
        e.insert("provisional".into(), toml::Value::Boolean(true));
    }
    toml::Value::Table(e)
}

/// A tool window as kept: its id, the active view, its views; split, the groups' tree, the
/// current one, each one's active view.
fn tool_window_value(w: &SavedToolWindow) -> toml::Value {
    let mut t = toml::Table::new();
    t.insert("id".into(), toml::Value::String(w.id.clone()));
    t.insert("active".into(), toml::Value::Integer(w.active as i64));
    let views = w.views.iter().map(view_value).collect();
    t.insert("views".into(), toml::Value::Array(views));
    if !w.split.is_empty() {
        t.insert("split".into(), toml::Value::String(w.split.clone()));
        t.insert("group".into(), toml::Value::Integer(w.group as i64));
        let actives = w.actives.iter().map(|a| toml::Value::Integer(*a as i64)).collect();
        t.insert("actives".into(), toml::Value::Array(actives));
    }
    toml::Value::Table(t)
}

/// A tool window's view as kept: its title and kind, pinned, its group, its key (unless it's
/// its title), its memento.
fn view_value(v: &SavedView) -> toml::Value {
    let mut e = toml::Table::new();
    e.insert("title".into(), toml::Value::String(v.title.clone()));
    e.insert("extension".into(), toml::Value::String(v.extension.clone()));
    if v.pinned {
        e.insert("pinned".into(), toml::Value::Boolean(true));
    }
    if v.group > 0 {
        e.insert("group".into(), toml::Value::Integer(v.group as i64));
    }
    if let Some(key) = v.key.as_ref().filter(|k| **k != v.title) {
        e.insert("key".into(), toml::Value::String(key.clone()));
    }
    if let Some(memento) = &v.memento {
        e.insert("memento".into(), toml::Value::String(memento.clone()));
    }
    toml::Value::Table(e)
}

/// A count kept (none, or below zero: 0).
fn count(v: Option<&toml::Value>) -> usize {
    v.and_then(toml::Value::as_integer).unwrap_or(0).max(0) as usize
}

/// A flag kept (none: off).
fn flag(t: &toml::Table, key: &str) -> bool {
    t.get(key).and_then(toml::Value::as_bool).unwrap_or(false)
}

/// An editor group kept: its tabs, the active one.
fn saved_group(g: &toml::Value) -> Option<SavedGroup> {
    let g = g.as_table()?;
    let tabs = g.get("tabs")?.as_array()?.iter().filter_map(saved_tab).collect();
    Some(SavedGroup { tabs, active: count(g.get("active")) })
}

/// A tab kept: its file, pinned, its split (a finite share), locked, provisional.
fn saved_tab(t: &toml::Value) -> Option<SavedTab> {
    let t = t.as_table()?;
    Some(SavedTab {
        path: PathBuf::from(t.get("path")?.as_str()?),
        pinned: flag(t, "pinned"),
        split: t
            .get("split")
            .and_then(toml::Value::as_float)
            .map(|r| r as f32)
            .filter(|r| r.is_finite()),
        locked: flag(t, "locked"),
        provisional: flag(t, "provisional"),
    })
}

/// A tool window kept: its views, the active one, its split, its group, each group's active.
fn saved_tool_window(w: &toml::Value) -> Option<SavedToolWindow> {
    let w = w.as_table()?;
    let views = w.get("views")?.as_array()?.iter().filter_map(saved_view).collect();
    Some(SavedToolWindow {
        id: w.get("id")?.as_str()?.to_owned(),
        views,
        active: count(w.get("active")),
        split: w.get("split").and_then(toml::Value::as_str).unwrap_or_default().to_owned(),
        group: count(w.get("group")),
        actives: w
            .get("actives")
            .and_then(toml::Value::as_array)
            .map(|a| a.iter().map(|v| count(Some(v))).collect())
            .unwrap_or_default(),
    })
}

/// A tool window's view kept: its title, its kind, pinned, its group, its key, its memento.
fn saved_view(v: &toml::Value) -> Option<SavedView> {
    let v = v.as_table()?;
    Some(SavedView {
        title: v.get("title")?.as_str()?.to_owned(),
        extension: v.get("extension")?.as_str()?.to_owned(),
        pinned: flag(v, "pinned"),
        group: count(v.get("group")),
        key: v.get("key").and_then(toml::Value::as_str).map(str::to_owned),
        memento: v.get("memento").and_then(toml::Value::as_str).map(str::to_owned),
    })
}

/// The terminal as kept before it was a tool window like any (an alias: its shells, their
/// names and pins, read as its window's views), and whether it was shown. `None`: no shell.
fn old_terminal(t: &toml::Table) -> Option<(SavedToolWindow, bool)> {
    let pinned: Vec<bool> = t
        .get("pinned")
        .and_then(toml::Value::as_array)
        .map(|a| a.iter().map(|p| p.as_bool().unwrap_or(false)).collect())
        .unwrap_or_default();
    let views: Vec<SavedView> = t
        .get("tabs")
        .and_then(toml::Value::as_array)
        .map(|a| {
            a.iter()
                .enumerate()
                .map(|(i, n)| SavedView {
                    title: match n.as_str().filter(|s| !s.is_empty()) {
                        Some(name) => name.to_owned(),
                        None if i == 0 => "Local".to_owned(),
                        None => format!("Local ({})", i + 1),
                    },
                    extension: "view-terminal".to_owned(),
                    pinned: pinned.get(i).copied().unwrap_or(false),
                    group: 0,
                    key: None,
                    memento: None,
                })
                .collect()
        })
        .unwrap_or_default();
    if views.is_empty() {
        return None;
    }
    let window = SavedToolWindow {
        id: "terminal".to_owned(),
        views,
        active: count(t.get("active")),
        ..SavedToolWindow::default()
    };
    Some((window, flag(t, "visible")))
}

/// The side panels kept (each its id and what it shows), in order.
fn panels_of(table: &toml::Table) -> Vec<(String, String)> {
    let Some(t) = table.get("panels").and_then(toml::Value::as_table) else { return Vec::new() };
    let mut panels: Vec<(String, String)> =
        t.iter().filter_map(|(id, v)| Some((id.clone(), v.as_str()?.to_owned()))).collect();
    panels.sort();
    panels
}

/// The sizes kept (each its key and a finite size; a whole number read as one).
fn sizes_of(table: &toml::Table) -> Vec<(String, f32)> {
    let Some(t) = table.get("sizes").and_then(toml::Value::as_table) else { return Vec::new() };
    t.iter()
        .filter_map(|(key, v)| {
            let size = v.as_float().or_else(|| v.as_integer().map(|i| i as f64))? as f32;
            size.is_finite().then(|| (key.clone(), size))
        })
        .collect()
}

#[cfg(test)]
#[path = "../tests/unit/session.rs"]
mod tests;
