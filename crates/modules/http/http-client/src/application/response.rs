//! A run's response as a tab's model (the component rule): what the tab shows — the run going
//! (what came so far), its failure, or its part made readable once it's done — and, for a
//! page, the page made for the web engine. Making a part readable (a body read from its file,
//! formatted) and making the page are its effects, on the view's pool; a newer run's answer
//! replaces an older one's, and what it made is let go when the tab is purged.

use std::sync::Arc;

use http_client_domain::Files;
use i18n::t;
use kernel::work::Work;
use reactive::{Effects, Model, Tracked, Write};

use crate::format::{self, Kind};
use crate::runs::{Outcome, RunState};
use http_requests::vars::ResolvedRequest;

/// The pool a response is made readable on (its threads named so in the Task Manager).
pub const POOL: &str = "http-view";

/// What of a run a tab shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Part {
    /// The response's body, readable.
    Body,
    /// The request's headers, then the response's.
    Headers,
    /// How long each part took, the redirects.
    Timeline,
    /// The exchange as sent and received (the request's body, the response's headers).
    Raw,
    /// What its scripts did: their tests, their logs (only for a request with scripts).
    Tests,
    /// Its page, shown by the system's web engine (only for an HTML response).
    Preview,
}

impl Part {
    pub const ALL: [Self; 4] = [Self::Body, Self::Headers, Self::Timeline, Self::Raw];

    /// What its tab is derived by (with its node's identity).
    pub fn key(self) -> &'static str {
        match self {
            Self::Body => "response",
            Self::Headers => "headers",
            Self::Timeline => "timeline",
            Self::Raw => "raw",
            Self::Tests => "tests",
            Self::Preview => "preview",
        }
    }

    pub fn title(self) -> String {
        t(match self {
            Self::Body => "http.response_tab",
            Self::Headers => "http.headers_tab",
            Self::Timeline => "http.timeline_tab",
            Self::Raw => "http.raw_tab",
            Self::Tests => "http.tests_tab",
            Self::Preview => "http.preview",
        })
    }

    /// The parts a run's tabs show: the four, its tests when it has scripts, its page when
    /// it's HTML.
    pub fn of(state: &RunState) -> Vec<Self> {
        let outcome = match state {
            RunState::Done(outcome) => Some(outcome),
            _ => None,
        };
        let scripted = outcome.is_some_and(|o| o.script.is_some());
        let page = outcome.is_some_and(|o| crate::page::shows(o));
        Self::ALL
            .into_iter()
            .chain(scripted.then_some(Self::Tests))
            .chain(page.then_some(Self::Preview))
            .collect()
    }
}

/// A request's header as shown: its secrets hidden ([`ResolvedRequest::masked`]); a header
/// that carries credentials hidden whole when a secret went into the request.
fn shown_header(request: &ResolvedRequest, header: &http_requests::Header) -> String {
    let carries = ["authorization", "cookie", "x-api-key", "proxy-authorization"];
    let value = if request.secret && carries.contains(&header.name.to_ascii_lowercase().as_str()) {
        "••••••".to_owned()
    } else {
        request.masked(&header.value)
    };
    format!("{}: {value}", header.name)
}

/// The lines of `part` of `outcome` (the body's: [`done`]'s), and the extension that colors
/// them.
pub(crate) fn part_lines(part: Part, outcome: &Outcome) -> (Vec<String>, &'static str) {
    let request = &outcome.request;
    let response = &outcome.response;
    let header = |h: &http_requests::Header| shown_header(request, h);
    match part {
        Part::Body | Part::Preview => (Vec::new(), "txt"),
        Part::Tests => {
            let mut lines = Vec::new();
            if let Some(run) = &outcome.script {
                for test in &run.tests {
                    lines.push(match &test.failure {
                        None => format!("✓ {}", test.name),
                        Some(why) => format!("✗ {} — {why}", test.name),
                    });
                }
                if let Some(why) = &run.error {
                    lines
                        .push(format!("✗ {}", i18n::tr!("http.script_failed", why = why.as_str())));
                }
                if lines.is_empty() {
                    lines.push(i18n::t("http.no_tests"));
                }
                if !run.logs.is_empty() {
                    lines.push(String::new());
                    lines.push(i18n::t("http.log_title"));
                    lines.extend(run.logs.iter().flat_map(|l| l.lines().map(str::to_owned)));
                }
            }
            (lines, "txt")
        }
        Part::Headers => {
            let mut lines =
                vec![format!("### {} {}", request.method, request.masked(&request.url))];
            lines.extend(request.headers.iter().map(header));
            lines.push(String::new());
            lines.push(format!("### {} {} {}", response.version, response.status, response.reason));
            lines.extend(response.headers.iter().map(|h| format!("{}: {}", h.name, h.value)));
            (lines, "http")
        }
        Part::Timeline => {
            let t = response.timings;
            let ms = |d: std::time::Duration| format!("{} ms", d.as_millis());
            let mut lines = vec![
                format!("{:<20}{}", i18n::t("http.waiting"), ms(t.headers)),
                format!(
                    "{:<20}{}",
                    i18n::t("http.download"),
                    ms(t.total.saturating_sub(t.headers))
                ),
                format!("{:<20}{}", i18n::t("http.total"), ms(t.total)),
            ];
            if !response.hops.is_empty() {
                lines.push(String::new());
                lines.push(i18n::t("http.redirects_title"));
                for hop in &response.hops {
                    lines.push(format!("  {} {} → {}", hop.status, hop.url, hop.location));
                }
            }
            (lines, "txt")
        }
        Part::Raw => {
            let mut lines =
                vec![format!("{} {} HTTP/1.1", request.method, request.masked(&request.url))];
            lines.extend(request.headers.iter().map(header));
            for piece in &request.body {
                lines.push(String::new());
                match piece {
                    http_requests::BodyPart::Text(text) => {
                        lines.extend(request.masked(text).lines().map(str::to_owned))
                    }
                    http_requests::BodyPart::File(path) => lines.push(format!("< {path}")),
                }
            }
            lines.push(String::new());
            lines.push(format!("{} {} {}", response.version, response.status, response.reason));
            lines.extend(response.headers.iter().map(|h| format!("{}: {}", h.name, h.value)));
            (lines, "http")
        }
    }
}

/// The most bytes of a body shown here (the rest: in the editor).
const SHOWN: usize = 2 * 1024 * 1024;

/// The most characters of a line drawn (a minified body is one long line: the rest is in
/// the editor).
pub const LINE_SHOWN: usize = 4_000;

/// A text by its lines: one allocation, where each line starts.
#[derive(Debug, Default)]
pub struct Lines {
    pub text: String,
    starts: Vec<usize>,
}

impl Lines {
    pub fn new(text: String) -> Self {
        let mut starts = vec![0];
        starts.extend(text.match_indices('\n').map(|(i, _)| i + 1).filter(|i| *i < text.len()));
        if text.is_empty() {
            starts.clear();
        }
        Self { text, starts }
    }

    /// No lines at all.
    pub fn is_empty(&self) -> bool {
        self.starts.is_empty()
    }

    pub fn len(&self) -> usize {
        self.starts.len()
    }

    /// Line `i` without its end.
    pub fn get(&self, i: usize) -> &str {
        let start = self.starts[i];
        let end = self.starts.get(i + 1).map_or(self.text.len(), |next| next - 1);
        self.text[start..end].strip_suffix('\r').unwrap_or(&self.text[start..end])
    }

    /// Line `i` as drawn: at most [`LINE_SHOWN`] characters.
    pub fn shown(&self, i: usize) -> &str {
        let line = self.get(i);
        line.char_indices().nth(LINE_SHOWN).map_or(line, |(at, _)| &line[..at])
    }
}

/// A finished run's part made readable (on [`POOL`]).
#[derive(Debug, Default)]
pub struct Body {
    pub lines: Lines,
    pub extension: &'static str,
    /// More than [`SHOWN`]: the rest is in the editor.
    pub cut: bool,
}

/// What the view shows now.
#[derive(Debug, Default)]
pub enum Shown {
    #[default]
    Running,
    /// What came so far, while it goes (a stream of events, a long body).
    Streaming(Body),
    Failed(String),
    /// Its part being made readable until `body` is there.
    Done {
        outcome: Arc<Outcome>,
        body: Option<Body>,
    },
}

/// What a finished run's `part` shows, made readable (on a worker: a body read from its
/// file, formatted).
fn prepare(files: &Files, part: Part, outcome: &Outcome) -> Body {
    // The page shows itself (the web engine): no lines.
    if part == Part::Preview {
        return Body { lines: Lines::new(String::new()), extension: "txt", cut: false };
    }
    if part != Part::Body {
        let (lines, extension) = part_lines(part, outcome);
        return Body { lines: Lines::new(lines.join("\n")), extension, cut: false };
    }
    let response = &outcome.response;
    let kind = format::kind(response.media_type().as_deref());
    let extension = format::extension(response.media_type().as_deref());
    let (text, cut) = match (&response.body, kind) {
        (_, Kind::Image | Kind::Binary) => (t("http.binary_body"), false),
        (http_requests::transport::IncomingBody::Memory(bytes), _) => {
            let cut = bytes.len() > SHOWN;
            (format::readable(kind, &bytes[..bytes.len().min(SHOWN)]), cut)
        }
        (http_requests::transport::IncomingBody::File { path, len }, _) => {
            let head = files.read_head(path, SHOWN);
            (format::readable(kind, &head), *len as usize > SHOWN)
        }
    };
    Body { lines: Lines::new(text), extension, cut }
}

/// The model's state.
#[derive(Debug, Default)]
pub struct Response {
    /// The disk (the domain's port).
    files: Files,
    part: Option<Part>,
    /// What the tab shows now.
    pub shown: Tracked<Shown>,
    /// Its page (Preview), once made.
    pub page: Tracked<Option<Arc<str>>>,
    /// A done run's outcome to make readable; the answers counted (an older one let go).
    asked: Option<Arc<Outcome>>,
    made: u64,
}

/// What changes it.
#[derive(Debug)]
pub enum ResponseMessage {
    /// The part of a run the tab shows.
    Show(Part),
    /// The run as it is now (`None`: gone), and what came so far while it goes.
    Run(Option<RunState>, Option<String>),
    Prepared(u64, Body),
    Paged(u64, Option<String>),
    /// What it made let go (made again from the run when shown next).
    Purge,
}

impl Response {
    /// A model reaching the disk through `files`.
    pub fn new(files: Files) -> Self {
        Self { files, ..Self::default() }
    }
}

impl Model for Response {
    type Message = ResponseMessage;
    const NAME: &'static str = "http-response";

    fn apply(&mut self, message: ResponseMessage, write: &mut Write) {
        match message {
            ResponseMessage::Show(part) => self.part = Some(part),
            ResponseMessage::Run(None, _) => {
                self.shown.set(write, Shown::Failed(t("http.run_gone")))
            }
            ResponseMessage::Run(Some(state), live) => self.run(state, live, write),
            ResponseMessage::Prepared(made, prepared) => {
                if made == self.made {
                    self.shown.update(write, |shown| {
                        if let Shown::Done { body, .. } = shown {
                            *body = Some(prepared);
                        }
                    });
                }
            }
            ResponseMessage::Paged(made, page) => {
                if made == self.made {
                    self.page.set(write, page.map(Arc::from));
                }
            }
            ResponseMessage::Purge => {
                self.made += 1;
                self.asked = None;
                self.shown.set(write, Shown::Running);
                self.page.set_if_changed(write, None);
            }
        }
    }

    fn effects(&mut self, run: &mut Effects<'_, ResponseMessage>) {
        let (Some(outcome), Some(part)) = (self.asked.take(), self.part) else { return };
        let made = self.made;
        if part == Part::Preview {
            // The page made on a worker (a large body is read from its file).
            let paged = Arc::clone(&outcome);
            let job = move || ResponseMessage::Paged(made, crate::page::html_of(&paged));
            run.start_or(Work::on(POOL), ("page", made), (job, ResponseMessage::Paged(made, None)));
        }
        // A part that fell to be made: shown empty, never "being made" for ever.
        let files = self.files.clone();
        let job = move || ResponseMessage::Prepared(made, prepare(&files, part, &outcome));
        let gave = ResponseMessage::Prepared(made, Body::default());
        run.start_or(Work::on(POOL), ("prepare", made), (job, gave));
    }
}

impl Response {
    /// The run as it is now shown: going (what came so far), failed, or done (its part made
    /// readable, once).
    fn run(&mut self, state: RunState, live: Option<String>, write: &mut Write) {
        let was_running = matches!(self.shown.get(), Shown::Running | Shown::Streaming(_));
        match state {
            RunState::Running => {
                let shown = match live {
                    // What came so far (it's small: its last part only), shown as it is.
                    Some(text) => Shown::Streaming(Body {
                        lines: Lines::new(text),
                        extension: "txt",
                        cut: false,
                    }),
                    None => Shown::Running,
                };
                self.shown.set(write, shown);
            }
            RunState::Failed(why) => self.shown.set(write, Shown::Failed(why)),
            RunState::Done(outcome)
                if was_running || !matches!(self.shown.get(), Shown::Done { .. }) =>
            {
                self.made += 1;
                self.asked = Some(Arc::clone(&outcome));
                self.shown.set(write, Shown::Done { outcome, body: None });
            }
            // Already shown: the run's lighter form taken (its body left in its file by the
            // memory budget), so the heavy one goes; what's shown stays as it was made.
            RunState::Done(fresh) => {
                let lighter = matches!(self.shown.get(), Shown::Done { outcome, .. } if !Arc::ptr_eq(outcome, &fresh));
                if lighter {
                    self.shown.update(write, |shown| {
                        if let Shown::Done { outcome, .. } = shown {
                            *outcome = fresh;
                        }
                    });
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/application/response.rs"]
mod tests;
