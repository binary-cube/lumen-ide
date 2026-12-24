//! cURL in and out: a resolved request as a `curl` command (to share, to run in a terminal),
//! and a `curl` command pasted (from a browser's "Copy as cURL", a docs page) as a request of
//! a `.http` file.

use crate::model::BodyPart;
use crate::vars::ResolvedRequest;

/// `text` quoted for a POSIX shell (single quotes, a single quote inside closed and opened
/// again).
fn quote(text: &str) -> String {
    if !text.is_empty()
        && text.chars().all(|c| c.is_ascii_alphanumeric() || "-_./:=@%+,".contains(c))
    {
        return text.to_owned();
    }
    format!("'{}'", text.replace('\'', r"'\''"))
}

/// `request` as a `curl` command, one option a line.
/// `request` as PHP code sending it with Guzzle ("Convert to PHP / Guzzle").
pub fn to_guzzle(request: &ResolvedRequest) -> String {
    let php = |text: &str| format!("'{}'", text.replace('\\', "\\\\").replace('\'', "\\'"));
    let mut out = String::from("$client = new \\GuzzleHttp\\Client();\n");
    out.push_str(&format!(
        "$response = $client->request({}, {}, [\n",
        php(&request.method),
        php(&request.url)
    ));
    if !request.headers.is_empty() {
        out.push_str("    'headers' => [\n");
        for header in &request.headers {
            out.push_str(&format!("        {} => {},\n", php(&header.name), php(&header.value)));
        }
        out.push_str("    ],\n");
    }
    match request.body.as_slice() {
        [] => {}
        [BodyPart::File(path)] => {
            out.push_str(&format!("    'body' => fopen({}, 'r'),\n", php(path)))
        }
        parts => {
            let text: String = parts
                .iter()
                .map(|p| match p {
                    BodyPart::Text(t) => t.clone(),
                    BodyPart::File(path) => format!("< {path}"),
                })
                .collect();
            out.push_str(&format!("    'body' => {},\n", php(&text)));
        }
    }
    out.push_str("]);\n");
    out
}

pub fn to_curl(request: &ResolvedRequest) -> String {
    let mut parts = vec![format!("curl -X {}", request.method), quote(&request.url)];
    for header in &request.headers {
        parts.push(format!("-H {}", quote(&format!("{}: {}", header.name, header.value))));
    }
    for part in &request.body {
        match part {
            BodyPart::Text(text) => parts.push(format!("--data-raw {}", quote(text))),
            BodyPart::File(path) => {
                parts.push(format!("--data-binary {}", quote(&format!("@{path}"))))
            }
        }
    }
    parts.join(" \\\n  ")
}

/// A shell command's words (quotes, escapes and line continuations as a POSIX shell reads
/// them; `$'…'` too, browsers write it).
fn words(command: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut word = String::new();
    let mut started = false;
    let mut chars = command.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                // A line continued.
                Some('\n') => {}
                Some('\r') => {
                    chars.next_if_eq(&'\n');
                }
                Some(next) => {
                    word.push(next);
                    started = true;
                }
                None => {}
            },
            '\'' => {
                started = true;
                for c in chars.by_ref() {
                    if c == '\'' {
                        break;
                    }
                    word.push(c);
                }
            }
            '$' if chars.peek() == Some(&'\'') => {
                chars.next();
                started = true;
                while let Some(c) = chars.next() {
                    match c {
                        '\'' => break,
                        '\\' => match chars.next() {
                            Some('n') => word.push('\n'),
                            Some('t') => word.push('\t'),
                            Some('r') => word.push('\r'),
                            Some(other) => word.push(other),
                            None => {}
                        },
                        _ => word.push(c),
                    }
                }
            }
            '"' => {
                started = true;
                while let Some(c) = chars.next() {
                    match c {
                        '"' => break,
                        '\\' => {
                            if let Some(next) = chars.next() {
                                if !matches!(next, '"' | '\\' | '$' | '`') {
                                    word.push('\\');
                                }
                                word.push(next);
                            }
                        }
                        _ => word.push(c),
                    }
                }
            }
            c if c.is_whitespace() => {
                if started {
                    out.push(std::mem::take(&mut word));
                    started = false;
                }
            }
            c => {
                word.push(c);
                started = true;
            }
        }
    }
    if started {
        out.push(word);
    }
    out
}

/// `bytes` in Base64 (standard alphabet, padded).
pub fn base64(bytes: &[u8]) -> String {
    kernel::hash::base64(bytes)
}

/// A `curl` command as a request of a `.http` file (`None`: not a `curl` command, or no URL
/// in it). What a request can't say (`--compressed`, `-L`, `-s`…) is left out.
pub fn from_curl(command: &str) -> Option<String> {
    Curl::read(command)?.request()
}

/// What a `curl` command asks for, read from its words.
#[derive(Debug, Default)]
struct Curl {
    method: Option<String>,
    url: Option<String>,
    headers: Vec<String>,
    data: Vec<String>,
    /// `-G`: the data goes in the URL's query.
    get: bool,
    /// `-d @file`: the body read from that file (`< file` in a request).
    from_file: Option<String>,
}

impl Curl {
    /// The command's words read (`None`: not a `curl` command).
    fn read(command: &str) -> Option<Self> {
        let words = words(command.trim());
        let mut words = words.into_iter();
        if words.next().as_deref() != Some("curl") {
            return None;
        }
        let mut c = Self::default();
        while let Some(word) = words.next() {
            let (flag, inline) = match word.split_once('=') {
                Some((flag, value)) if word.starts_with("--") => {
                    (flag.to_owned(), Some(value.to_owned()))
                }
                _ => (word.clone(), None),
            };
            let mut value = || inline.clone().or_else(|| words.next());
            match flag.as_str() {
                "-X" | "--request" => c.method = value(),
                "-H" | "--header" => c.headers.extend(value()),
                "-d" | "--data" | "--data-raw" | "--data-ascii" | "--data-binary"
                | "--data-urlencode" => match value() {
                    Some(v) if flag != "--data-raw" && v.starts_with('@') => {
                        c.from_file = Some(v[1..].to_owned());
                    }
                    v => c.data.extend(v),
                },
                "--json" => {
                    c.data.extend(value());
                    c.headers.push("Content-Type: application/json".to_owned());
                    c.headers.push("Accept: application/json".to_owned());
                }
                "-u" | "--user" => {
                    if let Some(user) = value() {
                        c.headers.push(format!("Authorization: Basic {}", base64(user.as_bytes())));
                    }
                }
                "-A" | "--user-agent" => {
                    c.headers.extend(value().map(|v| format!("User-Agent: {v}")))
                }
                "-b" | "--cookie" => c.headers.extend(value().map(|v| format!("Cookie: {v}"))),
                "-e" | "--referer" => c.headers.extend(value().map(|v| format!("Referer: {v}"))),
                "--url" => c.url = value(),
                "-G" | "--get" => c.get = true,
                // Options taking a value that a request doesn't need.
                "-o" | "--output" | "-m" | "--max-time" | "--connect-timeout" | "-x"
                | "--proxy" | "-w" | "--write-out" | "--retry" => {
                    value();
                }
                other if other.starts_with('-') => {}
                _ if c.url.is_none() => c.url = Some(word),
                _ => {}
            }
        }
        Some(c)
    }

    /// The request as a `.http` file writes it (`None`: no URL).
    fn request(self) -> Option<String> {
        let mut url = self.url?;
        let body = match self.from_file {
            Some(path) => format!("< {path}"),
            None => self.data.join("&"),
        };
        if self.get && !body.is_empty() {
            url.push(if url.contains('?') { '&' } else { '?' });
            url.push_str(&body);
        }
        let has_body = !self.get && !body.is_empty();
        let method =
            self.method.unwrap_or_else(|| if has_body { "POST" } else { "GET" }.to_owned());
        let mut out = format!("{} {url}\n", method.to_ascii_uppercase());
        let typed =
            self.headers.iter().any(|h| h.to_ascii_lowercase().starts_with("content-type:"));
        for header in &self.headers {
            out.push_str(header);
            out.push('\n');
        }
        if has_body {
            if !typed {
                out.push_str("Content-Type: application/x-www-form-urlencoded\n");
            }
            out.push('\n');
            out.push_str(&body);
            out.push('\n');
        }
        Some(out)
    }
}

#[cfg(test)]
#[path = "../tests/unit/curl.rs"]
mod tests;
