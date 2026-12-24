//! The editor under the keys and the mouse: a picker opened and its choice taken, a field typed in (a new row added), a press on its parts, Tab to the next field.

use super::*;

impl RequestEditor {
    pub(super) fn open_picker(&mut self, pick: Pick) {
        let Some(form) = &self.form else { return };
        let (items, chosen): (Vec<PickerItem>, Option<usize>) = match pick {
            Pick::Method => (
                form::METHODS
                    .iter()
                    .map(|m| PickerItem { label: (*m).into(), ..PickerItem::default() })
                    .collect(),
                form::METHODS.iter().position(|m| *m == form.method),
            ),
            Pick::Body => (
                BodyKind::ALL
                    .iter()
                    .map(|k| PickerItem { label: i18n::t(k.label_key()), ..PickerItem::default() })
                    .collect(),
                BodyKind::ALL.iter().position(|k| *k == form.body_kind),
            ),
            Pick::Auth => (
                AuthKind::ALL
                    .iter()
                    .map(|k| PickerItem { label: i18n::t(k.label_key()), ..PickerItem::default() })
                    .collect(),
                AuthKind::ALL.iter().position(|k| *k == form.auth_kind),
            ),
            Pick::Suggest(..) => return,
        };
        self.picker.open(items, chosen);
        self.picking = Some(pick);
    }

    pub(super) fn picked(&mut self, i: usize) {
        let (Some(pick), Some(form)) = (self.picking.take(), self.form.as_mut()) else { return };
        match pick {
            Pick::Method => {
                if let Some(method) = form::METHODS.get(i) {
                    form.method = (*method).to_owned();
                }
            }
            Pick::Body => {
                if let Some(kind) = BodyKind::ALL.get(i) {
                    form.set_body_kind(*kind);
                }
            }
            Pick::Auth => {
                if let Some(kind) = AuthKind::ALL.get(i) {
                    form.set_auth_kind(*kind);
                }
            }
            Pick::Suggest(focus, start) => {
                let Some(insert) = self.suggestions.get(i).map(|s| s.insert.clone()) else {
                    return;
                };
                if let Focus::Area(area) = focus {
                    // Many lines: what's typed after `{{` taken back, the name put in.
                    let Some(field) = self.area(area) else { return };
                    let (text, cursor) = (field.text().to_owned(), field.cursor());
                    let typed = text.get(start..cursor).map_or(0, |t| t.chars().count());
                    for _ in 0..typed {
                        field.backspace(false);
                    }
                    let open_path = insert.ends_with(".$") || insert.ends_with('.');
                    let closed = text[cursor..].starts_with("}}") || open_path;
                    field.insert(&format!("{insert}{}", if closed { "" } else { "}}" }));
                    self.typed_in(focus);
                    self.suggest(focus);
                    return;
                }
                let Some(input) = self.input(focus) else { return };
                let (text, cursor) = (input.text().to_owned(), input.cursor());
                let (new, caret) = suggest::apply(&text, (start, cursor), &insert);
                input.set_text(&new);
                input.select(caret..caret);
                self.typed_in(focus);
                // A path still being written: its next steps offered.
                self.suggest(focus);
                return;
            }
        }
        self.changed();
    }

    /// The one-line field `focus` is.
    pub(super) fn input(&mut self, focus: Focus) -> Option<&mut TextInput> {
        let form = self.form.as_mut()?;
        match focus {
            Focus::Title => Some(&mut form.title),
            Focus::Url => Some(&mut form.url),
            Focus::Cell(table, row, value) => {
                let row = form.rows(table).get_mut(row)?;
                Some(if value { &mut row.value } else { &mut row.name })
            }
            Focus::Auth(i) => form.auth.get_mut(i),
            Focus::File => Some(&mut form.file),
            Focus::Timeout => Some(&mut form.timeout),
            Focus::ConnectTimeout => Some(&mut form.connect_timeout),
            Focus::Area(_) => None,
        }
    }

    /// The field of many lines `area` is.
    pub(super) fn area(&mut self, area: Area) -> Option<&mut MultilineField> {
        if area == Area::Bulk {
            return self.bulk.as_mut();
        }
        let form = self.form.as_mut()?;
        Some(match area {
            Area::Body => &mut form.body,
            Area::Variables => &mut form.variables,
            Area::Pre => &mut form.pre,
            Area::Post => &mut form.post,
            Area::Docs => &mut form.docs,
            Area::Bulk => unreachable!("handled above"),
        })
    }

    /// What typing in `focus` changes beyond its text: the URL and the parameters follow each
    /// other; a table's last row typed in gets a new empty one after it.
    pub(super) fn typed_in(&mut self, focus: Focus) {
        let Some(form) = self.form.as_mut() else { return };
        match focus {
            Focus::Url => form.url_typed(),
            Focus::Cell(table, row, _) => {
                let rows = form.rows(table);
                if row + 1 == rows.len() {
                    rows.push(form::Row::new("", "", true));
                }
                if table == Table::Params {
                    form.params_changed();
                }
            }
            Focus::Area(Area::Bulk) => {
                let text = self.bulk.as_ref().map(|b| b.text().to_owned()).unwrap_or_default();
                form.params = text
                    .lines()
                    .filter(|l| !l.trim().is_empty())
                    .map(|l| {
                        let (name, value) = l.split_once('=').unwrap_or((l, ""));
                        form::Row::new(name.trim(), value.trim(), true)
                    })
                    .collect();
                form.params_changed();
            }
            _ => {}
        }
        self.changed();
    }

    /// The table's rows with an empty one to type a new entry into, last.
    pub(super) fn ensure_new_row(&mut self, table: Table) {
        if let Some(form) = self.form.as_mut() {
            let rows = form.rows(table);
            if rows.last().is_none_or(|r| !r.name.text().is_empty() || !r.value.text().is_empty()) {
                rows.push(form::Row::new("", "", true));
            }
        }
    }

    pub(super) fn press_hit(&mut self, hit: Hit, p: Point, clicks: u32) {
        match hit {
            Hit::Field(focus) => self.press_field(focus, (p, clicks)),
            Hit::Method => self.open_picker(Pick::Method),
            Hit::Cancel => {
                if let (Some(data), Some(id)) = (&self.data, self.running()) {
                    data.runs.cancel(id);
                }
            }
            Hit::Clear(focus) => {
                if let Some(input) = self.input(focus) {
                    input.set_text("");
                }
                self.focus = Some(focus);
                self.typed_in(focus);
            }
            Hit::Toggle(setting) => self.toggle_setting(setting),
            Hit::BodyKind => self.open_picker(Pick::Body),
            Hit::AuthKind => self.open_picker(Pick::Auth),
            Hit::Send => self.send(),
            Hit::Tab(tab) => self.show_tab(tab),
            Hit::Check(..)
            | Hit::Remove(..)
            | Hit::FileToggle(_)
            | Hit::Add(_)
            | Hit::DeleteAll(_) => {
                self.press_row(hit);
            }
            Hit::KeyPlace => {
                if let Some(form) = self.form.as_mut() {
                    form.key_in_query = !form.key_in_query;
                }
                self.changed();
            }
            Hit::Bulk => self.toggle_bulk(),
            Hit::CopyUrl => {
                if let Some(form) = &self.form {
                    let url = form.url.text().to_owned();
                    self.action =
                        Some(ViewerAction::Request(ui_components::AppRequest::CopyText(url)));
                }
            }
            Hit::Part(part) => {
                self.part = Some(part);
                self.follow_response();
            }
            Hit::DocsMode(preview) => self.docs_preview = preview,
        }
    }

    /// A field pressed: it has the keys, its caret where pressed (a drag selects in it).
    fn press_field(&mut self, focus: Focus, (p, clicks): (Point, u32)) {
        self.focus = Some(focus);
        self.dragging = Some(focus);
        match focus {
            Focus::Area(area) => {
                if let Some(field) = self.area(area) {
                    field.press(p, clicks, false);
                }
            }
            _ => {
                if let Some(input) = self.input(focus) {
                    input.press(p.x, clicks);
                }
            }
        }
    }

    /// One of the request's switches (redirects, cookies, the log, the encoding) turned.
    fn toggle_setting(&mut self, setting: Setting) {
        if let Some(form) = self.form.as_mut() {
            let on = match setting {
                Setting::Redirects => &mut form.follow_redirects,
                Setting::Cookies => &mut form.cookie_jar,
                Setting::History => &mut form.history,
                Setting::Encoding => &mut form.encoding,
            };
            *on = !*on;
        }
        self.changed();
    }

    /// A tab shown, its tables with an empty row to type a new one into.
    fn show_tab(&mut self, tab: Tab) {
        self.tab = Some(tab);
        self.focus = None;
        match tab {
            Tab::Params => self.ensure_new_row(Table::Params),
            Tab::Headers => self.ensure_new_row(Table::Headers),
            Tab::Body => {
                self.ensure_new_row(Table::Form);
                self.ensure_new_row(Table::Multipart);
            }
            _ => {}
        }
    }

    /// A table's row on or off, removed, a part's file or text turned, a row added, all of
    /// them deleted (the URL's query follows the parameters).
    fn press_row(&mut self, hit: Hit) {
        match hit {
            Hit::Check(table, row) => {
                if let Some(r) = self.form.as_mut().and_then(|f| f.rows(table).get_mut(row)) {
                    r.enabled = !r.enabled;
                }
                if table == Table::Params
                    && let Some(form) = self.form.as_mut()
                {
                    form.params_changed();
                }
                self.changed();
            }
            Hit::Remove(table, row) => {
                if let Some(form) = self.form.as_mut() {
                    let rows = form.rows(table);
                    if row < rows.len() {
                        rows.remove(row);
                    }
                    if table == Table::Params {
                        form.params_changed();
                    }
                }
                self.focus = None;
                self.ensure_new_row(table);
                self.changed();
            }
            Hit::FileToggle(row) => {
                if let Some(r) = self.form.as_mut().and_then(|f| f.parts.get_mut(row)) {
                    r.file = !r.file;
                }
                self.changed();
            }
            Hit::Add(table) => {
                self.ensure_new_row(table);
                let last = self.form.as_mut().map_or(0, |f| f.rows(table).len().saturating_sub(1));
                self.focus = Some(Focus::Cell(table, last, false));
            }
            Hit::DeleteAll(table) => {
                if let Some(form) = self.form.as_mut() {
                    form.rows(table).clear();
                    if table == Table::Params {
                        form.params_changed();
                    }
                }
                self.ensure_new_row(table);
                self.changed();
            }
            _ => {}
        }
    }

    /// The parameters edited in bulk (`name=value` a line) or back as rows.
    fn toggle_bulk(&mut self) {
        self.bulk = match self.bulk.take() {
            Some(_) => None,
            None => {
                let lines: Vec<String> = self
                    .form
                    .as_ref()
                    .map(|f| {
                        f.params
                            .iter()
                            .filter(|r| r.enabled && !r.name.text().is_empty())
                            .map(|r| format!("{}={}", r.name.text(), r.value.text()))
                            .collect()
                    })
                    .unwrap_or_default();
                Some(MultilineField::new(&lines.join("\n")))
            }
        };
        if self.bulk.is_some() {
            self.focus = Some(Focus::Area(Area::Bulk));
        } else {
            self.ensure_new_row(Table::Params);
        }
    }

    /// The keys to the URL field, its text chosen (as Tab reaches it): a request opened
    /// with ↵ from the tree is typed into at once.
    pub(crate) fn focus_url(&mut self) {
        self.focus = Some(Focus::Url);
        // Not read yet: chosen when it is.
        self.choose_url = self.form.is_none();
        if let Some(input) = self.input(Focus::Url) {
            input.select_all();
        }
    }

    /// Its URL's text is chosen once the form is read.
    #[cfg(test)]
    pub(crate) fn chooses_url(&self) -> bool {
        self.choose_url
    }

    /// The field with the keys (tests of whoever holds it).
    #[cfg(test)]
    pub(crate) fn focused(&self) -> Option<Focus> {
        self.focus
    }

    /// Tab from a field: the next one of its row or table.
    pub(super) fn next_field(&mut self, back: bool) {
        let Some(focus) = self.focus else { return };
        let next = match focus {
            Focus::Title => Focus::Url,
            Focus::Url if !back => Focus::Title,
            Focus::Cell(table, row, value) => {
                let len = self.form.as_mut().map_or(0, |f| f.rows(table).len());
                match (value, back) {
                    (false, false) => Focus::Cell(table, row, true),
                    (true, false) if row + 1 < len => Focus::Cell(table, row + 1, false),
                    (true, true) => Focus::Cell(table, row, false),
                    (false, true) if row > 0 => Focus::Cell(table, row - 1, true),
                    _ => focus,
                }
            }
            Focus::Auth(i) => {
                let len = self.form.as_ref().map_or(0, |f| f.auth.len());
                Focus::Auth(if back {
                    i.saturating_sub(1)
                } else {
                    (i + 1).min(len.saturating_sub(1))
                })
            }
            other => other,
        };
        self.focus = Some(next);
        if let Some(input) = self.input(next) {
            input.select_all();
        }
    }
}
