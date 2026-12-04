//! Go to definition: the built-in engine's or a server's answer, the hint shown while ⌘ is held.

use super::*;

impl Workbench {
    /// Jumps to the declaration of what's under the cursor. `false` if not found.
    pub fn goto_definition(&mut self, text: &mut TextSystem) -> bool {
        let Some(head) = self.tabs.get(self.active).map(|t| t.doc.selections().primary().head)
        else {
            return false;
        };
        // A module's command for what's there (a console's table: its structure), or its
        // places to choose from (a key's `.env` files).
        let assisted =
            self.tabs.get(self.active).and_then(|t| self.assist_definition(&t.text(), head));
        match assisted {
            Some(code_intelligence::AssistTarget::Command(command)) => {
                return self.run_command_named(&command).unwrap_or(false);
            }
            Some(code_intelligence::AssistTarget::Choose { title, places }) if places.len() > 1 => {
                return self.choose_place(text, &title, places);
            }
            _ => {}
        }
        // A language server's declaration (the jump comes with its answer; none, an error, a
        // timeout: the built-in engine's) — unless a module or a framework knows where the
        // name leads (a template, a component, a route): no server does.
        let explained = self.tabs.get(self.active).is_some_and(|tab| {
            let source = tab.text();
            self.assist_definition(&source, head).is_some()
                || self.framework_definition(&source, head).is_some()
        });
        if !explained && self.served_at(head).uses_server() && self.ask_served_definition(head) {
            return true;
        }
        self.goto_built_in_definition(text, head)
    }

    /// Jumps to the declaration the built-in engine finds for what's at `head`.
    pub(in crate::workbench) fn goto_built_in_definition(
        &mut self,
        text: &mut TextSystem,
        head: usize,
    ) -> bool {
        self.refresh_symbols_now();
        let Some(target) = self.definition_at(head) else {
            tracing::debug!("no declaration found");
            return false;
        };
        let path = Self::index_path(&self.tabs[self.active]);
        let target = &target;
        if target.path != path
            && let Err(e) = self.open_file(&target.path)
        {
            tracing::warn!(path = %target.path.display(), error = %e, "can't open");
            return false;
        }
        let offset = target.offset;
        self.move_focus(Focus::Editor);
        self.jump(text, |doc| commands::click(doc, (offset.min(doc.buffer().len()), false, false)))
    }

    /// The declaration of the symbol at `offset` in the active document.
    pub(in crate::workbench) fn definition_at(
        &self,
        offset: usize,
    ) -> Option<code_intelligence::Location> {
        self.find_definition(offset, true)
    }

    /// [`definition_at`](Self::definition_at) for a hint (⌘ over a word, on every word the
    /// mouse meets): never waiting for the indexer (`None` while it writes).
    pub(in crate::workbench) fn definition_hint(
        &self,
        offset: usize,
    ) -> Option<code_intelligence::Location> {
        self.find_definition(offset, false)
    }

    pub(super) fn find_definition(
        &self,
        offset: usize,
        wait: bool,
    ) -> Option<code_intelligence::Location> {
        let tab = self.tabs.get(self.active)?;
        let source = tab.text();
        if let Some(found) =
            self.assist_definition(&source, offset).as_ref().and_then(|t| t.first_place())
        {
            return Some(found.clone());
        }
        if let Some(found) = self.framework_definition(&source, offset) {
            return Some(found);
        }
        let path = Self::index_path(tab);
        // Another language's name an assist found here (a PHP class in a template's `@var`).
        if let Some((intel, target)) = self.assist_code(&source, offset) {
            let index = if wait {
                self.data.symbols.read().ok()?
            } else {
                self.data.symbols.try_read().ok()?
            };
            let locations = self.with_project(|project| {
                code_intelligence::definition_of(
                    (intel.as_ref(), &index, project),
                    (&path, &source),
                    (offset, &target),
                )
            });
            return locations.into_iter().next();
        }
        let intel = self.intelligence_at(offset)?;
        let index = if wait {
            self.data.symbols.read().ok()?
        } else {
            self.data.symbols.try_read().ok()?
        };
        let locations = self.with_project(|project| {
            code_intelligence::definition(
                (intel.as_ref(), &index, project),
                (&path, &source),
                offset,
            )
        });
        locations.into_iter().next()
    }
}
