# Working on a step

Part of the project's rules: [index](project-conventions.md). Related: [writing code](code.md), [the log](logging.md).

- Plans in `docs/plan/NN-*.md` (Romanian): each step gets **Făcut** (what was done, how)
  and **Lăsat** (what wasn't, why) once done.
- **A plan over many parts keeps their list** (asked 2026-12-01): every module (or part) it
  touches, in a table in the plan, with what each needs and its state; one is marked `done`
  only after its step's gate, so none is left out.
- **Gate before every commit**: `./scripts/check.sh` (fmt, clippy host + Windows + Linux, tests,
  check-deps, and web-host's fmt and clippy where a CEF is there) must give only `ok`
  lines (a `skipped` web-host clippy is fine without a CEF); run it in the background. One commit per step, a
  descriptive message (title, then what changed and why), ending with the
  `Co-Authored-By` line. **The title starts with the step it belongs to** (`104c: …`; asked
  2026-12-01): a step's commits are found with `git log --grep '^104c:'` and taken back with
  `git revert`, without touching the others. Never commit `.lumen/`, `.codegraph/` or `.claude/` — except
  `.claude/rules/` (these rules: committed, kept current).
- After a large piece, a **review by a separate agent** (not anchored on the author's view),
  then the findings verified and fixed (or weighed and written down).
- **Never touch the user's real files, keychain, projects or containers**; run the app with
  an isolated `HOME` and `EDITOR_NEW_INSTANCE=1`; snapshots go to the scratchpad; no git
  writes on user repos to test; no dist builds (the user runs them).
- **What the user sees stays**: a change never removes a feature or changes how it behaves
  to save resources; "foarte foarte important să nu stricăm nimic din ce avem deja
  funcțional".
- **Replies to the user are in Romanian**; code, comments, commits and `ROADMAP.md` in
  English; plans (`docs/plan/`) in Romanian.
- **No other products' names** in code, docs, plans or commits (describe the behavior);
  no app name in internal identifiers (`kernel::brand` for what the user sees).
- **Show, don't open**: a visual change is checked with a `--snapshot` (hooks
  `EDITOR_SNAPSHOT_*`, an isolated `HOME`, the real `CARGO_HOME`/`RUSTUP_HOME`), the PNG's
  path given to the user — never opened for them.
- **Commit or push only when the user says so**; push as the project's account
  (`github-microthread`). Releases and dist builds are the user's.
- **Keep the user posted**: a long piece says in a line what it's doing; a new request in
  the middle is noted and done after, unless it's about what's being done.
- **These rules are kept current**: what the user asks more than once becomes a rule here,
  in the file of its topic.
