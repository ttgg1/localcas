# localcas

Native Rust/egui calculator front end for the local SageMath installation. See `docs/superpowers/specs/2026-12-18-localcas-design.md` for the approved design and `docs/superpowers/plans/2026-12-18-localcas-plan.md` for the implementation plan.

## License

`localcas` is public-release software licensed under `GPL-3.0-or-later`. The full unmodified GNU GPL v3 text is in the repository-root `LICENSE` file, and Cargo/PKGBUILD/README metadata declare the same SPDX identifier. By contributing, you agree that your contributions are licensed under `GPL-3.0-or-later`.

## Agent skills

### Issue tracker

Issues live in GitHub Issues on `ttgg1/localcas`; use `gh`. See `docs/agents/issue-tracker.md`.

### Triage labels

Default canonical labels: `needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`. See `docs/agents/triage-labels.md`.

### Domain docs

Single-context layout: root `GLOSSARY.md` and `docs/adr/` when they exist. See `docs/agents/domain.md`.

## Build and test

Fast default suite (routine development; does not launch real Sage, SymPy, Maxima, Qalculate!, or PARI/GP `gp`):

- `cargo build`
- `cargo test`
- `cargo fmt --all -- --check`
- `cargo clippy --all-targets -- -D warnings`

Full suite (real Sage, SymPy, Maxima, Qalculate!, and PARI/GP integration tests; required before commit/merge/PR —
interpreter startup dominates test time, so the default `cargo test` gates the
`worker_protocol` and `sage_bridge` targets behind `sage-tests`,
`sympy_backend` behind `sympy-tests`, `maxima_backend` behind
`maxima-tests`, `qalculate_backend` behind `qalculate-tests`, and
`pari_backend` behind `pari-tests`; the default fast suite never launches
`qalc` or `gp`):

- `CARGO_BUILD_JOBS=$(nproc) cargo test --features sage-tests`
- `CARGO_BUILD_JOBS=$(nproc) cargo test --features sympy-tests`
- `CARGO_BUILD_JOBS=$(nproc) cargo test --features maxima-tests`
- `CARGO_BUILD_JOBS=$(nproc) cargo test --features qalculate-tests`
- `CARGO_BUILD_JOBS=$(nproc) cargo test --features pari-tests`
- `CARGO_BUILD_JOBS=$(nproc) cargo test --features sage-tests,sympy-tests,maxima-tests,qalculate-tests,pari-tests`
- `cargo fmt --all -- --check`
- `cargo clippy --all-targets --features sage-tests,sympy-tests,maxima-tests,qalculate-tests,pari-tests -- -D warnings`

Targeted real-Sage, SymPy, Maxima, Qalculate!, and PARI/GP runs:

- `cargo test --test worker_protocol --features sage-tests`
- `cargo test --test sage_bridge --features sage-tests`
- `cargo test --test sympy_backend --features sympy-tests`
- `cargo test --test maxima_backend --features maxima-tests`
- `cargo test --test qalculate_backend --features qalculate-tests`
- `cargo test --test pari_backend --features pari-tests`

## Execution pipeline

Orchestrator (main session) coordinates implementer and reviewer subagents, using the non-fast model `opencode-go/deepseek-v4.1-flash` (DeepSeek V4.1 Flash 1214) for all pipeline subagents per user direction. Implementers work ticket-by-ticket following the plan; reviewers check each task and then the whole branch using the `code-review` skill (Standards + Spec). Commit and push to the `ttgg1/localcas` repo as work progresses.

## Context-efficient workflow

- **One active task per main-session context.** Finish, review, merge, and clean up the current task before starting the next (except genuinely independent work with a shared Cargo thread budget).
- **Durable progress file.** Keep a compact Markdown progress file for the active task (use `docs/agents/progress-template.md`; store it at `.superpowers/PROGRESS.md` inside the active worktree, which is git-ignored). Update it at every handoff/review/merge boundary. Read only the relevant section with `grep`/`sed`/`head` — never load the whole file or plan into context.
- **Files are handoffs.** Task briefs, implementer reports, review diffs, and fix reports stay on disk. Dispatch prompts point to file paths plus the minimum interface/decision notes; subagents return only status, commits, test summary, concerns, and report path.
- **Read and verify narrowly.** Prefer `rg -n`, `sed -n`, `git diff --stat`, and `tail` of test logs over full-file/full-suite output in the main session. Subagents run their own focused tests; the main session reruns full checks only at branch integration.
- **Compress closed work.** After each task/PR merge, overwrite the progress summary with current state, compress closed conversation ranges, and discard raw logs/tool output. Drop superseded exploration and completed-task detail.
- **Clean up after merge.** Remove merged worktrees, branches, and task scratch/SDD workspaces; GitHub Issues remain the durable long-term queue. Keep only the current task’s progress file and references in active context.
- **Structured checkpoints.** At task boundaries record: current issue/goal, branch + base/HEAD, pushed state, next exact commands, decisions/rulings and their cost if wrong, parked review notes, and remaining queue order.
