//! The steps one request's run goes through ([`super::execute`]): its scripts before and
//! after it, what's sent and how, its client certificate, its body kept and written where
//! it asks.

use super::*;

/// The scripts' engine for `step`: the environment's variables, the file's own.
fn engine(step: Step<'_>) -> http_scripts::QuickJs {
    http_scripts::QuickJs::with_environment(
        step.environments
            .variables(step.environment)
            .into_iter()
            .map(|(name, v)| (name.to_owned(), v.value.clone()))
            .collect(),
    )
    .with_file(step.variables.iter().map(|v| (v.name.clone(), v.value.clone())).collect())
}

/// The request's script before it (`< {% … %}`), if it has one: what it set (this request's
/// variables, the globals it keeps, the headers it adds). Failed: the request's end, said.
pub(super) fn run_before(step: Step<'_>, round: &Iteration) -> Result<Option<ScriptRun>, RunState> {
    let Step { runs, file, request, .. } = step;
    let Some(pre) = &request.pre_script else { return Ok(None) };
    let before = runs.globals();
    let mut run =
        ScriptRun { globals: before.clone(), iteration: round.index, ..ScriptRun::default() };
    match script_source(file, pre) {
        Ok(source) => {
            engine(step).run((&source, Phase::Before), (&script_request(request), None), &mut run);
        }
        Err(why) => run.error = Some(why),
    }
    runs.apply_globals(&before, &run.globals);
    runs.apply_headers(&run.headers);
    if let Some(why) = &run.error {
        return Err(RunState::Failed(i18n::tr!("http.script_failed", why = why.as_str())));
    }
    Ok(Some(run))
}

/// The request's script after it (`> {% … %}`, `> ./handler.js`): its tests, its logs, on what
/// the one before kept.
pub(super) fn run_after(
    (step, round): (Step<'_>, &Iteration),
    (post, kept): (&http_requests::Script, Option<ScriptRun>),
    response: &http_requests::transport::Incoming,
) -> ScriptRun {
    let Step { runs, file, request, .. } = step;
    let mut run = kept.unwrap_or_default();
    let before = runs.globals();
    run.globals = before.clone();
    run.iteration = round.index;
    run.headers.clear();
    match script_source(file, post) {
        Ok(source) => engine(step).run(
            (&source, Phase::After),
            (&script_request(request), Some(&script_response(response))),
            &mut run,
        ),
        Err(why) => run.error = Some(why),
    }
    runs.apply_globals(&before, &run.globals);
    runs.apply_headers(&run.headers);
    run
}

/// What's sent: the resolved request, its files' parts beside its file, the scripts' global
/// headers after its own.
pub(super) fn outgoing(
    resolved: &http_requests::vars::ResolvedRequest,
    (file, runs): (&Path, &Runs),
) -> Outgoing {
    let dir = file.parent().map_or_else(PathBuf::new, Path::to_path_buf);
    let body = resolved
        .body
        .iter()
        .map(|part| match part {
            BodyPart::Text(text) => OutgoingPart::Bytes(text.clone().into_bytes()),
            BodyPart::File(path) => OutgoingPart::File(dir.join(path)),
        })
        .collect();
    let mut headers = resolved.headers.clone();
    for (name, value) in runs.global_headers() {
        if !headers.iter().any(|h| h.name.eq_ignore_ascii_case(&name)) {
            headers.push(http_requests::Header { name, value });
        }
    }
    Outgoing { method: resolved.method.clone(), url: resolved.url.clone(), headers, body }
}

/// How it's sent: its directives (redirects, timeouts), a large body read into `folder`, the
/// environment's `SSLConfiguration` (the server's certificate checked or not), HTTP/2 as the
/// request line asks.
pub(super) fn send_options(
    request: &Request,
    (ssl, folder): (&http_requests::env::Ssl, &Path),
) -> SendOptions {
    SendOptions {
        follow_redirects: !request.options.no_redirect,
        timeout: request.options.timeout.or(SendOptions::default().timeout),
        connect_timeout: request
            .options
            .connection_timeout
            .or(SendOptions::default().connect_timeout),
        spill_dir: Some(folder.join("bodies")),
        verify_tls: ssl.verify_host,
        http2: http_requests::transport::Http2::written(request.version.as_deref()),
        ..SendOptions::default()
    }
}

/// The client's certificate, read here (on the run's worker) beside the environment's file;
/// asked for but not read: why (it isn't sent without it — the server would answer as to
/// anyone, or refuse with a reason less clear).
pub(super) fn client_certificate(
    (file, runs): (&Path, &Runs),
    ssl: &http_requests::env::Ssl,
) -> Result<Option<http_requests::transport::ClientCertificate>, String> {
    let Some(cert) = &ssl.client_certificate else { return Ok(None) };
    let dir = http_environments::folder_for(file, runs.root().as_deref());
    let files = crate::files();
    let read = |name: &str| files.read_bytes(&dir.join(name)).map_err(|e| format!("{name}: {e}"));
    let chain = read(cert)?;
    let key = match &ssl.client_key {
        Some(key) => read(key)?,
        None => chain.clone(),
    };
    Ok(Some(http_requests::transport::ClientCertificate { chain, key }))
}

/// Where the response is kept: saved with the history, or (`@no-log`) not saved — a large body
/// still read into a file (to show), only the newest of those kept; one held in memory past
/// [`NOT_LOGGED_KEPT`] gets a private copy beside them, which the memory budget can leave it in.
pub(super) fn keep_body(
    request: &Request,
    folder: &Path,
    response: &mut http_requests::transport::Incoming,
) -> Kept {
    if !request.options.no_log {
        return (save(folder, response), None);
    }
    let kept = match &response.body {
        IncomingBody::Memory(bytes) if bytes.len() > NOT_LOGGED_KEPT => {
            keep_private(&folder.join("bodies"), bytes)
        }
        _ => None,
    };
    if matches!(response.body, IncomingBody::File { .. }) || kept.is_some() {
        keep_newest(&folder.join("bodies"));
    }
    (None, kept)
}

/// `>> file` / `>>! file`: the body written there too, in the project only (`path`: the file
/// as resolved).
pub(super) fn write_saved(
    (save_to, path): (&http_requests::SaveTo, &str),
    (file, runs): (&Path, &Runs),
    response: &http_requests::transport::Incoming,
) -> Result<(), String> {
    let dir = file.parent().unwrap_or(Path::new("."));
    let within = runs.root().unwrap_or_else(|| dir.to_path_buf());
    match confined(&dir.join(path), &within) {
        Some(to) => write_response_to(response, &to, save_to.replace),
        None => Err(i18n::tr!("http.save_outside", path = path)),
    }
}

/// Values as plain variables (none secret).
pub(super) fn plain(map: &std::collections::BTreeMap<String, String>) -> Variables {
    map.iter().map(|(k, v)| (k.clone(), http_requests::vars::Value::plain(v.clone()))).collect()
}

/// A request's own variables: what its script set, the configuration's OAuth tokens it names
/// (`{{$auth.token("id")}}`, had first on this worker), this round's element of a collection
/// over everything else. A token not had: the request's end, said.
pub(super) fn own_variables(
    (step, round): (Step<'_>, &Iteration),
    script: Option<&ScriptRun>,
) -> Result<Variables, RunState> {
    let mut own = script.map(|s| plain(&s.variables)).unwrap_or_default();
    oauth_tokens(step, &mut own).map_err(RunState::Failed)?;
    if let Some((name, value)) = &round.value {
        own.insert(name.clone(), http_requests::vars::Value::plain(value.clone()));
    }
    Ok(own)
}

/// How the request is sent (see [`send_options`]), with its client certificate; one asked
/// for but not read: the request's end, said.
pub(super) fn prepared_options(step: Step<'_>, folder: &Path) -> Result<SendOptions, RunState> {
    let Step { runs, environments, file, request, environment, .. } = step;
    let ssl = environments.ssl(environment);
    let mut options = send_options(request, (&ssl, folder));
    options.client_certificate = client_certificate((file, runs), &ssl)
        .map_err(|why| RunState::Failed(i18n::tr!("http.client_cert", why = why.as_str())))?;
    Ok(options)
}

/// Where a response's body was kept: saved with the history, or a private copy (`@no-log`).
pub(super) type Kept = (Option<PathBuf>, Option<PathBuf>);

/// A request's variables, by name.
pub(super) type Variables = std::collections::BTreeMap<String, http_requests::vars::Value>;

/// The request sent, its body told to `live` as it comes, with the cookies kept (unless it
/// says not to): counted for a profile (how many, never what or where), timed on this worker,
/// and what went and came counted (once it went; a compressed body as unpacked).
pub(super) fn send(
    step: Step<'_>,
    (outgoing, options, folder): (&Outgoing, &SendOptions, &Path),
    live: &dyn Fn(&[u8]),
) -> Result<http_requests::transport::Incoming, TransportError> {
    let Step { runs, request, cancel, .. } = step;
    let before = (!request.options.no_cookie_jar).then(|| cookies(runs, folder));
    let mut jar = before.clone();
    kernel::probe::count("http-client", "requests", 1);
    let sent = {
        let _timed = kernel::probe::time("http-client", "request");
        transport().send_streaming(outgoing, (options, cancel), (jar.as_mut(), live))
    };
    if let Ok(response) = &sent {
        runs.traffic.sent(outgoing_bytes(outgoing));
        runs.traffic.received(incoming_bytes(response));
    }
    if let (Some(before), Some(after)) = (before, jar) {
        keep_cookies(runs, folder, (&before, &after));
    }
    sent
}

/// The run's end: its script after it (`> {% … %}`, `> ./handler.js`: its tests, its logs), a
/// `>>`'s failure told with what its scripts tell, the outcome.
pub(super) fn done(
    (step, round): (Step<'_>, &Iteration),
    (resolved, response): (
        http_requests::vars::ResolvedRequest,
        http_requests::transport::Incoming,
    ),
    (mut script, (saved, kept), wrote): (Option<ScriptRun>, Kept, Option<Result<(), String>>),
) -> RunState {
    let json = Outcome::json_of(&response);
    if let Some(post) = &step.request.post_script {
        script = Some(run_after((step, round), (post, script.take()), &response));
    }
    if let Some(Err(why)) = wrote {
        script.get_or_insert_with(Default::default).logs.push(why);
    }
    RunState::Done(Arc::new(Outcome { request: resolved, response, saved, kept, json, script }))
}
