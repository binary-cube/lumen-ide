//! A request's scripts run around it: their source found and confined, what they see of the request and the response.

use super::*;

/// `path` with its `.` and `..` worked out, if it stays inside `within` (else `None`: a
/// `>>` never writes outside the project). A link inside pointing out isn't followed here:
/// the file's own folder is checked once it exists.
pub(crate) fn confined(path: &Path, within: &Path) -> Option<PathBuf> {
    use std::path::Component;
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::ParentDir => {
                if !out.pop() {
                    return None;
                }
            }
            Component::CurDir => {}
            other => out.push(other),
        }
    }
    if !out.starts_with(within) {
        return None;
    }
    // Its folder, as far as it exists, followed through links: still inside.
    let files = crate::files();
    let real_within = files.canonical(within).unwrap_or_else(|| within.to_path_buf());
    let existing = out.ancestors().find(|a| files.exists(a))?;
    let real = files.canonical(existing)?;
    real.starts_with(&real_within).then_some(out)
}

/// A script's text: written in the file, or the file it names (beside the request's).
pub(super) fn script_source(file: &Path, script: &http_requests::Script) -> Result<String, String> {
    match script {
        http_requests::Script::Inline(source) => Ok(source.clone()),
        http_requests::Script::File(path) => {
            let dir = file.parent().unwrap_or(Path::new("."));
            crate::files().load(&dir.join(path)).map_err(|e| format!("{path}: {e}"))
        }
    }
}

/// The request as its scripts see it: as written.
pub(super) fn script_request(request: &Request) -> ScriptRequest {
    let body = request
        .body
        .iter()
        .map(|part| match part {
            BodyPart::Text(text) => text.clone(),
            BodyPart::File(path) => format!("< {path}"),
        })
        .collect();
    ScriptRequest {
        method: request.method.clone(),
        url: request.url.clone(),
        headers: request.headers.clone(),
        body,
    }
}

/// The most of a body a script is given.
pub(super) const SCRIPT_BODY: usize = 8 * 1024 * 1024;

/// The response as its scripts see it (its body as text, up to [`SCRIPT_BODY`]).
pub(super) fn script_response(response: &http_requests::transport::Incoming) -> ScriptResponse {
    let body = match &response.body {
        IncomingBody::Memory(bytes) => {
            String::from_utf8_lossy(&bytes[..bytes.len().min(SCRIPT_BODY)]).into_owned()
        }
        // A large one in its file: its start read.
        IncomingBody::File { path, .. } => {
            String::from_utf8_lossy(&crate::files().read_head(path, SCRIPT_BODY)).into_owned()
        }
    };
    let charset = response.header("content-type").and_then(|t| {
        t.split(';').find_map(|p| {
            let (key, value) = p.trim().split_once('=')?;
            key.trim().eq_ignore_ascii_case("charset").then(|| value.trim_matches('"').to_owned())
        })
    });
    ScriptResponse {
        status: response.status,
        headers: response.headers.clone(),
        body,
        content_type: response.media_type(),
        charset,
    }
}
