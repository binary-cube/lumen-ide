//! The fake server's answers: each kind of request answered from the documents it holds
//! (the word where it's asked, its occurrences, the file's words).

use super::*;

impl Server {
    pub(super) fn request(&mut self, method: &str, params: &Value) -> Result<Value, ResponseError> {
        let missing =
            || ResponseError { code: codes::INVALID_PARAMS, message: "unknown document".into() };
        if let Some(answer) = Self::without_document(method, params) {
            return Ok(answer);
        }
        let uri = params["textDocument"]["uri"].as_str().unwrap_or_default().to_owned();
        let text = self.docs.get(&uri).cloned().ok_or_else(missing)?;
        let at = params.get("position").or_else(|| params.get("range").map(|r| &r["start"]));
        let offset = at.map_or(0, |p| self.offset(&text, p));
        let word = Self::word(&text, offset);
        let name = word.map(|(s, e)| text[s..e].to_owned());
        let at = Asked { uri: &uri, text: &text, offset, word, name };
        Ok(match method {
            "textDocument/completion" => self.completion(&at),
            "textDocument/signatureHelp" => self.signature(&at),
            "textDocument/references" => self.references(&at),
            "textDocument/rename" => self.rename(&at, params),
            "textDocument/diagnostic" => self.diagnostic(&at, params),
            "textDocument/documentSymbol" => self.symbols(&at),
            "textDocument/formatting" => self.formatting(&at),
            // `n:` before each number right after `(`.
            "textDocument/inlayHint" => self.inlay_hints(&at, params),
            // The first `function` gets `2 references`, the others a lens to resolve.
            "textDocument/codeLens" => self.code_lenses(&at),
            "textDocument/documentLink" => self.links(&at),
            _ => match self.located(method, &at) {
                Some(answer) => answer,
                None => {
                    return Err(ResponseError {
                        code: codes::METHOD_NOT_FOUND,
                        message: method.into(),
                    });
                }
            },
        })
    }

    /// The answers about the word where it's asked: its definition, its occurrences lit, its
    /// implementations (every later occurrence), its type (its last), its type hierarchy, its
    /// hover, renaming it, what can be done with it. `None`: no such request.
    fn located(&self, method: &str, at: &Asked<'_>) -> Option<Value> {
        let (uri, text, word, name) = (at.uri, at.text, at.word, &at.name);
        Some(match method {
            "textDocument/definition" => match &name {
                Some(n) => match Self::occurrences(text, n).first() {
                    Some(&(s, e)) => json!([{"uri": uri, "range": self.range(text, s, e)}]),
                    None => json!([]),
                },
                None => json!([]),
            },
            "textDocument/documentHighlight" => match &name {
                Some(n) => Value::Array(
                    Self::occurrences(text, n)
                        .into_iter()
                        .map(|(s, e)| json!({"range": self.range(text, s, e), "kind": 1}))
                        .collect(),
                ),
                None => json!([]),
            },
            // Every later occurrence of the word implements it; its last one is its type.
            "textDocument/implementation" => match &name {
                Some(n) => Value::Array(
                    Self::occurrences(text, n)
                        .into_iter()
                        .skip(1)
                        .map(|(s, e)| json!({"uri": uri, "range": self.range(text, s, e)}))
                        .collect(),
                ),
                None => json!([]),
            },
            "textDocument/typeDefinition" => match &name {
                Some(n) => match Self::occurrences(text, n).last() {
                    Some(&(s, e)) => json!([{"uri": uri, "range": self.range(text, s, e)}]),
                    None => json!([]),
                },
                None => json!([]),
            },
            "textDocument/prepareTypeHierarchy" => match word {
                Some((s, e)) => {
                    json!([{"name": &text[s..e], "kind": 5, "detail": "Fake", "uri": uri,
                    "range": self.range(text, s, e), "selectionRange": self.range(text, s, e)}])
                }
                None => json!([]),
            },
            "textDocument/hover" => match word {
                Some((s, e)) => {
                    json!({"contents": {"kind": "markdown", "value": format!("```typescript\nconst {}: number\n```\nThe value of **{}**.", &text[s..e], &text[s..e])},
                    "range": self.range(text, s, e)})
                }
                None => Value::Null,
            },
            "textDocument/prepareRename" => match word {
                Some((s, e)) => {
                    json!({"range": self.range(text, s, e), "placeholder": &text[s..e]})
                }
                None => Value::Null,
            },
            "textDocument/codeAction" => match word {
                Some((s, e)) => {
                    json!([{"title": format!("Uppercase '{}'", &text[s..e]), "kind": "refactor.rewrite",
                    "edit": {"changes": {uri: [{"range": self.range(text, s, e), "newText": text[s..e].to_uppercase()}]}}},
                    {"title": "Run a command", "command": "fake.command"}])
                }
                None => json!([]),
            },
            _ => return None,
        })
    }

    /// The answer to what's asked without a document (shutting down, an item or a lens
    /// resolved, a command, a type's supertypes and subtypes); `None`: one about a document.
    fn without_document(method: &str, params: &Value) -> Option<Value> {
        if method == "shutdown" {
            return Some(Value::Null);
        }
        if method == "completionItem/resolve" {
            let mut item = params.clone();
            if item["label"] == "readFile" {
                item["additionalTextEdits"] = json!([{"range": {"start": {"line": 0, "character": 0}, "end": {"line": 0, "character": 0}}, "newText": "import { readFile } from 'fs';\n"}]);
                item["detail"] = json!("function readFile(path: string): string");
            }
            return Some(item);
        }
        if method == "workspace/executeCommand" {
            return Some(Value::Null);
        }
        // A type's supertype is `Base`, its subtype `Child` (each once: theirs are none).
        if let Some(up) = match method {
            "typeHierarchy/supertypes" => Some(true),
            "typeHierarchy/subtypes" => Some(false),
            _ => None,
        } {
            let item = &params["item"];
            let name = item["name"].as_str().unwrap_or_default();
            if matches!(name, "Base" | "Child") {
                return Some(json!([]));
            }
            let mut other = item.clone();
            other["name"] = json!(if up { "Base" } else { "Child" });
            return Some(json!([other]));
        }
        if method == "codeLens/resolve" {
            let mut lens = params.clone();
            lens["command"] = json!({"title": "resolved", "command": "fake.lens"});
            return Some(lens);
        }
        None
    }

    /// The completions here: after a dot, a console's members; else the file's words (a stylesheet's as properties) and `readFile` to import.
    fn completion(&self, at: &Asked<'_>) -> Value {
        let uri = at.uri;
        let text = at.text;
        let offset = at.offset;
        let word = at.word;
        let name = &at.name;
        let start = word.map_or(offset, |(s, _)| s).min(offset);
        let after_dot = text[..start].ends_with('.');
        let range = self.range(text, start, offset);
        let mut items: Vec<Value> = Vec::new();
        if after_dot {
            for (i, member) in ["log", "error", "warn", "table"].iter().enumerate() {
                items.push(json!({"label": member, "kind": 2, "detail": format!("(method) console.{member}(...data: any[]): void"),
                    "sortText": format!("{i}"), "insertTextFormat": 2, "textEdit": {"range": range, "newText": format!("{member}($1)$0")}}));
            }
        } else {
            let mut names: Vec<&str> = text
                .split(|c: char| !is_word(c))
                .filter(|w| w.len() >= 3 && !w.chars().all(|c| c.is_ascii_digit()))
                .collect();
            names.sort_unstable();
            names.dedup();
            // A stylesheet's words are its properties (as the CSS server says them),
            // any other file's its variables.
            let stylesheet = uri.ends_with(".css") || uri.ends_with(".scss");
            let kind = if stylesheet { 10 } else { 6 };
            for (i, n) in names.iter().enumerate().filter(|(_, n)| Some(**n) != name.as_deref()) {
                items.push(json!({"label": n, "kind": kind, "sortText": format!("1{i:04}"), "textEdit": {"range": range, "newText": n}}));
            }
            items.push(
                json!({"label": "readFile", "kind": 3, "sortText": "2", "data": {"from": "fs"}}),
            );
        }
        json!({"isIncomplete": false, "items": items})
    }

    /// Every occurrence of the word, in every document (by their names, in order).
    fn references(&self, at: &Asked<'_>) -> Value {
        let name = &at.name;
        let Some(n) = &name else { return json!([]) };
        let mut out = Vec::new();
        let mut uris: Vec<&String> = self.docs.keys().collect();
        uris.sort();
        for u in uris {
            let t = &self.docs[u];
            out.extend(
                Self::occurrences(t, n)
                    .into_iter()
                    .map(|(s, e)| json!({"uri": u, "range": self.range(t, s, e)})),
            );
        }
        Value::Array(out)
    }

    /// The word renamed everywhere it occurs.
    fn rename(&self, at: &Asked<'_>, params: &Value) -> Value {
        let name = &at.name;
        let Some(n) = &name else { return Value::Null };
        let new_name = params["newName"].as_str().unwrap_or_default();
        let mut changes = serde_json::Map::new();
        for (u, t) in &self.docs {
            let edits: Vec<Value> = Self::occurrences(t, n)
                .into_iter()
                .map(|(s, e)| json!({"range": self.range(t, s, e), "newText": new_name}))
                .collect();
            if !edits.is_empty() {
                changes.insert(u.clone(), Value::Array(edits));
            }
        }
        json!({"changes": changes})
    }

    /// Its functions and classes.
    fn symbols(&self, at: &Asked<'_>) -> Value {
        let text = at.text;
        let mut out = Vec::new();
        for keyword in ["function ", "class "] {
            for (at, _) in text.match_indices(keyword) {
                let start = at + keyword.len();
                if let Some((s, e)) = Self::word(text, start) {
                    let end = text[s..].find('\n').map_or(text.len(), |i| s + i);
                    out.push(json!({"name": &text[s..e], "kind": if keyword == "class " { 5 } else { 12 },
                        "range": self.range(text, at, end), "selectionRange": self.range(text, s, e)}));
                }
            }
        }
        Value::Array(out)
    }

    /// Every line's trailing blanks taken away.
    fn formatting(&self, at: &Asked<'_>) -> Value {
        let text = at.text;
        let mut edits = Vec::new();
        let mut start = 0;
        for line in text.split('\n') {
            let trimmed = line.trim_end_matches([' ', '\t']);
            if trimmed.len() < line.len() {
                edits.push(json!({"range": self.range(text, start + trimmed.len(), start + line.len()), "newText": ""}));
            }
            start += line.len() + 1;
        }
        Value::Array(edits)
    }

    /// `n:` before each number right after `(` in the range asked.
    fn inlay_hints(&self, at: &Asked<'_>, params: &Value) -> Value {
        let text = at.text;
        let start = params["range"]["start"].clone();
        let end = params["range"]["end"].clone();
        let (from, to) = (self.offset(text, &start), self.offset(text, &end));
        let mut out = Vec::new();
        for (at, _) in text.match_indices('(') {
            let next = text[at + 1..].chars().next();
            if at >= from && at < to && next.is_some_and(|c| c.is_ascii_digit()) {
                out.push(
                    json!({"position": self.position(text, at + 1), "label": "n:", "kind": 2}),
                );
            }
        }
        Value::Array(out)
    }

    /// The first `function` gets `2 references`, the others a lens to resolve.
    fn code_lenses(&self, at: &Asked<'_>) -> Value {
        let text = at.text;
        let mut out = Vec::new();
        for (i, (at, _)) in text.match_indices("function ").enumerate() {
            let range = self.range(text, at, at + 8);
            out.push(if i == 0 {
                json!({"range": range, "command": {"title": "2 references", "command": "fake.lens"}})
            } else {
                json!({"range": range, "data": i})
            });
        }
        Value::Array(out)
    }

    /// Its `https://` addresses as links.
    fn links(&self, at: &Asked<'_>) -> Value {
        let text = at.text;
        let mut out = Vec::new();
        for (at, _) in text.match_indices("https://") {
            let end = text[at..]
                .find(|c: char| c.is_whitespace() || c == '\'' || c == '"')
                .map_or(text.len(), |n| at + n);
            out.push(json!({"range": self.range(text, at, end), "target": &text[at..end]}));
        }
        Value::Array(out)
    }

    /// The call around the place: its signature, the argument it's at.
    fn signature(&self, at: &Asked<'_>) -> Value {
        let (text, offset) = (at.text, at.offset);
        let open = text[..offset].rfind('(');
        match open.and_then(|o| Self::word(text, o).map(|(s, _)| (s, o))) {
            Some((s, o)) => {
                let args = text[o + 1..offset].matches(',').count();
                json!({"signatures": [{"label": format!("{}(a: number, b: string): void", &text[s..o]),
                    "parameters": [{"label": "a: number"}, {"label": "b: string"}]}], "activeSignature": 0, "activeParameter": args})
            }
            None => Value::Null,
        }
    }

    /// Its diagnostics, unchanged when its version (the text's length) is the one asked about.
    fn diagnostic(&self, at: &Asked<'_>, params: &Value) -> Value {
        let uri = at.uri;
        let text = at.text;
        // The text's length as the version of what it reports.
        let id = text.len().to_string();
        if params["previousResultId"].as_str() == Some(id.as_str()) {
            json!({"kind": "unchanged", "resultId": id})
        } else {
            json!({"kind": "full", "resultId": id, "items": self.diagnostics(uri)})
        }
    }
}

/// What a request about a document is asked of: the document, the place in it, the word
/// there.
struct Asked<'a> {
    uri: &'a str,
    text: &'a str,
    offset: usize,
    word: Option<(usize, usize)>,
    name: Option<String>,
}
