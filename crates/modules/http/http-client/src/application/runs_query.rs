//! What a project's runs say, asked of their list: the engine's (a chain's step on its
//! worker) and the views' (what was published to them) ask the same way.

use std::path::Path;
use std::sync::Arc;

use ui_components::editor_toolbar::{MarkState, StatementMark, text_hash};

use crate::runs::{Outcome, Run, RunId, RunState};

/// What their responses hold in memory.
pub fn memory(runs: &[Run]) -> u64 {
    runs.iter()
        .map(|r| match &r.state {
            RunState::Done(outcome) => outcome.held() as u64,
            RunState::Running | RunState::Failed(_) => 0,
        })
        .sum()
}

/// How many runs there are and how many are going.
pub fn counts(runs: &[Run]) -> (usize, usize) {
    (runs.len(), runs.iter().filter(|r| matches!(r.state, RunState::Running)).count())
}

/// Run `id`.
pub fn run(runs: &[Run], id: RunId) -> Option<&Run> {
    runs.iter().find(|r| r.id == id)
}

/// Whether a run of `file` is going.
pub fn running(runs: &[Run], file: &Path) -> bool {
    runs.iter().any(|r| r.file == file && matches!(r.state, RunState::Running))
}

/// The newest response of the request named `name` in `file`.
pub fn latest(runs: &[Run], (file, name): (&Path, &str)) -> Option<Arc<Outcome>> {
    runs.iter().rev().find_map(|r| match &r.state {
        RunState::Done(outcome) if r.file == file && r.label == name => Some(Arc::clone(outcome)),
        _ => None,
    })
}

/// The run going for request `label` of `file`, if one is.
pub fn running_for(runs: &[Run], (file, label): (&Path, &str)) -> Option<RunId> {
    let latest = runs.iter().rev().find(|r| r.file == file && r.label == label)?;
    matches!(latest.state, RunState::Running).then_some(latest.id)
}

/// The latest run's state of each of `labels` (requests of `file`).
pub fn states(runs: &[Run], (file, labels): (&Path, &[String])) -> Vec<Option<RunState>> {
    labels
        .iter()
        .map(|label| {
            runs.iter().rev().find(|r| r.file == file && r.label == *label).map(|r| r.state.clone())
        })
        .collect()
}

/// `file`'s gutter marks: each request's latest run (its request line, unchanged since):
/// running, done, failed; `parsed`: the file now (`text` read), its other requests ready to
/// run.
pub fn marks(
    runs: &[Run],
    file: &Path,
    (parsed, text): (&http_requests::HttpFile, &str),
) -> Vec<StatementMark> {
    parsed
        .requests
        .iter()
        .filter_map(|request| {
            let line = request.line_range.clone();
            let hash = text_hash(text.get(line.clone())?);
            let ran =
                runs.iter().rev().find(|r| r.file == file && r.line == line && r.hash == hash);
            let state = match ran.map(|r| &r.state) {
                Some(RunState::Running) => MarkState::Running,
                Some(RunState::Done(outcome)) if outcome.response.status < 400 => MarkState::Done,
                Some(RunState::Done(_) | RunState::Failed(_)) => MarkState::Failed,
                None => MarkState::Runnable,
            };
            Some(StatementMark { range: line, hash, state })
        })
        .collect()
}
