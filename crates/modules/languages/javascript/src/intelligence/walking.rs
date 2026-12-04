//! How a file's declarations are walked.

use super::*;

impl Extractor<'_> {
    /// Only top-level declarations (and those in `export`); not function bodies.
    pub(super) fn walk(&mut self, node: Node<'_>, depth: usize) {
        match node.kind() {
            "function_declaration" | "generator_function_declaration" => {
                if let Some(name) = node.child_by_field_name("name") {
                    let params = node.child_by_field_name("parameters").map(|p| self.text(p));
                    self.push((node, name), (SymbolKind::Function, None, params));
                }
            }
            "class_declaration" | "abstract_class_declaration" => self.class(node),
            // TypeScript's own declarations.
            "interface_declaration" => {
                if let Some(name) = node.child_by_field_name("name") {
                    self.push((node, name), (SymbolKind::Interface, None, None));
                }
            }
            "enum_declaration" => {
                if let Some(name) = node.child_by_field_name("name") {
                    self.push((node, name), (SymbolKind::Enum, None, None));
                }
            }
            "type_alias_declaration" => {
                if let Some(name) = node.child_by_field_name("name") {
                    self.push((node, name), (SymbolKind::Class, None, None));
                }
            }
            "lexical_declaration" | "variable_declaration" if depth <= 2 => {
                for declarator in children(node).filter(|c| c.kind() == "variable_declarator") {
                    let Some(name) =
                        declarator.child_by_field_name("name").filter(|n| n.kind() == "identifier")
                    else {
                        continue;
                    };
                    let value = declarator.child_by_field_name("value");
                    match value.map(|v| v.kind()) {
                        Some("arrow_function" | "function_expression" | "function") => {
                            let params = value
                                .and_then(|v| {
                                    v.child_by_field_name("parameters")
                                        .or_else(|| v.child_by_field_name("parameter"))
                                })
                                .map(|p| self.text(p));
                            self.push((declarator, name), (SymbolKind::Function, None, params));
                        }
                        Some("class") => {
                            self.push((declarator, name), (SymbolKind::Class, None, None));
                        }
                        _ => {
                            self.push((declarator, name), (SymbolKind::Variable, None, None));
                        }
                    }
                }
            }
            "program" | "export_statement" | "ambient_declaration" => {
                for child in children(node) {
                    self.walk(child, depth + 1);
                }
            }
            _ => {}
        }
    }

    pub(super) fn class(&mut self, node: Node<'_>) {
        let Some(name) = node.child_by_field_name("name") else { return };
        let class = self.text(name);
        let index = self.push((node, name), (SymbolKind::Class, None, None));
        if let Some(heritage) = children(node).find(|c| c.kind() == "class_heritage") {
            // TypeScript wraps it: `extends_clause` (then maybe `implements_clause`).
            let heritage =
                children(heritage).find(|c| c.kind() == "extends_clause").unwrap_or(heritage);
            let parent: String = self
                .text(heritage)
                .trim_start_matches("extends")
                .trim()
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '$' || *c == '.')
                .collect();
            if !parent.is_empty() {
                // A class extends one: its parents, made once (a fixed slice).
                let symbol = &mut self.file.symbols[index];
                let mut parents = std::mem::take(&mut symbol.parents).into_vec();
                parents.push(parent.into());
                symbol.parents = parents.into();
            }
        }
        let Some(body) = node.child_by_field_name("body") else { return };
        for member in children(body) {
            let is_static = children(member).any(|c| c.kind() == "static");
            match member.kind() {
                "method_definition" => {
                    if let Some(name) = member.child_by_field_name("name") {
                        let params = member.child_by_field_name("parameters").map(|p| self.text(p));
                        let i =
                            self.push((member, name), (SymbolKind::Method, Some(&class), params));
                        self.file.symbols[i].is_static = is_static;
                    }
                }
                // `public_field_definition`: TypeScript's (its name is `name`).
                "field_definition" | "public_field_definition" => {
                    let name = member
                        .child_by_field_name("property")
                        .or_else(|| member.child_by_field_name("name"));
                    if let Some(name) = name {
                        let i =
                            self.push((member, name), (SymbolKind::Property, Some(&class), None));
                        self.file.symbols[i].is_static = is_static;
                    }
                }
                _ => {}
            }
        }
    }
}
