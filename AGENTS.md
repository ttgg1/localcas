# localcas

Native Rust/egui calculator front end for the local SageMath installation. See `docs/superpowers/specs/2026-12-18-localcas-design.md` for the approved design and `docs/superpowers/plans/2026-12-18-localcas-plan.md` for the implementation plan.

## Agent skills

### Issue tracker

Issues live in GitHub Issues on `ttgg1/localcas`; use `gh`. See `docs/agents/issue-tracker.md`.

### Triage labels

Default canonical labels: `needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`. See `docs/agents/triage-labels.md`.

### Domain docs

Single-context layout: root `GLOSSARY.md` and `docs/adr/` when they exist. See `docs/agents/domain.md`.

## Build and test

- `cargo build`
- `cargo test`
- `cargo fmt --all -- --check`
- `cargo clippy --all-targets -- -D warnings`

## Execution pipeline

Orchestrator (main session) coordinates implementer and reviewer subagents, using `opencode-go/deepseek-v4.1-flash-fast` (DeepSeek V4.1 Flash 1214 Fast) for subagents per user direction; non-fast `opencode-go/deepseek-v4.1-flash` is also permitted. Implementers work ticket-by-ticket following the plan; reviewers check each task and then the whole branch using the `code-review` skill (Standards + Spec). Commit and push to the private `ttgg1/localcas` repo as work progresses.
