//! A small language server for tests and the app's snapshots: it speaks LSP on two streams
//! (in memory, or a process's stdin and stdout), keeps the documents it's sent — applying
//! their changes with its own position counting, not the client's — and answers from
//! their words: completion (a member list after `.`, the document's names), hover,
//! signature help, definition, references, highlights, rename, symbols, formatting (trailing
//! spaces), a code action, implementations (a word's later occurrences), the type (its last
//! one), a type hierarchy (`Base` above, `Child` below), inlay hints (`n:` after `(` before a
//! number), code lenses (on each `function`, the later ones to resolve) and document links
//! (`https://…`); it reports a warning on each `TODO` and an error on each
//! `FIXME`. What it does is told by a [`Behaviour`] (slow, hung, crashing on a method, its
//! encoding) and what it got is kept in a [`Seen`] for the tests to look at.

use std::collections::{BTreeMap, HashMap};
use std::io::{self, BufReader, Read, Write};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};

use crate::jsonrpc::{self, Id, Message, ResponseError, codes};
use crate::launch::{Connection, FnLauncher};

/// How the fake server behaves.
#[derive(Debug, Clone, Default)]
pub struct Behaviour {
    /// Each answer waits this long first.
    pub delay: Duration,
    /// After `initialize`, it stops reading anything (a server stuck in its work).
    pub hang: bool,
    /// Its diagnostics are asked for (`textDocument/diagnostic`), never pushed.
    pub pull: bool,
    /// It ends (a crash) when it gets this method.
    pub crash_on: Option<String>,
    /// It counts columns in UTF-8 bytes (else UTF-16 units, LSP's default).
    pub utf8: bool,
    /// It syncs whole documents (else incremental changes).
    pub full_sync: bool,
    /// It reports progress (`Indexing`) after `initialize`.
    pub progress: bool,
    /// It suggests nothing (an empty list for every completion).
    pub silent_completion: bool,
    /// The methods it answers with an error (`textDocument/hover`…).
    pub failing: Vec<String>,
    /// The methods it answers with nothing (`null`).
    pub empty: Vec<String>,
    /// The methods it never answers (the client's timeout ends them).
    pub unanswered: Vec<String>,
    /// The methods it answers only after this long (a server busy elsewhere).
    pub slow: Vec<(String, Duration)>,
    /// The URLs it asks the client for once initialized (`vscode/content`, as the JSON
    /// server asks for its schemas).
    pub contents: Vec<String>,
    /// A message it asks to be shown once initialized (`window/showMessage`: its type, its
    /// text), echoing `{options}` with its initialization options (a licence's activation).
    pub message: Option<(u8, String)>,
    /// The capabilities it doesn't have (`renameProvider`: intelephense without a licence).
    pub without: Vec<String>,
}

/// What the fake server got.
#[derive(Debug, Default)]
pub struct Seen {
    /// Every method, in order (requests and notifications).
    pub methods: Vec<String>,
    /// The requests cancelled (`$/cancelRequest`'s ids).
    pub cancelled: Vec<i64>,
    /// Every request's method and id, in order.
    pub asked: Vec<(String, i64)>,
    /// The documents' texts as it has them, by URI.
    pub documents: BTreeMap<String, String>,
    /// The changes it got, one per `didChange`.
    pub changes: usize,
    /// `workspace/didChangeWatchedFiles`' URIs.
    pub watched: Vec<String>,
    /// The settings it was given last.
    pub settings: Value,
    /// Its `initialize` parameters.
    pub initialize: Value,
    /// What the client answered to its `workspace/configuration` (for section `fake`).
    pub configuration: Value,
    /// Whether the client applied the edit it asked for (`workspace/applyEdit`).
    pub applied: Option<bool>,
    /// The client's answers to its `vscode/content` requests, by URL (`Err`: refused).
    pub contents: BTreeMap<String, Result<String, String>>,
    /// How many diagnostics each `textDocument/codeAction` was sent in its context.
    pub action_diagnostics: Vec<usize>,
}

impl Seen {
    pub fn count(&self, method: &str) -> usize {
        self.methods.iter().filter(|m| *m == method).count()
    }
}

/// A launcher starting a fake server in memory each time (on its own thread), counting its
/// launches; `behaviour(n)` says how the `n`th (from 0) behaves.
pub fn launcher(
    seen: Arc<Mutex<Seen>>,
    launches: Arc<Mutex<usize>>,
    behaviour: impl Fn(usize) -> Behaviour + Send + 'static,
) -> FnLauncher {
    FnLauncher(Box::new(move || {
        let n = {
            let mut l = launches.lock().map_err(|_| io::Error::other("poisoned"))?;
            *l += 1;
            *l - 1
        };
        // What the client writes, the server reads; and the other way round.
        let (from_client, server_input) = io::pipe()?;
        let (to_client, server_output) = io::pipe()?;
        let seen = Arc::clone(&seen);
        let behaviour = behaviour(n);
        // own thread: the fake server of the tests, for as long as it runs.
        #[allow(clippy::disallowed_methods)]
        std::thread::Builder::new().name("fake-language-server".into()).spawn(move || {
            serve(from_client, server_output, (&behaviour, &seen));
        })?;
        Ok(Connection {
            input: Box::new(server_input),
            output: Box::new(to_client),
            errors: None,
            pid: None,
            keep: None,
        })
    }))
}

/// Serves LSP on `input` / `output` until `exit`, the end of `input` or a crash.
pub fn serve(
    input: impl Read,
    mut output: impl Write,
    (behaviour, seen): (&Behaviour, &Mutex<Seen>),
) {
    let mut reader = BufReader::new(input);
    let mut server = Server { docs: HashMap::new(), utf8: behaviour.utf8 };
    let mut hung = false;
    loop {
        if hung {
            // Stuck: reads nothing more, answers nothing (until the process is killed).
            std::thread::sleep(Duration::from_secs(3600));
            continue;
        }
        let Ok(Some(message)) = jsonrpc::read_message(&mut reader) else { return };
        let method = match &message {
            Message::Request { method, .. } | Message::Notification { method, .. } => {
                method.clone()
            }
            Message::Response { id, result } => {
                note_answer(seen, (id, result));
                continue;
            }
        };
        note_asked(seen, (&message, &method));
        if behaviour.crash_on.as_deref() == Some(method.as_str()) {
            return;
        }
        match message {
            Message::Request { id, method, params } => {
                if !behaviour.delay.is_zero() {
                    std::thread::sleep(behaviour.delay);
                }
                if method == "initialize" {
                    hung = initialize(&mut output, (behaviour, seen), (id, &params));
                    continue;
                }
                answer(&mut output, (&mut server, behaviour), (id, &method, &params));
            }
            Message::Notification { method, params } => {
                if told(&mut output, (&mut server, behaviour, seen), (&method, &params)) {
                    return;
                }
            }
            Message::Response { .. } => {}
        }
    }
}

/// An answer to what the server asked the client: its settings, whether an edit was
/// applied, a document's contents.
fn note_answer(seen: &Mutex<Seen>, (id, result): (&Id, &Result<Value, ResponseError>)) {
    if let Ok(mut s) = seen.lock() {
        match (id, result) {
            (Id::Text(t), Ok(v)) if t == "configuration" => s.configuration = v.clone(),
            (Id::Text(t), Ok(v)) if t == "apply" => s.applied = v["applied"].as_bool(),
            (Id::Text(t), answer) if t.starts_with("content:") => {
                let answer = match answer {
                    Ok(v) => Ok(v.as_str().unwrap_or_default().to_owned()),
                    Err(e) => Err(e.message.clone()),
                };
                s.contents.insert(t["content:".len()..].to_owned(), answer);
            }
            _ => {}
        }
    }
}

/// What the client asked or told, kept: its method, a request's id, a code action's
/// diagnostics.
fn note_asked(seen: &Mutex<Seen>, (message, method): (&Message, &String)) {
    if let Ok(mut s) = seen.lock() {
        s.methods.push(method.clone());
        if let Message::Request { id: Id::Number(id), .. } = &message {
            s.asked.push((method.clone(), *id));
        }
        if method == "textDocument/codeAction"
            && let Message::Request { params, .. } = &message
        {
            let sent = params["context"]["diagnostics"].as_array().map_or(0, Vec::len);
            s.action_diagnostics.push(sent);
        }
    }
}

/// `initialize` answered (with its capabilities), then the progress and the message its
/// behaviour sends. Whether it hangs from now on.
fn initialize(
    output: &mut impl Write,
    (behaviour, seen): (&Behaviour, &Mutex<Seen>),
    (id, params): (Id, &Value),
) -> bool {
    if let Ok(mut s) = seen.lock() {
        s.initialize = params.clone();
    }
    let result = initialize_result(behaviour);
    let _ = send(output, Message::Response { id, result: Ok(result) });
    if behaviour.progress {
        let _ = send(
            output,
            notification(
                "$/progress",
                json!({"token": "index", "value": {"kind": "begin", "title": "Indexing", "percentage": 40}}),
            ),
        );
    }
    if let Some((kind, text)) = &behaviour.message {
        let options = params.get("initializationOptions").cloned().unwrap_or_default();
        let text = text.replace("{options}", &options.to_string());
        let _ = send(
            output,
            notification("window/showMessage", json!({"type": kind, "message": text})),
        );
    }
    behaviour.hang
}

/// A request answered as its behaviour says (unanswered, slow, empty, failing, else the
/// fake's own answer); running a command asks the client to apply an edit.
fn answer(
    output: &mut impl Write,
    (server, behaviour): (&mut Server, &Behaviour),
    (id, method, params): (Id, &String, &Value),
) {
    if behaviour.unanswered.contains(method) {
        return;
    }
    if let Some((_, wait)) = behaviour.slow.iter().find(|(m, _)| m == method) {
        std::thread::sleep(*wait);
    }
    let result = if behaviour.silent_completion && method == "textDocument/completion" {
        Ok(json!({"isIncomplete": false, "items": []}))
    } else if behaviour.failing.contains(method) {
        Err(ResponseError { code: codes::INTERNAL_ERROR, message: "it failed".into() })
    } else if behaviour.empty.contains(method) {
        Ok(Value::Null)
    } else {
        server.request(method, params)
    };
    let _ = send(output, Message::Response { id, result });
    if method == "workspace/executeCommand"
        && let Some(uri) = server.docs.keys().min().cloned()
    {
        let zero = json!({"line": 0, "character": 0});
        let edit = json!({"changes": {uri: [{"range": {"start": zero, "end": zero}, "newText": "// done\n"}]}});
        let request = Message::Request {
            id: Id::Text("apply".into()),
            method: "workspace/applyEdit".into(),
            params: json!({"label": "Run a command", "edit": edit}),
        };
        let _ = send(output, request);
    }
}

/// A notification followed: the documents opened and changed (their diagnostics published
/// unless they're pulled), the configuration, the watched files, the requests cancelled.
/// Whether it's `exit`.
fn told(
    output: &mut impl Write,
    (server, behaviour, seen): (&mut Server, &Behaviour, &Mutex<Seen>),
    (method, params): (&String, &Value),
) -> bool {
    match method.as_str() {
        "exit" => return true,
        "initialized" => {
            let request = Message::Request {
                id: Id::Text("configuration".into()),
                method: "workspace/configuration".into(),
                params: json!({"items": [{"section": "fake"}, {"section": "missing.key"}]}),
            };
            let _ = send(output, request);
            for url in &behaviour.contents {
                let request = Message::Request {
                    id: Id::Text(format!("content:{url}")),
                    method: "vscode/content".into(),
                    params: json!([url]),
                };
                let _ = send(output, request);
            }
        }
        "$/cancelRequest" => {
            if let (Ok(mut s), Some(id)) = (seen.lock(), params.get("id").and_then(Value::as_i64)) {
                s.cancelled.push(id);
            }
        }
        "workspace/didChangeConfiguration" => {
            if let Ok(mut s) = seen.lock() {
                s.settings = params.get("settings").cloned().unwrap_or(Value::Null);
            }
        }
        "workspace/didChangeWatchedFiles" => {
            if let Ok(mut s) = seen.lock() {
                let uris = params["changes"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|c| c["uri"].as_str().map(str::to_owned));
                s.watched.extend(uris);
            }
        }
        _ => {}
    }
    if let Some(uri) = server.notification(method, params) {
        if let Ok(mut s) = seen.lock() {
            if method == "textDocument/didChange" {
                s.changes += 1;
            }
            match server.docs.get(&uri) {
                Some(text) => s.documents.insert(uri.clone(), text.clone()),
                None => s.documents.remove(&uri),
            };
        }
        if !behaviour.pull
            && let Some(diagnostics) = server.diagnostics(&uri)
        {
            let params = json!({"uri": uri, "diagnostics": diagnostics});
            let _ = send(output, notification("textDocument/publishDiagnostics", params));
        }
    }
    false
}

fn notification(method: &str, params: Value) -> Message {
    Message::Notification { method: method.into(), params }
}

fn send(output: &mut impl Write, message: Message) -> io::Result<usize> {
    jsonrpc::write_message(output, &message.to_value())
}

fn initialize_result(behaviour: &Behaviour) -> Value {
    let mut result = full_capabilities(behaviour);
    if let Some(capabilities) = result.get_mut("capabilities").and_then(Value::as_object_mut) {
        for key in &behaviour.without {
            capabilities.remove(key);
        }
        if behaviour.pull {
            capabilities
                .insert("diagnosticProvider".into(), json!({"interFileDependencies": false}));
        }
    }
    result
}

fn full_capabilities(behaviour: &Behaviour) -> Value {
    json!({
        "capabilities": {
            "positionEncoding": if behaviour.utf8 { "utf-8" } else { "utf-16" },
            "textDocumentSync": {"openClose": true, "change": if behaviour.full_sync { 1 } else { 2 }, "save": {"includeText": false}},
            "completionProvider": {"triggerCharacters": ["."], "resolveProvider": true},
            "hoverProvider": true,
            "signatureHelpProvider": {"triggerCharacters": ["(", ","]},
            "definitionProvider": true,
            "referencesProvider": true,
            "documentHighlightProvider": true,
            "documentSymbolProvider": true,
            "documentFormattingProvider": true,
            "renameProvider": {"prepareProvider": true},
            "codeActionProvider": {"resolveProvider": false},
            "implementationProvider": true,
            "typeDefinitionProvider": true,
            "typeHierarchyProvider": true,
            "inlayHintProvider": true,
            "codeLensProvider": {"resolveProvider": true},
            "documentLinkProvider": {"resolveProvider": false},
        },
        "serverInfo": {"name": "fake", "version": "1"},
    })
}

/// The fake server's documents.
struct Server {
    docs: HashMap<String, String>,
    utf8: bool,
}

/// A name's characters.
fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}

impl Server {
    /// Byte `offset` of `text` as a position, counted here (not with the client's code).
    fn position(&self, text: &str, offset: usize) -> Value {
        let before = &text[..offset];
        let line = before.matches('\n').count();
        let start = before.rfind('\n').map_or(0, |i| i + 1);
        let column: usize =
            if self.utf8 { offset - start } else { before[start..].encode_utf16().count() };
        json!({"line": line, "character": column})
    }

    /// A position as a byte offset of `text` (clamped).
    fn offset(&self, text: &str, position: &Value) -> usize {
        let line = position["line"].as_u64().unwrap_or(0) as usize;
        let column = position["character"].as_u64().unwrap_or(0) as usize;
        let mut start = 0;
        for _ in 0..line {
            match text[start..].find('\n') {
                Some(i) => start += i + 1,
                None => return text.len(),
            }
        }
        let end = text[start..].find('\n').map_or(text.len(), |i| start + i);
        let mut units = 0;
        for (i, c) in text[start..end].char_indices() {
            if units >= column {
                return start + i;
            }
            units += if self.utf8 { c.len_utf8() } else { c.len_utf16() };
        }
        end
    }

    fn range(&self, text: &str, start: usize, end: usize) -> Value {
        json!({"start": self.position(text, start), "end": self.position(text, end)})
    }

    /// A notification about a document: the URI whose text changed.
    fn notification(&mut self, method: &str, params: &Value) -> Option<String> {
        let uri = params["textDocument"]["uri"].as_str()?.to_owned();
        match method {
            "textDocument/didOpen" => {
                self.docs.insert(uri.clone(), params["textDocument"]["text"].as_str()?.to_owned());
            }
            "textDocument/didChange" => {
                let mut text = self.docs.get(&uri)?.clone();
                for change in params["contentChanges"].as_array()? {
                    let new = change["text"].as_str()?;
                    match change.get("range") {
                        Some(range) => {
                            let start = self.offset(&text, &range["start"]);
                            let end = self.offset(&text, &range["end"]).max(start);
                            text.replace_range(start..end, new);
                        }
                        None => text = new.to_owned(),
                    }
                }
                self.docs.insert(uri.clone(), text);
            }
            "textDocument/didClose" => {
                self.docs.remove(&uri);
            }
            _ => return None,
        }
        Some(uri)
    }

    /// A warning on each `TODO`, an error on each `FIXME` (none for a closed document).
    fn diagnostics(&self, uri: &str) -> Option<Value> {
        let Some(text) = self.docs.get(uri) else { return Some(json!([])) };
        let mut out = Vec::new();
        for (word, severity, message) in
            [("TODO", 2, "A task is left here."), ("FIXME", 1, "Something is broken here.")]
        {
            for (at, _) in text.match_indices(word) {
                out.push(json!({"range": self.range(text, at, at + word.len()), "severity": severity, "message": message, "source": "fake", "code": word.to_lowercase()}));
            }
        }
        Some(Value::Array(out))
    }

    /// The word around byte `offset` of `text`.
    fn word(text: &str, offset: usize) -> Option<(usize, usize)> {
        let start = text[..offset]
            .char_indices()
            .rev()
            .take_while(|(_, c)| is_word(*c))
            .last()
            .map_or(offset, |(i, _)| i);
        let end =
            offset + text[offset..].find(|c: char| !is_word(c)).unwrap_or(text.len() - offset);
        (start < end).then_some((start, end))
    }

    /// Every whole-word occurrence of `word` in `text`.
    fn occurrences(text: &str, word: &str) -> Vec<(usize, usize)> {
        text.match_indices(word)
            .filter(|(at, _)| {
                let before = text[..*at].chars().next_back();
                let after = text[at + word.len()..].chars().next();
                !before.is_some_and(is_word) && !after.is_some_and(is_word)
            })
            .map(|(at, _)| (at, at + word.len()))
            .collect()
    }
}

/// Serves on this process's stdin and stdout (the app's `--fake-language-server`).
pub fn serve_stdio() {
    let seen = Mutex::new(Seen::default());
    let behaviour = Behaviour {
        progress: std::env::var_os("EDITOR_FAKE_LSP_PROGRESS").is_some(),
        ..Behaviour::default()
    };
    serve(io::stdin().lock(), io::stdout().lock(), (&behaviour, &seen));
}

mod answers;
