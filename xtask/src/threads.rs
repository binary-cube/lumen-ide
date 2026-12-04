//! How the sources use threads and what they share with them (plan 104f): a thread made
//! outside `kernel::work` says why (`// own thread:` above it); a module's thread doesn't
//! sleep (a wait is the process's clock's); a module's state shared with workers
//! (`Arc<Mutex>` / `Arc<RwLock>`) says why (`// shared with workers:`); a module's channel is
//! a stream that says so (`// a stream:`; a result is a `Pending`, plan 104z); a module has
//! no waker type of its own (`kernel::Wake`). What was there before is listed by file
//! (`xtask/data/{threads,sleeps,shared-locks,channels,wake-aliases}.txt`, `path count`) and
//! only shrinks. Binding since plan 104p: one more than listed fails `check-deps`. The
//! system's clock is read through `kernel::time::now()` (plan 110: a test may stop it); a
//! direct `Instant::now()` says why it must be real (`// real time:`), those from before
//! listed in `xtask/data/clock-reads.txt`.

use std::collections::BTreeMap;

use crate::app_sources::{Source, code_of};

/// What is looked for, where, and how one says why.
pub struct Rule {
    /// Its name in the messages.
    pub name: &'static str,
    /// Its list, from the workspace's root.
    pub listed: &'static str,
    /// The sources it looks at (paths from `crates/`).
    within: fn(&str) -> bool,
    /// How many of it a line of code holds.
    found: fn(&str) -> usize,
    /// What a comment above one says to make it allowed, any of them (none: it can only be
    /// listed).
    marks: &'static [&'static str],
    /// What to do instead.
    advice: &'static str,
}

/// How many lines of comments above a site are read for its mark.
const REACH: usize = 4;

fn count(line: &str, needle: &str) -> usize {
    line.matches(needle).count()
}

/// The channels a line makes: `mpsc::channel()`, a `channel()` / `channel::<…>()` imported,
/// one passed as a function (`(channel)`), a `sync_channel`.
fn channels(line: &str) -> usize {
    let word = |at: usize| {
        !line[..at].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_')
    };
    let made = line
        .match_indices("channel")
        .filter(|(at, _)| word(*at))
        .filter(|(at, _)| {
            let rest = &line[at + "channel".len()..];
            rest.starts_with('(') || rest.starts_with("::<") || rest.starts_with(')')
        })
        .count();
    made + count(line, "sync_channel(")
}

/// A type of a module's own for a waker: `type Wake = …`, or any name given to
/// `Arc<dyn Fn() + Send + Sync>` (however it's made visible, generic or not).
fn waker_type(line: &str) -> usize {
    let line = line.trim_start();
    let Some(at) = line.find("type ") else { return 0 };
    let before = &line[..at];
    let visible = before.is_empty() || (before.starts_with("pub") && before.ends_with(' '));
    let Some((name, value)) = line[at + "type ".len()..].split_once('=') else { return 0 };
    let name = name.split('<').next().unwrap_or_default().trim();
    let value: String = value.chars().filter(|c| !c.is_whitespace()).collect();
    let a_waker = name == "Wake" || name == "Waker" || value.starts_with("Arc<dynFn()+Send+Sync>");
    usize::from(visible && a_waker)
}

fn outside_kernel(path: &str) -> bool {
    !path.starts_with("kernel/")
}

fn in_modules(path: &str) -> bool {
    path.starts_with("modules/")
}

/// Every source but the clock itself (`kernel::time`) and the snapshots' scripted scenes.
fn outside_the_clock(path: &str) -> bool {
    path != "kernel/kernel/src/time.rs" && !path.contains("/src/snapshot/")
}

/// The rules, in the order they're told.
pub const RULES: &[Rule] = &[
    Rule {
        name: "a thread of its own",
        listed: "xtask/data/threads.txt",
        within: outside_kernel,
        found: |l| {
            count(l, "thread::Builder::new")
                + count(l, "thread::spawn(")
                + count(l, "thread::scope(")
                + usize::from(l.contains(".spawn_scoped(") && !l.contains("Builder::new"))
        },
        marks: &["own thread:"],
        advice: "use a pool (`kernel::work`), or say why above it (`// own thread: why`)",
    },
    Rule {
        name: "a module's thread asleep",
        listed: "xtask/data/sleeps.txt",
        within: in_modules,
        found: |l| {
            if l.contains("fn sleep(") {
                return 0;
            }
            count(l, "thread::sleep(")
        },
        marks: &[],
        advice: "wait on the process's clock (`kernel::work::after` / `every`)",
    },
    Rule {
        name: "a module's state shared with workers",
        listed: "xtask/data/shared-locks.txt",
        within: in_modules,
        found: |l| count(l, "Arc<Mutex<") + count(l, "Arc<RwLock<"),
        marks: &["shared with workers:"],
        advice: "take results at the poll (`kernel::work::Pending`), or say why above it \
                 (`// shared with workers: why`)",
    },
    Rule {
        name: "a module's channel",
        listed: "xtask/data/channels.txt",
        within: in_modules,
        found: channels,
        marks: &["a stream:", "a reply:"],
        advice: "a result taken at the poll is a `kernel::work::Pending` (a model's: its \
                 `Inbox`); a stream of values says so above it (`// a stream: what flows`), a \
                 reply that may be refused (its sender dropped for \"no\") too (`// a reply: …`)",
    },
    Rule {
        name: "a module's own waker type",
        listed: "xtask/data/wake-aliases.txt",
        within: in_modules,
        found: waker_type,
        marks: &[],
        advice: "use `kernel::Wake`",
    },
    Rule {
        name: "the system's clock read directly",
        listed: "xtask/data/clock-reads.txt",
        within: outside_the_clock,
        found: |l| count(l, "Instant::now()"),
        marks: &["real time:"],
        advice: "read `kernel::time::now()` (a test may stop it: plan 110), or say why it must \
                 be the real time above it (`// real time: a measurement…`)",
    },
];

/// Whether a source is a test's (never looked at).
fn is_test(path: &str) -> bool {
    path.contains("/tests/") || path.contains("/benches/")
}

/// How many unmarked sites of `rule` each source holds (paths from `crates/`; none left out).
pub fn sites(rule: &Rule, sources: &[Source]) -> BTreeMap<String, usize> {
    let mut found = BTreeMap::new();
    for source in sources.iter().filter(|s| !is_test(&s.path) && (rule.within)(&s.path)) {
        let lines: Vec<&str> = source.text.lines().collect();
        let mut n = 0;
        for (at, line) in lines.iter().enumerate() {
            let here = (rule.found)(code_of(line));
            if here == 0 {
                continue;
            }
            let marked = rule.marks.iter().any(|mark| {
                lines[at.saturating_sub(REACH)..at].iter().any(|above| above.contains(mark))
            });
            if !marked {
                n += here;
            }
        }
        if n > 0 {
            found.insert(source.path.clone(), n);
        }
    }
    found
}

/// A list read (`path count` a line; `#` comments).
pub fn read_listed(text: &str) -> BTreeMap<String, usize> {
    text.lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .filter_map(|l| {
            let (path, n) = l.rsplit_once(' ')?;
            Some((path.to_owned(), n.parse().ok()?))
        })
        .collect()
}

/// What `rule` tells of `sources` against what was listed: one more than listed, or fewer
/// (the list then follows it down).
pub fn warnings(rule: &Rule, sources: &[Source], listed: &BTreeMap<String, usize>) -> Vec<String> {
    let now = sites(rule, sources);
    let mut told = Vec::new();
    for (path, &n) in &now {
        let before = listed.get(path).copied().unwrap_or(0);
        if n > before {
            told.push(format!(
                "{path}: {} {} more than listed in {}: {}",
                n - before,
                rule.name,
                rule.listed,
                rule.advice
            ));
        }
    }
    for (path, &before) in listed {
        let n = now.get(path).copied().unwrap_or(0);
        if n < before {
            told.push(format!(
                "{path}: {n} {} now, listed at {before}: write {n} in {}",
                rule.name, rule.listed
            ));
        }
    }
    told
}

/// `rule`'s list as the sources are now (to start it).
pub fn list_now(rule: &Rule, sources: &[Source]) -> String {
    let mut text = format!(
        "# {} (plan 104f), by file (`path count`, from crates/): there before; only shrinks.\n",
        rule.name
    );
    for (path, n) in sites(rule, sources) {
        text.push_str(&format!("{path} {n}\n"));
    }
    text
}

#[cfg(test)]
#[path = "../tests/unit/threads.rs"]
mod tests;
