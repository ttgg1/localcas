# localcas Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build `localcas`, a native Rust/egui desktop calculator front end for the local SageMath installation, with friendly math entry, live LaTeX preview, contextual help, two switchable layouts, and a persistent Sage bridge.

**Architecture:** A single Rust binary crate with pure modules `mathlang` (lexer → parser → AST → LaTeX/Sage lowering), `sage` (JSON-lines Python worker + supervising thread with queue/cancel/replay), `render` (RaTeX rasterization and egui texture cache), `help` (static registry, context lookup, templates, completions), and `app` (eframe UI with one shared `Session` rendered as either the Rail or Desk layout). No async runtime, no webview, no Jupyter; UI never blocks on Sage.

**Tech Stack:** Rust 1.100.1 (`edition = "2021"`), eframe/egui 0.38, RaTeX 0.1.16 (`ratex-parser`, `ratex-layout`, `ratex-render`, `ratex-katex-fonts` — builder confirms exact crate APIs), `serde`/`serde_json`, `image` (PNG), local Sage 10.10.

**Spec:** `docs/superpowers/specs/2026-12-18-localcas-design.md` (approved 2026-12-18; currently also at `/home/paul/.opencode/plan/2026-12-18-localcas-design.md`, copied into the repo in Task 1)

## Global Constraints

- Target is this Linux machine: Sage 10.10 at `/usr/bin/sage`; `/usr/bin/python` can `import sage.all`; **`sage -python` is unsupported here** — discovery must probe a working Sage-capable Python rather than assume it.
- Friendly Sage lowering emits **Python-syntax code** (`**`, `oo`, `pi`, `N(expr, digits=n)` — note `digits=` keyword, not positional bits) evaluated in a persistent namespace seeded from `sage.all`; unbound identifiers become symbolic variables via `var()`.
- Raw `sage:` lines are run with Sage's preparser (`sage.repl.preparse.preparse`) and share the same namespace.
- UI must never block on Sage I/O; one calculation in flight, FIFO queue, request IDs, cancel running = kill/restart/replay recorded successful assignments; cancelling queued = remove; cancel queue keeps running.
- Every entry can show its equivalent Sage code; raw Sage is always available; no webview/Jupyter/Electron; runtime works offline.
- `N(expr, digits)` means decimal significant digits (`approx(pi, 10)` → `3.141592654`).
- Layouts: Rail (`REPL + help rail`) and Desk (`Calculator desk`) are views over one shared `Session`; help is docked in Rail and a toggleable drawer in Desk; layout switch preserves input, history, selection, pending work.
- Persist settings and history as JSON in XDG dirs; history capped at 200; namespace starts fresh per launch (replayed only within a session after worker restart).
- **Public release (Task 41):** the repository `ttgg1/localcas` is prepared for public release under **GPL-3.0-or-later** with root `LICENSE`, matching Cargo/PKGBUILD/README metadata, release tarball/installer/PKGBUILD license installation, and public-facing docs. Owner confirmation is still required before flipping repository visibility or publishing a stable release.
- All orchestrator/implementer/reviewer subagents run on the non-fast model `opencode-go/deepseek-v4.1-flash` (DeepSeek V4.1 Flash 1214), per user direction; commit after every task; push to the `ttgg1/localcas` repo as work progresses.
- **Packaging (v1, Linux x86_64 only):** ship an installable self-contained release binary distributed via GitHub Releases. A nightly GitHub Actions workflow (`.github/workflows/nightly.yml`; schedule + `workflow_dispatch` + push to `main`) builds `cargo build --release --locked` and publishes/updates a rolling `nightly` pre-release with assets `localcas-x86_64-unknown-linux-gnu.tar.gz` (binary `localcas` at archive root) and `SHA256SUMS`; `scripts/install.sh` honors `LOCALCAS_RELEASE_BASE_URL` when set and otherwise uses an authenticated `gh` CLI, then `GH_TOKEN`/`GITHUB_TOKEN`, then a direct public release download fallback, verifies SHA-256, and installs the binary, desktop entry, icon, and `LICENSE` without root. Repo-root `PKGBUILD` packages the same prebuilt tarball for Arch-family systems (`depends` `sagemath`, `glibc`, `gcc-libs`; `license=('GPL-3.0-or-later')`; installs `/usr/share/licenses/localcas/LICENSE`); `scripts/test-pkgbuild.sh` covers syntax, `package()`, and a real `makepkg` build against a fake `file://` release tarball.
- **Color schemes (v1):** named curated scheme table (default dark "Dark Laboratory", light, high-contrast, and editor-style themes) drives egui visuals, typeset math foreground color, and plot palette (background, grid, box/axes, curve ramp); settings picker live-applies and persists the scheme id (default for missing/unknown); plot requests carry the active plot style so plots render in scheme colors (transparent Sage save composited onto scheme plot surface; already-rendered history plots store their background/style so they remain legible). Tests for scheme completeness, WCAG selection-text contrast, math style color, plot styling/rendering, settings round-trip; scheme data is in-app/offline.
- `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` clean before completion.

## Review Focus

Inputs/failure modes implied by the spec that no single feature test naturally covers — each line gets a test in the owning task:

1. **Empty/whitespace input, `sage:` with no code, Unicode/greek input while typing** — must never panic; empty evaluates as a friendly diagnostic and `sage:`-only reports missing Sage code without calling the bridge. Tests in Tasks 5/6/10.
2. **User code writes to stdout / worker dies or is cancelled mid-request** — protocol frames must never be corrupted and the session must recover with assignments intact and queued work continuing in order. Tests in Tasks 7/8.
3. **Cursor inside a multi-byte character (π, θ, ∞) or at odd byte offsets** — help context, completion word extraction, and template insertion must clamp/skip without panicking or splitting UTF-8. Tests in Tasks 10/13.
4. **Corrupt/missing settings or history JSON and missing/corrupt plot PNG** — load with defaults/empty history and show a non-crashing error/placeholder, never panic. Tests in Tasks 9/11.
5. **Rapid Enter presses while a slow calculation runs, plus cancelling one of the queued entries** — every queued entry gets its own result/cancel outcome in order, with no id mixups or lost pending rows. Tests in Task 8.
6. **Release-install, PKGBUILD, and nightly-publish hazards** — a checksum mismatch, failed download, or missing required asset (including `LICENSE`) in `scripts/install.sh` must exit non-zero and leave no `localcas`, desktop entry, icon, or license installed; a non-Linux OS must be refused; the `PKGBUILD` must package the prebuilt tarball via a real `makepkg` test/build and declare/install the GPL-3.0-or-later license; the nightly workflow must only publish a release after a successful `cargo build --release --locked`; overlapping runs must not race (concurrency group). Tests/verification in Tasks 16/41.
7. **Color-scheme and plot-theming hazards** — a scheme switch (valid, persisted-unknown, or malformed settings) must live-apply without resetting input/history/selection/pending work or panicking; selection text on the accent must clear WCAG contrast in every scheme; plot background/curve/axes/grid must follow the scheme (transparent save + composite, since `bgcolor=` is rejected) and previously rendered history plots must remain legible; tests in Task 17.

---

### Task 1: Repo bootstrap, skills, spec, private GitHub repo

**Files:**
- Create: `.gitignore`, `docs/superpowers/specs/2026-12-18-localcas-design.md`, `docs/superpowers/plans/2026-12-18-localcas.md`
- Create (by installer): project-local mattpocock skills and setup docs/config

**Interfaces:**
- Produces: git repo at `/home/paul/projects/localcas` with `origin` = private `ttgg1/localcas`; design and plan committed; repo-local skills installed.

- [ ] **Step 1: Verify tools and copy docs**

Run: `cd /home/paul/projects/localcas && git init -b main && mkdir -p docs/superpowers/specs docs/superpowers/plans`
Copy `/home/paul/.opencode/plan/2026-12-18-localcas-design.md` to `docs/superpowers/specs/2026-12-18-localcas-design.md` and `/home/paul/.opencode/plan/2026-12-18-localcas-plan.md` to `docs/superpowers/plans/2026-12-18-localcas.md`.

- [ ] **Step 2: Add `.gitignore` and install mattpocock skills for this repo**

`.gitignore` contains `/target`, `.superpowers/`, `.scratch/`, `*.swp`. Run `npx skills@latest add mattpocock/skills -a opencode` (project-local/opencode; follow its prompts) and invoke the `setup-matt-pocock-skills` skill choosing a **local Markdown issue tracker** and `docs/` location. Verify skill files exist in the repo and the setup skill's config/docs are written.

- [ ] **Step 3: Initial commit and private GitHub repo**

Run `git add -A && git commit -m "chore: initialize localcas with design and plan"`, then `gh auth status` (expect account `ttgg1`), `gh repo view ttgg1/localcas` (expect not found), and `gh repo create localcas --private --source=. --remote=origin --push`. Verify with `gh repo view ttgg1/localcas --json visibility,url` → `"visibility":"PRIVATE"`.

---

### Task 2: Cargo scaffold and `mathlang` lexer

**Files:**
- Create: `Cargo.toml`, `src/lib.rs`, `src/main.rs`, `src/mathlang/mod.rs`, `src/mathlang/diagnostics.rs`, `src/mathlang/lexer.rs`
- Test: `src/mathlang/lexer.rs` (`#[cfg(test)] mod tests`)

**Interfaces:**
- Consumes: nothing.
- Produces: crate `localcas` with modules `mathlang`, `sage`, `render`, `help`, `app` (later tasks add files; `lib.rs` declares them as they appear); `Span { start: usize, end: usize }`, `Diagnostic { span: Span, message: String, hint: Option<String> }`; `Token { kind: TokenKind, lexeme: String, span: Span }`; `TokenKind::{Number(String), Ident(String), Plus, Minus, Star, Slash, Caret, LParen, RParen, Comma, DotDot, Arrow, Equals}`; `pub fn lex(input: &str) -> Result<Vec<Token>, Vec<Diagnostic>>`.

- [ ] **Step 1: Scaffold the crate**

`Cargo.toml`: `name = "localcas"`, `version = "0.1.0"`, `edition = "2021"`, dependencies `eframe = "0.38"`, `egui = "0.38"`, `serde = { version = "1", features = ["derive"] }`, `serde_json = "1"`, `ratex-parser = "0.1.16"`, `ratex-layout = "0.1.16"`, `ratex-render = "0.1.16"`, `ratex-katex-fonts = "0.1.16"`, `image = { version = "0.25", default-features = false, features = ["png"] }` (add `ratex-*` only when Task 9 needs them if a crate name differs on crates.io; builder may add `ratex-types` if required). `src/lib.rs` declares `pub mod mathlang;` etc. `src/main.rs` is a placeholder `fn main() {}` for now.

- [ ] **Step 2: Write failing lexer tests**

```rust
#[test]
fn lexes_arithmetic_with_spans() {
    let toks = lex("2x + 3").unwrap();
    let kinds: Vec<_> = toks.iter().map(|t| t.kind.clone()).collect();
    assert_eq!(kinds, vec![TokenKind::Number("2".into()), TokenKind::Ident("x".into()), TokenKind::Plus, TokenKind::Number("3".into())]);
    assert_eq!(toks[1].span, Span::new(1, 2));
}
#[test]
fn normalizes_greek_constants_and_operators() {
    let toks = lex("π + dθ, 1..2 -> x = ∞").unwrap();
    assert_eq!(toks[0].kind, TokenKind::Ident("pi".into()));
    assert_eq!(toks[2].kind, TokenKind::Ident("dtheta".into()));
    assert_eq!(toks[2].lexeme, "dθ");
    assert!(toks.iter().any(|t| t.kind == TokenKind::DotDot));
    assert!(toks.iter().any(|t| t.kind == TokenKind::Arrow));
    assert!(toks.iter().any(|t| t.kind == TokenKind::Ident("inf".into())));
}
#[test]
fn lexes_scientific_numbers_and_rejects_unknown_chars() {
    assert_eq!(lex("1.5e-3").unwrap()[0].kind, TokenKind::Number("1.5e-3".into()));
    let err = lex("x @ y").unwrap_err();
    assert_eq!(err[0].span, Span::new(2, 3));
}
```

- [ ] **Step 3: Run tests to confirm failure**

Run: `cargo test lexer` — expected: compile failure (`lex`/`TokenKind` undefined).

- [ ] **Step 4: Implement lexer and types**

Implement span/diagnostic types; normalize `π→pi`, `∞→inf`, `Σ→sum`, `∏→prod`, and Greek letters α..ω (lowercase map; e.g. `θ→theta`) inside identifiers while preserving the original text in `lexeme`; `dθ` becomes `Ident("dtheta")` with `lexeme == "dθ"`. `Number` keeps its raw lexeme. Unknown chars produce one diagnostic spanning that char.

- [ ] **Step 5: Run tests and commit**

Run: `cargo test lexer` → PASS. `git add -A && git commit -m "feat(mathlang): add spans, diagnostics, and lexer"`.

---

### Task 3: `mathlang` parser — arithmetic expressions

**Files:**
- Create: `src/mathlang/ast.rs`, `src/mathlang/parser.rs`
- Modify: `src/mathlang/mod.rs`
- Test: `src/mathlang/parser.rs`

**Interfaces:**
- Produces: `Expr`, `UnaryOp`, `BinaryOp`, `SumKind`, `Calculation`, `Expr::span(&self) -> Span`; `pub fn parse(input: &str) -> Result<Calculation, Vec<Diagnostic>>` (Task 4 extends it for constructs). AST variants exactly as below (Task 4/5/6 rely on them):

```rust
pub enum Expr {
    Number { value: String, span: Span },
    Ident { name: String, span: Span },
    Unary { op: UnaryOp, expr: Box<Expr>, span: Span },
    Binary { op: BinaryOp, lhs: Box<Expr>, rhs: Box<Expr>, span: Span }, // BinaryOp: Add, Sub, Mul, ImplicitMul, Div, Pow
    Call { name: String, args: Vec<Expr>, span: Span },
    Equation { lhs: Box<Expr>, rhs: Box<Expr>, span: Span },
    Integral { integrand: Box<Expr>, var: String, lower: Option<Box<Expr>>, upper: Option<Box<Expr>>, span: Span },
    Derivative { var: String, expr: Box<Expr>, span: Span },
    Limit { var: String, target: Box<Expr>, expr: Box<Expr>, span: Span },
    SumProduct { kind: SumKind, expr: Box<Expr>, var: String, lower: Box<Expr>, upper: Box<Expr>, span: Span },
    Plot { expr: Box<Expr>, var: String, lower: Option<Box<Expr>>, upper: Option<Box<Expr>>, span: Span },
}
pub enum Calculation { Expression(Expr), Assignment { name: String, value: Expr, span: Span }, RawSage { code: String, span: Span } }
```

- [ ] **Step 1: Write failing parser tests**

```rust
fn expr(s: &str) -> Expr { match parse(s).unwrap() { Calculation::Expression(e) => e, other => panic!("{other:?}") } }
#[test] fn precedence_and_associativity() {
    assert!(matches!(expr("2x + 3"), Expr::Binary { op: BinaryOp::Add, .. }));
    assert!(matches!(expr("-x^2"), Expr::Unary { op: UnaryOp::Neg, .. }));
    // -x^2 = -(x^2); 2^3^2 = 2^(3^2); 1/2x = (1/2)*x
    assert!(matches!(expr("2^3^2"), Expr::Binary { op: BinaryOp::Pow, rhs, .. } if matches!(*rhs, Expr::Binary { op: BinaryOp::Pow, .. })));
    assert!(matches!(expr("1/2x"), Expr::Binary { op: BinaryOp::ImplicitMul, lhs, .. } if matches!(*lhs, Expr::Binary { op: BinaryOp::Div, .. })));
}
#[test] fn implicit_multiplication_and_calls() {
    assert!(matches!(expr("(x+1)(x-1)"), Expr::Binary { op: BinaryOp::ImplicitMul, .. }));
    assert!(matches!(expr("sin(x)"), Expr::Call { name, args, .. } if name == "sin" && args.len() == 1));
}
#[test] fn reports_positioned_errors() {
    let e1 = parse("x +").unwrap_err(); assert!(!e1.is_empty());
    let e2 = parse("(x+1").unwrap_err(); assert_eq!(e2[0].span.start, 0);
    assert!(parse("2 @ 3").is_err());
}
```

- [ ] **Step 2: Run tests to confirm failure** — `cargo test parser` fails to compile/assert.

- [ ] **Step 3: Implement parser**

Hand-written recursive descent/Pratt: precedence `+ -` < `* / ImplicitMul` (left-assoc) < unary `- +` < `^` (right-assoc, allows `2^-1`); implicit multiplication when a primary-start token (number, ident, `(`) follows a completed operand; `Call` for `Ident(`; spans cover the full expression. Parse errors produce `Diagnostic`s with spans; parser stops at first error (or recovers at delimiter), returning `Err`.

- [ ] **Step 4: Run tests and commit** — `cargo test parser` PASS; `git commit -am "feat(mathlang): parse arithmetic expressions"`.

---

### Task 4: `mathlang` parser — calculus/algebra constructs, assignment, equations

**Files:**
- Modify: `src/mathlang/parser.rs`
- Test: `src/mathlang/parser.rs`

**Interfaces:**
- Produces: parse support for `Integral` (both forms; differential = `d` + one variable letter; canonical trailing `, var=a..b` and leading `int a..b f dx` with bound-atom bounds), `Derivative` (`d/dv expr`), `Limit` (`lim v->atom expr`), `SumProduct` (`sum`/`prod` with `, v=a..b`), `Solve` as `Call` with `Equation` first arg (only allowed there), `Plot` (`plot(expr)` or `plot(expr, v=a..b)` default bounds `None`), top-level `Assignment` for `Ident = expr`, and `RawSage` detection for trimmed `sage:` prefix (code = text after `sage:` trimmed start; empty code is a diagnostic "Enter Sage code after 'sage:'").

- [ ] **Step 1: Write failing tests**

```rust
#[test] fn parses_integrals_in_both_forms() {
    assert!(matches!(expr("int x^2 sin(x) dx"), Expr::Integral { var, lower: None, .. } if var == "x"));
    assert!(matches!(expr("int x^2 sin(x) dx, x=0..pi"), Expr::Integral { lower: Some(_), upper: Some(_), .. }));
    assert!(matches!(expr("int 0..pi x^2 sin(x) dx"), Expr::Integral { lower: Some(_), upper: Some(_), .. }));
    assert!(matches!(expr("int 0..(2*pi) x dx"), Expr::Integral { upper: Some(_), .. }));
    assert!(parse("int 0..pi/2 x dx").is_err()); // leading bounds must be bound atoms/parenthesized
    assert!(parse("int x^2 sin(x)").unwrap_err()[0].message.contains("d"));
}
#[test] fn parses_derivative_limit_sum_and_solve() {
    assert!(matches!(expr("d/dx (x^3 e^x)"), Expr::Derivative { var, .. } if var == "x"));
    assert!(matches!(expr("lim x->0 sin(x)/x"), Expr::Limit { var, target, .. } if var == "x" && matches!(*target, Expr::Number { .. })));
    assert!(matches!(expr("sum 1/n^2, n=1..inf"), Expr::SumProduct { kind: SumKind::Sum, var, .. } if var == "n"));
    let Calculation::Expression(e) = parse("solve(x^2 - 5x + 6 = 0, x)").unwrap() else { panic!() };
    assert!(matches!(e, Expr::Call { ref args, .. } if matches!(args[0], Expr::Equation { .. })));
}
#[test] fn parses_plot_assignment_and_rejects_equations_outside_solve() {
    assert!(matches!(expr("plot(sin(x), x=-5..5)"), Expr::Plot { var, lower: Some(_), upper: Some(_), .. } if var == "x"));
    assert!(matches!(expr("plot(sin(x))"), Expr::Plot { lower: None, upper: None, .. }));
    let Calculation::Assignment { name, .. } = parse("a = 5").unwrap() else { panic!() };
    assert_eq!(name, "a");
    let err = parse("x^2 = 4").unwrap_err();
    assert!(err[0].hint.as_deref().unwrap_or("").contains("solve"));
    assert_eq!(parse("int x^2 dx, y=0..1").unwrap_err()[0].message, "integration variable mismatch");
}
#[test] fn raw_sage_detection_and_empty_input() {
    assert!(matches!(parse("  sage: factor(x^2 - 1)").unwrap(), Calculation::RawSage { code, .. } if code == "factor(x^2 - 1)"));
    assert!(parse("sage:   ").is_err());
    assert!(parse("   ").is_err());
}
```

- [ ] **Step 2: Run tests to confirm failure.**

- [ ] **Step 3: Implement constructs**

Add keyword dispatch before generic identifiers when token is `int`, `lim`, `sum`, `prod`, or `d` followed by `/`; implement helper `parse_bound_atom` (number, identifier, unary `+/-` of atom, or `(` full expr `)`); integrand parsing stops at comma or differential token (`is_differential`: token lexeme is `d` followed by one ASCII letter or one Greek char, var = normalized rest after `d`); parse `plot` specially; parse `solve` args with equation allowed only there; top-level assignment recognized when first token is identifier followed by `=`; raw prefix check first; validate trailing tokens.

- [ ] **Step 4: Run tests and commit** — `cargo test parser` PASS; `git commit -am "feat(mathlang): parse calculus and algebra constructs"`.

---

### Task 5: `mathlang` LaTeX lowering (live preview)

**Files:**
- Create: `src/mathlang/latex.rs`
- Modify: `src/mathlang/mod.rs`
- Test: `src/mathlang/latex.rs`

**Interfaces:**
- Produces: `pub fn expr_to_latex(expr: &Expr) -> String`; `pub fn calculation_to_latex(calc: &Calculation) -> Option<String>` (`None` only for `RawSage`). Conventions: binary `a + b`, `a - b`, explicit mul `a \cdot b`, implicit `a b`, div `\frac{a}{b}`, pow `a^{b}`; grouping `\left(...\right)`; functions `\sin\left(x\right)` (mapping `ln→\ln`, `log→\log`, `arcsin/asin→\arcsin`, etc.; `sqrt→\sqrt{x}`, `abs→\left|x\right|`; others `\operatorname{name}\left(...\right)`); constants `\pi`, `\infty`; Greek normalized names `\theta`; identifiers with `_` render subscripts (`v_0 → v_{0}`); integral `\int f\,dx` / `\int_{a}^{b} f\,dx`; derivative `\frac{d}{dv}\left(expr\right)`; limit `\lim_{v \to a} expr`; sum/product `\sum_{n=a}^{b} expr` / `\prod...`; equation `lhs = rhs`; assignment `name = expr`; plot `\operatorname{plot}\left(expr,\ v = a \ldots b\right)`.

- [ ] **Step 1: Write failing tests**

```rust
fn tex(s: &str) -> String { calculation_to_latex(&parse(s).unwrap()).unwrap() }
#[test] fn latex_acceptance_examples() {
    assert_eq!(tex("int x^2 sin(x) dx"), r"\int x^{2} \sin\left(x\right)\,dx");
    assert_eq!(tex("int x^2 sin(x) dx, x=0..pi"), r"\int_{0}^{\pi} x^{2} \sin\left(x\right)\,dx");
    assert_eq!(tex("d/dx (x^3 e^x)"), r"\frac{d}{dx}\left(x^{3} e^{x}\right)");
    assert_eq!(tex("lim x->0 sin(x)/x"), r"\lim_{x \to 0} \frac{\sin\left(x\right)}{x}");
    assert_eq!(tex("sum 1/n^2, n=1..inf"), r"\sum_{n=1}^{\infty} \frac{1}{n^{2}}");
    assert_eq!(tex("solve(x^2 - 5x + 6 = 0, x)"), r"\operatorname{solve}\left(x^{2} - 5 x + 6 = 0,\ x\right)");
    assert_eq!(tex("a = 5"), "a = 5");
    assert_eq!(tex("plot(sin(x), x=-5..5)"), r"\operatorname{plot}\left(\sin\left(x\right),\ x = -5 \ldots 5\right)");
    assert_eq!(calculation_to_latex(&parse("sage: factor(x^2 - 1)").unwrap()), None);
}
#[test] fn latex_symbols_functions_and_precedence() {
    assert_eq!(tex("2 * x"), r"2 \cdot x");
    assert_eq!(tex("2x"), "2 x");
    assert_eq!(tex("x/(x+1)"), r"\frac{x}{x + 1}");
    assert_eq!(tex("(x+1)(x-1)"), r"\left(x + 1\right) \left(x - 1\right)");
    assert_eq!(tex("ln(pi) + sqrt(v_0)"), r"\ln\left(\pi\right) + \sqrt{v_{0}}");
}
```

- [ ] **Step 2: Run tests to confirm failure.**

- [ ] **Step 3: Implement LaTeX lowering** with precedence-aware parenthesization. Plain text fallback for raw is handled in the app.

- [ ] **Step 4: Run tests and commit** — `cargo test latex` PASS; `git commit -am "feat(mathlang): lower AST to LaTeX"`.

---

### Task 6: `mathlang` Sage lowering and `compile` API

**Files:**
- Create: `src/mathlang/sage.rs`
- Modify: `src/mathlang/mod.rs`, `src/mathlang/ast.rs` (add serde derives to `CalculationKind` etc.)
- Test: `src/mathlang/sage.rs`, `src/mathlang/mod.rs`

**Interfaces:**
- Produces:
```rust
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CalculationKind { Expression, Assignment { name: String }, Plot, RawSage }
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledCalculation { pub input: String, pub latex: Option<String>, pub sage_display: String, pub sage_code: String, pub kind: CalculationKind }
pub fn compile(input: &str) -> Result<CompiledCalculation, Vec<Diagnostic>>;
pub fn expr_to_sage(expr: &Expr) -> String;
```
`compile` parses, lowers LaTeX + Sage, derives kind; `sage_code` for assignments is the value expression only (bridge stores it under `name`), `sage_display` is `"name = expr"`; `sage_display == sage_code` otherwise; raw keeps the raw text after `sage:`; empty/whitespace and bare `sage:` are diagnostics.

- [ ] **Step 1: Write failing tests**

```rust
fn code(s: &str) -> CompiledCalculation { compile(s).unwrap() }
#[test] fn sage_lowering_acceptance_examples() {
    assert_eq!(code("int x^2 sin(x) dx").sage_code, "integrate(x**2*sin(x), x)");
    assert_eq!(code("int 0..pi x^2 sin(x) dx").sage_code, "integrate(x**2*sin(x), (x, 0, pi))");
    assert_eq!(code("int 1/(1+x^2) dx, x=-inf..inf").sage_code, "integrate(1/(1+x**2), (x, -oo, oo))");
    assert_eq!(code("d/dx (x^3 e^x)").sage_code, "diff(x**3*e**x, x)");
    assert_eq!(code("lim x->0 sin(x)/x").sage_code, "limit(sin(x)/x, x=0)");
    assert_eq!(code("sum 1/n^2, n=1..inf").sage_code, "sum(1/n**2, n, 1, oo)");
    assert_eq!(code("prod n, n=1..5").sage_code, "product(n, n, 1, 5)");
    assert_eq!(code("solve(x^2 - 5x + 6 = 0, x)").sage_code, "solve(x**2-5*x+6==0, x)");
    assert_eq!(code("approx(pi, 10)").sage_code, "N(pi, digits=10)");
    assert_eq!(code("ln(x)").sage_code, "log(x)");
    assert_eq!(code("asin(x)").sage_code, "arcsin(x)");
}
#[test] fn plot_assignment_and_raw_shapes() {
    let p = code("plot(sin(x), x=-5..5)");
    assert_eq!((p.sage_code.as_str(), p.kind), ("plot(sin(x), (x, -5, 5))", CalculationKind::Plot));
    assert_eq!(code("plot(sin(x))").sage_code, "plot(sin(x), (x, -5, 5))");
    let a = code("a = 5");
    assert_eq!((a.sage_code.as_str(), a.sage_display.as_str(), a.kind.clone()), ("5", "a = 5", CalculationKind::Assignment { name: "a".into() }));
    let r = code("sage: factor(x^2 - 1)");
    assert_eq!((r.sage_code.as_str(), r.sage_display.as_str(), r.latex, r.kind), ("factor(x^2 - 1)", "factor(x^2 - 1)", None, CalculationKind::RawSage));
}
#[test] fn compile_diagnostics_for_bad_input() {
    assert!(!compile("").unwrap_err().is_empty());
    assert!(!compile("   ").unwrap_err().is_empty());
    assert!(compile("sage:   ").unwrap_err()[0].message.contains("Sage code"));
    let err = compile("x^2 = 4").unwrap_err();
    assert!(err[0].hint.as_deref().unwrap_or("").contains("solve"));
}
```

- [ ] **Step 2: Run tests to confirm failure.**

- [ ] **Step 3: Implement Sage lowering** (Python syntax; no spaces around operators; precedence-aware parens; constants `pi`, `oo`, `e`, function mappings `ln→log`, `asin/arcsin→arcsin`, `acos→arccos`, `atan→arctan`, `simplify/factor/expand→same`, `approx→N(..., digits=n)`, `solve→solve(...)`, plot default `(x, -5, 5)`) and `compile()` wiring.

- [ ] **Step 4: Run full mathlang tests and commit** — `cargo test mathlang` PASS; `git commit -am "feat(mathlang): lower to Sage and add compile API"`.

---

### Task 7: Sage bridge protocol, interpreter discovery, and Python worker

**Files:**
- Create: `src/sage/mod.rs`, `src/sage/protocol.rs`, `src/sage/interpreter.rs`, `src/sage/worker.py`
- Modify: `src/lib.rs`
- Test: `tests/worker_protocol.rs`

**Interfaces:**
```rust
// protocol.rs
pub enum EvalKind { Expression, Assignment, Plot, Raw } // serde snake_case
pub struct Request // serde tag "type": Ping { id } | Eval { id, kind, code, name: Option<String>, plot_path: Option<String> }
pub struct Response // Pong { id, sage_version } | Result { id, ok, latex, text, stdout, stderr, image_path, error: Option<ErrorInfo> }
pub struct ErrorInfo { pub kind: String, pub message: String }
// interpreter.rs
pub struct Interpreter { pub program: String, pub prefix_args: Vec<String> }
pub const WORKER_SCRIPT: &str = include_str!("worker.py");
pub fn discover_interpreter(override_exe: Option<&str>) -> Result<Interpreter, String>;
pub fn spawn_worker(interp: &Interpreter) -> Result<std::process::Child, String>;
```
Request JSON lines (e.g. `{"type":"ping","id":1}`; `{"type":"eval","id":2,"kind":"expression","code":"integrate(1/(1+x**2), x)","name":null,"plot_path":null}`). Discovery probes candidates in order: override (treated as Python executable able to import `sage.all`), `sage -python`, `python3`, `python`, `/usr/bin/python`; probe runs `-c "import sage.all; from sage.repl.preparse import preparse"`; first success wins. Worker runs `program prefix_args -u -c WORKER_SCRIPT` with piped stdio; protocol writes go to the saved original stdout (`sys.__stdout__`); evaluation redirects `sys.stdout/stderr` to capture user prints; captures Sage version for `Pong`; unbound `Name` loads in evaluated code get `var(name)` created in the persistent namespace; raw kind runs `preparse(code)` first; expression kind evals Python expression (`eval`), raw falls back to `exec` for statements; assignment evals `code`, stores `ns[name] = value`, returns formatted value; plot evals code then `value.save(plot_path)`; formatting tries `latex(value)` safely (fallback `text = str(value)`), errors return `ok: false`, `error = {kind: exception class name, message: str(e)}`; worker stays alive after errors.

- [ ] **Step 1: Write failing integration tests** (`tests/worker_protocol.rs`, real Sage; helper spawns via `spawn_worker`, writes JSON lines, reads one line with `BufReader` into `Response`; skip with clear panic if discovery fails, since Sage is expected here):

```rust
#[test] fn handshake_latex_plot_raw_error_and_stdout() {
    // ping -> ok Pong with non-empty sage_version
    // eval expression code "integrate(1/(1+x**2), x)" -> ok, latex == Some(r"\arctan\left(x\right)")
    // eval assignment code "5" name Some("a") -> ok; then expression code "a**2" -> latex == Some("25")
    // eval raw code "factor(x^2 - 1)" -> ok, latex is Some
    // eval plot code "plot(sin(x), (x, -5, 5))" with temp plot_path -> ok, image_path is Some and file starts with PNG magic bytes
    // eval raw code "print(\"hello\")" -> ok, stdout contains "hello"
    // eval expression code "1/0" -> ok == false, error.kind == "ZeroDivisionError"
    // follow-up expression code "2+2" -> ok, latex == Some("4") // worker survived error
}
```

- [ ] **Step 2: Run tests to confirm failure.**

- [ ] **Step 3: Implement worker and discovery.** Interpreter override may be tried first; on this machine `/usr/bin/python` succeeds even though `sage -python` fails (probe must survive failed candidates). Use only stdlib + Sage inside worker.

- [ ] **Step 4: Run tests and commit** — `cargo test --test worker_protocol` PASS against local Sage; `git commit -am "feat(sage): add bridge protocol, discovery, and worker"`.

---

### Task 8: Sage supervisor — queue, cancel, restart/replay, events

**Files:**
- Create: `src/sage/supervisor.rs`
- Modify: `src/sage/mod.rs`
- Test: `tests/sage_bridge.rs`

**Interfaces:**
```rust
pub enum BridgeStatus { Starting, Ready { version: String }, Restarting, Error(String) }
pub struct BridgeResult { pub ok: bool, pub latex: Option<String>, pub text: Option<String>, pub stdout: String, pub stderr: String, pub image_path: Option<String>, pub error: Option<ErrorInfo> }
pub struct EvalRequest { pub id: u64, pub kind: EvalKind, pub code: String, pub name: Option<String>, pub plot_path: Option<String> }
pub enum BridgeEvent { Status(BridgeStatus), Started { id: u64 }, Completed { id: u64, outcome: Result<BridgeResult, String> }, Cancelled { id: u64 } }
pub struct BridgeHandle { /* channels */ }
impl BridgeHandle {
    pub fn spawn(sage_python: Option<String>, plot_dir: PathBuf, notify: Arc<dyn Fn() + Send + Sync>) -> BridgeHandle;
    pub fn submit(&self, request: EvalRequest);
    pub fn cancel(&self, id: u64);
    pub fn shutdown(&self);
    pub fn events(&self) -> &std::sync::mpsc::Receiver<BridgeEvent>;
}
```
Supervisor thread owns the worker child, FIFO queue, running request, assignment log, and a reader thread per worker generation; `notify()` is called after every event. Behavior: `Status(Starting)` then handshake → `Status(Ready{version})`; one in-flight; each dequeued request emits `Started{id}`; success/failure emits `Completed{id, outcome}` (`Ok(BridgeResult)` includes protocol-level `ok:false` errors in `ok`/`error`; `Err(String)` is only for process/protocol failure). On successful assignment completion, append request to assignment log. `cancel(id)`: if queued → remove and emit `Cancelled{id}`; if running → kill child, emit `Cancelled{id}`, respawn, replay assignment log in order (silently; emit `Status(Restarting)` then `Ready` again), then continue queue. Unexpected child death → running request `Completed{id, outcome: Err(message)}`, status `Error`/restart, replay, continue. `shutdown`: kill child and stop thread.

- [ ] **Step 1: Write failing integration tests** (`tests/sage_bridge.rs`; helper waits with timeout for events matching a predicate):

```rust
#[test] fn evaluates_and_survives_protocol_errors() {
    // Ready event with version; submit expression integrate(1/(1+x**2), x) -> Completed ok true latex arctan...
    // submit 1/0 -> Completed with ok false error.kind ZeroDivisionError; submit 2+2 -> 4
}
#[test] fn cancel_running_replays_assignments_and_runs_queue_in_order() {
    // assignment a=5 completes; submit raw "import time; time.sleep(30)" id 2; submit expression "a+1" id 3; submit expression "a+2" id 4
    // wait Started{2}; cancel(3) -> Cancelled{3} without killing running; cancel(2) -> Cancelled{2}, then Completed{3? no 3 cancelled} Completed{4} latex "7"; assignments replayed (a still 5)
    // ids match: queue order id 4 only, no stale id 2 result
}
#[test] fn cancel_queued_only_drops_that_request() {
    // slow raw id 10 started; expression id 11 queued; cancel(11) -> Cancelled{11}; cancel(10) -> Cancelled{10}; no Completed for either
}
```
Ensure raw `import time; time.sleep(30)` works: worker raw exec allows import; make sure not stuck > test timeout because cancel kills process.

- [ ] **Step 2: Run tests to confirm failure.**

- [ ] **Step 3: Implement supervisor** using std threads + mpsc channels, `recv_timeout` to interleave commands and worker responses, kill/wait on cancel/death. Replayed assignments use the same assignment protocol (`EvalKind::Assignment`, code, name) and must not emit user-visible events except status transitions.

> **Final review update (supersedes parts of Task 8):** replay log records successful raw `sage:` runs as well as assignments; replay requests carry `replay: true` for strict namespace evaluation (no `_eval_with_autovar`). Replay failures emit `BridgeEvent::ReplayWarning`, drop the failed entry from the log, complete/fail queued/running requests with a terminal outcome, and return to a usable Idle/Error state so future submits work. Raw statements returning `None` return no latex/text result. One-argument friendly `solve(eq)` lowers to a worker helper that requires exactly one free symbol (session-aware) and returns a friendly error otherwise.

- [ ] **Step 4: Run tests and commit** — `cargo test --test sage_bridge` PASS; `git commit -am "feat(sage): add supervising bridge with queue, cancel, and replay"`.

---

### Task 9: RaTeX renderer and PNG decode

**Files:**
- Create: `src/render/mod.rs`
- Modify: `src/lib.rs`
- Test: `src/render/mod.rs`

**Interfaces:**
```rust
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MathStyle { pub font_size: u32, pub color: [u8; 4], pub scale_percent: u32 }
impl Default for MathStyle { fn default() -> Self { Self { font_size: 24, color: [235, 235, 235, 255], scale_percent: 100 } } }
pub struct MathImage { pub width: u32, pub height: u32, pub rgba: Vec<u8> } // rgba len == width*height*4
pub fn rasterize_latex(latex: &str, style: &MathStyle) -> Result<MathImage, String>;
pub struct MathRenderer { /* cache of key -> egui::TextureHandle */ }
impl MathRenderer {
    pub fn new() -> Self;
    pub fn texture(&mut self, ctx: &egui::Context, latex: &str, style: &MathStyle) -> Option<egui::TextureHandle>;
    pub fn clear(&mut self);
}
pub struct DecodedImage { pub width: u32, pub height: u32, pub rgba: Vec<u8> }
pub fn decode_png(path: &std::path::Path) -> Result<DecodedImage, String>;
```
`texture` returns `None` on invalid LaTeX (caller falls back to text), caches by `(latex, style)`; embedded KaTeX fonts via `ratex-katex-fonts` (no runtime font paths); `decode_png` returns `Err` for missing/invalid files without panicking.

> **Final review update (supersedes the synchronous Task 9 API):** RaTeX rasterization runs on a background worker thread. `MathRenderer::new(ctx)` / `with_capacity(ctx, cap)` expose `request(latex, style) -> MathTextureState::{Ready, Pending, Failed}` and `poll(ctx)` (uploads textures on the UI thread), plus `set_generation(u64)`/`clear()` for discarding stale scheme generations. The cache is a bounded LRU keyed by `(latex, style)` with negative caching for failures; `display_size` accounts for `scale_percent`/DPR. `math_style(scheme, pixels_per_point)` derives `scale_percent` from `ctx.pixels_per_point()`. Rail history uses `ScrollArea::show_rows` row virtualization and Desk's history sidebar is likewise virtualized.

- [ ] **Step 1: Write failing tests**

```rust
#[test] fn rasterizes_valid_latex_to_rgba() {
    let img = rasterize_latex(r"\int x^{2}\,dx", &MathStyle::default()).unwrap();
    assert!(img.width > 0 && img.height > 0);
    assert_eq!(img.rgba.len(), (img.width * img.height * 4) as usize);
    assert!(img.rgba.chunks_exact(4).any(|p| p[3] > 0));
}
#[test] fn invalid_latex_and_bad_png_are_errors() {
    assert!(rasterize_latex(r"\frac{", &MathStyle::default()).is_err());
    assert!(decode_png(std::path::Path::new("/nonexistent/plot.png")).is_err());
}
```

- [ ] **Step 2: Run tests to confirm failure.**

- [ ] **Step 3: Implement renderer.** Inspect RaTeX 0.1.16 API; pick raster output path (PNG bytes via `ratex-render` or equivalent) and decode to RGBA; convert to `egui::ColorImage`/texture; if a required crate isn't in Cargo.toml add it here. Keep `rasterize_latex` pure (no egui context needed).

- [ ] **Step 4: Run tests and commit** — `cargo test render` PASS; `git commit -am "feat(render): rasterize LaTeX with RaTeX and decode plot PNGs"`.

---

### Task 10: Help registry, context resolution, completions, templates

**Files:**
- Create: `src/help/mod.rs`, `src/help/registry.rs`
- Modify: `src/lib.rs`
- Test: `src/help/mod.rs`

**Interfaces:**
```rust
pub struct HelpExample { pub input: &'static str }
pub struct HelpEntry {
    pub key: &'static str, pub title: &'static str, pub category: &'static str,
    pub summary: &'static str, pub syntax: &'static [&'static str],
    pub examples: &'static [HelpExample], pub sage_equivalent: &'static str, pub note: Option<&'static str>,
}
pub struct Template { pub label: &'static str, pub before: &'static str, pub after: &'static str }
pub struct Completion { pub text: String, pub detail: &'static str }
pub fn entry(key: &str) -> Option<&'static HelpEntry>;
pub fn all_entries() -> &'static [HelpEntry];
pub fn quick_start() -> &'static HelpEntry;
pub fn context_key(input: &str, cursor_byte: usize) -> &'static str;
pub fn templates() -> &'static [Template];
pub fn completions(prefix: &str, session_vars: &[String]) -> Vec<Completion>;
```
Required keys: `quick_start`, `int`, `derivative`, `limit`, `sum`, `prod`, `solve`, `simplify`, `factor`, `expand`, `approx`, `plot`, `assignment`, `raw_sage`, `functions`. Each entry has real summary/syntax/1–3 examples/equivalent Sage; examples match supported syntax and are used by the UI. `context_key` returns the key of the construct token under the cursor if present, otherwise the first construct/command keyword in the input, otherwise `quick_start`; identifier inside a function vocabulary → `functions`; top-level `name = ...` → `assignment`; trimmed input starting `sage:` → `raw_sage`; invalid UTF-8 offsets must clamp to a char boundary and never panic. Templates (10, in order): `∫` (`before: "int "`, `after: " dx"`), `d/dx` (`"d/dx "`/`""`), `lim` (`"lim x->"`/`" "`), `Σ` (`"sum "`/`", n=1.."`), `solve` (`"solve("`/`", x)"`), `simplify` (`"simplify("`/`")"`), `factor` (`"factor("`/`")"`), `expand` (`"expand("`/`")"`), `approx` (`"approx("`/`")"`), `plot` (`"plot("`/`", x=-5..5)"`).

- [ ] **Step 1: Write failing tests**

```rust
#[test] fn registry_covers_all_constructs() {
    for key in ["quick_start","int","derivative","limit","sum","prod","solve","simplify","factor","expand","approx","plot","assignment","raw_sage","functions"] {
        let e = entry(key).unwrap_or_else(|| panic!("missing {key}"));
        assert!(!e.summary.is_empty() && !e.examples.is_empty());
    }
    assert_eq!(templates().len(), 10);
    assert_eq!((templates()[0].label, templates()[0].before, templates()[0].after), ("∫", "int ", " dx"));
}
#[test] fn context_follows_cursor_and_constructs() {
    assert_eq!(context_key("", 0), "quick_start");
    assert_eq!(context_key("int x^2 dx", 2), "int");
    assert_eq!(context_key("int x^2 dx", 9), "int");
    assert_eq!(context_key("solve(x^2 = 4, x)", 1), "solve");
    assert_eq!(context_key("sin(x)", 0), "functions");
    assert_eq!(context_key("a = 5", 0), "assignment");
    assert_eq!(context_key("sage: factor(x^2 - 1)", 0), "raw_sage");
    let _ = context_key("π + x", 1); // inside multi-byte char: no panic
    assert_eq!(context_key("π + x", 1), "quick_start");
}
#[test] fn completions_include_commands_functions_and_vars() {
    let c = completions("si", &[]);
    assert!(c.iter().any(|x| x.text == "simplify" && !x.detail.is_empty()));
    assert!(c.iter().any(|x| x.text == "sin"));
    assert!(completions("in", &[]).iter().any(|x| x.text == "int"));
    assert!(completions("al", &["alpha".into()]).iter().any(|x| x.text == "alpha"));
}
```

- [ ] **Step 2: Run tests to confirm failure.**

- [ ] **Step 3: Implement registry and pure helpers.** Keep help data in `registry.rs` (plain static slices). Completion vocabulary = command keywords + curated function/constant names; prefix match case-sensitive, commands first, session vars after, dedup.

- [ ] **Step 4: Run tests and commit** — `cargo test help` PASS; `git commit -am "feat(help): add help registry, context lookup, templates, and completions"`.

---

### Task 11: App state — settings, history persistence, session transitions

**Files:**
- Create: `src/app/mod.rs`, `src/app/state.rs`, `src/app/paths.rs`
- Modify: `src/lib.rs`
- Test: `src/app/state.rs`, `src/app/paths.rs`

**Interfaces:**
```rust
// paths.rs
pub fn config_dir() -> PathBuf; pub fn data_dir() -> PathBuf; pub fn cache_dir() -> PathBuf; // XDG env or ~/.config, ~/.local/share, ~/.cache + "/localcas"
// state.rs
pub const HISTORY_CAP: usize = 200;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)] pub enum LayoutMode { Rail, Desk }
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)] pub struct Settings { pub layout: LayoutMode, pub sage_python: Option<String> }
impl Default for Settings { /* Rail, None */ }
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Outcome { Pending, Value { latex: Option<String>, text: String, stdout: String }, Plot { image_path: PathBuf }, Error { message: String }, Cancelled }
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HistoryEntry { pub id: u64, pub input: String, pub latex: Option<String>, pub sage_display: String, pub kind: CalculationKind, pub outcome: Outcome, pub created_at_secs: u64 }
pub struct Session { pub entries: Vec<HistoryEntry>, pub selected: Option<u64>, pub next_id: u64 }
impl Session {
    pub fn new(entries: Vec<HistoryEntry>) -> Self;
    pub fn push_pending(&mut self, id: u64, input: String, compiled: &CompiledCalculation) -> ();
    pub fn complete(&mut self, id: u64, outcome: Outcome);
    pub fn cancel(&mut self, id: u64);
    pub fn select(&mut self, id: Option<u64>);
    pub fn history_for_save(&self) -> Vec<HistoryEntry>; // excludes Pending, keeps last HISTORY_CAP
}
pub fn load_settings(dir: &Path) -> Settings; pub fn save_settings(dir: &Path, s: &Settings) -> io::Result<()>;
pub fn load_history(dir: &Path) -> Vec<HistoryEntry>; pub fn save_history(dir: &Path, entries: &[HistoryEntry]) -> io::Result<()>;
pub fn outcome_from_result(kind: &CalculationKind, result: Result<BridgeResult, String>) -> Outcome;
```
`push_pending` appends an entry capturing `compiled.input`, `compiled.latex`, `compiled.sage_display`, `compiled.kind` with `Outcome::Pending`, updates `next_id = max(next_id, id+1)`, selects new id. `complete` updates matching entry (leaves others untouched); `cancel` sets `Cancelled`; selection unchanged if it pointed elsewhere. Files: `settings.json` (`Settings`) and `history.json` (`{ "entries": [...] }` or plain array — pick one and keep load/save consistent; builder pins in tests). Missing/corrupt files return defaults/empty, never panic. `outcome_from_result`: transport `Err` → `Error{message}`; protocol `ok:false` → `Error{message: error.message or "Sage error"}`; Plot with path → `Plot{image_path}`; otherwise Value{latex, text: text.unwrap_or_default(), stdout}.

- [ ] **Step 1: Write failing tests** (use `std::env::temp_dir()` unique subdir per test, cleaned up after):

```rust
#[test] fn settings_roundtrip_defaults_and_corrupt() {
    // missing dir -> default (Rail, None); save/load Desk + Some("/usr/bin/python") equal
    // write "not json" to settings.json -> load_settings returns default without panic
}
#[test] fn history_roundtrip_cap_and_filters_pending() {
    // 205 entries -> save_history/load_history returns last 200 in order
    // entry with Outcome::Pending is excluded by save_history; corrupt history.json -> empty Vec
}
#[test] fn session_transitions_and_outcome_mapping() {
    // push_pending sets Pending + selected; complete(id, Value{..}) updates only that entry;
    // cancel(id) -> Cancelled; select(other) preserved across complete of another id
    // outcome_from_result Plot(ok, image_path) -> Plot; ok:false -> Error; Err("died") -> Error; Value maps text fallback ""
}
```

- [ ] **Step 2: Run tests to confirm failure.**

- [ ] **Step 3: Implement paths/state/persistence.** Create dirs on save; write via temp file + rename or direct write (builder's call); no panics on I/O errors from load.

- [ ] **Step 4: Run tests and commit** — `cargo test app::state` PASS; `git commit -am "feat(app): add session state, settings, and history persistence"`.

---

### Task 12: App shell and Rail layout (end-to-end usable UI)

**Files:**
- Create: `src/app/input.rs`, `src/app/preview.rs`, `src/app/rail.rs`
- Modify: `src/app/mod.rs`, `src/main.rs`, `src/lib.rs`
- Test: `src/app/input.rs`

**Interfaces:**
- Produces: `pub fn run() -> eframe::Result<()>` (called by `main.rs`), `LocalCasApp` with fields `settings: Settings`, `session: Session`, `input: String`, `diagnostics: Vec<Diagnostic>`, `renderer: MathRenderer`, `bridge: BridgeHandle`, `status: BridgeStatus`, `plot_textures: HashMap<PathBuf, Result<egui::TextureHandle, String>>`, etc. Pure helper in `input.rs`: `pub fn recall_history(entries: &[HistoryEntry], cursor: Option<usize>, up: bool) -> Option<(usize, String)>` (returns `(new_cursor, input)` cycling over nonempty prior inputs; `None` when nothing to recall). App behavior:
  - Startup: load settings/history from XDG dirs, create plot dir (`cache_dir()/plots`), spawn `BridgeHandle` with `settings.sage_python`, notify = `ctx.request_repaint()` clone; poll `bridge.events()` each frame; persist history when terminal outcome changes.
  - Header: `localcas`, status pill from `BridgeStatus` (`Starting…`, `● Sage {version}`, `Restarting…`, `Error` message), Help button (placeholder state until Task 13), Settings button (placeholder until Task 14).
  - Input card: live preview (compile on each change; `Ok` → `renderer.texture(...)` with `MathStyle::default()`, fallback to monospace LaTeX text; `Err` → muted first diagnostic under the input and placeholder preview; raw `sage:` → monospace code with `Sage` badge), `TextEdit::singleline` (id stable, focused on launch), hint strip (`Enter evaluate · Tab complete · F1 help · Esc clear`; Up/Down history). Enter: trim nonempty, compile; on Err set diagnostics; on Ok compute id = session.next_id, `plot_path` = `plots/{id}.png` for Plot, `session.push_pending(id, input.clone(), &compiled)`, `bridge.submit(EvalRequest { id, kind, code: sage_code, name, plot_path })`, clear input + diagnostics, refocus. Esc clears input/diagnostics. Up/Down call `recall_history` when no completion popup (popup added Task 13). While a calculation runs the input stays editable.
  - Bridge events: `Started`/`Status` update status; `Completed{id, outcome}` → `outcome_from_result(&entry.kind, outcome)` → `session.complete(id, outcome)`; `Cancelled{id}` → `session.cancel(id)`; trigger repaint via notify; persist history on terminal outcome.
  - Rail layout (default): `egui::CentralPanel` + right `SidePanel` help rail placeholder (title "Help" until Task 13), main column vertical: `ScrollArea::vertical().stick_to_bottom(true)` history entries — each shows monospace input, typeset input preview, then outcome: `Pending` → spinner + Cancel button calling `bridge.cancel(id)`; `Value` → typeset result LaTeX (fallback monospace text), stdout if nonempty, Copy LaTeX/Copy Sage buttons using `ui.ctx().copy_text(...)`; `Plot` → load/decode PNG via `decode_png` → `ctx.load_texture` cached in `plot_textures` (failure shows "Could not load plot: …" not a panic), Copy Sage; `Error` → error card with message, Copy Sage; `Cancelled` → muted "Cancelled". Then bottom input card.

- [ ] **Step 1: Write failing test for history recall**

```rust
#[test] fn recall_history_cycles_nonempty_inputs() {
    let entries = vec![entry_with_input(1, "a = 5"), entry_with_input(2, "int x dx"), entry_with_input(3, " "), entry_with_input(4, "sin(x)")];
    assert_eq!(recall_history(&entries, None, true), Some((3, "sin(x)".into())));
    assert_eq!(recall_history(&entries, Some(3), true), Some((1, "int x dx".into())));
    assert_eq!(recall_history(&entries, Some(1), true), Some((0, "a = 5".into())));
    assert_eq!(recall_history(&entries, Some(0), false), Some((1, "int x dx".into())));
    assert_eq!(recall_history(&entries, Some(3), false), None);
    assert_eq!(recall_history(&[], None, true), None);
}
```

- [ ] **Step 2: Run tests to confirm failure.** Build fails (missing `recall_history`/app).

- [ ] **Step 3: Implement app shell, input/preview/rail.** Ensure UI thread never awaits the bridge; handle missing plot file via `decode_png` error path; persist history after completion/cancel. Keep preview invalid input muted (no red flashing).

- [ ] **Step 4: Build, test, and smoke-run** — `cargo test app::input` PASS, `cargo build` PASS. Run `cargo run` briefly (or let orchestrator do a manual smoke) and confirm window opens, status shows `Sage 10.10` (or version returned), typing shows preview, Enter on `int 1/(1+x^2) dx` shows typeset `\arctan(x)` in history, Esc clears. Commit: `git commit -am "feat(app): add eframe shell and REPL rail layout"`.

---

### Task 13: Help panel, clickable examples, templates, and Tab completion

**Files:**
- Modify: `src/app/mod.rs`, `src/app/input.rs`, `src/app/rail.rs`, `src/app/preview.rs`
- Create: `src/app/help_panel.rs`
- Test: `src/app/input.rs`, `src/app/help_panel.rs`

**Interfaces:**
- Produces pure helpers:
  - `pub fn current_word(input: &str, cursor_byte: usize) -> (String, usize)` — identifier prefix immediately before cursor (ASCII/Greek alnum/underscore; clamps byte offset to char boundary; returns word and byte start).
  - `pub fn insert_template(input: &str, cursor_byte: usize, template: &Template) -> (String, usize)` — inserts `before` at cursor, `after` right after it, returns new text and cursor byte position after `before` (clamped/snap to char boundary).
  - `pub struct CompletionState { pub candidates: Vec<Completion>, pub selected: usize, pub word_start: usize }`; **final review update:** plain typing never opens the popup; explicit Tab/Shift+Tab opens it (or cycles forward/back, accepting a sole candidate), Escape closes the popup before clearing input, and Enter always evaluates/submits rather than accepting a completion. Clicking candidate accepts. Routing is covered by pure key-state tests (`route_completion_keys`) over prefixes such as `pi`, `e`, `a`, `s`, `inf`. Session var names derived from assignment history entries (`CalculationKind::Assignment { name }`).
  - Shared `pub fn help_panel(ui: &mut egui::Ui, context: &HelpContext, actions: &mut HelpActions)` rendering `help::entry(context.key)` (or `quick_start`): title, summary, syntax forms, `Sage:` equivalent, clickable examples (`actions.load_example: Option<String>`), template chips (`actions.insert_template: Option<&'static Template>`). Rail uses it in right side panel; Desk drawer (Task 14) reuses it.
  - Context computed each frame: if `sage:` input → `raw_sage`, else cursor byte from `TextEditState` char cursor converted to byte offset, clamped, `help::context_key(&self.input, cursor_byte)`.
  - Clicking example: `input = example.input.to_string()`, clear diagnostics, refocus input (do not auto-run). Template chip: `insert_template` updates input + sets cursor/request focus.

- [ ] **Step 1: Write failing helper tests**

```rust
#[test] fn current_word_handles_unicode_and_offsets() {
    assert_eq!(current_word("int x^2", 3), ("int".into(), 0));
    assert_eq!(current_word("sin(x", 3), ("sin".into(), 0));
    assert_eq!(current_word("π + x", 1), ("".into(), 0)); // mid-char offset clamps, no panic
    assert_eq!(current_word("  solve(x", 7), ("solve".into(), 2));
}
#[test] fn insert_template_places_cursor_between_before_and_after() {
    let t = &templates()[0]; // int / dx
    assert_eq!(insert_template("", 0, t), ("int  dx".to_string(), 4));
    let (text, cur) = insert_template("x+", 2, t);
    assert_eq!((text.as_str(), cur), ("x+int  dx", 6));
    let _ = insert_template("π", 1, t); // mid-char offset clamps, no panic
}
```

- [ ] **Step 2: Run tests to confirm failure.**

- [ ] **Step 3: Implement helpers, help panel, completion popup, and example/template actions.** Warn: UI must avoid borrow conflicts between input buffer and completion actions (collect actions first, apply after rendering). Ensure help context updates as cursor moves; Quick Start shown for empty input.

- [ ] **Step 4: Run tests, build, and commit** — `cargo test` PASS, `cargo build` PASS; `git commit -am "feat(app): add contextual help panel, examples, templates, and completion"`.

---

### Task 14: Calculator Desk layout, history sidebar, result card, Settings dialog

**Files:**
- Create: `src/app/desk.rs`, `src/app/result_card.rs`
- Modify: `src/app/mod.rs`, `src/app/rail.rs`
- Test: `src/app/state.rs` (if new pure helper; otherwise build + manual checklist)

**Interfaces:**
- Produces: Desk view (`egui::SidePanel::left` history list newest-first, showing friendly input and status dot; clicking sets `session.select(Some(id))`, loads entry input into editor, clears diagnostics, focuses input; active highlighted); main desk with big centered preview; template button row using `help::templates()`; result card for selected entry (or latest entry if none selected): Pending → spinner + Cancel; Value → typeset result + stdout + Copy LaTeX/Copy Sage/Copy text; Plot → image; Error → message; Cancelled → muted; Copy uses `ctx.copy_text`. Help drawer: `SidePanel::right` shown when `help_open`, toggled by the single shared-header **Help** button or F1; uses shared `help_panel`. Header Settings opens a window/modal with Layout radio (`REPL + help rail` / `Calculator desk`) and Sage Python executable override text field, Save/Cancel; on Save update settings and call `save_settings(config_dir(), &settings)`; layout change immediately switches view without touching session/input/help/pending state. App loads saved layout at startup (already loaded in Task 12). Keyboard: F1 toggles help, `Ctrl+,` opens settings, `Ctrl+Shift+L` toggles layout (optional if simple). Ensure rail help placeholder from Task 12 is replaced by shared `help_panel`; history selection syncs between layouts; switching layout never respawns bridge or clears state.

- [ ] **Step 1: Implement Desk + result card + Settings.** Extract any pure formatting helpers you add into `state.rs` with tests (e.g., `selected_entry(&Session) -> Option<&HistoryEntry>` latest fallback; test selection/latest behavior). Add tests for `selected_entry`:

```rust
#[test]
fn selected_entry_falls_back_to_latest() {
    // empty -> None; entries [id1, id2] selected None -> id2; select Some(id1) -> id1; select missing id -> latest
}
```

- [ ] **Step 2: Run tests and build** — `cargo test` PASS, `cargo build` PASS.

- [ ] **Step 3: Manual smoke checklist** (record outcomes in commit message or notes) — launch `cargo run`: switch Rail↔Desk in Settings and confirm input/history/selection/pending survive; Desk history click loads entry; template chips insert; help drawer toggles; copy actions copy expected strings; relaunch restores layout and history.

- [ ] **Step 4: Commit** — `git commit -am "feat(app): add calculator desk layout, result card, and settings"`.

---

### Task 15: End-to-end verification, README, final review, and push

**Files:**
- Create: `README.md`
- Modify: any fixes found

- [ ] **Step 1: README.** Document: what localcas is; prerequisites (Rust, local Sage with a Python that imports `sage.all`; auto-discovery; Settings override); `cargo run`; notation cheat-sheet (`int`, `d/dx`, `lim`, `sum`, `solve`, `simplify`/`factor`/`expand`, `approx`, `plot`, `a = 5`, `sage:`); layouts/help/shortcuts; `cargo test`; private GitHub repo URL; installable Linux binary / nightly release overview (details completed in Task 16).

- [ ] **Step 2: Full automated verification**

Run each and require pass/clean: `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`. Fix all failures/warnings.

- [ ] **Step 3: Manual acceptance walk against local Sage** (from the spec's acceptance list): launch app, confirm Sage connected; `int x^2 sin(x) dx` previews and result typesets; `int 1/(1+x^2) dx, x=-inf..inf` → π; `int 0..pi sin(x) dx` → 2; `d/dx (x^3 e^x)`; `lim x->0 sin(x)/x`; `sum 1/n^2, n=1..inf`; `solve(x^2 - 5x + 6 = 0, x)`; `simplify/factor/expand`; `approx(pi, 10)` → `3.141592654`; `a = 5` then `a^2` → 25; cancel a slow integral and verify `a` still works; `plot(sin(x), x=-5..5)` shows image; `sage: factor(x^2 - 1)` works; switch layouts and relaunch persistence; invalid input friendly diagnostic; help context/examples/template insertion; corrupt JSON at runtime path loads defaults (optional).

- [ ] **Step 4: Reviewer pass, fix, commit, push.** Run the code-review skill (Standards + Spec, parallel reviewers on `opencode-go/deepseek-v4.1-flash`) over the branch; fix findings with tests; commit. Run `git push` and verify `gh repo view ttgg1/localcas --json visibility,url` → `PRIVATE` and local `main` is up to date with `origin/main`.

---

### Task 16: Linux installable binary, install script, PKGBUILD, and nightly GitHub Actions release

**Files:**
- Create: `.github/workflows/nightly.yml`, `scripts/install.sh`, `scripts/test-install.sh`, `PKGBUILD`, `scripts/test-pkgbuild.sh`, `tests/install_script.rs`, `tests/cli_version.rs`
- Modify: `src/main.rs` (handle `--version`/`-V`), `README.md` (Install section)

**Interfaces:**
- `localcas --version` and `localcas -V` print `localcas <CARGO_PKG_VERSION>` on stdout and exit 0 before eframe/GUI init (no display needed); normal launch unchanged.
- `scripts/install.sh` (POSIX `sh`): installs the Linux x86_64 binary to `${PREFIX:-$HOME/.local/bin}/localcas` (e.g. `PREFIX=/usr/local`), no root required by default. Release assets are `localcas-x86_64-unknown-linux-gnu.tar.gz` (binary at archive root) and `SHA256SUMS`, default base URL `https://github.com/ttgg1/localcas/releases/download/nightly`.
  - When `LOCALCAS_RELEASE_BASE_URL` is set: download both assets unauthenticated from `${LOCALCAS_RELEASE_BASE_URL}` (`file://` supported via curl or wget); used by offline/local tests.
  - When it is unset (repo is private, unauthenticated GitHub URLs 404): if `gh` is installed and authenticated, use `gh release download nightly --repo ttgg1/localcas` for both assets; else if `GH_TOKEN` or `GITHUB_TOKEN` is set, download with curl/wget sending `Authorization: Bearer $TOKEN`; else fail with a clear message explaining how to authenticate (an unauthenticated attempt may be tried first or omitted — builder's call, must fail cleanly).
  - Refuses non-Linux OS (`uname -s` ≠ `Linux`; test override such as `LOCALCAS_OS` allowed and documented), verifies SHA-256 before extracting/installing, exits non-zero and installs nothing on missing download tool (`curl` or `wget`), missing auth, download failure, missing asset, or checksum mismatch. Prints a PATH hint when the install dir is not on `PATH`.
- `.github/workflows/nightly.yml`: name `nightly`; triggers `schedule` (`cron: "23 3 * * *"`), `workflow_dispatch`, and `push` on `branches: [main]`; top-level `permissions: contents: write`; `concurrency: { group: nightly, cancel-in-progress: true }`. Single job on `ubuntu-latest`: `actions/checkout@v4` → Rust toolchain (`dtolnay/rust-toolchain@stable`) → `cargo build --release --locked` → package `dist/localcas-x86_64-unknown-linux-gnu.tar.gz` containing `localcas` at archive root, plus `dist/SHA256SUMS` in `sha256sum` format → ensure pre-release `nightly` exists (`gh release view nightly` / `gh release create nightly --prerelease --title "Nightly build" ...`) and upload both assets with `gh release upload nightly ... --clobber`; update title/notes with commit SHA + date. `GH_TOKEN: ${{ github.token }}`. Release upload only runs after build+packaging succeed.
- `PKGBUILD` at repo root (package `localcas`, prebuilt nightly tarball): `arch=('x86_64')`, `pkgver=0.1.0`, `pkgrel=1`, `provides=('localcas')`, no makedepends; `source=("${LOCALCAS_RELEASE_BASE_URL:-https://github.com/ttgg1/localcas/releases/download/nightly}/localcas-x86_64-unknown-linux-gnu.tar.gz")`; `sha256sums=('SKIP')` with a comment on pinning checksums for stable releases; `depends=('glibc' 'gcc-libs' 'sagemath')` (glibc/gcc-libs from `ldd target/release/localcas`; local Sage supplied by `sagemath`); `license` uses a neutral placeholder SPDX ref such as `LicenseRef-proprietary` with a TODO comment (no project LICENSE exists — do not invent a license); `package()` installs the extracted binary to `$pkgdir/usr/bin/localcas` mode 755. Comments document the private-repo flow: `gh release download nightly --repo ttgg1/localcas -p localcas-x86_64-unknown-linux-gnu.tar.gz -D <dir>` then `LOCALCAS_RELEASE_BASE_URL=file://<dir> makepkg -si`.
- `scripts/test-pkgbuild.sh`: validates `bash -n PKGBUILD`; tests `package()` in a temp srcdir/pkgdir with a fake tarball and asserts `$pkgdir/usr/bin/localcas` is executable with expected content; then copies `PKGBUILD` to a temp dir, builds a fake `file://` release tarball, and runs a real `makepkg` build there (non-root, skipping dependency installation as appropriate, e.g. `makepkg --nodeps`/`-d` with fakeroot), asserting a package is produced and contains `usr/bin/localcas`; `namcap` run is informational only.
- `tests/install_script.rs` invokes `sh scripts/test-install.sh` and asserts success; `scripts/test-install.sh` (POSIX sh, `set -eu`) builds a temp fake release (tar.gz with dummy executable `localcas` at archive root + matching `SHA256SUMS`), runs `PREFIX=$tmp/prefix LOCALCAS_RELEASE_BASE_URL=file://$tmp/release sh scripts/install.sh` and asserts `$tmp/prefix/localcas` exists, is executable, and has dummy content; failure cases each run in a fresh prefix: corrupted `SHA256SUMS`, missing asset, non-Linux refusal (`LOCALCAS_OS=Darwin`), missing auth (no `LOCALCAS_RELEASE_BASE_URL`, `PATH` with no `gh`, no token vars — use a stubbed `PATH`/override hooks documented in the script), token path (`GH_TOKEN` with a stub `curl` that records args/header — optional if simpler hook; must be covered or clearly noted), missing download tool; every failure asserts non-zero exit and no binary installed.

- [ ] **Step 1: CLI version flag (TDD).** Write `tests/cli_version.rs` running `env!("CARGO_BIN_EXE_localcas")` with `--version` and `-V` (capturing output non-interactively; unset/clear `DISPLAY`/`WAYLAND_DISPLAY`), asserting stdout `format!("localcas {}\n", env!("CARGO_PKG_VERSION"))`, stderr empty, exit 0. RED → handle the flags in `src/main.rs` before launching the GUI → GREEN; full `cargo test` passes.

- [ ] **Step 2: Install script + tests (TDD).** Add `tests/install_script.rs` and `scripts/test-install.sh` covering the success and failure modes in Interfaces. RED (script missing) → implement `scripts/install.sh` → GREEN.

- [ ] **Step 3: Nightly workflow.** Add `.github/workflows/nightly.yml` per Interfaces. Validate YAML parses (`python3 -c "import yaml,sys; yaml.safe_load(open(sys.argv[1]))" .github/workflows/nightly.yml`; if PyYAML unavailable use `ruby -ryaml` or equivalent); execute the packaging/release command lines locally in a temp dir (`tar -czf` archive-root layout + `sha256sum` format) and run the install script test against the locally generated dist artifacts via `file://` to confirm compatibility.

- [ ] **Step 4: PKGBUILD + test script.** Add `PKGBUILD` and `scripts/test-pkgbuild.sh` per Interfaces; run `sh scripts/test-pkgbuild.sh` and confirm the real `makepkg` temp build produces a package containing `usr/bin/localcas`.

- [ ] **Step 5: README Install section.** Document: prebuilt Linux x86_64 binary from the rolling `nightly` pre-release (updated nightly and on merge to `main`; Linux-only for now); that the repo is private so GitHub downloads need auth: `sh scripts/install.sh` from a clone using an authenticated `gh` CLI or `GH_TOKEN`/`GITHUB_TOKEN`, `PREFIX` override, PATH note, and an explicit warning that raw `curl | sh` one-liners will not work unauthenticated for a private repo (show the clone flow instead); `PKGBUILD`/`makepkg -si` usage with the `gh release download` + `LOCALCAS_RELEASE_BASE_URL=file://<dir>` flow and `LOCALCAS_RELEASE_BASE_URL` override; manual download via `gh release download nightly --repo ttgg1/localcas` + `tar` + `install -Dm755 localcas ~/.local/bin/localcas` with `sha256sum -c`; from source `cargo install --path . --locked` and `cargo build --release --locked`; nightly release notes/link; runtime prerequisites unchanged (local Sage + Sage-capable Python).

- [ ] **Step 6: Verification and commit.** Run `cargo test`, `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `sh scripts/test-install.sh`, `sh scripts/test-pkgbuild.sh`, and `cargo build --release --locked`; confirm `target/release/localcas --version` prints the version; `ldd target/release/localcas` matches the PKGBUILD `depends`; commit: `git commit -am "feat: add Linux installer, PKGBUILD, and nightly release workflow"`.

- [ ] **Step 7 (final finish, after merge to `main`; controller).** Confirm the workflow run succeeds (`gh run list --workflow nightly.yml --repo ttgg1/localcas`), the `nightly` release exists as a pre-release with both assets (`gh release view nightly --repo ttgg1/localcas --json isPrerelease,assets,url`), a downloaded asset matches `SHA256SUMS`, and a real `LOCALCAS_RELEASE_BASE_URL=file://<dir> makepkg` build in a temp copy succeeds against the downloaded nightly tarball.

---

### Task 17: App color schemes and scheme-driven plot colors

**Files:**
- Create: `src/app/scheme.rs`
- Modify: `src/app/mod.rs`, `src/app/state.rs`, `src/app/input.rs`/`preview.rs` (math style), `src/app/rail.rs`, `src/app/result_card.rs`, `src/app/desk.rs`, `src/render/mod.rs` (if style/math helper needed), `src/sage/protocol.rs`, `src/sage/supervisor.rs`, `src/sage/worker.py` or `src/mathlang/sage.rs` (plot style passing — builder picks the cleaner seam per the constraints below), `Cargo.toml` only if needed
- Test: `src/app/scheme.rs`, `src/app/state.rs`, `src/sage/worker.py` protocol tests (`tests/worker_protocol.rs`), `tests/sage_bridge.rs` (plot style round-trip)

**Interfaces:**
- Pure scheme table and helpers in `src/app/scheme.rs` (names final, pinned by tests):
  - `pub struct ColorScheme { pub id: &'static str, pub name: &'static str, pub dark: bool, pub ui: UiPalette, pub math_color: [u8; 4], pub plot: PlotPalette }` with palette fields sufficient to theme egui (background/panel, widget fills/strokes, text, accent, selection, corner rounding), math foreground, and plot palette (background surface color, gridline color/style, axes/box color, axes-label/tick-label colors, curve color ramp `&'static [[u8; 3]]` at least 1–6 colors).
  - `pub fn all_schemes() -> &'static [ColorScheme]` with at least: default dark scheme (id `dark_laboratory`, name "Dark Laboratory", approximating today's dark look), a light scheme ("White Paper"), a high-contrast scheme ("High Contrast"), plus several curated editor-style themes inspired by `vector-field-explorer` (e.g. Tokyo Night, Catppuccin Mocha, Catppuccin Latte, Nord, Gruvbox Dark, Solarized Light, Dracula, One Dark, Monokai — exact curated subset builder's call, ids unique, dark flag accurate, each with a distinct plot ramp).
  - `pub fn scheme_by_id(id: &str) -> ColorScheme` / `pub fn default_scheme() -> ColorScheme` (`dark_laboratory`); unknown id falls back to default without panic.
  - `pub fn selection_text_color(accent: [u8; 3]) -> egui::Color32` (WCAG relative-luminance pick between white/black; tests assert chosen color reaches at least 4.5:1 contrast against the accent for every scheme's accent); `pub fn apply_visuals(ctx: &egui::Context, scheme: &ColorScheme)` (idempotent every frame: sets theme dark/light, configures both stored `egui::Visuals` via `ctx.all_styles_mut`, selection/accent/hyperlink, hover/press feedback tints, rounding, spacing/text styles).
  - `pub fn math_style(scheme: &ColorScheme) -> MathStyle` (font size default 24, color = `scheme.math_color`); used for live preview and typeset results. Since `MathRenderer` texture cache keys include style, math recolours when the scheme changes.
  - `pub struct PlotStyle { pub background: [u8; 3], pub curve: [u8; 3], pub axes: [u8; 3], pub axes_label: [u8; 3], pub tick_label: [u8; 3], pub grid: [u8; 3], pub grid_width: u32, pub axes_width: u32 }` (serde Serialize/Deserialize, PartialEq for tests) and `pub fn plot_style(scheme: &ColorScheme) -> PlotStyle` (curve from ramp[0], grid/axes/labels/background from the scheme's plot palette).
- **Plot theming end-to-end** (Sage 10.10 constraints verified): `plot(sin(x), (x,-5,5))` renders via Sage `Graphics`; `plot()` accepts `color=`, `frame=`, `gridlines=`, `figsize=`, `dpi=`, and `gridlinesstyle={'color': ...}`; axes/axes-label/tick-label colors and axes width are set by Graphics mutator methods (`g.axes_color(hex)`, `g.axes_label_color(hex)`, `g.tick_label_color(hex)`, `g.axes_width(w)`); **`bgcolor=` is rejected** (`TypeError: Graphics.matplotlib() got an unexpected keyword argument 'bgcolor'`), and `transparent=True` on `save(path, ...)` works. Therefore:
  - Carry the active `PlotStyle` from the app to the worker for `Plot` requests (e.g. optional `plot_style` field on protocol `Request::Eval`/`EvalRequest`, serde default so old/fake workers still work; or an equivalent clean seam) — do not hard-code colors in friendly-lowered Sage source. The worker renders curves with `curve` color, grid/axes ticks/labels with `PlotStyle` colors/widths, saves a transparent PNG (or equivalent that lets the app place it on the `background`), and returns it normally. If practical, composite the transparent PNG onto `background` before display (worker with Sage's Python image libs or app via decoded RGBA) so the returned/displayed plot has the scheme's background. `tests/worker_protocol.rs`/`tests/sage_bridge.rs` must pin: a styled plot request returns `ok` + image, decoded plot pixels contain the scheme background color (or transparent PNG composited by app renders background) and non-grayscale curve color matching the requested style, and two different `PlotStyle`s produce different images/colors.
  - `Outcome::Plot` stores the plot's background/style (`Plot { image_path, background }` or similar serde-default field so old history JSON still loads) or bakes an opaque background; already-rendered history plots render with their stored background so switching schemes later does not put e.g. a light-bg plot on a dark surface. New plots use the active scheme at submit time. Old history JSON without the field falls back to the default scheme background.
- **Settings/persistence:** `Settings` gains `color_scheme: String` (or scheme id; `#[serde(default)]` = `dark_laboratory`) persisted in `settings.json`; old settings without the field load the default; unknown id falls back to default on load/apply. Settings dialog shows a **Color scheme** picker (combo/radio list of `all_schemes()` by display name) next to Layout and Sage Python; selecting a scheme applies it immediately in the UI (both layouts, help drawer, math preview/results, result card, plots drawer behavior) and tracks it in the settings draft; Save persists (Cancel restores previous applied scheme). Changing scheme never touches session/input/selection/pending/bridge. Startup applies the persisted scheme before first frame.
- **Math/result colours:** live preview, history typeset inputs/results, desk result card math and error/heading code samples use the scheme's foreground; ensure dark text on light schemes and light text on dark schemes using `math_color` (`MathStyle` foreground). Plot textures cache key includes the plot style/background (or are recomputed) so scheme changes re-render displays correctly; existing cached `MathRenderer` handles style-keyed caches.

- [ ] **Step 1: Scheme table + helpers (TDD).** Write unit tests in `src/app/scheme.rs`: every scheme has non-empty unique id/name, all palette colors valid, at least one dark default ("Dark Laboratory"), one light, one high-contrast, and several named themes; `plot_style` picks curve = ramp[0] and other plot colors from the scheme; `selection_text_color` reaches ≥4.5:1 WCAG contrast for every scheme accent and returns white/black appropriately; `math_style` color equals `scheme.math_color`; `scheme_by_id` unknown falls back to default. Implement `scheme.rs`, including `apply_visuals` (borrowing ideas, not code, from vector-field-explorer; do not copy GPL-3.0 code).

- [ ] **Step 2: Wire theme into app and settings (TDD for state).** Add `color_scheme` to `Settings` with serde default; tests for round-trip, missing field → default, unknown id → default. Apply `apply_visuals` + math styles each frame from the current scheme; theme the Settings picker with live apply + Save/Cancel/revert; keep session untouched. Update preview/result/rail/desk/card/drawer colors. Existing tests must remain green (update expected `MathStyle`/colors only where they pinned the old constant, and keep a test asserting the new scheme-driven color).

- [ ] **Step 3: Plot styling end-to-end (TDD with real Sage).** Extend protocol/supervisor/worker (or lowering, per chosen seam) to carry `PlotStyle`; implement transparent plot save with styled curves/axes/ticks/labels/grid and background compositing; store plot background/style with `Outcome::Plot` (serde default for legacy entries); tests in `tests/worker_protocol.rs`/`tests/sage_bridge.rs` assert styled plot succeeds against real Sage, background/curve colors differ by scheme, and legacy/default styling still works. Run `cargo test`.

- [ ] **Step 4: Manual UI check and commit.** Launch app (isolated XDG dirs), open Settings, switch between at least Dark Laboratory, White Paper, High Contrast, and one editor theme: confirm UI, live preview and typeset result math colors, and Settings persistence after relaunch; evaluate `plot(sin(x), x=-5..5)` in two different schemes and confirm curve/axes/grid/background follow the scheme (screenshot); confirm a history plot remains legible after switching scheme; confirm input/history/selection/pending survive switching and both layouts stay usable. Run `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`; commit `feat(app): add named color schemes and scheme-driven plot styling`.

---

### Task 18: Symbolic constants (`name = const`) preserved through calculus

**Files:**
- Modify: `src/mathlang/ast.rs`, `src/mathlang/parser.rs`, `src/mathlang/latex.rs`, `src/mathlang/mod.rs`, `src/sage/worker.py`, `src/help/registry.rs`, `src/help/mod.rs`, `src/app/help_panel.rs`, `src/app/input.rs` (plus compiler-flagged exhaustive matches in `src/app/*.rs`), `README.md`
- Test: `src/mathlang/parser.rs`, `src/mathlang/latex.rs`, `src/mathlang/mod.rs`, `src/help/mod.rs`, `src/app/help_panel.rs`, `tests/worker_protocol.rs`

**Interfaces:**
- `Calculation::ConstantDeclaration { name: String, span: Span }` and `CalculationKind::Constant { name: String }` (serde). Top-level input `name = const` (single identifier, `=`, then the lone identifier `const`) parses to `ConstantDeclaration`; `const` is rejected as an identifier anywhere else, with a diagnostic explaining `name = const`; assigning `const = 3` is rejected the same way. Constant declarations of reserved names are rejected with friendly built-in/reserved diagnostics: `pi`, `e`, `inf`, `oo`, `const`, and friendly function/command vocabulary (`sin`, `int`, `solve`, etc.). Other identifiers keep ordinary assignment semantics (`phi = 2` is a normal value assignment).
- LaTeX lowering: `phi = const` → `\phi = \mathrm{const}` (Greek/Unicode via existing `ident_to_latex`, subscript names too). `compile` returns `sage_code = "var('phi')"`, `sage_display = "phi = var('phi')"`, `latex = Some(...)`, `kind = Constant { name: "phi" }`; input trimming unchanged.
- Worker: add `"var"` to the friendly names whitelist so `var('phi')` is evaluated in the friendly namespace. No protocol change: the app submits a constant declaration as `EvalKind::Assignment` with `name = Some("phi")`, `code = "var('phi')"`; the existing assignment path records it in the supervisor's replay log, and strict replay restores it. `phi` evaluates as a symbolic variable: `diff(phi*x**2, x)` keeps `\phi` (latex `2 \, \phi x`), `integrate(phi*x, x)` keeps `\phi` (`\frac{1}{2} \, \phi x^{2}`), `limit(phi*sin(x)/x, x=0)` → `\phi`. Built-ins unchanged.
- Help: new registry entry key `constants`, title `Symbolic constants`, category `Algebra`, summary/syntax `["<name> = const"]`/compilable examples `phi = const`, `d/dx (phi x^2)`, `int phi x dx`, sage_equivalent `phi = var('phi')`, note explaining symbolic preservation, built-in constants remaining built-in, harmless redeclaration, and later value assignment replacing the constant. `REQUIRED_KEYS` gains `constants` (all_entries length test updated); Quick Start syntax includes `name = const`; `context_key("phi = const", 0) == "constants"` and `context_key("φ = const", 0) == "constants"`; declared constant names appear in completion session vars via `session_var_names` including `CalculationKind::Constant { name }` (successful `Outcome::Value`/`Plot` entries only). README notation cheat-sheet adds `phi = const`.
- App: `CalculationKind::Constant { name } => (EvalKind::Assignment, Some(name))` in the submit mapping; any exhaustive matches updated. No new UI controls.

- [ ] **Step 1: Write failing parser/AST/LaTeX/compile tests.**

```rust
#[test] fn parses_symbolic_constant_declarations() {
    let Calculation::ConstantDeclaration { name, .. } = parse("phi = const").unwrap() else { panic!() };
    assert_eq!(name, "phi");
    let Calculation::ConstantDeclaration { name, .. } = parse("φ = const").unwrap() else { panic!() };
    assert_eq!(name, "phi");
    // ordinary assignment still wins when RHS is not const
    assert!(matches!(parse("phi = 2").unwrap(), Calculation::Assignment { .. }));
    for bad in ["pi = const", "e = const", "inf = const", "sin = const", "const = 3", "x = const + 1", "const"] {
        let err = parse(bad).unwrap_err();
        assert!(!err.is_empty(), "{bad} should fail");
    }
    let err = parse("pi = const").unwrap_err();
    assert!(err[0].message.contains("built-in"));
}
#[test] fn latex_compiles_constants() {
    assert_eq!(tex("phi = const"), r"\phi = \mathrm{const}");
    assert_eq!(tex("θ = const"), r"\theta = \mathrm{const}");
    assert!(calculation_to_latex(&parse("sage: factor(x^2 - 1)").unwrap()).is_none());
}
// mod.rs: compile("phi = const") -> sage_code "var('phi')", sage_display "phi = var('phi')", kind Constant { name: "phi" }, latex Some(..)
```

- [ ] **Step 2: Run tests to confirm failure; implement parser/AST/latex/mod changes → GREEN.** Run `cargo test mathlang`.

- [ ] **Step 3: Failing worker/help/app tests.** Worker integration test (`tests/worker_protocol.rs`): assignment request `code = "var('phi')"`, `name = Some("phi")` succeeds; expression `diff(phi*x**2, x)` returns `ok` and latex containing `\phi` (and not a numeric-only result); `integrate(phi*x, x)` and `limit(phi*sin(x)/x, x=0)` keep `\phi`; a strict replay (`replay: true`) of the assignment works. Help tests: `entry("constants").is_some()`, examples compile, context tests for `phi = const`/`φ = const`, session var names include successful `Constant { name: "phi" }` and exclude failed/cancelled/pending constants. App input test (or compile-checked mapping test) pins `Constant` → `(EvalKind::Assignment, Some(name))`. Implement `worker.py` whitelist, help registry/context/quick-start, `session_var_names`, app submit mapping; run `cargo test` → GREEN.

- [ ] **Step 4: README + verification + commit.** Add `phi = const` to the README notation cheat-sheet (and mention symbolic constants stay in results); run `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`; optionally smoke-run against real Sage with `phi = const`, `d/dx (phi x^2)`, `int phi x dx`; commit `feat(mathlang): add symbolic constant declarations`.

---

### Task 19: Copy Typst button via local pandoc

**Files:**
- Create: `src/app/typst.rs`
- Modify: `src/app/mod.rs`, `src/app/state.rs`, `src/app/result_card.rs`, `src/app/rail.rs`, `src/app/desk.rs`, `README.md`
- Test: `src/app/typst.rs`, `src/app/state.rs`, `src/app/result_card.rs`/UI wiring tests where practical

**Interfaces:**
- `src/app/typst.rs`:
  - `pub const PANDOC_DEFAULT: &str = "pandoc";`
  - `pub fn typst_math_input(latex: &str) -> String` → `format!("${latex}$")`.
  - `pub fn strip_typst_delimiters(output: &str) -> String` — trim; if at least 2 chars start with `$` and end with `$`, strip that outer pair and trim again; return body without `$` delimiters.
  - `pub fn convert_latex_to_typst(pandoc: &str, latex: &str) -> Result<String, String>` — `std::process::Command::new(pandoc)` with args `["-f", "latex", "-t", "typst"]`, piped stdin/stdout/stderr; write `typst_math_input(latex)` to stdin; wait_with_output. Spawn error → friendly `Err` naming the executable and saying to install pandoc or set its path in Settings; non-zero exit → `Err` with stderr (or status); empty output after stripping → `Err("pandoc produced no Typst output")`. No panics.
  - `pub enum TypstStatus { Pending, Ready(String), Failed(String) }` (`Debug, Clone, PartialEq, Eq`); `pub struct TypstEntry { latex: String, status: TypstStatus }`; `pub struct TypstCache { entries: HashMap<u64, TypstEntry> }` with `new()`, `status(&self, id: u64, latex: &str) -> Option<&TypstStatus>` (None if absent or latex differs), `begin(&mut self, id: u64, latex: &str) -> bool` (false if same latex already Pending or Ready; otherwise set Pending and return true — Failed retries), `apply(&mut self, id: u64, latex: &str, result: Result<String, String>) -> Option<String>` (update only matching Pending entry whose latex matches; Ready(text) returns `Some(text)` for auto-copy; Failed stores message; return None otherwise).
  - `pub struct TypstResult { pub id: u64, pub latex: String, pub result: Result<String, String> }`; `pub struct TypstManager { pandoc: Option<String>, cache: TypstCache, tx: Sender<TypstResult>, rx: Receiver<TypstResult> }` with `new()`, `set_pandoc(Option<String>)`, `status(&self, id, latex) -> Option<&TypstStatus>`, `request(&mut self, ctx: &egui::Context, id: u64, latex: &str)` (if `cache.begin` is true, spawn named `localcas-typst` thread running `convert_latex_to_typst` with `pandoc` trimmed or `PANDOC_DEFAULT`; spawn failure records `Failed`; thread sends `TypstResult` then calls `ctx.request_repaint()`; request itself never blocks), `poll(&mut self, ctx: &egui::Context)` (drain channel, `cache.apply`; on `Some(text)` call `ctx.copy_text(text)` to auto-copy when conversion finishes).
- Settings/state: `Settings` gains `pub pandoc: Option<String>` (`#[serde(default)]`/Option default `None`; missing field loads `None`; round-trips `Some("/usr/bin/pandoc")` and `None`; existing sanitize/validation unaffected).
- App wiring: `LocalCasApp` gains `typst: TypstManager` and `settings_pandoc: String`; `new()` builds manager with `settings.pandoc.clone()`; each frame call `self.typst.poll(ui.ctx())` before drawing; `open_settings` copies `settings.pandoc` into draft; Settings dialog adds **Pandoc executable (Copy Typst)** label, description "Optional override for the pandoc used by Copy Typst. Leave blank to use pandoc on PATH.", singleline text edit hint `pandoc`; Save trims blank to `None`, stores `settings.pandoc`, calls `self.typst.set_pandoc(self.settings.pandoc.clone())`, persists settings; Cancel restores draft from saved settings.
- Result card/rail/desk: `outcome_view`, `result_card`, rail `entry_card`/`history_view`, and desk `desk_result_ui` take `typst: &mut TypstManager` (call sites updated). In the `Outcome::Value` action row, when valid non-empty LaTeX exists, render **Copy Typst** immediately after **Copy LaTeX** (before Copy Sage). Status: `None` → enabled "Copy Typst", click calls `typst.request(ui.ctx(), entry.id, latex)`; `Pending` → disabled "Converting…"; `Ready(text)` → enabled "Copy Typst", click calls `ctx.copy_text(text.clone())`; `Failed(_)` → enabled "Copy Typst" (click retries via `typst.request`). Below the row when `Failed(message)`, show inline error text `Copy Typst failed: {message}` (Copy LaTeX stays functional). No Copy Typst button when LaTeX is absent/whitespace-only, or for raw/plot/error/cancelled/pending outcomes. Copy semantics: copy Typst math body without outer `$` delimiters; README documents wrapping in `$...$`.
- README: Copy Typst feature next to Copy LaTeX, optional local pandoc dependency (`pandoc -f latex -t typst`; tested with pandoc 3.11), Settings override blank = PATH, copy semantics (math body, wrap in `$…$`), non-blocking/cmd failure behavior and that Copy LaTeX is unaffected.

- [ ] **Step 1: Write failing `typst.rs` tests (pure helpers, real pandoc, errors, cache) and state settings tests.** Real-pandoc acceptance exact outputs after delimiter stripping: `\frac{1}{1 + x^{2}}` → `frac(1, 1 + x^2)`; `\frac{d}{dx}\left(x^{3} e^{x}\right)` → `frac(d, d x) (x^3 e^x)`; `\int_{0}^{\pi} x^{2} \sin\left(x\right)\,dx` → `integral_0^pi x^2 sin (x) thin d x`. `strip_typst_delimiters("  $frac(1, 1 + x^2)$  ") == "frac(1, 1 + x^2)"`. Missing executable (e.g. `/nonexistent/localcas-pandoc`) returns `Err` mentioning Settings/install without panic; `/bin/false` returns `Err`; `/bin/true` empty stdout returns `Err` containing "no Typst output". Cache tests cover begin/apply/status, Pending reuse, Ready reuse, Failed retry, changed latex replacement, stale apply ignored. Manager test with `egui::Context::default()` requests real pandoc and polls with deadline to `Ready("frac(1, 1 + x^2)")`. State tests: `pandoc` default None, round-trip Some, legacy JSON missing field → None.

- [ ] **Step 2: Run tests to confirm failure; implement `typst.rs` and state changes → GREEN.**

- [ ] **Step 3: Wire UI/settings and README.** Update app settings dialog/draft/save/cancel and manager construction, thread `typst` through result card actions and desk/rail call sites, add button/status/error rendering, update README. Run `cargo test` → GREEN; check all old tests still pass.

- [ ] **Step 4: Manual UI check + verification + commit.** With isolated XDG dirs launch the app against local Sage: evaluate an integral/number in Rail, click Copy Typst next to Copy LaTeX and verify clipboard gets Typst body; click again uses cache; repeat in Desk result card; set Pandoc executable override to a nonexistent path in Settings, Save, click Copy Typst and confirm inline error appears while Copy LaTeX still works; blank override and confirm it works again; verify persistence of override in settings.json. Run `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`; commit `feat(app): add Copy Typst button via local pandoc`.

---

### Task 20: Taylor series expansions (default degree 3)

**Files:**
- Create: `src/mathlang/taylor.rs` (only if lowering/AST helper needs its own module; otherwise keep parsing in `parser.rs` and lowering in `sage.rs`)
- Modify: `src/mathlang/ast.rs`, `src/mathlang/parser.rs`, `src/mathlang/latex.rs`, `src/mathlang/sage.rs`, `src/mathlang/mod.rs`, `src/sage/worker.py`, `src/help/registry.rs`, `src/help/mod.rs`, `src/app/input.rs` (exhaustive matches/completion plumbing if needed), `README.md`
- Test: `src/mathlang/parser.rs`, `src/mathlang/latex.rs`, `src/mathlang/sage.rs`, `src/mathlang/mod.rs`, `src/help/mod.rs`, `tests/worker_protocol.rs` (and a small UI helper test if relevant)

**Interfaces:**
- AST: `Expr::Taylor { expr: Box<Expr>, var: Option<String>, point: Option<Box<Expr>>, order: Option<u32>, span: Span }` (or equivalent shape with the same parsed information) and update every exhaustive `Expr` match (`latex.rs`, `sage.rs`, `span()`, etc.).
- Parser: accepts `taylor(expr)`, `taylor(expr, x=a)`, `taylor(expr, x=a, n)` where `x` is a single identifier (normalized Greek allowed), `a` is an expression parsed like a normal argument (no `=`/comma), and `n` is a non-negative integer literal; defaults are `point = 0`, `order = 3`. Whitespace-insensitive. Reject malformed forms with positioned diagnostics: negative/non-integer/empty order, missing variable before `=`, non-identifier variable, extra/missing arguments, `taylor()` empty, malformed `x=a`; reject an unexpected `=` leftover with a helpful hint. `taylor` can appear inside larger expressions (`taylor(sin(x)) + 1`, `2 * taylor(...)`, `taylor(...) + x`).
- LaTeX: render input preview for the friendly call, e.g. `\operatorname{taylor}\left(\sin\left(x\right)\right)`, and include named arguments `x = a` / order where present so live preview/help examples typeset sensibly; result typesetting comes from Sage's `latex()` through the existing result pipeline.
- Sage lowering: 
  - `taylor(expr, x=a, n)` → `(expr).taylor(x, a, n)`;
  - `taylor(expr, x=a)` → `(expr).taylor(x, a, 3)`;
  - `taylor(expr)` → `__localcas_taylor_auto__(expr)`.
  - Worker: define `_localcas_taylor_auto(expr)` exposed in the friendly namespace (like `__localcas_solve_auto__`): inspect `expr.variables()`, require exactly one free symbol else raise a friendly `ValueError` ("taylor(expr) needs exactly one free variable to infer the expansion variable; found N ... Pass it explicitly, e.g. taylor(expr, x=0)."), then return `expr.taylor(var, 0, 3)` (verified Sage 10.10: `sin(x).taylor(x,0,3)` → `-1/6*x^3 + x`). Explicit `.taylor` works with autovar/friendly names and declared constants (`phi = const`). Add any worker-level names to the shared `src/mathlang/names.rs` reserved vocabulary if needed (do not allow them as constants if they become friendly targets).
- Help: `REQUIRED_KEYS` gains `taylor`; registry gets a **Taylor expansions** entry (syntax `taylor(expr)`, `taylor(expr, x=a)`, `taylor(expr, x=a, n)`, examples that compile, e.g. `taylor(sin(x))`, `taylor(ln(x), x=1)`, `taylor(exp(x), x=0, 5)`, sage_equivalent `f.taylor(x, a, n)`, note defaults a=0/n=3 and degree meaning). `COMMANDS`/completions include `taylor`; `context_key` recognizes a `taylor(` call at/near the cursor and as first construct; Quick Start may mention it. Keep all existing help/context/completion tests green and update pinned counts/keys as required.
- README: add `taylor(expr, x=a, n)` to the notation cheat-sheet with defaults (`a=0`, `n=3`, truncated polynomial) and examples (`taylor(sin(x))` → `x - x^3/6`, `taylor(ln(x), x=1)`, `taylor(exp(x), x=0, 5)`).

- [ ] **Step 1: Write failing parser/AST/LaTeX/lowering tests.** Add parser unit tests for accepted forms and defaults (`taylor(sin(x))`, `taylor(ln(x), x=1)`, `taylor(exp(x), x=0, 5)`, `taylor(sin(phi*x), x=0, 3)`, Greek variable `taylor(sin(θ), θ=0, 2)`), precedence/whitespace/nesting (`taylor(sin(x)) + 1`, `2*taylor(exp(x), x=0, 2)`), and rejection/diagnostic spans for `taylor()`, `taylor(sin(x), x=0, -1)`, `taylor(sin(x), x=0, 2.5)`, `taylor(sin(x), x=0, x)`, `taylor(sin(x), =0)`, `taylor(sin(x), x=0, 3, 4)`, `taylor(sin(x), x=0, )`, `taylor(sin(x), 0)`. Wrong-arity/variable diagnostics carry helpful messages. LaTeX tests pin preview strings. Sage lowering tests pin exact code: `taylor(sin(x))` → `__localcas_taylor_auto__(sin(x))`; `taylor(ln(x), x=1)` → `(log(x)).taylor(x, 1, 3)`; `taylor(exp(x), x=0, 5)` → `(exp(x)).taylor(x, 0, 5)`; `taylor(sin(phi*x), x=0, 3)` → `(sin(phi*x)).taylor(x, 0, 3)`. Confirm existing precedence tests still pass. Run `cargo test mathlang` → RED.
- [ ] **Step 2: Implement AST/parser/LaTeX/Sage lowering → GREEN.** Extend lexer/parser as needed without breaking general calls or `solve`/`plot` syntax. Ensure `CalculationKind` serialization remains compatible (no new kind needed; Taylor is an expression). Run `cargo test mathlang` → GREEN.
- [ ] **Step 3: Failing worker + help tests.** Worker real-Sage integration (`tests/worker_protocol.rs`): compiled `taylor(sin(x))` request returns ok and LaTeX equivalent of `-1/6 x^3 + x`; `taylor(ln(x), x=1)` returns degree-3 about 1; `taylor(exp(x), x=0, 5)` returns degree-5 Maclaurin (latex contains `x^{5}` etc.); `taylor(sin(phi*x), x=0, 3)` after `phi = const` assignment keeps `\phi` in result; multi-free-variable `taylor(x*y)` returns `ok:false` with friendly "Pass it explicitly"/variable message (not parametric/odd result); wrong types/order are rejected at parse before worker. Help tests: `entry("taylor")` present with compilable examples and expected syntax/sage hint, `context_key("taylor(sin(x))", ...) == "taylor"`, completions include `taylor`, quick-start/consistent keys. Implement worker helper `_localcas_taylor_auto` + friendly namespace + tests; help registry/context/completion. Run `cargo test` → GREEN.
- [ ] **Step 4: README + verification + manual smoke + commit.** Update README cheat-sheet. Run `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`; smoke-run the app with isolated XDG dirs against local Sage: type `taylor(sin(x))` and confirm live typeset preview, Enter result typeset (and Copy LaTeX/Copy Sage), test `taylor(ln(x), x=1)`, `taylor(exp(x), x=0, 5)`, `taylor(sin(phi*x), x=0, 3)` (after `phi = const`), and an interactive/help check for `taylor` completion/entry. Commit `feat(mathlang): add Taylor series expansions`.

---

### Task 21: Vectors and vector calculus (literals, dot/cross shortcuts, grad/div/curl/laplacian)

**Files:**
- Modify: `src/mathlang/ast.rs`, `src/mathlang/lexer.rs`, `src/mathlang/parser.rs`, `src/mathlang/latex.rs`, `src/mathlang/sage.rs`, `src/mathlang/mod.rs`, `src/mathlang/names.rs`, `src/sage/worker.py`, `src/help/registry.rs`, `src/help/mod.rs`, `src/app/input.rs` (only if exhaustive matches need updates), `README.md`
- Test: `src/mathlang/parser.rs`, `src/mathlang/latex.rs`, `src/mathlang/sage.rs`, `src/mathlang/mod.rs`, `src/help/mod.rs`, `tests/worker_protocol.rs`

**Interfaces:**
- Lexer: add bracket tokens (`LBracket`, `RBracket`) for vector literals; optionally normalize Unicode `×` to the cross operator/identifier `x` without disturbing other tokens or existing identifiers.
- AST: `Expr::Vector { items: Vec<Expr>, span: Span }` for vector literals (`items` non-empty) and a cross shortcut operator (`BinaryOp::Cross` or equivalent) for `a x b`; update every exhaustive `Expr`/`BinaryOp` match (`span()`, LaTeX, Sage lowering, parser tests, etc.). AST vector elements may be any friendly expression (including arithmetic, calls, constants, `phi`, nested vectors are not required but deterministic/clean diagnostics preferred).
- Parser:
  - `[e1, e2, ...]` is a vector literal wherever an expression primary is accepted; whitespace-insensitive; commas separate expressions. Reject `[]`, missing/extra comma, unclosed `[`, and malformed elements with positioned diagnostics; ensure ordinary `(` grouping and all existing syntax still work.
  - `dot(u, v)`, `cross(u, v)`, `norm(u)`, `grad(f, coords?)`, `div(F, coords?)`, `curl(F, coords?)`, `laplacian(f, coords?)` parse as normal `Call`s; validate obvious arity/forms in the parser or helper with friendly diagnostics (dot/cross 2 args, norm 1, grad/div/curl/laplacian 1 or 2 args; coordinate list if present is an expression, typically `[x, y, z]`; `div(...)` is a function name and `/` remains division).
  - Shortcut `*`: ordinary multiplication lowering is enough because Sage vectors natively implement vector * vector = dot product, scalar * vector = scaling, vector +/− = elementwise (verified `vector([1,2,3]) * vector([x,y,z])` → `x + 2y + 3z`, `2 * vector([1,2,3])` → `(2,4,6)`, `vector([1,2,3]) * 2` → `(2,4,6)`, `x * vector([1,2,3])` → `(x, 2x, 3x)`). Do not break scalar multiplication or non-vector `*`; document that `dot(u, v)` is available for explicit calls.
  - Shortcut `x`: only when the left operand is a vector literal/vector-valued expression ending in `]` and the next token is identifier `x` (or Unicode `×`) immediately followed by `[` starting a right vector literal; whitespace-insensitive (`[1,2,3] x [1,2,3]`, `[1,2,3]x[1,2,3]`, `[1,2,3] x [x,y,z]`). `x` remains an ordinary variable everywhere else (`x^2`, `[x, y] x [1, 2]` token `x` inside brackets is a component; `cross(u, v)` for vector variables). Cross shortcut precedence matches `*`/`/` (tighter than `+`/`-`, left-associative with other multiplicative ops); reject obvious misuse like `2 x [1,2,3]` or `[1,2,3] x 2` with a friendly diagnostic rather than silently treating scalar-operand cross as valid.
  - Exact acceptance examples: `[1,2,3]*[1,2,3]` → `14`; `[1,2,3] x [1,2,3]` → zero vector `(0, 0, 0)`; `[1,2,3]*[x,y,z]` → `x + 2y + 3z`; `[x,y,z] x [1,2,3]` → `(3y - 2z, -3x + z, 2x - y)`; `2*[1,2,3]`, `[1,2,3]*2`, `x*[1,2,3]`, `[1,2,3]*x` stay scalar scaling; `x` remains a variable; `dot/cross/norm/grad/div/curl/laplacian` work with vector literals and variables.
- LaTeX preview: vector literals typeset clearly; prefer column vectors `\begin{pmatrix} a \\ b \\ c \end{pmatrix}` (RaTeX/KaTeX compatible; if implementation verifies rendering concerns, Sage-style `\left(a,\,b,\,c\right)` is an acceptable documented fallback). Show vector arithmetic/cross naturally (`\times` between vectors for cross shortcut, `\cdot` for dot/call or function notation) and render Taylor-style commands as readable operator calls. Exact preview strings pinned in tests.
- Sage lowering:
  - Vector literal `[e1, e2, ...]` → `vector([e1, e2, ...])` (or `vector([...])` consistent with existing comma spacing in lowered calls; exact tests).
  - `dot(u, v)` → `__localcas_dot__(u, v)` (or `(u).dot_product(v)`; exact tests, must handle vector variables/autovar), `cross(u, v)` → `__localcas_cross__(u, v)`, `norm(u)` → `__localcas_norm__(u)` (or equivalent direct Sage methods); cross shortcut `lhs x rhs` → cross helper/lowering. Arithmetic `+ - * /` stays normal lowering; Sage vector type handles `*` dot and scalar scaling as verified.
  - `grad(f)` / `grad(f, coords)` → worker helper `__localcas_grad__(f[, coords])`; `div(F[, coords])` → `__localcas_div__(F[, coords])`; `curl(F[, coords])` → `__localcas_curl__(F[, coords])`; `laplacian(f[, coords])` → `__localcas_laplacian__(f[, coords])`. Helpers validate vector/scalar/coordinate types with friendly `ValueError`s, infer coordinates when omitted only if the expression/vector has exactly one free symbolic variable (else friendly error telling user to pass coordinate list e.g. `[x, y, z]`), and compute using verified Sage 10.10 operations: gradient `f.gradient(coords)` (also verify `f.gradient()`/explicit coords); divergence `F.div(coords)` (verified `[x^2*y, y*z, z^2]` with `[x,y,z]` → `2xy + 3z`); curl `F.curl(coords)` (verified → `(-y, 0, -x^2)`); Laplacian `sum(diff(f, v, 2) for v in coords)` (verified expected `2y + 6z` for `x^2*y + z^3`); norm `.norm()` (or `sqrt(sum(c^2))` fallback); dot `.dot_product(other)`; cross `.cross_product(other)`. Expose helpers in `_friendly_namespace()` like `__localcas_solve_auto__`/`__localcas_taylor_auto__`; no helper leaks as a symbolic var; keep `_FRIENDLY_SAGE_NAMES`/shared vocabulary drift guards consistent. Symbolic constants from #17 remain symbolic in results (e.g. vector `[phi, 0, 1]` and fields containing `phi`). Friendly handling when worker value is a Sage vector: result typeset clearly (prefer column `pmatrix`, or document Sage default row style if simpler; tests pin exact expected latex or accept either with explicit assertions).
- Help/context/completions: add help entry `vectors` (title "Vectors & vector calculus", syntax covering literals, `*` dot shortcut, `x` cross shortcut, dot/cross/norm, grad/div/curl/laplacian and optional coordinate inference; clickable examples all compile and have nonempty Sage code: `[1,2,3]*[1,2,3]`, `[1,2,3] x [1,2,3]`, `dot([1,2,3], [x,y,z])`, `norm([1,2,3])`, `grad(x^2*y + z^3, [x,y,z])`, `div([x^2*y, y*z, z^2], [x,y,z])`, `curl([x^2*y, y*z, z^2], [x,y,z])`, `laplacian(x^2*y + z^3, [x,y,z])`; equivalent Sage `vector(...)`, `.dot_product`, `.cross_product`, `.norm`, `.gradient`, `.div`, `.curl`, scalar `sum(diff(..., v, 2))`; note `div` is a function and `/` remains division). Update `REQUIRED_KEYS`, registry command/function lists, shared `names.rs` vocabulary/reserved names/drift tests (helper/command names e.g. `dot`, `cross`, `norm`, `grad`, `div`, `curl`, `laplacian`), `construct_key`/`context_key` to select `vectors` for vector literal or these calls at cursor, and completions to include them. Quick Start/README may mention vectors; update pinned counts/keys in tests as required.
- README: add vector notation to cheat-sheet with literals, `*` dot shortcut, `x` cross shortcut (with whitespace examples and `cross()` for variables), norm/grad/div/curl/laplacian, coordinate lists/inference, and disclaimer that `x` stays an ordinary variable outside the vector-literal cross pattern.

- [ ] **Step 1: Write failing parser/AST/LaTeX/lowering tests.** Parser unit tests: vector literal accepted (`[1,2,3]`, `[x, y, z]`, `[phi, 0, 1]`, `[x+1, 2x, sin(x)]`, whitespace, Greek); rejected (`[]`, `[1,2,]`, `[1,,2]`, `[1 2]`, `[1,2` unclosed) with exact diagnostic spans/messages. Shortcut precedence/ambiguity tests: `[1,2,3]*[1,2,3]`, `[1,2,3] * [x,y,z]`, `2*[1,2,3]`, `[1,2,3]*2`, `x*[1,2,3]`, `[1,2,3]*x` (scalar scaling preserved), `[1,2,3]x[1,2,3]`, `[1,2,3] x [1,2,3]`, `[1,2,3] x [x,y,z]`, `[x,y,z] x [1,2,3] + [1,0,0]` (precedence), `×` Unicode if supported; `x` as variable alone/inside brackets/exponents (`x^2`, `[x, y] x [1, 2]`); chained ops and composition inside `int`/`taylor`/calls; rejected misuse `2 x [1,2,3]`, `[1,2,3] x 2`, malformed calls (`dot([1,2,3])`, `cross([1,2,3])`, `norm()`, `grad()`, etc.) with positioned diagnostics. LaTeX tests pin vector literal rendering (column `pmatrix` or documented fallback), cross `\times`, dot/call/operator preview strings, grad/div/curl/laplacian previews. Sage lowering tests pin exact code for acceptance examples and helpers (vector literal → `vector([...])`, dot/cross/norm/helper forms, `grad`, `div`, `curl`, `laplacian` lowering with/without coords). `cargo test mathlang` → RED.
- [ ] **Step 2: Implement AST/lexer/parser/LaTeX/Sage lowering → GREEN.** Extend lexer with brackets; implement `Expr::Vector`/cross op and precedence/shortcuts; update all matches; implement preview lowering and Sage lowering for vectors/calls/shortcuts. Keep existing Taylor/solve/plot/names tests green. Run `cargo test mathlang` → GREEN.
- [ ] **Step 3: Failing worker + help tests, implement → GREEN.** Worker real-Sage integration (`tests/worker_protocol.rs`) for every acceptance expression (list above) and symbolic constant case (`phi = const`, vector/field with phi), wrong-type friendly errors, single-free-variable coordinate inference and multi-free-variable friendly error, malformed input surviving worker, etc. Add worker helpers in `src/sage/worker.py` exposed in `_friendly_namespace()`; validate operands (`vector` operands, scalar field, coordinate list) and raise friendly `ValueError`; ensure result formatting handles vectors cleanly (typeset pmatrix or consistent style) and errors don't panic. Help tests: `entry("vectors")` present with required syntax/examples compiling and Sage hint; `context_key` for vector literal and each command returns `vectors`; completions include dot/cross/norm/grad/div/curl/laplacian; shared names drift tests updated/passing; existing help/completion tests green. Run `cargo test` → GREEN.
- [ ] **Step 4: README + verification + manual smoke + commit.** Update README cheat-sheet. Run `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`; manual smoke in app with isolated XDG dirs against local Sage: vector preview typeset, evaluate `[1,2,3]*[1,2,3]` → 14, `[1,2,3] x [1,2,3]` → zero vector, `[x,y,z]*[1,2,3]`, `[x,y,z] x [1,2,3]`, `dot/cross/norm/grad/div/curl/laplacian` results typeset, help `vectors` examples load, Copy LaTeX/Copy Sage work, errors show friendly message; if display smoke unavailable state that honestly (automated parser/worker/help tests still required). Commit `feat(mathlang): add vectors and vector calculus` (or `feat(mathlang): add vector literals and vector calculus`).

---

### Task 22: Matrices, determinants, eigenvalues, and linear systems

**Files:**
- Modify: `src/mathlang/ast.rs`, `src/mathlang/lexer.rs`, `src/mathlang/parser.rs`, `src/mathlang/latex.rs`, `src/mathlang/sage.rs`, `src/mathlang/mod.rs`, `src/mathlang/names.rs`, `src/sage/worker.py`, `src/help/registry.rs`, `src/help/mod.rs`, `src/app/input.rs` (only if exhaustive matches need updates), `README.md`
- Test: `src/mathlang/parser.rs`, `src/mathlang/latex.rs`, `src/mathlang/sage.rs`, `src/mathlang/mod.rs`, `src/help/mod.rs`, `tests/worker_protocol.rs`

**Interfaces:**
- Lexer/parser: matrix literal `[[e11, e12], [e21, e22]]` where the outer brackets contain one or more bracket-delimited rows; each row is a non-empty comma-separated list of friendly expressions with equal length. Reject empty `[]`/`[[]]`, ragged rows, deeply nested/invalid rows (`[[[1]]]`), missing commas/brackets, and trailing tokens with positioned diagnostics. Matrix literals are ordinary expression primaries and compose with arithmetic/calls. Equation list + variable list in `solve`: extend parser so `solve([eq1, eq2], [x, y])` (and optionally `solve([eq1, eq2])` with single/inferred variables) is accepted; existing `solve(equation)` and `solve(equation, var)` unchanged. Track equation-list arguments separately from vector literals so vectors/matrix literals in `solve` misuse get friendly diagnostics.
- AST: `Expr::Matrix { rows: Vec<Vec<Expr>>, span: Span }` (and any solve-equation-list representation or reuse of `Expr::Call` with equation arguments); `CalculationKind` remains compatible (matrices are expressions). Update every exhaustive match (`span()`, LaTeX, Sage lowering, parser tests). `is_vector_valued`/shape helpers must not treat matrices as vectors; matrix `*` vector/matrix goes through Sage normal lowering or helpers as chosen.
- LaTeX preview: matrix literals render clearly as matrices (prefer `\begin{pmatrix}...\end{pmatrix}`; if RaTeX/KaTeX constraints require, document and pin Sage's `\left(\begin{array}{...}...\end{array}\right)` style fallback). Matrix commands preview naturally as operator calls (`\operatorname{det}\left(...\right)`, etc.); equation lists in `solve` preview readably.
- Sage lowering + worker helpers: matrix literal → `matrix(SR, [[...], [...]])` (exact tests; symbolic/rational entries exact). Commands lower to worker helpers exposed in `_friendly_namespace()` (like solve/Taylor/vector helpers): `det`, `transpose`, `inverse`, `rank`, `trace`, `rref`, `eigenvalues`, `eigenvectors` (optional `charpoly`). Helpers validate matrix shape/type/arity with friendly `ValueError`s; square-matrix requirements for det/inverse/trace/eigen*; verified Sage 10.10 results: `matrix([[1,2],[3,4]]).det()` → `-2`; `matrix(SR, [[1,2],[3,4]])` latex array; `matrix(SR, [[2,-1],[-1,2]]).eigenvalues()` → `[3, 1]` (present sorted/readable e.g. `{1, 3}`); `.eigenvectors_right()` → eigenvalues/vectors tuples (format clearly readable); `.inverse()`, `.transpose()`, `.rank()`, `.trace()`, `.rref()`, symbolic `det([[x,y],[1,phi]])` → `phi*x - y`. `solve([x+y==3, x-y==1], [x,y])` for systems: both equations and variable list parsed with friendly syntax, lowering to worker helper/system solve using `solution_dict=True` or lists, returning readable `x = 2, y = 1` typeset in result card/plain fallback; symbolic constants/parameters stay symbolic; malformed systems/wrong variable lists friendly errors. Matrix * vector / matrix * matrix shape-aware via Sage (e.g. `matrix(SR, [[1,2],[3,4]]) * vector([x,y])` → `(x+2y, 3x+4y)`), scalar scaling both sides, matrix +/-; vector * vector dot shortcut unchanged.
- Worker/result formatting: format vector/matrix/list/equation results nicely in LaTeX (pmatrix/array matrices, readable eigen/system outputs); friendly errors for non-matrix arguments, nonsquare, singular inverse, mismatched dimensions, unsupported operators; worker stays alive after errors.
- Help/vocab/context/completions: add help entry `matrices` (title "Matrices & linear systems", category Algebra/Linear algebra, syntax, clickable examples that compile with nonempty sage code, equivalent Sage, note square requirements/shape rules and `div` unrelated). Update `REQUIRED_KEYS`, registry command/function lists, `src/mathlang/names.rs` shared vocabulary/reserved names/drift guards (`det`, `transpose`, `inverse`, `rank`, `trace`, `rref`, `eigenvalues`, `eigenvectors`, optional `charpoly`), `construct_key`/`context_key` to select `matrices` for matrix literals/commands/system solve, completions, README cheat-sheet (matrix literals, commands, systems, shape behavior, examples). Keep existing solve/Taylor/vectors/constants/help/completion tests green; update pinned counts/keys as required.
- Tests: parser acceptance/rejection/diagnostics/spans for matrix literals (valid symbolic/rational/expressions, ragged/empty/deeply-nested/missing comma/unclosed, whitespace/Unicode/Greek, precedence/composition with vectors/operators/calls), equation-list systems parsing (valid lists, mixed/missing variable list errors, existing solve forms), exact LaTeX preview and Sage lowering strings, real-Sage worker integration for all acceptance examples + inverse/transpose/rank/trace/rref + symbolic matrix with `phi = const` + matrix-vector/matrix-matrix/scaling + system solve + singular/nonsquare/wrong-type/mismatched-shape friendly errors + worker survival, help examples compile/context/completions/drift guards, README; manual UI smoke/preview/result typeset/Copy LaTeX/Copy Sage (if display automation unavailable, state honestly; automated coverage required); fmt/clippy/test clean.

- [ ] **Step 1: Write failing parser/AST/LaTeX/lowering tests.** Cover matrix literal acceptance (including `[[1, 2], [3, 4]]`, `[[x, y], [1, phi]]`, whitespace, Greek/Unicode) and rejection with positioned diagnostics/spans (`[]`, `[[]]`, `[[1,2],[3]]`, `[[1,2],[3,4]`, `[[1,2] [3,4]]`, `[[1,2],]`, `[[1,[2]]]`, etc.), composition/precedence (`det([[1,2],[3,4]]) + 1`, `[[1,2],[3,4]] * [x, y]`, vector shortcut unchanged), system `solve` parsing (`solve([x+y=3, x-y=1], [x,y])`, symbolic, malformed lists), LaTeX preview strings, exact Sage lowering/helper call forms. Run `cargo test mathlang` → RED.
- [ ] **Step 2: Implement AST/parser/LaTeX/Sage lowering → GREEN.** Add matrix literal parsing, solve system argument handling, lowering and preview; update all exhaustive matches and drift guards. Keep existing tests green. Run `cargo test mathlang` → GREEN.
- [ ] **Step 3: Failing worker/help tests, implement → GREEN.** Real-Sage worker tests for every acceptance example and error path above (including singular inverse, nonsquare, dimension mismatch, wrong types, symbolic `phi`, system solve, matrix*vector/matrix, worker survival); implement worker helpers/formatting. Help tests entry `matrices` present with compilable examples, context_key/completions/drift guards, README. Run `cargo test` → GREEN.
- [ ] **Step 4: README + verification + manual smoke + commit.** Update README cheat-sheet; run `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`; manual smoke check in app with isolated XDG dirs against local Sage for preview/result typesetting, `det([[1,2],[3,4]])` → `-2`, `eigenvalues([[2,-1],[-1,2]])` → `{1, 3}`, `inverse([[1,2],[3,4]])`, system `solve([x+y=3, x-y=1], [x,y])`, Copy LaTeX/Copy Sage, help examples/completions, friendly errors; if UI smoke blocked state honestly. Commit `feat(mathlang): add matrices and linear systems`.

---

### Task 23: Desktop entry, icon, and verified local installation

**Files:**
- Create: `packaging/localcas.desktop.in` (template with an `Exec=@EXEC@` placeholder), `packaging/localcas.svg` (simple scalable app icon)
- Modify: `scripts/install.sh`, `PKGBUILD`, `.github/workflows/nightly.yml`, `scripts/test-install.sh`, `scripts/test-pkgbuild.sh`, `README.md`
- Modify (docs): `docs/superpowers/specs/2026-12-18-localcas-design.md`, `docs/superpowers/plans/2026-12-18-localcas-plan.md` (already updated in the docs commit)
- Test: `scripts/test-install.sh`, `scripts/test-pkgbuild.sh`, `tests/install_script.rs` (invokes test-install.sh; unchanged unless extra assertion needed)

**Interfaces:**
- Desktop entry template (freedesktop Desktop Entry spec): `[Desktop Entry]`, `Type=Application`, `Name=localcas`, `Comment=Native desktop calculator front end for local SageMath`, `Exec=@EXEC@`, `Icon=localcas`, `Terminal=false`, `Categories=Science;Math;` (single main category to keep `desktop-file-validate` hint-free), `Keywords=calculator;mathematics;SageMath;physics;`, `StartupNotify=true`. SVG icon has viewBox and valid XML/SVG (simple calculator/math glyph, no external assets).
- `scripts/install.sh`: after checksum verification and extraction, require the archive to contain `localcas`, the desktop template, and the icon; if any is missing, exit non-zero with nothing installed. Install:
  - binary to `${PREFIX:-$HOME/.local/bin}/localcas` (unchanged path),
  - desktop entry to `${XDG_DATA_HOME:-$HOME/.local/share}/applications/localcas.desktop` where `Exec` is the absolute installed binary path (`${install_dir}/localcas`), formatted as a valid Desktop Entry Exec argument (double-quote when needed; escape `\`, `"`, `` ` ``, `$` inside quotes and `%` as `%%`), so launching works even when `~/.local/bin` is not on `PATH`,
  - icon to `${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor/scalable/apps/localcas.svg` (0644; binary 0755).
  - No root. All checks and staging happen before modifying install destinations; write temp files and move into place. If any install step fails, cleanup leaves no partial binary/desktop/icon. Optionally run `update-desktop-database`/`gtk-update-icon-cache` only when present, ignoring their failures.
- `.github/workflows/nightly.yml` Package release assets step: include `localcas` at archive root plus the desktop template and icon in `localcas-x86_64-unknown-linux-gnu.tar.gz` before hashing; SHA256SUMS still hashes the tarball. Keep the tarball layout flat at the root (e.g. `localcas`, `localcas.desktop.in`, `localcas.svg`).
- `PKGBUILD` `package()`: install binary to `/usr/bin/localcas` (755); render the desktop entry with `Exec=localcas` (or `/usr/bin/localcas`) to `/usr/share/applications/localcas.desktop` (644); install icon to `/usr/share/icons/hicolor/scalable/apps/localcas.svg` (644). Source tarball layout still extracted root.
- Tests (`scripts/test-install.sh`): isolate `HOME`, `XDG_DATA_HOME`, `PREFIX` per test so the real `~/.local/share` is never touched; extend fake release tarball to contain desktop template and icon; assert success installs binary, desktop, and icon, desktop `Exec` is the absolute installed binary path (including a `PREFIX` directory containing spaces if feasible), all expected fields are present, and `desktop-file-validate` (captured from the host PATH before restricting test PATH; guarded if unavailable) accepts the installed desktop entry. Failure cases (checksum mismatch, missing tarball, non-Linux, non-x86_64, missing auth, missing `curl`/`wget`, and missing desktop/icon assets in an archive) exit non-zero and leave no binary, desktop file, or icon in a fresh prefix/XDG dir. Cover default `$HOME/.local/share` when `XDG_DATA_HOME` is unset and custom `XDG_DATA_HOME` when set. Keep `gh`/wget/token paths green.
- Tests (`scripts/test-pkgbuild.sh`): package() harness srcdir includes `localcas`, desktop template, and icon fixtures; assert installed `/usr/bin/localcas` executable/content, `/usr/share/applications/localcas.desktop` content (`Exec=localcas` or `/usr/bin/localcas`, valid fields), and `/usr/share/icons/hicolor/scalable/apps/localcas.svg` content. Real `makepkg` test: fake release tarball includes the desktop template and icon at root; assert package listing contains all three `/usr/...` paths and package metadata (optional `desktop-file-validate` on packaging output if available).
- README Install section: document desktop entry + icon installation under `$XDG_DATA_HOME` (default `~/.local/share`) with absolute `Exec`, app-menu launch, PKGBUILD `/usr/share/...` paths, manual download flow including desktop template + icon install, `cargo install` note (no desktop entry from cargo), and uninstall note. Note `--version` still works headless.

- [ ] **Step 1: Write failing shell tests first.** Update `scripts/test-install.sh` and `scripts/test-pkgbuild.sh` to expect the new assets/paths and isolated XDG/HOME env as above (plus missing-asset failure case), create only minimal/placeholder missing assets if needed to demonstrate RED; run `sh scripts/test-install.sh` and `sh scripts/test-pkgbuild.sh` → fail because assets/install behavior are missing.
- [ ] **Step 2: Add desktop template + SVG icon, update install.sh/PKGBUILD/nightly.yml → GREEN.** Implement asset generation/installation with Exec escaping and staging/atomic cleanup; update harness/tarball packaging. Run `sh scripts/test-install.sh`, `sh scripts/test-pkgbuild.sh`, `bash -n scripts/install.sh PKGBUILD`, YAML parse check for nightly workflow (e.g. `python3 -c "import yaml..."` if available or ruby), `cargo test --test install_script` → GREEN.
- [ ] **Step 3: README + docs consistency.** Update README install section (desktop paths, launcher, PKGBUILD/manual/cargo notes, uninstall); ensure docs/spec + Task 23 text match implementation. Run `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`.
- [ ] **Step 4: Real local installation verification + commit.** Build release (`cargo build --release --locked`), create a local `file://` release dir containing the release tarball (binary + desktop template + icon) and `SHA256SUMS`, then run `LOCALCAS_RELEASE_BASE_URL=file://<dir> sh scripts/install.sh` with isolated temp `PREFIX`/`XDG_DATA_HOME`/`HOME`; run `/usr/bin/desktop-file-validate` on the installed desktop file and inspect it (`Exec` points to existing executable, icon exists). Then run the actual local installation on this machine using the locally built release (default `$HOME/.local/bin/localcas` + `$HOME/.local/share/applications/localcas.desktop` + icon; verify no pre-existing localcas installation is overwritten) and report exactly what was installed and validation output. Commit `feat(install): add desktop entry and icon installation`.

#### Task 23 addendum: App branding, public-release README, and unauthenticated install fallback

**Files:**
- Create: `packaging/localcas.png` (256×256 RGBA exported from `packaging/localcas.svg`), `src/app/branding.rs`
- Modify: `src/app/mod.rs`, `scripts/install.sh`, `scripts/test-install.sh`, `README.md`, `docs/superpowers/specs/2026-12-18-localcas-design.md`, `docs/superpowers/plans/2026-12-18-localcas-plan.md`
- Test: `src/app/branding.rs` (unit), `scripts/test-install.sh`

**Interfaces:**
- `branding.rs` embeds `packaging/localcas.png` via `include_bytes!`, decodes RGBA with `image`, exposes `window_icon() -> Option<Arc<egui::IconData>>`, `logo_color_image() -> Result<egui::ColorImage, String>`, `load_logo_texture(ctx) -> Result<egui::TextureHandle, String>`. `LocalCasApp` stores `logo_texture: Option<TextureHandle>` (fallback `None` on decode failure); window gets `ViewportBuilder::with_icon` when available; `header_ui` draws a 24px logo before the `localcas` title in both layouts.
- `scripts/install.sh`: when no `LOCALCAS_RELEASE_BASE_URL`, `gh` auth, or token is available, falls back to unauthenticated download from the default public release URL using curl/wget; override/gh/token precedence unchanged.
- README: centered logo at top (`packaging/localcas.svg`), public repository/release links, direct `curl` quick install, clone and PKGBUILD flows without private-auth prerequisite, optional gh/token explanation, manual direct downloads + logo/desktop/icon paths, uninstall and from-source notes. Actual repo visibility unchanged (still private unless made public).
- Tests: branding decode/dimensions/transparency; install test 5 replaced by unauthenticated default-URL download (stub curl) asserting binary/desktop/icon/Exec; existing override/gh/token/failure tests stay green; `scripts/test-pkgbuild.sh` still green.

- [ ] **Step 1: Branding tests and assets.** Export PNG from SVG (`rsvg-convert`), add `branding.rs` tests (square RGBA, transparency, 256px dimensions, color image/icon match), implement decode/icon/texture and wire header/window; run `cargo test --lib app::branding`.
- [ ] **Step 2: Public-release README + install fallback.** Rewrite README sections for public release with logo image; update install.sh fallback and test-install.sh default-URL stub test; update docs; run `sh scripts/test-install.sh`, `sh scripts/test-pkgbuild.sh`.
- [ ] **Step 3: Full checks + commit.** `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `CARGO_BUILD_JOBS=$(nproc) cargo test`, `sh scripts/test-install.sh`, `sh scripts/test-pkgbuild.sh`; commit `feat(app): add app branding logo and public release install docs`; request scoped review from c083874..HEAD; merge PR; sync main, run local checks (multithreaded cargo), update installed icon on machine, clean up task branch/worktree.

---

### Task 24: Complex numbers and phasors

**Files:**
- Modify: `src/mathlang/ast.rs` (only if a new expression shape is needed; ordinary calls/literals should reuse `Expr`), `src/mathlang/lexer.rs` (only if extra tokens needed), `src/mathlang/parser.rs`, `src/mathlang/latex.rs`, `src/mathlang/sage.rs`, `src/mathlang/names.rs`, `src/sage/worker.py`, `src/help/registry.rs`, `src/help/mod.rs`, `README.md`, `src/app/input.rs` (exhaustive matches / completion wiring if needed)
- Test: `src/mathlang/parser.rs`, `src/mathlang/latex.rs`, `src/mathlang/sage.rs`, `src/mathlang/mod.rs`, `tests/worker_protocol.rs`, `src/help/mod.rs` / registry tests

**Interfaces:**
- Syntax: `i` and `I` denote the imaginary unit in friendly input. They are reserved: reject as assignment targets, `name = const` constant names, and variable names in constructs that bind a variable (`int ... dx`, `d/dx`, `lim x->...`, `sum`/`prod`, `taylor`, `plot`, `solve`) with a positioned friendly diagnostic explaining that `i`/`I` is the imaginary unit (suggest another variable name or raw `sage:`). `j` remains an ordinary variable. `2i`, `i*theta`, and `exp(i*pi)` work through normal implicit multiplication/call parsing.
- Functions: existing `abs(complex)` works; friendly calls lower to Sage builtins: `conjugate(x)` (alias `conj(x)`) → `conjugate(x)`; `re(x)` / `real_part(x)` → `real_part(x)`; `im(x)` / `imag_part(x)` → `imag_part(x)`; `arg(x)` → `arg(x)`; `polar(r, theta)` → `r*exp(I*theta)`; `rect(r, theta)` → `r*cos(theta) + I*r*sin(theta)`. Enforce arity for helpers (`polar`/`rect` exactly 2; unary helpers exactly 1) with friendly parser diagnostics; wrong operand types at runtime get friendly worker errors where practical.
- LaTeX preview: map `i`/`I` identifiers to `\mathrm{i}`; render helper calls readably (`\operatorname{...}` or standard forms; exact preview strings pinned by tests). Sage's own result latex (`5 i + 5`, `-1`, etc.) flows through the result pipeline unchanged.
- Sage lowering: `ident_to_sage("i" | "I") -> "I"`; canonical function names lower to `conjugate`, `real_part`, `imag_part`, `arg`; parenthesize `polar`/`rect` expansions for correct precedence. Add `I`, `conjugate`, `real_part`, `imag_part`, `arg` to the worker's `_FRIENDLY_SAGE_NAMES` (aliases lower to canonical names), and keep `i`/`I` and helper names in the shared `names.rs` vocabulary so reserved-name checks and worker/help/lowering drift guards stay coherent. Raw `sage:` behavior remains unchanged; reconcile the existing direct worker expression test `i**2` with friendly `i` lowering (raw worker autovar behavior versus friendly `i -> I` should be explicit and tested).
- Help/README: add HelpEntry `complex` (title **Complex numbers & phasors**, category Algebra, summary, syntax, compilable examples `(1 + 2i) * (3 - i)`, `abs(3 + 4i)`, `exp(i*pi)`, `arg(i)`, `conjugate(3 + 4i)`, `polar(2, pi/3)`, `rect(2, pi/3)`, equivalent Sage, note reserved `i`/`I` and raw `sage:` escape). Update `REQUIRED_KEYS`/pinned registry tests/drift guards, `context_key` to select `complex` for complex helper calls (and `i` usage where sensible), completions for the helpers, and the README cheat-sheet. Symbolic constants (`phi = const`) stay symbolic with complex helpers.

- [ ] **Step 1: Write failing parser/LaTeX/lowering tests.** Cover `(1 + 2i) * (3 - i)`, `abs(3 + 4i)`, implicit multiplication (`2i`), `exp(i*pi)`, `arg(i)`, `conjugate(3 + 4i)`, `re`/`im` and `polar`/`rect` forms, precedence/whitespace/Unicode (e.g. `i` with Greek symbols), and positioned rejections for `i = 5`, `I = const`, binding uses (`int x dx` with i variable, `d/di`, `lim i->0`, `sum ..., i=1..2`, `taylor(x, i=0)`), plus arity errors (`polar(2)`, `conjugate(1, 2)`). Exact LaTeX preview strings and Sage lowering strings (`i` → `I`, aliases/helpers, polar/rect expansion). Run `cargo test mathlang` → RED.
- [ ] **Step 2: Implement lexer/parser/validation/LaTeX/Sage lowering → GREEN.** Add reserved imaginary-unit handling, complex helper calls and validator rules, LaTeX preview mappings, lowering, shared vocabulary updates; update all exhaustive matches and drift-guard expectations. Keep existing Taylor/vectors/matrices/constants tests green. Run `cargo test mathlang` → GREEN.
- [ ] **Step 3: Failing worker/help tests, implement → GREEN.** Real-Sage worker integration (`tests/worker_protocol.rs`): `(1+2i)*(3-i)` → latex contains `5 i + 5` (or exact expected), `abs(3 + 4i)` → `5`, `exp(i*pi)` → `-1`, `arg(i)` → `\frac{1}{2} \, \pi` / expected, `conjugate(3 + 4i)`, `re`/`im`, `polar`/`rect` numeric and symbolic forms, `phi = const` interaction, wrong-type friendly errors, and worker survival. Implement worker whitelist/aliases/helpers; add `complex` help entry with compilable examples, context/completions/drift tests; update README. Run `cargo test` → GREEN.
- [ ] **Step 4: Docs + full verification + manual smoke/commit.** Update README cheat-sheet and task docs as needed. Run `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `CARGO_BUILD_JOBS=$(nproc) cargo test`; smoke-check previews/results in the app with isolated XDG dirs against local Sage if display automation permits (state honestly if blocked; automated coverage required). Commit `feat(mathlang): add complex numbers and phasors`.

---

### Task 25: Numerical integration and root finding (`nint`, `find_root`, `nsolve`)

**Files:**
- Modify: `src/mathlang/ast.rs`, `src/mathlang/parser.rs`, `src/mathlang/latex.rs`, `src/mathlang/sage.rs`, `src/mathlang/mod.rs`, `src/mathlang/names.rs`, `src/sage/worker.py`, `src/help/registry.rs`, `src/help/mod.rs`, `README.md`
- Test: `src/mathlang/parser.rs`, `src/mathlang/latex.rs`, `src/mathlang/sage.rs`, `src/mathlang/mod.rs`, `tests/worker_protocol.rs`, help tests

**Interfaces:**
- AST: `Expr::NInt { expr: Box<Expr>, var: String, lower: Box<Expr>, upper: Box<Expr>, span: Span }`, `Expr::FindRoot { expr: Box<Expr>, var: String, lower: Box<Expr>, upper: Box<Expr>, span: Span }` (where `expr` may be an `Expr::Equation` or ordinary expression), `Expr::NSolve { equation: Box<Expr>, var: String, guess: Box<Expr>, span: Span }`. Update every exhaustive match (`span()`, LaTeX, Sage lowering, compile kind estimation, tests).
- Parser accepts:
  - `nint(expr, x=a..b)` — range required (no default bounds); bounds are normal expressions including `inf`/`-inf`, variable is a validated binding ident (reserved names/`i`/`I` rejected).
  - Prefix shorthand `nint <integrand> <a>..<b>` — bounds are bound atoms including `inf`/`-inf` and parenthesized expressions; infer the integration variable when the integrand has exactly one free symbolic variable, otherwise emit a positioned diagnostic directing to the explicit call form (reject `i`/`I` inference and multi/no-free-variable integrands).
  - `find_root(expr-or-equation, x=a..b)` — range required; first arg may include a top-level equation using `=` like `solve`'s first argument.
  - `nsolve(equation, x=guess)` — second argument uses `=` with a scalar expression guess, not a `..` range; first arg must be an equation (or accept an expression as `expr = 0` with docs/tests if clean — pick one consistent rule and document).
  - Malformed forms produce positioned diagnostics: missing/wrong range, `..` where `=` expected or vice versa, non-identifier binding var, `=` leftovers outside allowed equation positions with friendly hint, empty args, unclosed parens.
- LaTeX preview: `\operatorname{nint}\left(expr,\ x = a \ldots b\right)`, `\operatorname{find\_root}\left(expr,\ x = a \ldots b\right)`, `\operatorname{nsolve}\left(equation,\ x = guess\right)` with correct equation rendering; exact strings pinned.
- Sage lowering:
  - `nint(expr, x=a..b)` → `__localcas_nint__(expr, 'x', a, b)` (expr/bounds parentheses respected; var label recorded in AST/preview and passed to worker for free-variable validation; worker helper calls `numerical_integral(expr, a, b)[0]` and wraps failures as friendly ValueError; verify behavior when bounds use `oo`/`-oo` and free var is the bound symbol; constant integrands allowed).
  - `find_root(expr-or-eq, x=a..b)` → `__localcas_find_root__(expr, 'x', a, b)` (worker helper validates the declared variable against free variables from both equation sides and uses Sage `find_root` supporting expression or equation; wraps errors).
  - `nsolve(eq, x=guess)` → `__localcas_nsolve__(eq, 'x', guess)` (worker helper converts Sage equation lhs−rhs to SymPy, calls `sympy.nsolve(expr, sympy.Symbol(var), guess)`, returns Sage numeric value; friendly ValueError on import/convert/nonconvergence; no global nsolve in Sage 10.10).
  - Expose helpers in `_friendly_namespace()` (names starting `__` are skipped by sync); add `nint`/`find_root`/`nsolve` to `names.rs` `FRIENDLY_COMMANDS` + help commands/drift guards; ensure existing Taylor/vectors/matrices/complex/constants behavior and worker whitelist stay green.
- Help: add `numerics` entry to registry/`REQUIRED_KEYS` (title **Numerical methods**, category Calculus/Numerics, syntax lines, compilable examples `nint(sin(x), x=0..pi)`, `nint(exp(-x^2), x=-inf..inf)`, `find_root(x^2 = 4, x=0..3)`, `nsolve(cos(x) = x, x=0.7)`, equivalent Sage/SymPy lowering, note numeric approximations and errors, optional precision not included); update `COMMANDS`, `context_key`/`construct_key`, completions. README cheat-sheet numeric section and caveats. Drift/pinned-count tests updated.

- [ ] **Step 1: Failing parser/AST/LaTeX/lowering tests.** Cover accepted forms/defaults/rejections with exact spans/messages, equation allowed in find_root/nsolve first arg, reserved variable `i`/`I` rejection in range bindings, whitespace/Greek/Unicode, precedence/composition (`1 + nint(...)`, `nsolve(...) + 0`), nested `int`/`taylor` interactions; pin exact LaTeX previews and Sage lowering strings. Run `cargo test mathlang` → RED.
- [ ] **Step 2: Implement AST/parser/LaTeX/Sage lowering → GREEN.** Update exhaustive matches and shared vocabulary; keep all existing tests green. Run `cargo test mathlang` → GREEN.
- [ ] **Step 3: Failing worker/help tests, implement → GREEN.** Real-Sage worker integration (`tests/worker_protocol.rs`): `nint(sin(x), x=0..pi)` ≈ `2.0` (latex `2.0`/text), `nint(exp(-x^2), x=-inf..inf)` ≈ `1.7724538509055139`, `find_root(x^2 = 4, x=0..3)` ≈ `2.0`, `find_root(x^2 - 4, x=0..3)` ≈ `2.0`, `nsolve(cos(x) = x, x=0.7)` ≈ `0.739085133215161`, error paths (bad bounds, no sign change, unsolvable equation, wrong types) friendly `ok:false` and worker survives, symbolic constants behavior documented; help examples compile/context/completions/drift tests/README. Run `cargo test` → GREEN.
- [ ] **Step 4: README + verification + manual smoke + commit.** Update README cheat-sheet/docs; run `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `CARGO_BUILD_JOBS=$(nproc) cargo test`; optional manual smoke with isolated XDG dirs for `nint`/`nsolve` results and cancellation (state honestly if skipped). Commit `feat(mathlang): add numerical integration and root finding`.

---

### Task 26: ODE solving (`ode` and prime `==` shortcut)

**Files:**
- Modify: `src/mathlang/{lexer,ast,parser,latex,sage,mod,names}.rs`, `src/sage/worker.py`, `src/help/{registry,mod}.rs`, `README.md`, `docs/superpowers/specs/2026-12-18-localcas-design.md` (scope already added in docs commit), `src/app/input.rs` if exhaustive match
- Test: `src/mathlang/parser.rs`, `src/mathlang/latex.rs`, `src/mathlang/sage.rs`, `src/mathlang/mod.rs`, `src/help/mod.rs`, `tests/worker_protocol.rs`

**Interfaces:**
- **Syntax (approved proposal on issue #26):**
  - Prime postfix on the dependent name: `y'` = first derivative wrt default independent `x`; `y''` = second derivative; `y'(t)`/`y''(t)` name explicit independent variable `t`; `'` is distinct from factorial `!`. `y` without prime is the dependent function value.
  - Top-level auto-solve shorthand with `==`: `y' == k*y`, `y'(t) == -lambda*y(t)`, `y'' + omega^2 y == 0`; optional comma-separated initial conditions using `==`: `y' == k*y, y(0) == 1`; `y'' + omega^2 y == 0, y(0) == 1, y'(0) == 0` where `y(0)`/`y'(0)` are evaluated at point 0 of the independent variable.
  - Explicit wrapper fallback: `ode(<equation using = or ==>, <dependent>, <independent>)` with optional initial-condition arguments (`ode(y' = k*y, y, x, y(0) = 1)`). Keep existing assignment `=` and `solve(...)` syntax untouched. Bare algebraic `lhs == rhs` without differential prime/function in ODE context gets a clear diagnostic that ODE solving needs a dependent function/prime (algebra `==` auto-solve is #39, not yet available).
  - Reject unsupported/malformed forms with positioned diagnostics/spans: order > 2 or missing prime context, malformed primes (`'` not after identifier), conflicting independent variables (`y'(t)` + `y(x)`), non-identifier dependent/independent variable, reserved/imaginary bindings (`i`/`I`), missing/extra initial conditions (must match ODE order), non-equation first arg, ICs not `y(point)=value`/`y'(point)=value`, empty/misplaced commas, unclosed parens, mixed `==` and `=` misuse. Independent variable defaults to `x` if no `y(t)` argument is present. All non-dependent symbols (including `k`, `omega`, `lambda`, and declared `phi = const` symbolic constants) remain symbolic parameters.
- **AST/lowering:** add prime/differential AST nodes or a dedicated `Calculation`/`Expr` ODE representation that preserves dependent name, independent variable, equation/order, and ICs; update every exhaustive match. Exact LaTeX preview/typesetting for primes/derivatives and ODE inputs (e.g. `y'' + \omega^{2} y = 0`, ICs). Lower ODEs to a worker helper `__localcas_ode__(...)` (exact argument format pinned in tests; no raw user code execution) exposed in `_friendly_namespace()`; add `ode` to `names.rs` FRIENDLY_COMMANDS/help commands and shared vocabulary drift guards.
- **Worker solver:** use SymPy 1.14 (`from sympy import symbols, Function, Eq, Derivative, dsolve, simplify, cos, sin, exp` etc. — probes show SymPy Python is available in local Sage; Sage 10.10 `desolve` is brittle for unconstrained second-order parameters). Build the dependent `Function(dep)(indep)` and parameter symbols; convert the equation and ICs to SymPy; call `dsolve(eq, f, ics=...)` (handle IC count/order validation first); format result as Sage expression/LaTeX (`y(x) = C1 e^{k x}`, `y(x) = y0 e^{k x}`, harmonic family `C1 cos(omega x) + C2 sin(omega x)` via clean rewrite/simplify where practical or an equivalent documented exponential/trig form; harmonic ICs `y(0)=1,y'(0)=0` → `cos(omega x)`); return friendly ValueErrors for unsupported/failed solve/nonlinear/order too high/bad params; worker stays alive after errors. Equivalent Sage `desolve` snippet documented in help/README for reference though execution uses SymPy.
- **Help/README:** add `ode` help entry (title "Differential equations", category Calculus, syntax forms, compilable examples covering prime shorthand, explicit `ode`, IC decay, harmonic & harmonic ICs, equivalent Sage hint, note symbolic parameters/constants and order 1–2 scope), add `REQUIRED_KEYS`/pinned key counts, context selection for ODE/prime forms, completion `ode`, README ODE cheat-sheet section/examples and caveats.

- [ ] **Step 1: Write failing parser/AST/LaTeX/lowering tests.** Cover all accepted forms above, defaults (`x`), explicit `y'(t)`, `y''`, ICs of length 1/2, symbolic constants, comparisons with `=` assignments/`solve`, precedence/whitespace/Greek/Unicode, factorial `!` non-interaction, and each rejected/malformed case with spans/messages/hints. Pin exact LaTeX preview and lowering strings; confirm existing tests still compile. Run `cargo test mathlang` → RED.
- [ ] **Step 2: Implement lexer/AST/parser/LaTeX/Sage lowering → GREEN.** Add prime/`==` tokens/parsing and explicit `ode(...)`, update exhaustive matches and shared names; keep existing parser features green. Run `cargo test mathlang` → GREEN.
- [ ] **Step 3: Worker + help tests, implement → GREEN.** Real-SymPy worker integration (`tests/worker_protocol.rs`): `y' == k*y` → exponential family (verify `y(x)` solution text/latex), `y' == k*y, y(0) == y0` → `y0*e^(k*x)`, `y'(t) == -lambda*y(t)` uses `t`, `y'' + omega^2 y == 0` → sin/cos or documented equivalent family, harmonic ICs `y(0)=1,y'(0)=0` → `cos(omega*x)`, explicit `ode(y' = k*y, y, x)`, symbolic constant `phi = const` in parameters, error cases (order > 2, unsupported nonlinear, wrong IC count, malformed/failed solve) friendly `ok:false` and worker survival; help example compilation/context/completions/drift tests; README. Run `cargo test` → GREEN.
- [ ] **Step 4: Verification + manual smoke (optional/honest) + commit.** Run `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `CARGO_BUILD_JOBS=$(nproc) cargo test`; optional UI smoke with isolated XDG dirs (preview/result typesetting, error, cancel/replay) if display automation available, else state honestly. Commit `feat(mathlang): add ODE solving`.

---

### Task 27: First-order partial differential equations (suffix shorthand)

**Files:**
- Modify: `src/mathlang/{ast,parser,latex,sage,mod,names}.rs` (plus lexer only if suffix derivation needs tokens), `src/sage/worker.py`, `src/help/{registry,mod}.rs`, `README.md`, `src/app/input.rs` if exhaustive matches/context need it
- Test: `src/mathlang/parser.rs`, `src/mathlang/latex.rs`, `src/mathlang/sage.rs`, `src/mathlang/mod.rs`, `src/help/mod.rs`/registry tests, `tests/worker_protocol.rs`

**Interfaces:**
- **Suffix PDE syntax (issue #41, user @844@ requirement):** inside a top-level `==` equation, identifiers `base_suffix` where `suffix` is one or more letters from `{x, y, z, t}` denote partial derivatives of dependent field `base` (each suffix letter = one ∂/∂var; repeated/mixed letters = higher/mixed partials: `u_t`, `u_x`, `u_tt`, `u_xx`, `u_xy`). Independent variables = suffixes present in canonical order `[x, y, z, t]` (e.g. `u_t + c*u_x == 0` → `u(x, t)`; `u_x + u_y == 0` → `u(x, y)`). Bare `base` identifier in the same PDE equation refers to that function. Auto-trigger only for a top-level `==` equation containing at least one matching `base_<suffix>` identifier; normal identifiers (`v_0`, `T_1`, `x_max`, etc.) and non-top-level expressions keep existing meaning. Raw `sage:` remains escape. ODE prime shorthand (`y' == ...`), assignment `name = ...`, solve forms unchanged. Symbolic parameters/declared constants (`c = const`, `alpha = const`) stay symbolic; reject reserved/`i`/`I` bases or variable names with positioned diagnostics; malformed/inconsistent suffixes get friendly positioned diagnostics.
- **Solvers & exact honest error:** total derivative order = sum of suffix letter counts. First-order PDEs are solved via SymPy 1.14 `pdsolve` in worker helper (probed results: `u_t + c*u_x == 0` → `u(x, t) = F(x - c t)`, latex `u{\left(x,t \right)} = F{\left(x - c t \right)}`; `u_t == a*u_x` → `u(x,t) = F(a*t + x)`; `u_x + u_y == 0` → `u(x,y) = F(x - y)`; `u_t == 0` → `u(x,t) = F(x)`). Higher-order PDEs (heat `u_t == alpha*u_xx`, wave `u_tt == c^2*u_xx`, Laplace `u_xx + u_yy == 0`, order >= 2) or nonlinear/unsupported/failed `pdsolve` must parse/preview normally but return a friendly worker `ValueError` whose message clearly states **only first-order PDEs are currently supported** (include SymPy docs hint/link per user @844@; never raw `NotImplementedError`); worker survives. No IC/BC syntax in first cut (document/out-of-scope; leftover tokens get positioned diagnostic).
- **Lowering/AST:** represent PDE equation/dependent base/inferred independent vars in AST/calculation and lower to worker helper (e.g. `__localcas_pde__` with typed args preserving base, vars, equation/lhs/rhs; exact signatures/strings pinned in tests; no raw arbitrary code); add helper to `_friendly_namespace()` (friendly `__` names skipped by sync); update names.rs/shared vocabulary/help commands/drift guards for PDE/any command additions; ensure exhaustive matches updated.
- **Preview/help/README:** LaTeX preview for PDE suffix partials/equation (natural `\partial`/subscript rendering or documented consistent form; exact preview strings pinned); help entry key `pde` (title "Partial differential equations", category Calculus, syntax, compilable examples `u_t + c*u_x == 0`, `u_t == a*u_x`, `u_x + u_y == 0`, `u_t == 0`, and higher-order `u_t == alpha*u_xx` with note runtime error first-order-only; equivalent SymPy pdsolve reference, suffix notation/canonical vars/contextual rule/caveat), update `REQUIRED_KEYS`/pinned key tests/context_key/completions/README PDE section + SymPy docs link.

- [ ] **Step 1: Failing parser/AST/LaTeX/lowering tests.** Cover accepted suffix forms/orders, canonical var inference, bare base, whitespace/Unicode/Greek suffix/parameters, symbolic constants, PDE vs ordinary identifiers (`v_0`, `T_1`, `x_max`, `a_b` not PDE), coexistence with ODE prime `==`, assignments/solve, reserved/`i`/`I` base rejection, malformed suffix/leftover tokens (`u_t == alpha*u_xx, ...`), masks/exact spans, exact LaTeX previews and lowering strings. Run `cargo test mathlang` → RED.
- [ ] **Step 2: Implement parser/AST/LaTeX/Sage lowering → GREEN.** Detect contextual suffix PDE equations before other `==` handling, preserve base/vars, lower to worker helper, update exhaustive matches/shared vocabulary; keep existing Taylor/vectors/matrices/complex/numerics/ODE/constants tests green. Run `cargo test mathlang` → GREEN.
- [ ] **Step 3: Failing worker/help tests, implement → GREEN.** Real-SymPy worker integration (`tests/worker_protocol.rs`): `u_t + c*u_x == 0` general solution includes `F(x - c t)` (verify text/latex maybe exact per determined); `u_t == a*u_x`; `u_x + u_y == 0`; `u_t == 0`; symbolic constants (`c = const`); higher-order heat/wave/Laplace return `ok:false` with exact phrase "only first-order PDEs are currently supported" and not raw NotImplementedError; nonlinear/failed solve friendly errors; worker survival after errors; help example compile/context/completions/drift tests/README. Run `cargo test` → GREEN.
- [ ] **Step 4: Verification + optional UI smoke + commit.** Run `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `CARGO_BUILD_JOBS=$(nproc) cargo test`; optional manual smoke with isolated XDG dirs verifying preview/result for `u_t + c*u_x == 0` and friendly higher-order error (state honestly if skipped). Commit `feat(mathlang): add first-order PDE solving`.

---

### Task 28: Symbolic Laplace and Fourier transforms

**Files:**
- Modify: `src/mathlang/{ast,parser,latex,sage,mod,names}.rs`, `src/sage/worker.py`, `src/help/{registry,mod}.rs`, `README.md`, `src/app/input.rs` if exhaustive matches/context need it
- Test: `src/mathlang/parser.rs`, `src/mathlang/latex.rs`, `src/mathlang/sage.rs`, `src/mathlang/mod.rs`, `src/help/mod.rs`/registry tests, `tests/worker_protocol.rs`

**Interfaces:**
- **Syntax (issue #27):** `laplace(expr, source, target)`, `inverse_laplace(expr, source, target)`, `fourier(expr, source, target)`, `inverse_fourier(expr, source, target)` — exactly 3 arguments. First arg must be a scalar expression (reject equations, vectors, matrices, lists structurally with positioned parser diagnostics; runtime non-scalars friendly worker error). Second/third args are plain identifier variable bindings, distinct, not reserved/`i`/`I`; malformed/missing/extra args positioned diagnostics; source absent allowed for constants; target must be fresh (reject if free in input expression or declared symbolic constant); other free symbols/declared constants stay symbolic. Greek normalized; whitespace/precedence/composition with arithmetic/other calls correct (`1 + laplace(...)`), raw `sage:` unchanged.
- **Transform conventions/behavior:**
  - Laplace standard one-sided SymPy `laplace_transform(expr, t, s, noconds=True)`; outputs e.g. `1/s`, `1/(a+s)`, `t^2` → `2/s^3`, `sin(omega*t)` → `omega/(omega^2+s^2)`, `cos(omega*t)` → `s/(omega^2+s^2)`.
  - Inverse Laplace `inverse_laplace_transform(F, s, t)`; causal convention `t >= 0`, strip pure `Heaviside(t)` factor (after SymPy result) documented (e.g. `inverse_laplace(1/(s+a), s, t)` → `exp(-a*t)`; `1/s` → `1`; `s/(s^2+omega^2)` → `cos(omega*t)`; `1/(s*(s+1))` → `1 - exp(-t)`).
  - Fourier physics non-unitary angular-frequency convention `F(k)=∫f(x)e^{-ikx}dx`, inverse `f(x)=1/(2π)∫F(k)e^{ikx}dk`; implement via SymPy `fourier_transform` with `k -> k/(2π)` scaling and simplify (`fourier(exp(-x^2), x, k)` → `sqrt(pi)*exp(-k^2/4)`), and `inverse_fourier_transform(F, k, x/(2π))/(2π)` (`inverse_fourier(sqrt(pi)*exp(-k^2/4), k, x)` → `exp(-x^2)`). No unitary 2π-only SymPy convention leak.
  - Unsupported/unevaluated transform objects (`LaplaceTransform`, `InverseLaplaceTransform`, `FourierTransform`, etc.) or SymPy failures → friendly `ValueError` naming the command/unsupported transform; never raw traceback; worker survives.
- **AST/lowering/worker:** add `Expr` transform variants (or TransformKind struct) preserving expression/kind/source/target/span; update exhaustive matches; exact LaTeX preview strings pinned (`\mathcal{L}`/\mathcal{L}^{-1}`/\widehat etc with variables); lower to worker helpers `__localcas_laplace__`, `__localcas_inverse_laplace__`, `__localcas_fourier__`, `__localcas_inverse_fourier__` in `_friendly_namespace()` (typed arguments/no raw arbitrary code); add commands to names.rs `FRIENDLY_COMMANDS`/help commands/reserved/drift guards and expose helpers.
- **Help/README:** add `transforms` HelpEntry (title "Laplace & Fourier transforms", category Calculus, syntax lines, compilable examples above, equivalent SymPy/Sage reference, conventions/causal note/unsupported caveat, symbolic constants behavior), update `REQUIRED_KEYS`/pinned tests, `context_key` selection for these transform calls, completions, README transforms section with conventions/examples/caveats.

- [ ] **Step 1: Failing parser/AST/LaTeX/lowering tests.** Cover all four commands valid forms, whitespace/Greek/Unicode, nested/precedence/composition, symbolic constants, malformed/extra/missing args, non-identifier variables, duplicate/reversed vars, reserved/`i`/`I` bindings, structural equation/vector/matrix/list first args; pin exact LaTeX preview and lowering strings. Run `cargo test mathlang` → RED.
- [ ] **Step 2: Implement parser/AST/LaTeX/Sage lowering → GREEN.** Add transform parsing/validation/AST/exhaustive updates/lowering command vocab; keep existing Taylor/vectors/matrices/complex/numerics/ODE/PDE/constants tests green. Run `cargo test mathlang` → GREEN.
- [ ] **Step 3: Failing worker/help tests, implement → GREEN.** Real-SymPy worker integration (`tests/worker_protocol.rs`): Laplace `1`→`1/s`, `exp(-a*t)`→`1/(a+s)`, `t^2`→`2/s^3`, trig forms; inverse Laplace round-trips (`1/(s+a)`→`e^{-at}`, `1/s`→`1`, `s/(s^2+omega^2)`→`cos(omega*t)`) obey causal display; Fourier `exp(-x^2)`→`sqrt(pi)*exp(-k^2/4)`; inverse Fourier round-trip; symbolic constant `a = const`; wrong target variable free/declared constant/unsupported unevaluated/failure paths friendly `ok:false` + worker survival; help examples compile/context/completions/drift tests/README. Run `cargo test` → GREEN.
- [ ] **Step 4: Verification + optional UI smoke + commit.** Run `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `CARGO_BUILD_JOBS=$(nproc) cargo test`; optional UI smoke with isolated XDG dirs checking preview/results/errors (state honestly if skipped). Commit `feat(mathlang): add Laplace and Fourier transforms`.

---

### Task 29: Examples library and extensive user-addable physics formula collection (issue #29)

**Files:**
- Create: `src/help/examples.rs` (curated examples catalog + search/filter helpers, including >=8 graduate particle/HEP worked examples), `src/formulas/mod.rs` (Formula/FormulaVariable/coverage/search/filter/validation helpers), `src/formulas/store.rs` (custom formulas + favorites/recent JSON persistence/atomic writes), `src/formulas/data/mechanics.json`, `src/formulas/data/thermo.json`, `src/formulas/data/electromagnetism.json`, `src/formulas/data/waves_modern.json`, `src/formulas/data/relativity_math.json`, `src/formulas/data/particle_hep.json` (graduate Standard Model/QED/QCD/QFT/accelerator/HEP phenomenology follow-up, >=70 entries and >=10 per topic; total built-ins >=320), `src/app/browser.rs` (Examples & Formulas non-modal browser UI + add/edit formula editor state)
- Modify: `src/lib.rs` (modules), `src/help/registry.rs` (expand examples up to 5 where useful incl Quick Start >=5), `src/help/mod.rs` (re-exports/example cap/context/completions tests), `src/app/mod.rs` (header Examples button, browser state/open/toggle/insert action, poll preview renderer/typing etc.), `src/app/help_panel.rs` (Browse examples / Formula collection actions), `src/app/state.rs` or paths as needed, `src/app/input.rs` only if helper for loading input/focus, `README.md`, docs design/plan
- Test: new module unit tests (`src/help/examples.rs`, `src/formulas/mod.rs`, `src/formulas/store.rs`, `src/app/browser.rs`), existing `src/help/mod.rs`/registry tests, `tests/` if needed for persistence; no extra crates (serde/serde_json already available)

**Interfaces:**
- **Examples catalog:** `ExampleCategory { GettingStarted, Calculus, Algebra, Physics, Plotting, Advanced }`; `ExampleEntry { id, title, description, input, category, tags: Vec<String> }`; `pub fn all_examples() -> &'static [ExampleEntry]`; pure search/filter helper (query tokens case-insensitive across title/description/tags/input + category filter), category list. Stable unique ids, non-empty title/description/input, every `mathlang::compile(&input)` succeeds, examples cover all currently implemented features through transforms (Taylor, vectors, matrices, complex, numerics, ODE, PDE, transforms, constants, raw sage, plots). Pure tests uniqueness/fields/compile/category coverage/search.
- **Help registry expansion:** expand selected entries up to 5 examples, Quick Start >=5 varied examples (arithmetic/calculus/algebra/constants/plots/raw Sage); update pinned example-count/drift tests and help context/completions tests green; every example compiles.
- **Formula model/catalog:** `FormulaVariable { symbol, meaning, units }`; `Formula { id, title, subject, topic, tags, level, latex, description, variables, assumptions, notes, alternate_forms, constants, friendly_example: Option<String>, sage_equivalent: Option<String> }` (Serialize/Deserialize/Clone/Debug/PartialEq); built-in JSON files embedded with `include_str!` and parsed into `LazyLock`/`OnceLock` static catalog (`builtin_formulas() -> &'static [Formula]`); at least 250 built-ins, every issue #29 checklist topic represented (testable `COVERAGE_TOPICS`/minimums), unique stable ids, non-empty required fields, valid variable metadata, every built-in LaTeX rasterizes via RaTeX (renderer/module test; use compact style/scale), optional examples compile. Standard textbook formulas independently authored, RaTeX-compatible.
- **Custom store:** `FormulaStore`/pure helpers load/save custom formulas at `config_dir()/formulas.json` atomic temp+rename; favorites `HashSet<String>` + recent `Vec<String>` (cap 12, dedup, most recent first) at `config_dir()/formula_meta.json`, missing/corrupt files -> empty defaults no panic; `validate_formula_input` required fields + RaTeX LaTeX validation with friendly errors; `create_custom_formula` generates collision-free `user-...` id; edit preserves id; delete/mark favorite/record recent pure; built-ins immutable. Merge/search/filter helpers: full-text tokens over title/subject/topic/tags/description/latex/variable meaning/notes/assumptions; filters subject/topic/level/favoritesOnly; recent/favorites selection. Tests: catalog coverage/minimum counts/unique ids/fields/LaTeX rasterization/examples compile; search/filter/favorites/recent; save/load round-trip, corrupt/missing JSON fallback, atomic write behavior (no partial file), validation/CRUD; README/help drift.
- **Browser UI (`src/app/browser.rs`):** `BrowserState { open, tab: Examples|Formulas, example_query, example_category, formula_query, subject/topic/level filters, favorites_only, favorites, recent, selected_formula_id, editor: Option<FormulaEditor>, custom_formulas, ... }` + `BrowserAction { load_input: Option<String>, close: bool }` or equivalent clean seam. Non-modal resizable `egui::Window` (or equivalent) with tabs Examples/Formulas, search fields, category/topic/level filters, `ScrollArea::show_rows` virtualized lists; Examples row shows title/description/category/tags/input and Load button (clicking row/load sets action input = example.input); Formulas tab shows subject/topic sidebar/filters + virtualized result list + detail pane with live typeset formula via async MathRenderer (request/poll or owned renderer; fallback message), legend/assumptions/notes/alternate forms/constants/example, buttons Copy LaTeX, Copy Sage (when present), Copy Typst (via existing TypstManager or generalized keying, non-blocking), Insert (enabled when friendly example or Sage available: loads friendly_example or `sage: <sage_equivalent>` and focuses editor, closes; otherwise disabled tooltip), Favorite toggle, Add formula, Edit/Delete custom only. Editor UI with fields, variable rows add/remove, live preview/validation, Save/Cancel, required-field/LaTeX errors shown inline; persist via store on save/delete/favorite/recent. Color-scheme aware, no blocking UI/bridge; in-window state keeps working across open/close and Rail/Desk switches.
- **App wiring:** header gets `Examples` button (both layouts via shared header); Help panel adds `Browse examples`/`Formula collection` actions; browser state lives on `LocalCasApp` (not reset on layout switch/scheme change; close on load). Apply `BrowserAction.load_input` by replacing `input`, clearing diagnostics, focusing input, submitting no calculation. README section + help mention. Poll formula preview renderer each frame after creation/on change; cache last rendered latex/style; do not block UI.
- **Graduate particle & HEP follow-up scope (issue #29 addition):** add sixth subject `Graduate Particle & High-Energy Physics` + `src/formulas/data/particle_hep.json` (>=70 entries, >=10 each in Standard Model, QED, QCD, QFT, Accelerator Physics, Collider & HEP Phenomenology; overall built-ins >=320, `Graduate` level added to `LEVELS`); add >=8 graduate particle/HEP worked examples to `src/help/examples.rs` with clear `graduate` tags; extend `COVERAGE_TOPICS`/tests to require graduate totals/minimums, rasterization/unique/fields/search-filter coverage. Audit every graduate entry so assumptions/notes explicitly state its unit system (`ℏ = c = 1` natural units with GeV and metric conventions, or SI units for accelerator/luminosity formulas), metric/scheme/sign conventions; add selected alternate forms with explicit SI/Feynman-gauge/equivalent expressions and validate their LaTeX; keep README convention claims accurate and update design/plan/README/help docs.

- [ ] **Step 1: Failing catalog/data/store/help tests (RED).** Write `src/help/examples.rs` tests, help registry expansion/cap updates, `src/formulas` model/store/search/validation tests, built-in catalog JSON files + coverage/unique/field tests, RaTeX rasterization test over every built-in formula, custom persistence/corrupt/atomic tests; compile examples through mathlang. Run `CARGO_BUILD_JOBS=$(nproc) cargo test formulas help` → RED (missing modules/API/catalog).
- [ ] **Step 2: Implement catalogs, modules, store, validation and helpers → GREEN.** Add Formula model/JSON catalog/embedded loader, coverage checklist, store/favorites/recent atomic persistence/validation/search helpers, examples catalog, help registry expansions/cap updates. Ensure every built-in LaTeX renders via RaTeX; replace/respec unsupported LaTeX. Run targeted tests → GREEN.
- [ ] **Step 3: Implement browser UI/editor + app/help wiring + egui tests → GREEN.** Add non-modal browser window tabs/search/filter/virtualized lists/detail/formula preview/copy/insert/favorite/edit/delete/add editor live preview; wire header Examples button, Help panel actions, app state/action application/focus; existing layouts and color scheme integration. Add egui render/interaction tests where practical and pure action tests. Run `CARGO_BUILD_JOBS=$(nproc) cargo test` → GREEN.
- [ ] **Step 4: README/docs + full checks + optional manual smoke + commit.** Update README with Examples & Formulas browser, persistence paths, coverage/caveats, actions; run `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `CARGO_BUILD_JOBS=$(nproc) cargo test`; manual smoke in Rail + Desk with isolated XDG dirs if display automation permits (state honestly if blocked; egui tests + worker/help tests cover). Commit `feat(app): add examples and physics formulas browser`.

---

### Task 30: Guided tour / first-run onboarding walkthrough (issue #30)

**Files:**
- Create: `src/app/tour.rs` (pure tour state machine, layout-aware steps/targets, callout placement/highlight helpers, tests)
- Modify: `src/app/mod.rs` (wire `mod tour`, tour state/target rect capture/overlay rendering/actions, first-run auto-start, Esc priority, Settings/Help replay, Try it demo, README/help docs integration), `src/app/state.rs` (`Settings.tour_completed: bool` serde default false), `src/app/help_panel.rs` (`HelpActions` gains `start_tour: bool` and Guided tour button), `src/app/rail.rs` and `src/app/desk.rs` (record target rects / pass help actions), `README.md`, `docs/superpowers/specs/2026-12-18-localcas-design.md`, `docs/superpowers/plans/2026-12-18-localcas-plan.md`
- Test: `src/app/tour.rs` (state machine, steps, geometry, coverage, persistence eligibility), `src/app/state.rs` (Settings serde default/legacy/round-trip including `tour_completed`), `src/app/mod.rs`/`src/app/help_panel.rs` (pure action/routing tests, egui render/interaction tests where practical)

**Interfaces:**
- **Pure model:** `TourState { active: bool, step: usize }` (or equivalent) with `start()`, `next()`, `back()`, `skip()`, `finish()`, `current()`, `progress_label()`; Next on last finishes; skip/finish deactivate and report completion so caller persists. `TourTarget` enum and `TourStep { id, target, title, body, demo_input: Option<&'static str> }`; `steps_for_layout(LayoutMode) -> &'static [TourStep]` gives 7–8 steps each for Rail and Desk with unique stable ids, non-empty title/body, valid targets, and coverage of header/status, input + preview, Enter/Tab, result/history + Copy LaTeX/Copy Typst/Copy Sage, help/examples/templates, session variables/symbolic constants (`a = 5`, `phi = const`), Settings/layout/color schemes, Examples browser, and plots/raw Sage. Try it demo expression is one of `int 1/(1+x^2) dx`, `sin(x)` (pin exact string in tests) and only loads/focuses input without auto-run.
- **Settings/first-run/persistence:** `Settings { ..., #[serde(default)] pub tour_completed: bool }`, `Default` false; update all struct literals/tests using `Default`/field; `settings_roundtrip` and legacy JSON missing `tour_completed` -> false; `sanitized()` preserves bool. `should_auto_start(&Settings) -> bool` (or equivalent) is `!tour_completed`; `LocalCasApp::new` auto-starts tour when eligible after settings load; skip/finish sets `tour_completed = true` and persists via existing `save_settings(config_dir(), &settings)` (do not block/replace pending/input/session; surface save failure through existing settings_error/warning if non-intrusive). Replay via Help panel **Guided tour** action and Settings dialog **Guided tour** button starts at step 0 without resetting completed or any session/input/selection/pending/browser/help state.
- **Layout/geometry/overlay:** `TourTargets`/`HashMap<TourTarget, egui::Rect>` recorded each frame from actual widget responses in shared header/input/rail/desk/help/browser paths (record only when tour active or cheaply always). Pure placement helper `callout_rect(target: Option<Rect>, card_size: Vec2, viewport: Rect) -> Rect` (or equivalent) clamps near target preferring below/above, centers when absent/offscreen/narrow. Paint dimmed backdrop + highlight stroke as non-interactable foreground shapes (underlying UI incl. Cancel remains clickable); render callout in a foreground `Area` with Back/Next/Skip/Finish, progress `"{step+1} / {total}"`, optional Try it on demo step; color-scheme aware visuals. Changing layout mid-tour recomputes steps/targets and clamps/restarts step safely; closing tour preserves all session state and pending calculations. Esc while tour active dismisses/skips tour first (persists completion, consumes Esc) before completion popup/input clear; normal Enter/Tab editing behavior continues while tour active.
- **Help/README/docs:** `HelpActions` adds `start_tour: bool`; help panel shows a Guided tour button in both layouts; Settings dialog adds a replay button; README has a Guided tour section explaining first-run auto-start, Back/Next/Skip/Finish/Esc, progress, Try it demo without auto-run, replay via Help/Settings, `tour_completed` persisted in settings.json, layout/narrow fallback behavior, no state corruption.

- [ ] **Step 1: Failing pure model/settings/geometry tests (RED).** Write tests for `TourState` transitions/bounds/progress/finish-on-last, layout step lists/coverage/unique targets, Try it demo constant, callout placement clamping and centered fallback, first-run eligibility, Settings `tour_completed` default/legacy serde/round-trip, and skip/finish persistence helpers to a temp config dir. Run `CARGO_BUILD_JOBS=$(nproc) cargo test tour state` → RED.
- [ ] **Step 2: Implement pure model + Settings + helper wiring → GREEN.** Add `src/app/tour.rs` and `Settings.tour_completed` (serde default false), tests for pure transitions/geometry/persistence; update struct literals/defaults/sanitized and existing settings tests; keep all existing tests green. Run targeted tests → GREEN.
- [ ] **Step 3: Implement app wiring, overlay/highlight/callout, first-run/replay/Try it/Esc + egui tests → GREEN.** Record target rects from actual widgets; render non-interactable dim backdrop/highlight and interactive callout with Back/Next/Skip/Finish/progress/Try it; wire auto-start, persistence on skip/finish, Help panel + Settings replay actions, layout-change adaptation, Esc priority. Add egui/state interaction tests where practical (Next/Back/Skip/Finish/progress/replay/Try it/layout adapt/no session loss). Run `CARGO_BUILD_JOBS=$(nproc) cargo test` → GREEN.
- [ ] **Step 4: README/docs + full checks + optional manual smoke + commit.** Update README/help docs; run `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `CARGO_BUILD_JOBS=$(nproc) cargo test`; manual smoke in Rail and Desk (and narrow width) with isolated XDG dirs if display automation permits, verifying first-run auto-start, Next/Back/Skip/Finish/Esc, replay from Help, Try it loads demo without auto-run, session untouched, and `tour_completed` persists in settings.json (state honestly if blocked; egui tests cover). Commit `feat(app): add guided tour and first-run onboarding`.

---

### Task 31: Single Help control and crisp header brand mark (issue #50)

**Files:**
- Create: `packaging/localcas-mark.png` (dedicated simplified header mark, RGBA PNG with transparency; derived from the localcas integral/tile motif, sized for crisp rendering at 24–28 logical px on 1x/HiDPI/fractional displays, e.g. 96×96 or 128×128)
- Modify: `src/app/mod.rs` (remove duplicate header `?` button; use header mark texture/image with crisp sizing/filtering; keep Help button tooltip mentioning F1), `src/app/desk.rs` (remove Desk heading `?`), `src/app/branding.rs` (embed/decode header mark + texture loader; keep 256px window icon and SVG desktop logo), `README.md` (shortcut table/help references), `docs/superpowers/specs/2026-12-18-localcas-design.md`, `docs/superpowers/plans/2026-12-18-localcas-plan.md`
- Test: `src/app/branding.rs`, `src/app/mod.rs`, `src/app/desk.rs`, `src/app/help_panel.rs`/`tour.rs` if needed

**Interfaces:**
- **Help consolidation:** shared header keeps exactly one `Help` button (`ui.button("Help").on_hover_text("Toggle help (F1)")` or equivalent tooltip containing `F1`) that toggles existing help state; remove the header `?` button in `header_ui` and the Desk heading `?` button in `desk_view`. Preserve `F1`, Guided tour replay, auto-collapse behavior at `<900px`, help rail/drawer rendering, and tour header/help text (verify no `?` instruction remains). README shortcut row becomes `F1` or the **Help** button. Tests assert only one Help control is present and Help/F1/tour/auto-collapse still work; no duplicate `?` tooltips/buttons.
- **Header mark:** add `pub const HEADER_MARK_PNG: &[u8]` embedded from `packaging/localcas-mark.png`; decode/validate square RGBA with transparency and dimensions sufficient for HiDPI (>=64px, smaller/simpler than 256px logo); expose `header_mark_color_image() -> Result<egui::ColorImage,String>` and `load_header_mark_texture(ctx) -> Result<egui::TextureHandle,String>` (or equivalent), using appropriate texture options (e.g. mipmap minification when available + LINEAR magnification; graceful fallback to existing logo/no logo on failure). Header draws the mark at 24–28 logical px (e.g. 26px or 24px) beside `localcas`. Keep `LOGO_PNG` 256×256 as window icon (`window_icon`) and `packaging/localcas.svg` unchanged for desktop packaging. Branding tests updated: window icon remains 256×256, header mark decodes square RGBA >=64 with transparency and differs from the 256 tile; `packaging/localcas-mark.png` included in repo. Verify Rail/Desk/narrow/scheme layouts render without panic.

- [ ] **Step 1: Failing Help-consolidation tests (RED).** Add egui/state tests rendering shared header/desk that assert a single Help button (label `Help`, tooltip mentions `F1`), no duplicate `?` button in header or Desk heading, and Help toggle/F1/Guided tour/auto-collapse behavior preserved. Run targeted `cargo test app` → RED.
- [ ] **Step 2: Remove duplicate Help controls + update docs (GREEN).** Remove header `?` and Desk heading `?`; keep shared-header Help and tooltip; update README/spec/plan references from `?` to Help/F1; verify tour step bodies don't mention `?`. Run targeted tests → GREEN.
- [ ] **Step 3: Create header mark + failing branding/header tests (RED→GREEN).** Author a simplified crisp `packaging/localcas-mark.png` (transparent RGBA, >=64px) distinct from the detailed 256px tile; add failing branding tests for mark decode/dimensions/alpha/window-icon-still-256 then implement `HEADER_MARK_PNG`, decode/color-image/texture loader with crisp options/fallback, update `LocalCasApp` header to use mark at 24–28 logical px, keep SVG/desktop packaging and 256px window icon. Run targeted branding/app tests → GREEN.
- [ ] **Step 4: Full checks + optional UI smoke + commit.** Run `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `CARGO_BUILD_JOBS=$(nproc) cargo test`; optional manual smoke Rail/Desk/narrow/color schemes (state honestly if blocked). Commit `fix(app): consolidate Help controls and sharpen header mark`.

---

### Task 32: Clickable browser rows accept clicks on row text (issue #51)

**Files:**
- Modify: `src/app/browser.rs` (`formula_row`, `example_row`, audit clickable rows), `docs/superpowers/specs/2026-12-18-localcas-design.md`, `docs/superpowers/plans/2026-12-18-localcas-plan.md`, `README.md` if needed
- Test: `src/app/browser.rs`

**Interfaces:**
- **Row labels non-selectable:** in both `example_row` and `formula_row`, allocate the clickable parent as today and ensure all child labels painted inside the row are non-selectable: set `child.style_mut().interaction.selectable_labels = false` and explicitly `.selectable(false)` on row child labels (titles, category/tags, description, subject/topic, `Load →`, favorite/star, custom badge, input label). Clicking anywhere on the row text must reach the parent click response (select/load/hover/tooltip unchanged). Truncation, wrapping, virtualization, selected/hover painting, and row return semantics remain.
- **Audit:** inspect custom clickable/row widgets in `src/app` (e.g. Desk history row already uses `.selectable(false)`; lists/help/browser controls) and disable child label selection inside clickable rows while leaving ordinary non-clickable prose (formula detail, help panel, capability text) selectable. Do not regress existing interactions.
- **Regression tests:** add egui pointer-interaction tests clicking directly on the title/subject/description text rects inside rendered `formula_row` and `example_row` (using text-shape rect collection or known child rects and PointerMoved/PointerButton press+release across frames, as in help panel tests), asserting the row reports clicked/selects/loads; assert a pointer press over row text does not start label text selection (non-selectable child labels); add/keep existing browser render/load/action tests green. Include a check that ordinary detail prose remains selectable.

- [ ] **Step 1: Failing row-text click regression tests (RED).** Add egui interaction tests that render formula and example rows in the browser (or directly), locate text glyph rects, dispatch pointer move/press/release over the text (not padding), and assert row click/selection/load happens and no label text selection begins. Run targeted `cargo test browser` → RED.
- [ ] **Step 2: Make row child labels non-selectable + audit → GREEN.** Set child style `interaction.selectable_labels = false` and `.selectable(false)` on all child labels in `example_row`/`formula_row`; audit/fix other custom clickable rows while preserving selectable ordinary prose. Run targeted tests → GREEN.
- [ ] **Step 3: Full checks + optional smoke + docs.** Run `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `CARGO_BUILD_JOBS=$(nproc) cargo test`; optional manual smoke Rail/Desk clicking formula/example text in browser (state honestly if blocked). Update docs if needed; commit `fix(app): let browser row text clicks select and load rows`.

---

### Task 33: Combinatorics, binomial coefficients, and factorial shortcuts (issue #36)

**Files:**
- Modify: `src/mathlang/lexer.rs` (`!` and `;` tokens), `src/mathlang/ast.rs` (`Expr::Factorial` + exhaustive matches), `src/mathlang/names.rs` (friendly combinatorics names/reserved worker targets; not `gamma`), `src/mathlang/parser.rs` (postfix factorial, `(n; k)` shortcut, call arities/validation/diagnostics, free-variable/span handling), `src/mathlang/latex.rs` (factorial/binomial previews), `src/mathlang/sage.rs` (lowering + reserved-target drift list), `src/mathlang/mod.rs` (acceptance tests), `src/sage/worker.py` (`_FRIENDLY_SAGE_NAMES` additions and `__localcas_multinomial__`/`__localcas_gamma__` helpers), `src/help/registry.rs` (entry `combinatorics`, function/completion/context names, update stale factorial note), `src/help/mod.rs` (`REQUIRED_KEYS`, example cap/context/completion/drift tests), `src/help/examples.rs` (curated combinatorics examples), `README.md` (cheat-sheet row, details removing stale "factorials are not implemented" notes, examples list)
- Test: `src/mathlang/parser.rs`, `lexer.rs`, `latex.rs`, `sage.rs`, `mod.rs`, `src/help/mod.rs`/`registry.rs`/`examples.rs`, `tests/worker_protocol.rs` (real-Sage integration), existing regression suites
- Docs: `docs/superpowers/specs/2026-12-18-localcas-design.md`, `docs/superpowers/plans/2026-12-18-localcas-plan.md` (already updated)

**Interfaces:**
- **Lexer/AST:** add `TokenKind::Bang` for `!` and `TokenKind::Semicolon` for `;`. Add `Expr::Factorial { expr: Box<Expr>, span: Span }` preserving postfix span; update every exhaustive match (`span`, span edits, free-variable collection, LaTeX, Sage, compile/help kind checks). `(n; k)` parses to `Expr::Call { name: "binom", args: vec![lhs, rhs], span: open..close }`.
- **Parser syntax/precedence/errors:**
  - Postfix `n!` after a primary operand (number, identifier, parenthesized expression including `(n;k)`, call) parsed in the power path so it binds tighter than `^`: `-n!` = unary minus of `Factorial(n)`; `2n!` = implicit multiplication `2 * Factorial(n)`; `n!^2` = `Pow(Factorial(n), 2)`; `(n!)!` = `Factorial(Factorial(n))`; whitespace allowed (`n !`). Reject prefix/lone `!` (`!x`, `!`) with positioned friendly diagnostic that `!` is postfix factorial only; reject `n!!` explicitly (double factorial not supported; hint `(n!)!` or `factorial(n)*factorial(n-1)`); reject postfix factorial on vectors/matrices/lists/equations and vector-valued calls (e.g. `[1,2]!`, `[[1,2],[3,4]]!`, `[1,2,3] x [4,5,6]!` as applicable) with positioned diagnostics using `non_scalar_argument_kind`/vector helpers; runtime assigned non-scalars get friendly worker errors.
  - `(n; k)` only inside parentheses, exactly two comma-free expressions, whitespace-insensitive, nested expressions/parentheses allowed (`(n + 1; 2)`, `(5; 2 + 1)`, `((1+2); 3)`). Reject missing/empty sides `(;2)`/`(1;)`, extra parts `(1;2;3)`, comma-containing top-level subexpressions `(1,2;3)`, unclosed `(1;2`, and semicolons outside a binomial group (e.g. `1;2`) with positioned friendly diagnostics. Ordinary `(expr)` unchanged.
  - Call arities/validation: `binom(n,k)`/`choose(n,k)` exactly 2; `factorial(n)` exactly 1; `multinomial(k1, k2, ...)` comma-only with at least 2 arguments (variable arity; pin min 2, max unlimited); `perm(n,k)`/`arrangements(n,k)`/`falling_factorial(n,k)`/`rising_factorial(n,k)` exactly 2; `gamma(x)` exactly 1. Reject structural non-scalar arguments (vectors/matrices/lists/equations) with positioned diagnostics; wrong arity gets positioned diagnostics. Keep all existing syntax behavior (`i`/`I`, Greek variables incl `γ`=gamma, constants, vectors, matrices, solve, ODE/PDE/transforms, Taylor, numerics) intact.
- **LaTeX previews (exact pinned):** `binom(n, k)`/`choose(n, k)`/`(n; k)` → `\binom{n}{k}` (nested expressions rendered normally inside braces); `factorial(n)` and `n!` → `n!`; `5!` → `5!`; `(n + 1)!`/`factorial(n + 1)` → `\left(n + 1\right)!`; `(-n)!` → `\left(-n\right)!`; `n!^2` → `n!^{2}`; `(n!)!` → `\left(n!\right)!`; compound operands parenthesized using precedence. Other combinatorics helpers render with existing generic call form (`\operatorname{...}\left(...\right)`) unless a pinned special form is chosen; numeric/symbolic results come from Sage and flow through existing result LaTeX.
- **Sage lowering (exact pinned):** `binom(n,k)`/`choose(n,k)`/`(n;k)` → `binomial(n, k)`; `factorial(n)`/`n!` → `factorial(n)`; `(n+1)!` → `factorial(n+1)`; `(-n)!` → `factorial(-n)`; `(n!)!` → `factorial(factorial(n))`; `n!^2` → `factorial(n)**2`; `2n!` → `2*factorial(n)`; `-n!` → `-factorial(n)`; `perm(5,2)`/`arrangements(5,2)` → `falling_factorial(5, 2)`; `falling_factorial(5,2)` → `falling_factorial(5, 2)`; `rising_factorial(5,2)` → `rising_factorial(5, 2)`; `multinomial(3,1,2)` → `__localcas_multinomial__(3, 1, 2)`; `gamma(5)` → `__localcas_gamma__(5)`; nested/combined expressions preserve existing precedence (e.g. `1 + 2*binom(5,2)` → `1+2*binomial(5, 2)`). Add emitted target names to `names.rs`/reserved-target drift tests. Do **not** reserve or add `gamma` to `FRIENDLY_FUNCTIONS`/`_FRIENDLY_SAGE_NAMES` (Greek `γ` normalizes to `gamma` and must stay an ordinary variable); internal `__localcas_gamma__`/`__localcas_multinomial__` helpers are reserved by `__` and added to worker namespace. Add `binomial`, `factorial`, `falling_factorial`, `rising_factorial` to `_FRIENDLY_SAGE_NAMES`.
- **Worker behavior:** `_localcas_gamma__(x)` calls Sage `gamma` and converts failures to friendly ValueError; `_localcas_multinomial__(*parts)` calls Sage `multinomial` for numeric/valid parts and catches TypeError from symbolic/invalid cases returning a friendly ValueError (suggest numeric parts or binomial for symbolic two-part cases); worker survives. Real-Sage acceptance: `binom(5,2)`/`(5;2)` → `10`; `choose(5,2)` → `10`; symbolic `binom(n,k)` stays symbolic with preview `\binom{n}{k}`; generalized/negative `binom(-1/2,k)` remains exact rational (no float; preview `\binom{-\frac{1}{2}}{k}`), `binom(-3,2)` → `6`, `binom(5,-1)` → `0`; `factorial(5)` → `120`, `0!` → `1`, `(n+1)!` lowers and symbolic `n!` stays symbolic; `factorial(-1)` gives friendly error and worker survives; `multinomial(3,1,2)` → `60`, `multinomial(3,2,2)` → `210`, symbolic/invalid multinomial gives friendly error; `perm(5,2)`/`arrangements(5,2)` → `20` (falling factorial), symbolic falling/rising stays symbolic; `gamma(5)` → `24`, `gamma(1/2)` → `sqrt(pi)`; Greek `γ` remains usable as a variable (e.g. `γ = 2` or expression with `gamma*x`) and does not collide with helper; assignment/replay/worker survival intact.
- **Help/examples/docs:** add help entry key `combinatorics` (title **Combinatorics and factorials**, category Algebra, 1–4 syntax lines, <=5 compilable examples such as `binom(5, 2)`, `(5; 2)`, `5!`, `multinomial(3, 1, 2)`, `perm(5, 2)`/symbolic binomial, Sage equivalents, notes: precedence, generalized binomial exact/symbolic, multinomial parts/numeric limitation, gamma/Greek variable, double factorial out of scope). Add combinatorics friendly function names to help registry/completions/context (`construct_key` → `combinatorics`; include gamma context without adding it to reserved FUNCTIONS drift list) and `REQUIRED_KEYS`/max-example cap; add curated Algebra examples to `src/help/examples.rs`; update stale "(factorials are not implemented)" text in README and `ode` help note; update README cheat-sheet/details/examples list.

- [ ] **Step 1: Failing lexer/AST/parser/LaTeX/lowering tests (RED).** Add table-driven parser tests and exact span/diagnostic tests for `!`, `!` whitespace/precedence/nesting, `n!!`/prefix/lone/non-scalar rejection, `(n; k)` valid/whitespace/nested/ordinary parens and all malformed forms/top-level semicolon, call arities/structural non-scalar diagnostics, and unchanged existing features. Add exact LaTeX preview and Sage lowering tests (including reserved-target drift list); run targeted `cargo test mathlang` → RED.
- [ ] **Step 2: Implement lexer/AST/parser/LaTeX/Sage lowering → GREEN.** Add tokens/variant/matches/grammar/validation/diagnostics/previews/lowering/reserved targets; run `cargo test mathlang` → GREEN (existing parser/latex/sage/ODE/PDE/transform/vector/matrix/complex/numerics tests stay green).
- [ ] **Step 3: Failing worker/help/examples/docs tests, implement → GREEN.** Add real-Sage worker protocol tests for all acceptance examples, symbolic/negative/exact generalized binomial, error/friendly/survival/Greek-gamma cases; add help entry/context/completions/examples/drift tests and README updates; implement worker helpers/friendly names/help registry/examples; run `CARGO_BUILD_JOBS=$(nproc) cargo test` → GREEN.
- [ ] **Step 4: Full checks + optional UI smoke + commit.** Run `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `CARGO_BUILD_JOBS=$(nproc) cargo test`; optionally smoke preview/results/help in the app with isolated XDG dirs (state honestly if display automation is unavailable). Commit `feat(mathlang): add combinatorics, factorials, and binomial shortcuts`.

---

### Task 34: Refactor mathlang modules, keep tests separate, split worker protocol tests

**Files:**
- Modify/move: `src/mathlang/lexer.rs`, `src/mathlang/names.rs`, `src/mathlang/latex.rs`, `src/mathlang/sage.rs`, `src/mathlang/mod.rs`, `src/mathlang/parser.rs` (becomes `src/mathlang/parser/mod.rs` plus submodules), `src/help/registry.rs`/`src/sage/worker.py` only if a drift-test path changes (should not), `tests/worker_protocol.rs` (becomes harness plus `tests/worker_protocol/*.rs`)
- Create: `src/mathlang/lexer_tests.rs`, `src/mathlang/names_tests.rs`, `src/mathlang/latex_tests.rs`, `src/mathlang/sage_tests.rs`, `src/mathlang/mod_tests.rs` (or equivalent sibling test files), `src/mathlang/parser/mod.rs` + production submodules (core expressions/calls, calculus, ode, pde, numerics, transforms, literals, helpers/diagnostics), `src/mathlang/parser/tests.rs` + domain test files, `tests/worker_protocol/support.rs` + feature test modules
- Docs: design spec §Source repository structure, plan Tasks 34–37 (already committed)

**Interfaces / constraints:**
- Pure organization refactor: preserve public APIs (`mathlang::compile`, `parse`, AST/lowering/Latex functions, diagnostic types/messages/spans), all test assertions and test names/counts, warning-free output, and no new dependencies. No behavior/grammar/preview/worker changes.
- Extract every inline `#[cfg(test)] mod tests` out of these mathlang production files into sibling files included under `#[cfg(test)]`; split the ~5.2k-line parser tests into domain test files grouped under `parser/tests/` (or `parser/tests.rs` + child modules) so no single test file is dominated by unrelated features.
- Split parser production code into focused modules by responsibility (core expressions/precedence/calls; calculus constructs; ODE; PDE; numerics; transforms; literals/vectors/matrices/groups; shared arity/diagnostic/free-variable/validation helpers). Keep `parser/mod.rs` as the public entrypoint and shared `Parser` core; child modules may hold `impl Parser` blocks but cross-module methods/helpers must have appropriate `pub(super)`/`pub(in crate::mathlang::parser)` visibility. Avoid moving logic—motion + visibility only.
- Split `tests/worker_protocol.rs` into a thin harness (`mod support; mod ...;`) with feature-focused modules under `tests/worker_protocol/` and one shared support module for worker startup/protocol helpers; preserve every test and helper behavior; keep one integration target and all 36 worker tests.
- Do not split data tables mechanically or alter help/registry file paths unless necessary.

- [ ] **Step 1: Baseline + extract mathlang tests.** Record current test counts/`cargo test` baseline; extract lexer/names/latex/sage/mod tests to sibling test files via `#[cfg(test)] #[path = "..."] mod tests;` (or module directory equivalents), keeping assertions identical. Run `cargo test mathlang` → GREEN.
- [ ] **Step 2: Split parser production code.** Move parser code into `parser/mod.rs` + focused submodules with `pub(super)`/`pub(in ...)` visibility; keep public entrypoint/API paths unchanged; run `cargo test mathlang` → GREEN and check `cargo clippy --all-targets -- -D warnings` for visibility/dead-code issues.
- [ ] **Step 3: Split parser tests + worker_protocol tests.** Move parser tests into domain files without losing assertions; split `tests/worker_protocol.rs` into harness + `tests/worker_protocol/support.rs` + feature modules; run `cargo test --test worker_protocol` and `cargo test mathlang` → GREEN with same test counts.
- [ ] **Step 4: Full verification + commit.** Run `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `CARGO_BUILD_JOBS=$(nproc) cargo test`; confirm no behavior/test loss. Commit `refactor(mathlang): split parser modules and separate tests`.

---

### Task 35: Refactor help, formulas, and render modules with separate tests

**Files:**
- Modify/move: `src/help/mod.rs` (split context/query into `src/help/context.rs`), `src/help/registry.rs` (keep entries data, split vocabulary/lookup helpers if useful), `src/help/examples.rs` (extract tests), `src/formulas/mod.rs` (split model/catalog/search modules), `src/formulas/store.rs` (extract tests; optional validation/persistence seam), `src/render/mod.rs` (split renderer/resources/PNG helpers)
- Create: `src/help/tests.rs`, `src/help/examples_tests.rs`, `src/formulas/model.rs`, `src/formulas/catalog.rs`, `src/formulas/search.rs`, `src/formulas/tests.rs`, `src/formulas/store_tests.rs`, `src/render/*` submodules + `src/render/tests.rs` (names may vary if a cleaner responsibility split is found)
- Docs: spec/plan (already committed)

**Interfaces / constraints:**
- Pure organization refactor: preserve public types/functions/reexports and all behavior/assertions/test names/counts; no new dependencies; data tables (registry entries, examples catalog, formula JSON) may stay compact data files, but logic and tests are separated from data.
- `help`: `help/mod.rs` exposes types/reexports/context API; move query/scanning/context/completion helpers into focused module(s); split `registry.rs` vocabulary/context metadata/lookup from the entry table where it yields clear responsibility without duplicating data; extract all tests to sibling test files.
- `formulas`: `formulas/mod.rs` re-exports public API; split model/types, embedded catalog/loading and subject/topic/coverage helpers, and search/filter/favorite/recent pure helpers into named modules; split `store.rs` tests to a sibling file and separate validation from persistence if clean; all existing paths (`formulas::{...}`, `formulas::store::{...}`) remain valid.
- `render`: split async renderer/request/state/resources from LaTeX→PNG helper code along clear seams; keep `render::MathRenderer`/public entrypoints unchanged; tests move to `render/tests.rs`.
- Do not change help text/examples/formula data, registry keys, or rendering results.

- [ ] **Step 1: Extract help/formulas/render tests.** Move inline tests to sibling test files preserving assertions and names; run `cargo test help formulas render` → GREEN.
- [ ] **Step 2: Split production modules.** Create focused help/context, formula model/catalog/search, and render resource/renderer/PNG modules with re-exports keeping existing paths; run targeted tests + clippy → GREEN.
- [ ] **Step 3: Full verification + commit.** Confirm data tables/text/results unchanged and all test counts preserved; run `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `CARGO_BUILD_JOBS=$(nproc) cargo test`. Commit `refactor(help-formulas): split modules and separate tests`.

---

### Task 36: Refactor app modules and separate UI tests

**Files:**
- Modify/move: `src/app/mod.rs` (extract shared chrome/header/settings/status UI helpers into a child module where clean; extract tests), `src/app/browser.rs` (becomes `src/app/browser/mod.rs` + state/actions, examples, formulas/editor modules + tests), `src/app/tour.rs` (becomes `src/app/tour/mod.rs` + overlay module + tests), `src/app/scheme.rs` (becomes `src/app/scheme/mod.rs` + definitions/styling modules + tests), `src/app/state.rs`, `input.rs`, `help_panel.rs`, `result_card.rs`, `typst.rs`, `branding.rs`, `rail.rs`, `desk.rs` (tests separate; desk has no tests), `paths.rs`
- Create: `src/app/browser/{mod.rs,state.rs,examples.rs,formulas.rs,tests.rs}` (or equivalent clean split), `src/app/tour/{mod.rs,overlay.rs,tests.rs}`, `src/app/scheme/{mod.rs,... ,tests.rs}`, `src/app/*_tests.rs` / `tests.rs` files, optional `src/app/chrome.rs`
- Docs: spec/plan (already committed)

**Interfaces / constraints:**
- Pure organization refactor: preserve every public/crate-visible path used elsewhere (`app::browser::*`, `app::tour::*`, `app::scheme::*`, etc. re-exported at their old module paths), UI layout/text/tooltip behavior, tour steps/targets, browser tests, settings/history formats, and test names/counts; no new dependencies; warning-free output.
- `browser`: split pure state/actions/editor draft logic from examples-tab/row rendering and formulas-tab/detail/editor/preview UI; tests split by state/render/click interaction; preserve row click/non-selectable-label behavior and all render/interaction tests.
- `tour`: split pure state/steps/geometry/persistence helpers from overlay drawing/target capture; tests separate; preserve tour step content/targets/overlay behavior.
- `scheme`: split scheme definitions/data from style/color derivation helpers; tests separate; preserve scheme names/visuals.
- `app/mod.rs` production: keep app struct, `eframe::App` update, panel visibility/help logic, bridge polling/actions; move non-trivial header/chrome/status/settings dialog rendering into a focused module if this can be done without changing behaviors/visibility semantics; extract all inline tests to sibling test files. Every other app production file with inline tests gets its tests moved to a sibling test file. `desk.rs`/`preview.rs` stay as they are (no tests) unless trivial.
- Do not alter UI text, tour content, browser data, or rendering behavior.

- [ ] **Step 1: Extract app inline tests.** Move tests from all app files with `#[cfg(test)] mod tests` into sibling test files via `#[path]` or directory test modules; preserve assertions/names; run `cargo test app` → GREEN.
- [ ] **Step 2: Split browser/tour/scheme (and chrome seam if clean).** Create module directories with focused files and re-exports; keep public paths and behavior identical; run targeted tests + `cargo test app` + clippy → GREEN.
- [ ] **Step 3: Full verification + commit.** Run `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `CARGO_BUILD_JOBS=$(nproc) cargo test`; confirm egui/browser click/tour/scheme tests preserved and all counts unchanged. Commit `refactor(app): split browser, tour, and scheme modules and separate tests`.

---

### Task 37: Split embedded Sage worker source into ordered readable parts

**Files:**
- Create: `src/sage/worker/` ordered Python source part files (e.g. `00_prelude.py`, `10_protocol.py`, `20_validation.py`, `30_helpers.py`, `40_eval.py`, `50_main.py`; exact names/boundaries chosen to match logical sections), preserving exact execution text when concatenated
- Modify: `src/sage/interpreter.rs` (`WORKER_SCRIPT` built by compile-time `concat!(include_str!(...), ...)` of parts in order instead of `include_str!("worker.py")`), remove/replace `src/sage/worker.py`, any references in `src/mathlang/names.rs` drift test or packaging/tests to use `WORKER_SCRIPT`/assembled parts, docs/plan if needed
- Docs: spec/plan (already committed)

**Interfaces / constraints:**
- The Python program executed by the worker must be byte-for-byte equivalent in order/content to the previous `worker.py` (no logic/formatting/comment changes beyond file-boundary splits; ensure trailing newlines/indentation keep exact concatenation). `sage::interpreter::WORKER_SCRIPT` remains `&'static str`/same pub API and all worker/sage bridge tests unchanged.
- Split along top-level section boundaries into readable named parts (imports/prelude, protocol JSON I/O, validation/names, helper functions, evaluation/special constructs, worker main loop); avoid splitting inside functions/classes. If a single-file target is required anywhere, update references to the assembled script.
- Search all references to `worker.py` (Rust includes, tests, scripts/docs) and update them; no runtime file-path dependency changes for installed binaries.

- [ ] **Step 1: Baseline concatenation check.** Record current `worker.py` checksum/test behavior and identify safe top-level split boundaries/section map; note all references to `worker.py` via `rg`.
- [ ] **Step 2: Split Python parts + update embedding.** Create ordered part files and compile-time concatenation in `interpreter.rs`; update drift tests/references to use assembled `WORKER_SCRIPT`; verify concatenation matches prior script byte-for-byte (e.g. temp diff before deleting old file) and run `cargo test --test worker_protocol` + `cargo test sage_bridge` → GREEN.
- [ ] **Step 3: Full verification + docs/README check + commit.** Run `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `CARGO_BUILD_JOBS=$(nproc) cargo test`; confirm all test counts preserved and no stale `worker.py` references remain outside intended docs. Commit `refactor(sage): split worker source into ordered parts`.

---

### Task 38: Probability distributions for statistical physics (issue #37)

**Files:**
- Modify: `src/mathlang/names.rs` (add all distribution friendly function names; reserve them; worker target list if needed), `src/mathlang/parser/helpers.rs` (arities + scalar validation list for distribution helpers), `src/mathlang/parser/core.rs` (only if needed for tailored `binomial` arity hint; may combine adjacent arity if-let blocks), `src/mathlang/sage.rs` (lower distribution calls and `gaussian` alias to `__localcas_dist_*__` helpers; preserve `binom`/`choose` → `binomial`), `src/sage/interpreter.rs` if adding a new worker part file, `src/sage/worker/20_validation.py` or new ordered `25_distributions.py` part + `src/sage/worker/50_eval.py` (`_friendly_namespace` helper registrations), `src/help/registry.rs` (`distributions` HelpEntry + FUNCTIONS/completions details), `src/help/context.rs` (construct/context mapping → `distributions`), `src/help/examples.rs` (curated statistics examples), `README.md` (cheat-sheet row + details/examples list; remove/avoid stale claims)
- Test: `src/mathlang/parser/tests/distributions.rs` (or appropriate domain test file), `src/mathlang/sage_tests.rs` (lowering + reserved target list), `src/mathlang/latex_tests.rs` (generic previews), `src/mathlang/names_tests.rs` (reserved/vocab drift), `tests/worker_protocol/distributions.rs` + `tests/worker_protocol.rs` harness declaration, `src/help/tests.rs` (`REQUIRED_KEYS`, example cap, context/completions/drift/README tests), `src/help/examples_tests.rs` if coverage needles need update
- Docs: `docs/superpowers/specs/2026-12-18-localcas-design.md` §Probability distributions, this plan task (already committed)

**Interfaces / exact requirements:**
- **Public friendly functions (all scalar args, all reserved):**
  - `normal(mu, sigma, x)` PDF (arity 3); `gaussian(mu, sigma, x)` PDF alias (arity 3); `normal_cdf(mu, sigma, x)` (3); `normal_mean(mu, sigma)` (2); `normal_variance(mu, sigma)` (2); `normal_stddev(mu, sigma)` (2).
  - `binomial(n, p, k)` PMF (arity **3**; `binom`/`choose` stay arity 2 coefficients; wrong-arity diagnostic for `binomial` should hint `binom(n, k)`/`choose(n, k)` for coefficients); `binomial_cdf(n, p, k)` (3); `binomial_mean(n, p)` (2); `binomial_variance(n, p)` (2); `binomial_stddev(n, p)` (2).
  - `poisson(lambda, k)` PMF (2); `poisson_cdf(lambda, k)` (2); `poisson_mean(lambda)` (1); `poisson_variance(lambda)` (1); `poisson_stddev(lambda)` (1).
  - `exponential(lambda, x)` PDF (2); `exponential_cdf(lambda, x)` (2); `exponential_mean(lambda)` (1); `exponential_variance(lambda)` (1); `exponential_stddev(lambda)` (1).
  - `uniform(a, b, x)` PDF (3); `uniform_cdf(a, b, x)` (3); `uniform_mean(a, b)` (2); `uniform_variance(a, b)` (2); `uniform_stddev(a, b)` (2).
  - `geometric(p, k)` PMF (2, support k=1,2,...); `geometric_cdf(p, k)` (2); `geometric_mean(p)` (1); `geometric_variance(p)` (1); `geometric_stddev(p)` (1).
  - No `gaussian_*` companions and no `sample`/`rvs` (deferred); document alias/companion naming clearly.
- **Parser/diagnostics:** all args scalar structurally (`non_scalar_argument_kind` rejection for vector/matrix/list/equation arguments with existing positioned diagnostic style); wrong arg count/empty call uses existing arity diagnostics with position; whitespace/Greek/`lambda` identifiers work; `binom(n,k)`/`choose(n,k)` unchanged; reserve/complete all names.
- **Lowering exactness:** `normal(...)`/`gaussian(...)` → `__localcas_dist_normal__(...)`; `normal_cdf(...)` → `__localcas_dist_normal_cdf__(...)`; etc for all public helpers using canonical family names (`binomial`, `poisson`, `exponential`, `uniform`, `geometric` + `_cdf/_mean/_variance/_stddev`); `binom`/`choose` still → `binomial(n, k)`. Add all `__localcas_dist_*__` helpers emitted to `sage_tests.rs` reserved-target list. Generic call preview unchanged (`\operatorname{name}\left(...\right)` style); evaluated outputs use normal result LaTeX.
- **Worker closed forms / behavior (Sage SR expressions, exact rationals via preparse):**
  - `normal`: pdf `exp(-((x-mu)^2)/(2*sigma^2))/(sqrt(2*pi)*sigma)`; cdf `(1+erf((x-mu)/(sqrt(2)*sigma)))/2`; mean `mu`; variance `sigma^2`; stddev `sigma`.
  - `binomial`: pmf `binomial(n,k)*p^k*(1-p)^(n-k)`; cdf exact finite sum over `j=0..k` for concrete nonnegative integer `k` (e.g. `binomial_cdf(10, 1/2, 5)` → `319/512`), symbolic Sage sum for symbolic `k`, friendly ValueError for concrete non-integer/negative `k`; mean `n*p`; variance `n*p*(1-p)`; stddev `sqrt(n*p*(1-p))`.
  - `poisson`: pmf `lambda^k*exp(-lambda)/factorial(k)` (`poisson(2,3)` → `4/3*e^(-2)`); cdf exact finite sum for concrete nonnegative integer `k` (`poisson_cdf(2,3)` → `19/3*e^(-2)`), symbolic Sage sum for symbolic `k`, friendly ValueError for concrete invalid `k`; mean `lambda`; variance `lambda`; stddev `sqrt(lambda)`.
  - `exponential`: pdf `lambda*exp(-lambda*x)`; cdf `1-exp(-lambda*x)`; mean `1/lambda`; variance `1/lambda^2`; stddev `1/lambda`.
  - `uniform`: pdf `1/(b-a)`; cdf `(x-a)/(b-a)`; mean `(a+b)/2`; variance `(b-a)^2/12`; stddev `(b-a)/sqrt(12)`.
  - `geometric`: pmf `p*(1-p)^(k-1)`; cdf `1-(1-p)^k`; mean `1/p`; variance `(1-p)/p^2`; stddev `sqrt(1-p)/p` (Sage canonicalization allowed; assert symbolic equivalence/canonical output).
  - Formula-sheet support conventions documented in help/README (exponential `x>=0`, uniform `a<=x<=b`, geometric `k>=1`, binomial/poisson `k>=0`); v1 does not add Piecewise truncation. Parameters symbolic including `lambda`/Greek `λ` via `SR.symbol('lambda')`; `approx`/`N`/plot work. Worker helpers validate scalar runtime args and catch failures with friendly ValueError naming helper/argument, worker survives; helper calls exact/rational and assignments/replay unaffected.
- **Help/examples/README:** add `distributions` HelpEntry (title **Probability distributions**, category **Statistics**, summary, 1–4 syntax lines, <=12 compilable examples covering all families and individual CDF/mean/variance/stddev outputs, Sage-equivalent formula sheet, support/`lambda`/naming/no-sampling notes); add all 31 names to registry `FUNCTIONS` and `construct_key` → `distributions`; add `distributions` to `REQUIRED_KEYS` and max-examples cap 12; add curated Algebra/Physics examples (`normal(0,1,x)`, `binomial(10,1/2,5)`, `poisson(2,3)`, `normal_cdf(0,1,x)`, `normal_mean(0,sigma)`, etc) and coverage needles; README cheat-sheet row + details/examples list with support/naming notes.
- **Acceptance:** `normal(0, sigma, 0)` exact expression equal to `1/(sqrt(2*pi)*sigma)` (Sage canonical display such as `1/2*sqrt(2)/(sqrt(pi)*sigma)` acceptable if verified symbolically equal), `binomial(10, 1/2, 5)` → `63/256`, `poisson(2, 3)` → `4/3*e^(-2)`, `normal_cdf(0, 1, 0)` → `1/2`, `binomial_cdf(10, 1/2, 5)` → `319/512`, symbolic `binomial(10, p, 3)`, `normal(0, 1, x)`, `poisson(lambda, k)`, `geometric(p,k)`, all help examples compile, existing tests green.

- [ ] **Step 1: Failing parser/names/lowering/preview tests (RED).** Add arity/scalar-validation/diagnostic/span/whitespace/Greek/`lambda`/`binomial` vs `binom` tests, exact Sage lowering strings + reserved-target drift list, generic preview tests, names reservation/drift tests. Run `cargo test mathlang` → RED.
- [ ] **Step 2: Implement parser/names/Sage lowering → GREEN.** Add all distribution function names/arities/scalar validation/tailored binomial hint/lowering aliases/reserved targets; run `cargo test mathlang` → GREEN preserving existing suites.
- [ ] **Step 3: Failing worker + help/examples tests, implement → GREEN.** Add real-Sage worker tests in `tests/worker_protocol/distributions.rs` covering all acceptance/exact/symbolic/CDF sums/approx/plots/scalar errors/worker survival/Greek-lambda; add help registry/context/completions/examples/drift tests + README checks; implement worker closed-form helpers and friendly error handling (new ordered worker part or existing part as clean), help entry/functions/context/examples/README; run `CARGO_BUILD_JOBS=$(nproc) cargo test` → GREEN.
- [ ] **Step 4: Full checks + optional UI smoke + commit.** Run `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `CARGO_BUILD_JOBS=$(nproc) cargo test`; optionally smoke previews/results/help examples in the app with isolated XDG dirs (state honestly if display automation unavailable). Commit `feat(mathlang): add probability distributions and statistics helpers`.

### Task 39: Fast development test loop with optional real-Sage integration tests

- **Goal:** Speed up routine development testing by gating the expensive real-Sage integration targets behind an opt-in Cargo feature, removing one verified duplicate integration test, and moving the one pure protocol test into the fast default unit suite while preserving all meaningful coverage and documenting fast vs full commands.
- **Files:**
  - Modify: `Cargo.toml` (explicit `[[test]]` targets, `autotests = false`, `[features] default = []`, `sage-tests = []`)
  - Modify: `AGENTS.md` (Build and test fast/full commands and rationale)
  - Modify: `tests/worker_protocol.rs` (remove `plots` module declaration)
  - Modify: `tests/worker_protocol/protocol.rs` (remove `protocol_json_shapes_roundtrip`; keep the Sage handshake test and adjust imports)
  - Modify: `tests/worker_protocol/support.rs` (remove now-unused `send_styled_plot`, `has_exact_pixel`, `all_pixels_opaque` and any resulting unused imports; keep shared Worker/protocol helpers)
  - Delete: `tests/worker_protocol/plots.rs` (redundant with the bridge styled plot round-trip test)
  - Modify: `tests/sage_bridge.rs` (preserve the unique assertions from deleted `tests/worker_protocol/plots.rs`)
  - Create: `src/sage/protocol_tests.rs`; modify `src/sage/protocol.rs` to include `#[cfg(test)] #[path = "protocol_tests.rs"] mod tests;`
  - Audit: `tests/worker_protocol/**/*.rs` and `tests/sage_bridge.rs` for any Sage-free tests that should remain in the fast default suite (move to appropriate lib `*_tests.rs` only if truly Sage-free and coverage stays identical); otherwise keep gated targets unchanged.
- **Interfaces/configuration:**
  - `Cargo.toml`:
    ```toml
    [features]
    default = []
    sage-tests = []

    [[test]]
    name = "cli_version"
    path = "tests/cli_version.rs"

    [[test]]
    name = "install_script"
    path = "tests/install_script.rs"

    [[test]]
    name = "worker_protocol"
    path = "tests/worker_protocol.rs"
    required-features = ["sage-tests"]

    [[test]]
    name = "sage_bridge"
    path = "tests/sage_bridge.rs"
    required-features = ["sage-tests"]
    ```
    plus `autotests = false` under `[package]` (verify no other unregistered test targets exist under `tests/`).
  - Fast default: `cargo test` (~1.3–1.5s warm; 308 tests = 306 lib + 1 cli_version + 1 install_script); must not launch real Sage.
  - Full: `CARGO_BUILD_JOBS=$(nproc) cargo test --features sage-tests` (~13s warm; 353 tests = 306 lib + 1 cli_version + 1 install_script + 8 sage_bridge + 37 worker_protocol). Targeted real-Sage commands: `cargo test --test worker_protocol --features sage-tests`, `cargo test --test sage_bridge --features sage-tests`.
  - `src/sage/protocol_tests.rs` contains the exact existing `protocol_json_shapes_roundtrip` assertions moved from integration tests, using crate-relative imports (`crate::app::scheme::{plot_style, scheme_by_id}`, `crate::sage::protocol::{...}`), so `cargo test --lib protocol_json_shapes_roundtrip` passes without Sage.
  - Duplicate removal: bridge test `tests/sage_bridge.rs::styled_plot_roundtrip_follows_requested_style_and_legacy_default_works` remains the single styled/legacy plot pixel round-trip; deleting `tests/worker_protocol/plots.rs` must remove zero unique assertions.
- **Steps:**
  - [ ] **Step 1: Measure baseline and audit gated targets.** Record warm `cargo test` and per-target timings/counts before changes; verify `tests/worker_protocol/plots.rs` assertions are covered by the bridge styled plot test; inspect gated targets for any Sage-free tests.
  - [ ] **Step 2: Add feature-gated Cargo test targets and move pure test → default GREEN.** Edit `Cargo.toml`; move `protocol_json_shapes_roundtrip` to `src/sage/protocol_tests.rs`; remove its copy from `tests/worker_protocol/protocol.rs`; delete `tests/worker_protocol/plots.rs` and its harness declaration; remove unused support helpers/imports. Verify `cargo test` passes ~308 tests without Sage, `cargo test --features sage-tests` passes ~353 tests against real Sage, targeted integration command works with `--features sage-tests`.
  - [ ] **Step 3: Document workflow.** Update `AGENTS.md` Build and test bullets with fast default `cargo test`, full `CARGO_BUILD_JOBS=$(nproc) cargo test --features sage-tests`, full clippy `cargo clippy --all-targets --features sage-tests -- -D warnings`, fmt, rationale (Sage interpreter startup), and full-suite requirement before commit/merge/PR. Verify no other docs/commands contradict this (e.g. README/AGENTS execution pipeline); do not rewrite historical plan tasks.
  - [ ] **Step 4: Full verification + report timings + commit.** Run `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings` (check fast target set), `cargo clippy --all-targets --features sage-tests -- -D warnings`, `cargo test` (fast count/time), `CARGO_BUILD_JOBS=$(nproc) cargo test --features sage-tests` (full count/time); report before/after measured timings and exact test counts. Commit `chore: gate real-Sage integration tests behind sage-tests feature`.

### Task 40: Statistics and statistical mechanics helpers (issue #38)

- **Goal:** Add calculator-friendly list statistics (`mean`, `variance`, `stddev`), statistical-mechanics factors/distributions (`boltzmann`, `fermi_dirac`, `bose_einstein`, `maxwell_boltzmann`, `partition`), exact/symbolic/Sage-backed behavior, help/completions/examples/README, and full test coverage per spec §Statistics and statistical mechanics.
- **Files:**
  - Modify: `src/mathlang/names.rs` (8 public names), `src/mathlang/parser/helpers.rs` (arities, scalar validation for statmech calls, partition matrix validation helper), `src/mathlang/parser/core.rs` (wire custom validation for stats/partition), `src/mathlang/sage.rs` (lowering to internal helpers), `src/mathlang/names_tests.rs` (reserved/drift/worker helper checks), `src/mathlang/sage_tests.rs` (exact lowering + reserved-target list), `src/mathlang/latex_tests.rs` (generic previews), parser test harness + new `src/mathlang/parser/tests/statmech.rs`
  - Modify/create worker: `src/sage/interpreter.rs` (add ordered `27_statistics.py` include between `25_distributions.py` and `30_helpers.py`), create `src/sage/worker/27_statistics.py`, modify `src/sage/worker/50_eval.py` (register helpers in `_friendly_namespace()`)
  - Modify: `src/help/registry.rs` (`statmech` entry + 8 FUNCTIONS details), `src/help/context.rs` (`construct_key` mappings), `src/help/tests.rs` (`REQUIRED_KEYS`, example cap/context/completions/drift/README tests), `src/help/examples.rs` + `src/help/examples_tests.rs` (curated examples/coverage if appropriate), `README.md` (cheat-sheet/details/examples)
  - Modify/create tests: `tests/worker_protocol.rs` (+ new `tests/worker_protocol/statmech.rs` real-Sage integration tests)
- **Interfaces/semantics:**
  - `mean(v)`, `variance(v)`, `stddev(v)`: exactly 1 arg (parser arity); population variance `1/n`; worker accepts non-empty Sage vector/list of scalar entries and returns exact/symbolic formulas; reject runtime non-vectors, empty, matrices, strings/non-scalar entries with friendly ValueError; worker survives. Distribution moments stay `<family>_mean` etc.
  - `boltzmann(E, T)` 2 scalar args = `exp(-E/T)`; `fermi_dirac(E, mu, T)` 3 scalar args = `1/(exp((E-mu)/T)+1)`; `bose_einstein(E, mu, T)` 3 scalar args = `1/(exp((E-mu)/T)-1)`; `maxwell_boltzmann(m, T, v)` 3 scalar args = `sqrt(2/pi)*(m/T)^(3/2)*v^2*exp(-m*v^2/(2*T))`; `partition(levels, T)` 2 args with `levels` a square-bracket matrix literal of `[energy, degeneracy]` rows (>=1 row, exactly 2 columns) returning `sum_i g_i exp(-E_i/T)`. Parser rejects wrong arity/structural non-scalars and malformed partition matrices with positioned diagnostics; worker validates runtime types/shapes and concrete `T <= 0` / MB `m <= 0` friendly ValueError; symbolic `T`/`m` allowed.
  - Lowering: `mean` -> `__localcas_stats_mean__(...)`, `variance` -> `__localcas_stats_variance__(...)`, `stddev` -> `__localcas_stats_stddev__(...)`; statmech -> `__localcas_statmech_<name>__(...)`. Register helpers in worker `_friendly_namespace()` and add internal targets to `sage_tests.rs` reserved-target list. Generic call previews; help entry key `statmech` (title **Statistics and statistical mechanics**, Category **Statistics**, up to 12 compilable examples: list stats, symbolic stats, boltzmann/fermi/bose, MB PDF, partition, canonical average energy/diff note, symbolic constant case), all names in registry `FUNCTIONS`/context/completions, README cheat-sheet/details/examples.
  - Worker part `27_statistics.py` contains stats/statmech helper implementations and helper dict; `WORKER_SCRIPT` concat order updated; no new dependencies.
- **Steps:**
  - [ ] **Step 1: Failing parser/names/lowering/preview tests (RED).** Add parser tests for arities, partition matrix structural validation/diagnostics/spans, whitespace/Greek/reserved names, symbolic constants allowed; names reserved/drift; exact Sage lowering + internal helpers reserved list; generic LaTeX previews. Run `cargo test mathlang` → RED.
  - [ ] **Step 2: Implement parser/names/lowering → GREEN.** Add names, arities, scalar/partition validation, lowering to internal helper targets, tests; run `cargo test mathlang` → GREEN preserving existing suites.
  - [ ] **Step 3: Failing worker + help/examples tests, implement → GREEN.** Add real-Sage tests in `tests/worker_protocol/statmech.rs` (and harness declaration) covering exact acceptance `mean([1,2,3,4])=5/2`, `variance([1,2,3,4])=5/4`, `stddev([1,2,3,4])=sqrt(5)/2`, `fermi_dirac(0,0,T)=1/2`, symbolic `boltzmann`/`fermi_dirac`/`bose_einstein`/`maxwell_boltzmann`/`partition`, MB numeric/approx/plot integration, `partition([[0,1],[1,3]],T)=1+3*exp(-1/T)`, canonical average energy derivative example, symbolic constants, wrong-type/domain errors + worker survival; add help registry/context/completions/examples/drift/README tests; implement worker `27_statistics.py` + namespace registration + help/README/curated examples; run fast `cargo test` then `CARGO_BUILD_JOBS=$(nproc) cargo test --features sage-tests` → GREEN.
  - [ ] **Step 4: Full checks + commit.** Run `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo clippy --all-targets --features sage-tests -- -D warnings`, `cargo test`, `CARGO_BUILD_JOBS=$(nproc) cargo test --features sage-tests`; optionally smoke help/examples in app if display available (state honestly if not); commit `feat(mathlang): add statistics and statistical mechanics helpers`.
> **Superseding note for Tasks 1/16/41:** earlier historical tasks describe the repo as private and license-neutral because that was true at the time; Task 41 is the current authority for public-release visibility/licensing/package metadata (`GPL-3.0-or-later`, `LICENSE`, public README/install flow).

### Task 41: Public release preparation (GPL-3.0-or-later license, README revision, release metadata and license packaging)

- **Goal:** Prepare `localcas` for public release by adding the GPLv3 license, aligning package/release metadata and artifacts, revising the public README, and documenting the remaining owner-only visibility/release steps without making remote changes.
- **Files:**
  - Create: `LICENSE` (unmodified official GNU GPL v3 text from the system SPDX copy `/usr/share/licenses/spdx/GPL-3.0-or-later.txt`; verify byte-identical copy)
  - Modify: `README.md` (public landing-page revision; preserve all test-required feature needles and add license/install/contributing facts)
  - Modify: `Cargo.toml` (public release metadata: description, license = "GPL-3.0-or-later", repository, readme; no dependency/version changes)
  - Modify: `PKGBUILD` (license = GPL-3.0-or-later, remove placeholder/TODO license wording, install `/usr/share/licenses/localcas/LICENSE`, document public release/gh optional source; no package version change)
  - Modify: `.github/workflows/nightly.yml` (include `LICENSE` in the release tarball and remove staged copy after packaging)
  - Modify: `scripts/install.sh` (require and install `LICENSE` to `${XDG_DATA_HOME:-$HOME/.local/share}/licenses/localcas/LICENSE`, atomic staging/cleanup, output/docs)
  - Modify: `scripts/test-install.sh`, `scripts/test-pkgbuild.sh` (license asset/install/missing-license/package assertions)
  - Modify: `AGENTS.md`, `docs/superpowers/specs/2026-12-18-localcas-design.md`, `docs/superpowers/plans/2026-12-18-localcas-plan.md` (public release GPL-3.0-or-later + non-fast model wording; historical tasks superseded note)
  - Modify: `src/help/tests.rs` or `src/formulas/tests.rs` only if README revisions intentionally require new/changed assertions; preserve existing feature needles.
- **Interfaces/decisions:**
  - **License ruling:** use SPDX `GPL-3.0-or-later` (GNU GPL v3 or any later version). `LICENSE` is the full official text, unmodified. Standard GPLv3-or-later notice in README. Cargo license field `GPL-3.0-or-later`; PKGBUILD `license=('GPL-3.0-or-later')`.
  - **Installed license paths:** user installer `${XDG_DATA_HOME:-$HOME/.local/share}/licenses/localcas/LICENSE` (644, no root; removed by Uninstall snippet; printed on success; missing license in archive fails before any install); Arch package `/usr/share/licenses/localcas/LICENSE` (644). Nightly tarball root contains `LICENSE` alongside `localcas`, `localcas.desktop.in`, `localcas.svg`.
  - **README:** keep existing accurate detailed reference; add/public-polish header/tagline, links/badges, features overview, status/nightly note, clear navigation/TOC, quick install/prerequisites, license section with GPL-3.0-or-later boilerplate/warranty, contributing/issue reporting, development/testing fast/full commands. Preserve all needles tested by `readme_documents_*` and formulas radian claim; update install/uninstall/tarball content/license paths for `LICENSE`. No broken local image links; keep `packaging/localcas.svg` top logo.
  - **External steps left to owner (do not execute automatically):** flip GitHub repo visibility to public (`gh repo edit ttgg1/localcas --visibility public`), optional description/homepage/topics, optional stable v0.1.0 release/tag; document these in final handoff (not necessarily README).
  - **No new dependencies, no behavior changes to calculator/help content beyond README/test assertions.** Keep fast `cargo test` and full `--features sage-tests` suite green; run shell tests.
- **Steps:**
  - [ ] **Step 1: RED shell tests for license packaging.** Update `scripts/test-install.sh` and `scripts/test-pkgbuild.sh` first to require `LICENSE` in fixtures/archives, assert missing-license failure leaves nothing installed, assert installed license paths/mode/content and package listing; run them → RED until installer/PKGBUILD/archive fixture changes are implemented.
  - [ ] **Step 2: Add license, metadata, packaging/workflow/installer changes → GREEN.** Copy official GPLv3 text to `LICENSE`; update `Cargo.toml`, `PKGBUILD`, `.github/workflows/nightly.yml`, `scripts/install.sh`, shell tests; run `sh scripts/test-install.sh`, `sh scripts/test-pkgbuild.sh`, and `cargo metadata --locked --no-deps` / `cargo test` fast suite. Verify tarball packaging commands locally include `LICENSE` and `desktop-file-validate` remains clean.
  - [ ] **Step 3: Revise README and docs.** Apply public-facing README revision preserving all documented feature details/test needles; update `AGENTS.md` and spec/plan active public release/license/model wording. Run README/help/formula tests (`cargo test readme` and `cargo test` fast).
  - [ ] **Step 4: Full checks + report + commit.** Run `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo clippy --all-targets --features sage-tests -- -D warnings`, `CARGO_BUILD_JOBS=$(nproc) cargo test --features sage-tests`, `sh scripts/test-install.sh`, `sh scripts/test-pkgbuild.sh`; report exact results, license SHA-256/source, and any remaining owner-only public release steps. Commit `docs: prepare public release with GPLv3 license and revised README` (or split license/packaging and README/doc commits if cleaner; no amend of prior commits).

### Task 42: Export calculation history to PDF, Typst, or LaTeX (issue #46)

- **Goal:** Add a single shared-header Export button for calculation history with Settings-controlled format (`PDF` default, `Typst`, `LaTeX`), optional Typst template and LaTeX preamble overrides, bundled grape-suite-inspired Typst template, atomic background export through local tools, clear success/error reporting, docs/help, and tests.
- **Files:**
  - Modify: `src/app/state.rs` (serde-defaulted `ExportFormat`, `export_format`, `export_typst_template`, `export_latex_preamble`, `export_clean` fields; tests in `state_tests.rs`), `src/app/chrome.rs` (single header Export button/busy state), `src/app/mod.rs` (export job state/polling/wiring, overlay/status error display), settings dialog UI (fields for format/template/preamble)
  - Create/modify export module: `src/app/export.rs` (or `src/app/export/mod.rs` + submodules) with pure history-document rendering (`latex`, `typst`), template/preamble resolution/validation, filename/location helpers, atomic write, external command runner with timeout/kill/reap, background job manager; tests in sibling `export_tests.rs`
  - Create: `packaging/export/localcas-history.typ` embedded via `include_str!`
  - Modify: `src/help/registry.rs`/`context.rs`/`tests.rs` docs if needed; `README.md` feature/settings/prerequisites/output-location/grape-suite attribution/uninstall note
  - Create/modify tests: pure unit tests (renderers/escaping/relations/plots/errors/pending/empty/custom overrides/atomicity/missing tools), real-tool tests guarded clearly when `/usr/bin/typst`/`pandoc`/`/usr/bin/pdflatex` absent, egui/state tests (both layouts, disabled/busy/no-concurrent, background doesn't block frames, timeout/cancel, error display), settings round-trip/defaults; no new Rust dependencies
- **Interfaces/decisions:**
  - One shared-header **Export** button in both Rail/Desk (`Export`, disabled when no terminal history or busy, `Exporting…` busy state, one export at a time; status/toast or inline dialog shows saved path or friendly error).
  - Settings fields: `export_format` (`Pdf` default / `Typst` / `Latex`), `export_typst_template: Option<String>` (blank absent = bundled; existing readable path = file contents, otherwise inline text), `export_latex_preamble: Option<String>` (blank absent = built-in standalone preamble prefix; existing readable path = file contents, otherwise inline preamble), `export_clean: bool` (default `false`; checkbox **Clean export (typeset only)** with short explanation). Serde defaults preserve legacy settings; draft/Save/Cancel settings UI.
  - PDF uses Typst backend (pandoc math conversion + `typst compile`) using bundled/custom template; Typst export uses pandoc conversion and template; LaTeX export writes `.tex` using built-in/custom preamble prefix + `\begin{document}`...`\end{document}`. Missing `pandoc`/`typst`, broken template/preamble/marker, or compile errors produce friendly errors (with stderr summary) and no partial output; external commands have bounded timeout with kill/reap; no network.
  - Bundled `packaging/export/localcas-history.typ` (grape-suite-inspired, MIT attribution documented): offline standalone, purple primary/accent header/footer rules, Atkinson Hyperlegible/Libertinus + STIX Two Math fallback, clean margins, title `localcas — Calculation history`, calculation lines inserted at marker `// LOCALCAS_HISTORY_BODY`; custom templates must contain that marker.
  - Content: chronological terminal entries oldest→newest, one calculation per block/line; skip `Pending`; errors/cancelled readable (`input => error: message`, `=> cancelled`); typeset input/result from stored LaTeX/raw Sage display fallback; relation rule: direct evaluation/assignments/declarations use `=`, solve/equation/system/ODE/PDE/transform relational results use `\Rightarrow`; raw `sage:` safely escaped/verbatim in LaTeX/Typst; plots embed stored image/background when available with Typst/LaTeX image commands and labelled placeholder fallback when missing; empty history never writes output.
  - Clean export (`export_clean`): all formats emit only typeset input/result math and available plot images, preserving order/relation/template/preamble mechanics; omit raw Sage code, raw/plain input text, plain-text result fallbacks, stdout, Sage equivalents, labels, error/cancelled text, and pending entries. Entries with no typeset content or available plot image (raw `sage:`, text-only results, failed/cancelled/pending) are omitted completely; plot entries include typeset input when present and image, and are omitted when image missing (no placeholder); zero remaining blocks returns a friendly error and writes no output file. Non-clean default behavior unchanged.
  - Output: `${XDG_DOWNLOAD_DIR:-$HOME/Downloads}/localcas-history-<UTC epoch seconds>.<ext>` (create dirs, collision suffix, fallback data dir), atomic temp-write + rename; print full path; document XDG_DOWNLOAD_DIR override and that uninstall leaves exported documents.
- **Steps:**
  - [ ] **Step 1: Failing unit/UI tests (RED).** Add Settings serde defaults/round-trip tests (including `export_clean`), pure export renderer tests (ordering, relation rule for expression/assignment/solve/symbolic constant/vector/matrix/raw Sage/error/plot/pending filtering/empty/custom preamble+template/marker validation/escaping/atomic failure/clean-vs-full filtering and zero-block error), filename/location/missing-tool/command-timeout tests, and egui/state tests for single Export button in Rail/Desk, disabled/busy/no-concurrent states, settings fields including clean checkbox, background non-blocking success/error. Run focused/fast `cargo test` → RED.
  - [ ] **Step 2: Implement settings, export engine, background job, shared header button, bundled template → GREEN.** Implement serde fields/settings UI, export renderers/toolchain runner/job manager/atomic writer, template asset, header Export wiring and status/error display; run fast `cargo test` and real-tool export tests (`cargo test --features sage-tests` where appropriate) → GREEN.
  - [ ] **Step 3: Real-tool integration, docs, help/README.** Add guarded real-tool tests: `/usr/bin/typst` compiles generated `.typ`, `/usr/bin/pdflatex` compiles generated `.tex`, PDF starts with `%PDF` and is non-empty, custom template/preamble override applied, broken override/missing tool fails gracefully, and clean export across formats compiles/omits non-typeset content; update README/help docs (including clean export semantics) and attribution. Run README/help tests and full local tool checks.
  - [ ] **Step 4: Full verification + commit.** Run `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo clippy --all-targets --features sage-tests -- -D warnings`, `cargo test`, `CARGO_BUILD_JOBS=$(nproc) cargo test --features sage-tests`, shell tests if packaging docs changed; state honestly if manual GUI smoke unavailable. Commit `feat(app): export history to PDF, Typst, or LaTeX`.

### Task 43: Built-in Sage symbolic constants and `#name` physical constant expressions (issue #47, part 1)

- **Goal:** Add built-in Sage symbolic constants and collision-safe `#name` SciPy physical-constant expressions through lexer/AST/parser/LaTeX/Sage lowering/worker, with vocabulary drift guards, help/context/completions, README docs, and real-Sage tests. Catalog protocol/UI come in Tasks 44–45.
- **Files:**
  - Modify: `src/mathlang/lexer.rs` (`TokenKind::Hash`), `src/mathlang/ast.rs` (`Expr::PhysicalConstant { name, span }` plus all exhaustive matches), `src/mathlang/parser/` (`mod.rs` reserved/binder/assignment/constant-declaration checks; `core.rs` `#` primary atom, implicit multiplication with `#` and validation; `calculus.rs`/`ode.rs`/`pde.rs`/`transforms.rs`/`literals.rs`/`helpers.rs` reserved-name rejection in all binding/assignment/declaration positions; parser tests in `src/mathlang/parser/tests/` including new constants tests), `src/mathlang/names.rs` (`FRIENDLY_CONSTANTS` additions, alias table for supported `#` names, reserved checks and tests), `src/mathlang/latex.rs` (constant symbol mappings; `PhysicalConstant` formatting), `src/mathlang/sage.rs` (Sage constant lowering, `infinity`→`oo`, `PhysicalConstant` → `__localcas_physical_constant__('name')`), tests in `latex_tests.rs`/`sage_tests.rs`/`mod_tests.rs`/`names_tests.rs`
  - Create: `src/sage/worker/28_constants.py` (alias→SciPy key metadata, slug normalization, `_localcas_physical_constant__`, shared resolver used by Task 44 catalog) between `27_statistics.py` and `30_helpers.py`; register part in `src/sage/interpreter.rs` `WORKER_SCRIPT` and helper in `src/sage/worker/50_eval.py::_friendly_namespace()`
  - Modify: `src/sage/worker/10_names.py` (add Sage symbolic constant names to `_FRIENDLY_SAGE_NAMES`; keep `gamma` unreserved), `src/help/registry.rs` (constants entry/FUNCTIONS), `src/help/context.rs` (built-in constant + `#` context/completions), `src/help/tests.rs` (constants/context/completions/drift/README tests), `src/help/examples.rs` + `examples_tests.rs` (curated constants examples), `README.md`; real-Sage tests in new `tests/worker_protocol/constants.rs` + declaration in `tests/worker_protocol.rs`
- **Interfaces/decisions:**
  - Exact constants: `pi`, `e`, `golden_ratio`, `euler_gamma`, `catalan`, `log2`, `khinchin`, `glaisher`, `twinprime`, `mertens`; `inf`/`oo`/`infinity` lower to `oo` (preview `\infty`); existing `i`/`I` unchanged. `phi` and `γ`/`gamma` remain ordinary user variables; `phi = const` works alongside `golden_ratio`. Do not add uppercase Sage class aliases, `NaN`, `phi`/`golden` aliases.
  - Pinned LaTeX: `golden_ratio`→`\phi`, `euler_gamma`→`\gamma_E`, `catalan`→`G`, `log2`→`\log(2)`, `khinchin`→`K_0`, `glaisher`→`A`, `twinprime`→`C_2`, `mertens`→`B_1`, `infinity`/`oo`→`\infty`. `PhysicalConstant` preview: `\#` + `ident_to_latex(name)` (e.g. `#c`→`\#c`, `#m_e`→`\#m_{e}`, `#epsilon_0`→`\#\epsilon_{0}`).
  - `#name` lexical/AST: `TokenKind::Hash`; no whitespace between `#` and identifier; supports all exact alias names listed in spec (`c`, `speed_of_light`, `mu_0`, `epsilon_0`, `h`, `Planck`, `hbar`, `G`, `gravitational_constant`, `g`, `e`, `elementary_charge`, `eV`, `electron_volt`, `R`, `gas_constant`, `alpha`, `fine_structure`, `N_A`, `Avogadro`, `k`, `Boltzmann`, `k_B`, `sigma`, `Stefan_Boltzmann`, `Wien`, `Rydberg`, `m_e`, `electron_mass`, `m_p`, `proton_mass`, `m_n`, `neutron_mass`, `u`, `atomic_mass`) and lowercase normalized slugs (`[a-z0-9]+(?:_[a-z0-9]+)+`) of `physical_constants` keys. Positioned parser diagnostics for `#` alone/`##`/whitespace/malformed/non-ASCII/unknown simple names and `#i`/`#I` (hint bare imaginary unit); unknown slug-form name yields friendly worker error. Illegal `#` in assignment/binder/constant target diagnostics. Implicit multiplication supports `2 #hbar`; `#c^2`, `#e / #m_e`, `#hbar * #c` parse naturally. `sage:` untouched.
  - Lowering: Sage constants keep canonical Sage identifiers, `infinity`→`oo`, `PhysicalConstant`→`__localcas_physical_constant__('name')` (add helper target to reserved-target drift test). Worker lazily imports `scipy.constants`; alias/slug resolver uses runtime `physical_constants` values; returns approximate Sage expression (`_sage_SR(float(value))`); missing SciPy or unknown slug gives friendly `ValueError` and worker survives; no SciPy numeric values or physical-constant tables in Rust/JSON.
  - Worker `_FRIENDLY_SAGE_NAMES` adds `golden_ratio`, `euler_gamma`, `catalan`, `log2`, `khinchin`, `glaisher`, `twinprime`, `mertens` (and `Infinity` only if needed by lowering; `oo` already existing) so they resolve to Sage values rather than autovars; extend `names_tests.rs` drift checks and `sage_tests.rs` reserved-target list; `is_reserved_constant_name` covers all new friendly names; `collect_free_variables` excludes them.
  - Help/context: update `constants` entry title to `Constants`, summary/syntax/examples (cap raised to fit declaration + built-in + `#` examples, e.g. 10), notes explaining `phi = const` vs `golden_ratio`, LaTeX, exact vs approximate, `#` collision table, catalog/missing-SciPy availability; add built-in constants to registry `FUNCTIONS` (so completions/drift include them) and `construct_key` → `constants`; scanner/context selects `constants` for built-in constant identifiers and `#name` atoms; preserve all existing README needles and add constants/`#name` docs (cheat-sheet/details/caveats). Curated examples compile (Algebra/Physics: `golden_ratio`, `approx(golden_ratio, 12)`, `euler_gamma`, `#c`, `#hbar * #c`, `#e / #m_e`).
  - Tests: parser raw/no-AST lower-level assertions for spans and exact diagnostics; AST/LaTeX/lowering table for every constant and `#` form including nesting/precedence/implicit multiplication/complex interactions; reserved/binder/assignment/const-declaration rejection matrix; `phi = const` coexistence; Greek/Unicode; name drift guards; real-Sage worker tests in `tests/worker_protocol/constants.rs` (worker spawn, every symbolic constant exact/value/latex/approx digits/simplify/diff/integrate/solve/plot/replay, every alias+slug sample including `#c`, `#k_B`, `#epsilon_0`, `#m_e`, `slug` lookup, arithmetic/`2 #hbar`, unknown slug/missing-SciPy friendly error & survival, assignment/const behavior, `sage:` raw untouched). Missing SciPy in Task 44 uses the deterministic test-only worker environment hook `LOCALCAS_TEST_HIDE_SCIPY=1`; Task 43 focuses on real-SciPy resolver/error tests and unit-testable resolver logic. README/help/examples/formulas compile suites green.
- **Steps:**
  - [ ] **Step 1: RED tests.** Add parser/lexer/AST/LaTeX/Sage/names drift/reserved-binder tests and help/context/completions/curated-example/README tests first; add real-Sage `tests/worker_protocol/constants.rs` acceptance tests; run focused/fast tests (and new worker test with `--features sage-tests`) → RED.
  - [ ] **Step 2: Implement lexer/AST/parser/LaTeX/Sage/names/worker → GREEN.** Implement constants, `#name` grammar/diagnostics, lowering/worker helper/part wiring/friendly namespace, help/context/registry/examples/README updates; run focused tests, fast `cargo test`, and targeted worker constants tests → GREEN.
  - [ ] **Step 3: Full verification + manual smoke note.** Run `cargo fmt --all -- --check`, clippy default and `--features sage-tests`, full `CARGO_BUILD_JOBS=$(nproc) cargo test --features sage-tests`; report whether GUI manual smoke was possible (headless unavailable); verify `golden_ratio` preview typesets `\phi`, `approx(golden_ratio, 12)`, `#c` evaluation, no regressions in `i`/`I`/`phi`.
  - [ ] **Step 4: Commit + report.** Commit `feat(mathlang): add Sage constants and physical constant syntax` on `feat/constants`; write `task-43-report.md` with TDD RED/GREEN evidence, files, tests, concerns.

### Task 44: Runtime physical constants catalog protocol and bridge cache (issue #47, part 2)

- **Goal:** Expose the runtime SciPy/Sage constants catalog through a new worker request and supervisor-managed cache/generation refresh so the app can load it asynchronously, with missing-SciPy fallback and no hardcoded SciPy values.
- **Files:**
  - Modify: `src/sage/protocol.rs` (new `Request::Constants { id }` / `Response::Constants { … }` plus wire structs for catalog entries; JSON shape tests in `src/sage/protocol_tests.rs`), `src/sage/worker/28_constants.py` (catalog builder using runtime `scipy.constants.physical_constants`, `_codata._current_codata`, `precision`, alias attachment, availability/error reason; Task 43 resolver reused), `src/sage/worker/60_main.py` (handle `"constants"` request), `src/sage/supervisor.rs` (constants refresh command, auto-fetch once per generation after ready/replay, stale generation ignore, explicit refresh/coalescing, new `BridgeEvent::ConstantsLoaded`), `src/sage/mod.rs` re-exports, `tests/sage_bridge.rs` (lifecycle/restart/refresh/missing-SciPy/malformed-response tests), `tests/worker_protocol/constants.rs` (catalog integrity/real runtime/protocol test additions)
  - Possibly create: `src/constants/mod.rs` (Rust `ConstantsCatalog`/`CatalogConstant`/`ConstantSource` typed model + static Sage catalog definitions + pure filter/search helpers + tests in `constants/tests.rs`) if not already introduced in Task 43; keep worker wire JSON separate from UI state.
- **Interfaces/decisions:**
  - Wire format (exact field names pinned in tests): request `{"type":"constants","id":<u64>}`; response `{"type":"constants","id":…,"ok":true,"available":true,"codata":"CODATA 2022","entries":[{"name":"<slug>","title":"<original physical_constants key>","aliases":["c","speed_of_light"],"scipy_key":"speed of light in vacuum","value":"299792458.0","unit":"m s^-1","uncertainty":"0.0","relative_uncertainty":"0.0"}],"error":null}`; unavailable response `ok:true, available:false, codata:null, entries:[], error:{"kind":"ImportError","message":"SciPy is not available in the configured Sage Python; physical constants are unavailable."}` (kind/message friendly; exact string pinned in tests); malformed/worker failures are handled by supervisor Err/error paths. All entry value/unit/uncertainty/relative_uncertainty strings come from runtime SciPy calls; `scipy_key`/title metadata from runtime keys; aliases from alias table; entries sorted deterministically (title or slug) and alias table checked so every alias points to an existing key.
  - Static Sage catalog model: entries for pi, e, imaginary unit (`i` with alias `I`), golden_ratio, euler_gamma, catalan, log2, khinchin, glaisher, twinprime, mertens, infinity (`inf` with aliases `oo`/`infinity`, insert name `inf`), each with unique id (`sage:<canonical>`), source `Sage`, category `Mathematical`, title, description, insert expression, LaTeX, exact definition/Sage expression, approximation/value text, aliases/notes. SciPy entries map to ids `scipy:<slug>`, source `SciPy`, category `Physical`, insert expression `#<slug>`, LaTeX preview (`\#` + ident typesetting), Python equivalent (`scipy.constants.<attr>` when an alias attr exists else `scipy.constants.physical_constants[<key>]`), sage expression, value/units/uncertainty/relative precision/CODATA/key/aliases; no SciPy numeric constants hardcoded in Rust.
  - Supervisor: `BridgeHandle::refresh_constants(&self)` sends a constants-refresh command; supervisor auto-issues `Request::Constants { id: INTERNAL_ID }` once per worker generation when ready (coexists with user eval queue without corrupting running/queued eval completion, no replay-log entry; responses matched by type+generation), emits `BridgeEvent::ConstantsLoaded { outcome: Result<ConstantsCatalog, String> }`; no cache reuse across worker restart; explicit refresh re-fetches and coalesces if already pending/in flight; late/stale generation responses dropped; `BridgeStatus` events still emitted in existing order; disabled/disconnected handle no-op. Missing SciPy is `Ok(catalog available=false reason)` not crash; malformed response/worker error is `Err(friendly)` and worker restarts per existing protocol-error semantics (pin behavior in bridge tests).
  - Tests: protocol JSON round-trip/pinned snapshots including optional/default error; real worker catalog returns 445 entries, CODATA `CODATA 2022`, named aliases resolve, value/unit/uncertainty/relative precision present and numeric-parseable, every alias/slug evaluable via `#name` expression test or resolver check, missing-SciPy fallback simulated deterministically by a test-only `LOCALCAS_TEST_HIDE_SCIPY=1` environment hook in `28_constants.py` (worker tests spawn a worker with that env through a test-support helper; the supervisor maps an underlying availability=false response via a pure conversion function unit-tested with an unavailable fixture), worker survives; supervisor bridge tests verify automatic load after Ready, explicit refresh emits new catalog, worker restart triggers fresh load, malformed response friendly error/restart, no interference with eval/replay/cancel; static model integrity/filter/search pure tests.
- **Steps:**
  - [ ] **Step 1: RED tests.** Add protocol shape tests, worker catalog real-Sage tests (and missing-SciPy hook), bridge lifecycle/refresh/restart tests, static model/filter/search tests; run focused fast + `--features sage-tests` tests → RED.
  - [ ] **Step 2: Implement protocol, worker catalog, supervisor integration, static model → GREEN.** Wire new worker part request in `60_main.py`, helper functions in `28_constants.py`, supervisor generation/refresh logic and event, Rust model/searches; run focused tests and both default/full suites → GREEN.
  - [ ] **Step 3: Full verification.** `cargo fmt --all -- --check`, clippy default + `--features sage-tests`, `CARGO_BUILD_JOBS=$(nproc) cargo test --features sage-tests`; report missing-SciPy simulation and real-SciPy catalog counts/provenance.
  - [ ] **Step 4: Commit + report.** Commit `feat(sage): expose runtime physical constants catalog` on `feat/constants`; write `task-44-report.md` with RED/GREEN evidence, tests, concerns.

### Task 45: Constants catalog browser tab, Help integration, and public docs (issue #47, part 3)

- **Goal:** Deliver the user-facing Constants catalog alongside Examples/Formulas, accessible from both layouts, with search/filter, detail preview/copy/insert, loading/unavailable/refresh states, Help panel access, docs/README, and UI tests; then run full branch verification.
- **Files:**
  - Create: `src/app/browser/constants.rs` (Constants tab UI: search, source/category/unit filters, virtualized list, detail pane, async RaTeX preview, copy buttons, Insert, Refresh/Retry, availability/loading/error states); `src/app/browser/constants_tests.rs` or additions to `src/app/browser/tests.rs`
  - Modify: `src/app/browser/state.rs` (`BrowserTab::Constants`, catalog cache/filter/selected-id/preview/status fields, `open_constants`, catalog setters/actions, insert action semantics), `src/app/browser/mod.rs` (third tab label/selection, dispatch, title/tooltip), `src/app/mod.rs` (poll `BridgeEvent::ConstantsLoaded` into browser, trigger refresh from browser action/ready/restart, focus input on Insert preserving no-auto-run semantics), `src/app/chrome.rs` (header Examples tooltip/browser access; keep single Export/Help controls), `src/app/help_panel.rs` + `help_panel_tests.rs` (`open_constants` action/button), `src/app/rail.rs`/`desk.rs` wiring for new help action, `src/app/state_tests.rs` (any catalog/browser persistence state as needed), `src/app/tour/` wording if needed (Examples/formula browser mention constants)
  - Modify: `src/help/registry.rs`/`context.rs`/`tests.rs` (Help panel Constants catalog docs, context `#` atom, README needles), `README.md` (Examples & Formulas/Constants catalog sections, constants list/collision/`#`/exact-vs-approx/missing SciPy/provenance/units/copy/insert instructions), docs/spec if behavior clarifications needed
  - Modify: `packaging`/release only if needed (none expected); no new deps/network.
- **Interfaces/decisions:**
  - Constants tab UI reuses existing browser layout conventions: left list + right detail (or scrollable row/detail responsive), search box, `All/Sage/SciPy` source filter, category combo, unit filter, refresh button; rows show canonical name/insert expression/title/source/units; selecting triggers/caches RaTeX preview via existing renderer with stale-generation safety; detail shows all fields (name, title, source/category, exact/approx value, units, uncertainty/relative precision, CODATA provenance, aliases, scipy key/Sage equivalent/Python equivalent, LaTeX, description/notes), Copy name/value/units/LaTeX/Sage/Python buttons using `ctx.copy_text`, and Insert button returning `load_input` expression (`golden_ratio`, `#c`, etc.) which loads into input/focuses and closes browser without auto-running. Keep existing Examples/Formulas behavior and draft/editor semantics; Add formula header action only on Formulas tab.
  - States: static Sage entries always visible; physical section shows Loading until `ConstantsLoaded`, unavailable warning + Retry when SciPy missing, retry/refresh on error, manual Refresh triggers `refresh_constants`; clear/invalidate SciPy entries on bridge restart (or mark stale until new load) while Sage remains; avoid duplicate refresh storms on each frame; browser state survives close/reopen and window resize; scheme changes apply immediately to preview/selection; long names/units wrap/truncate without panic.
  - Help panel gains **Constants catalog** button next to Browse examples/Formula collection opening the browser Constants tab in both Rail/Desk; header Examples button tooltip mentions constants (keep single Help/Export). Tour text updated only if pinned tests require; avoid unnecessary tour churn.
  - Tests: pure filter/search/sort/selection/state tests (source/category/unit/query combinations, Sage+SciPy merge, unavailable/missing SciPy, refresh, insert expression, copy payloads, stale async preview discarded); egui tests render Constants tab with fixture catalog, click rows/filters/copy/insert/refresh, verify no panic in Rail/Desk/narrow window, verify state actions; help panel open_constants action test; app polling/bridge event integration test (ConstantsLoaded populates browser, restart clears/refreshes); README/help/context/completions/drift tests; full fast + full `--features sage-tests` checks; record manual GUI smoke limitations honestly.
- **Steps:**
  - [ ] **Step 1: RED tests.** Add browser catalog state/filter/search tests, egui UI interaction tests with fixture catalog, help panel/action tests, app bridge-event wiring tests, README/help tests; run fast `cargo test` → RED.
  - [ ] **Step 2: Implement browser state/UI/wiring/chrome/help/docs → GREEN.** Implement `BrowserTab::Constants`/catalog UI, app bridge event polling + refresh/restart wiring, help panel/chrome access, README/help docs, preview/copy/insert; run focused and fast tests → GREEN.
  - [ ] **Step 3: Full checks + real-Sage integration.** Run `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo clippy --all-targets --features sage-tests -- -D warnings`, `CARGO_BUILD_JOBS=$(nproc) cargo test --features sage-tests`, shell tests if packaging untouched not needed; verify README/help/curated example coverage; report manual GUI smoke status.
  - [ ] **Step 4: Commit + report.** Commit `feat(app): add constants catalog and constant docs` on `feat/constants`; write `task-45-report.md` with TDD RED/GREEN evidence, exact tests/timings, concerns.

### Task 46: Unit-aware expression syntax, LaTeX previews, lowering, and reserved vocabulary (issue #48, part 1)

- **Goal:** Add Rust-side unit-aware AST/parser/LaTeX/lowering for quantities, conversions, and explicit `unit(...)` with exact positioned diagnostics and vocabulary drift guards. Worker evaluation/formatting/docs follow in Tasks 47–48.
- **Files:**
  - Create/modify: `src/mathlang/units.rs` (unit AST types `UnitExpr`/`UnitFactor`/`UnitExponent`, canonical Rust unit alias/prefix/display/LaTeX vocabulary matching worker canonical symbols, canonicalization/formatting helpers) or equivalent module; `src/mathlang/ast.rs` (`Expr::Quantity { value, unit, span }`, `Expr::UnitQuantity { unit, span }`, `Expr::Conversion { expr, target, span }`, `ConversionTarget::{Units(UnitExpr), Base}` plus exhaustive `span()`/helpers); lexer updates if needed for Unicode unit symbols (`Ω`, `µ`/`μ`, `Å`, `°C`/`°F`, `°`) while preserving Greek variable normalization and existing tokens (`TokenKind::Arrow` used by limits).
  - Create/modify parser: `src/mathlang/parser/units.rs`, `src/mathlang/parser/{mod,core,helpers}.rs` (quantity suffix only after numeric literals; unit-expression parser with implicit/`*` multiplication, `/`, parenthesized groups, integer/rational powers, `m2`/`s-1` adjacency shorthand, aliases/prefixes; `unit(...)` special form one unit argument; trailing `to` and `->` conversion with target unit expression/`base`/rejected `optimal`; collision rule preserving bare variables/constants/`5*m`; stop `to` only in conversion context; binders/reserved checks; positioned diagnostics/spans for malformed units, unknown units, missing/empty targets, `unit()` arg errors, `to optimal`, trailing operators); tests in `src/mathlang/parser/tests/units.rs` declared from `parser/tests/mod.rs`.
  - Modify: `src/mathlang/latex.rs` + `latex_tests.rs` (quantity/unit/conversion previews, unit exponents/negative powers/Unicode unit LaTeX, `unit(...)`/conversion arrow); `src/mathlang/sage.rs` + `sage_tests.rs` (lower Quantity -> `__localcas_quantity__(value, 'canonical unit')`, UnitQuantity -> `__localcas_unit__('canonical unit')`, Conversion -> `__localcas_convert__(expr, 'canonical target')` for units or `'base'`; precedence; add helper targets to reserved-target drift list); `src/mathlang/names.rs` + `names_tests.rs` (add `unit` to friendly functions/reserved/completions vocabulary; `to` remains contextual and not reserved unless needed); `src/mathlang/mod_tests.rs` compile/LaTeX/lowering integration tests.
- **Interfaces/decisions:**
  - AST canonical unit expression stores reduced rational exponents per canonical unit id (e.g. `m`, `kg`, `s`, `A`, `K`, `mol`, `cd`, derived ids, prefixed ids like `km`, `MeV`, `um`, `degC`, `degF`, `ohm`, `angstrom`); parser canonicalizes aliases/plural/Unicode/prefixes and lower-case/canonical symbol spellings; canonical lowering string is deterministic (e.g. `m`, `m/s^2`, `kg m/s^2`, `eV nm`) and passed as single-quoted ASCII worker argument (no user text injection; reject/escape unexpected characters). Worker canonical ids must match Rust vocabulary; add a drift test (e.g. worker protocol or Rust source check) covering canonical ids/key aliases.
  - Quantity suffix attaches only to numeric literals (`5 m`, `9.81 m/s^2`, `sin(90 deg)`, `100 km/h`), combining with following unit operators only while the next token is a valid unit atom/group; explicit `*` followed by non-unit/scalar ends the unit expression (`2 kg * 3 m` -> two quantities; `5 m * s` unit product unless parenthesized). Bare identifiers/constants remain variables/constants; `unit(...)` is the explicit escape (`phi * unit(m)`). Conversion `to` binds looser than arithmetic and applies at the end of the whole expression (standalone expressions and assignment RHS; `5 ft + 2 in to m` converts the sum); `->` conversion works where not consumed by limit/ODE shorthand; `to` is only treated as a conversion keyword after a complete expression when followed by a unit target token or `base`/`optimal`, so variables/functions named `to` elsewhere remain usable. `to optimal` parses and yields a positioned friendly diagnostic that `to optimal` is not implemented (suggest `to base`/explicit unit).
  - Unit expression syntax: implicit multiplication between unit atoms and `*`; `/` left-associative; `^`/adjacent exponent shorthand with integer or rational exponents (`m^2`, `s^-1`, `m2`, `s-1`, `m^(1/2)`); parentheses for grouping (`J/(kg K)`); Unicode `Ω` and `ohm` -> `ohm`, `Å`/`angstrom` -> `angstrom`, `µ`/`μ`/`u` micro prefix forms (`µm`, `μm`, `um`), `°` -> `deg`, `°C`/`degC`/`celsius` -> `degC`, `°F`/`degF`/`fahrenheit` -> `degF`. Unknown unit/malformed/empty target/unsupported constructs produce positioned diagnostics with hints; existing variable/Greek/prime/ODE/PDE/limit/Taylor/plot/vector/matrix/combinatorics/constants parsing must not regress.
  - LaTeX pinned conventions: quantity `value\,\unit` with `5 m` -> `5\,\mathrm{m}`, `9.81 m/s^2` -> `9.81\,\mathrm{m}/\mathrm{s}^{2}`, `kg m^2/s^2` -> `\mathrm{kg}\,\mathrm{m}^{2}/\mathrm{s}^{2}`, `unit(m)` -> `\mathrm{m}` (or `1\,\mathrm{m}` pinned consistently), conversion `5 m to ft` -> `5\,\mathrm{m} \to \mathrm{ft}`, `100 km/h -> m/s` -> `100\,\mathrm{km}/\mathrm{h} \to \mathrm{m}/\mathrm{s}`, `#hbar * #c to eV nm` conversion target latex `\mathrm{eV}\,\mathrm{nm}`; Unicode units use LaTeX commands (`\Omega`, `\mu\mathrm{m}`, `\mathring{\mathrm{A}}`/`\mathrm{\AA}`, `{}^\circ\mathrm{C}` pinned); exact tests pin all.
  - Parser tests matrix: acceptance forms/whitespace/prefix thrashing/nested parens/negative+rational powers/shorthand/Unicode/plural aliases/`to`/`->`/assignment RHS/`unit(...)`/symbolic constants separate from units/numeric literal collision (`5 m` vs `5*m`, bare `m`, `phi`, `gamma`, `i`/`I`, variables `s`, `G`, `C`, `K`); rejected forms with exact spans/messages (`5 m to`, `5 m to s` parses then worker error, `unit()`, `unit(m, s)`, `to optimal`, malformed `m^^2`, unexpected operators); unchanged existing parser/smoke tests. Full fast suite green.
- **Steps:**
  - [ ] **Step 1: RED tests.** Add AST/parser/LaTeX/lowering/names drift tests for quantities, unit expressions, conversions, Unicode/prefixes/shorthand, collision cases, exact diagnostics; run focused/fast `cargo test` → RED.
  - [ ] **Step 2: Implement unit vocabulary/AST/lexer/parser/LaTeX/lowering → GREEN.** Add module and exhaustive matches; canonical unit parsing/collision/error handling; update LaTeX/Sage lowering/previews/vocab; run focused + fast tests → GREEN (existing worker tests unaffected because existing lowering unchanged).
  - [ ] **Step 3: Full checks + commit.** Run `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo clippy --all-targets --features sage-tests -- -D warnings`, `cargo test`, and `CARGO_BUILD_JOBS=$(nproc) cargo test --features sage-tests` (existing tests should remain green; unit worker helpers arrive next task); commit `feat(mathlang): add unit-aware syntax and conversions` on `feat/units`; write `task-46-report.md`.

### Task 47: Worker unit engine, physical-constant units, formatting, and real-Sage integration (issue #48, part 2)

- **Goal:** Implement the worker-side offline unit catalog, quantity arithmetic/dimension validation, conversions, affine temperatures, unit-aware physical constants, `approx`/`N`, result formatting, and comprehensive real-Sage tests including updating #47 constant expectations for unit-bearing physical constants.
- **Files:**
  - Create: `src/sage/worker/29_units.py` between `28_constants.py` and `30_helpers.py`; register ordered part in `src/sage/interpreter.rs` `WORKER_SCRIPT` (update any script checksum/drift tests as needed).
  - Modify: `src/sage/worker/10_names.py` if needed for helper/target names (internal `__` reserved), `src/sage/worker/28_constants.py` (`_localcas_physical_constant__` returns exact rational value with runtime SciPy unit monomial; parse all SciPy `physical_constants` unit strings encountered; dimensionless entries stay scalar; missing-SciPy/errors unchanged), `src/sage/worker/30_helpers.py` (extend `_localcas_add__`/`_localcas_sub__` unit dimension validation/compatible normalization via functions in `29_units.py`, preserve matrix behavior), `src/sage/worker/50_eval.py` (register `__localcas_quantity__`, `__localcas_unit__`, `__localcas_convert__` in `_friendly_namespace()`; override friendly `N` with unit-aware wrapper delegating scalar behavior to Sage `N`; unit-aware `_format_value` text/LaTeX formatting and friendly function-dimension validation; friendly exceptions/survival), `src/sage/worker/60_main.py` if protocol handling needs anything; tests in `tests/worker_protocol/units.rs` declared in `tests/worker_protocol.rs`; modify `tests/worker_protocol/constants.rs` deliberately for unit-bearing `#name` outputs and add unit conversions, and existing protocol/examples tests only if required by deliberate behavior change.
- **Interfaces/decisions:**
  - Internal unit symbols are positive Sage symbolic variables keyed by canonical unit id (e.g. `__localcas_unit_m__`, `__localcas_unit_kg__`, `__localcas_unit_km__`, `__localcas_unit_degC__`), created with `SR.var(name, domain='positive')` (not `SR.symbol(..., positive=True)`); metadata table maps canonical id -> exact `QQ` factor to SI base, 7-dimension rational vector, optional affine offset/display text/LaTeX. Angle units are dimensionless exact factors (`rad=1`, `deg=pi/180`; `deg` factor symbolic `pi/180` exact Sage), so `sin(90 deg)` naturally evaluates to `1`. Prefixes expand to canonical prefixed ids or factor*base symbol with exact rational factor; catalog includes comprehensive SI/common physics units per spec, aliases/plurals/Unicode resolved consistently with Rust canonical ids, and SciPy unit-string tokens (`m s^-1`, `J Hz^-1`, `(GeV/c^2)^-2`, `E_h`, `C_90 mol^-1`, `lm W^-1`, `MeV/c`, `ohm`, `u`, etc.). No hardcoded SciPy numeric values; unit factor definitions are SI exact values/declared constants offline.
  - `__localcas_quantity__(value, unit)`: scalar value validation; builds `value * unit_monomial`; single affine `degC`/`degF` literal converts to Kelvin expression using offset (e.g. `25 °C` -> `298.15 K`); compound/affine mixes rejected friendly; non-scalar rejected. `__localcas_unit__(unit)`: returns quantity `1 * unit` with same validation/normalization. `__localcas_convert__(expr, target)`: validates target (unit expr or `base`), computes expression base magnitude/factor and target factor/dimensions; dimension mismatch friendly error names dimensions/value and `to` target; returns new scalar coefficient * target display unit monomial (or base SI symbols for `base`); affine target applies offset (e.g. `25 °C to °F` -> `77 °F` base internally 298.15 K -> 77); symbolic coefficients allowed (`x m to ft` keeps symbolic scalar times ft). Conversion of incompatible/empty/non-scalar gives friendly `ValueError` without killing worker.
  - Arithmetic semantics: `*`/`/` via Sage symbolic units; `+`/`-` helper validates dimensions recursively, rejects mixed dimensionless/unitful or incompatible dimensions with friendly error, normalizes compatible quantities to base SI symbols (preserve direct base; normalized additions display base SI units), preserves matrix add/sub behavior; `sqrt`/powers work via Sage positive unit symbols (`sqrt(9 m^2)` -> `3 m`, rational powers supported); transcendental functions (`exp`, `log`, `ln`, trig) and unitful arguments validated as dimensionless where applicable (trig accepts dimensionless angle units; `exp(2 m)`/`ln(2 m)` friendly error; formatter decomposition raises friendly error if units remain inside functions). Assignment (`d = 5 m`, later `d to ft`), replay, cancellation, worker survival, Python/Sage namespace behavior preserved; expressions containing unit symbols are kept out of user-visible Sage variable autovar pollution.
  - Physical constants: `#c` returns value with unit `m/s`, `#hbar` with `s J`, `#k_B` with `J/K`, `#m_e` with `kg`, etc. (unitless `#alpha`, `#eV`? `eV` is energy unit, `#eV` value has unit `J` per SciPy `electron volt` unit `J`; dimensionless constants like `#alpha` scalar). Existing #47 tests in `constants.rs` must be updated deliberately to expect unit-bearing text/latex/approx/simplify/replay (e.g. `#c` text includes `299792458` and `m/s`; `approx(#c,12)` preserves units; `int #c dx`/`solve`/`plot #alpha` behavior checked) and add `#hbar * #c to eV nm`, `#k_B * 300 K to eV`; no regression in aliases/slugs/missing SciPy/catalog tests.
  - Formatting: decompose unitful expression recursively into scalar coefficient and canonical unit exponent map; combine homogeneous symbolic sums; reject unitful nonlinear function operands friendly. Text formatting: exact rational terminating decimal when finite (trim trailing zeros; scientific notation when magnitude >= 1e6 or < 1e-4, e.g. `1.602176634e-19`), repeating rationals rounded to 10 significant digits (e.g. `16.40419948`, `27.77777778`), symbolic coefficients via existing `str`/LaTeX; unit product sorted deterministically (e.g. `kg m/s^2`, `km/h`, `eV nm`), `^` integer exponents, rational exponents `^{p/q}`; text `coeff unit`. LaTeX: coefficient latex (scientific `a \times 10^{n}`) + `\,` + unit latex atoms (`\mathrm{...}`, `\Omega`, `\mu\mathrm{m}`, degree/angstrom/ohm/°C/°F mappings), positive exponents as `\mathrm{s}^{2}`, denominator `/`, e.g. `16.40419948\,\mathrm{ft}`, `5\,\mathrm{m}`, `\mathrm{m}/\mathrm{s}^{2}`, `19.62\,\mathrm{N}`, `1.602176634 \times 10^{-19}\,\mathrm{J}`, `77\,{}^\circ\mathrm{F}` (pin exact strings in tests). `approx`/`N` wrapper: scalar behavior identical to existing `N`; unitful extracts numeric coefficient, approximates with requested digits via Sage `N`, reattaches unit monomial; works for symbolic coefficient/units.
  - Tests in `tests/worker_protocol/units.rs`: all acceptance examples with numeric coefficient assertions (`5 m to ft` ≈16.4042 ft, `5 ft + 2 in to m`=1.5748 m, `50 mph to km/h`≈80.4672 km/h, `100 km/h -> m/s`≈27.7778 m/s, `9.81 m/s^2 * 2 kg to N`=19.62 N, `1 eV to J`=1.602176634e-19 J, `25 °C to °F`=77 °F, `1 kWh to MJ`=3.6 MJ); prefixes/aliases/Unicode/shorthand/powers/compound/parentheses/`to base`/`unit(...)`/`phi * unit(m)`/`2 pi unit(m)`; `sqrt(9 m^2)`=`3 m`, `sin(90 deg)`=1, `exp(2 m)`/`ln(2 m)` errors; `5 m + 2 s`, `5 m to s`, unknown unit/malformed errors friendly + worker survival; exact/terminating/repeating formatting text+latex; `approx`/`N` with units; assignments/replay/raw Sage untouched; `#hbar * #c to eV nm`, `#k_B * 300 K to eV`; symbolic constant/expression composition; full existing regressions. Also run all updated constants tests.
- **Steps:**
  - [ ] **Step 1: RED tests.** Add worker protocol `units.rs` acceptance/error/formatting/calculus/replay tests and update #47 constants tests for unitful physical constants/conversions; run targeted worker tests (`cargo test --test worker_protocol --features sage-tests units` and `... constants`) → RED.
  - [ ] **Step 2: Implement worker unit engine/constants integration/formatting/approx → GREEN.** Add `29_units.py`, register helper names/part, update `28_constants.py`/`30_helpers.py`/`50_eval.py`; iterate focused worker tests until GREEN; keep Rust parser/lowering consistent with worker canonical ids.
  - [ ] **Step 3: Full verification + commit.** Run `cargo fmt --all -- --check`, clippy default + `--features sage-tests`, fast `cargo test`, full `CARGO_BUILD_JOBS=$(nproc) cargo test --features sage-tests`; manually probe a representative set through worker if helpful; commit `feat(worker): evaluate and format units` on `feat/units`; write `task-47-report.md` with TDD evidence/tests/concerns.

### Task 48: Units Help entry, curated examples, completions/context, README docs, and integration verification (issue #48, part 3)

- **Goal:** Document units thoroughly as an offline first-class feature, add curated examples/help/completions/context, update README and drift tests, and finish branch verification.
- **Files:**
  - Modify: `src/help/registry.rs` (new `units` HelpEntry title `Units and conversions`, category `Physics`/`Reference`, summary, 4 max syntax lines, up to 12 compilable examples, sage_equivalent explaining helper lowering, detailed note covering collision rule/`unit(...)`/`to`+`->`/`to base`/`to optimal` deferred/prefixes/catalog highlights/compound powers/shorthand/Unicode/angle+affine temp/formatting/approx/errors/Sage constants+`#name`/offline provenance; add `unit` and any new friendly names to `FUNCTIONS`, ensure constants/distributions/statmech/combinatorics entries remain accurate); `src/help/tests.rs` (`REQUIRED_KEYS` add `units`, examples cap 12, registry compile/drift/context/completion tests, README units needle test); `src/help/context.rs` (construct_key `unit` -> `units`, context detection for unit suffix/`to`/`->`/unit tokens, completions include `unit`/common unit keywords if design supports cleanly; preserve existing context behavior); `src/help/examples.rs` + `examples_tests.rs` (curated units examples across Physics/Algebra demonstrating conversions, constants, `phi * unit(m)`, `sqrt(9 m^2)`, `sin(90 deg)`, etc.; all compile and coverage tests updated); `src/help/registry.rs`/formulas catalog if unit conversion/statmech formula entries fit existing JSON schema cleanly (add a small number of physics/unit examples only if all rasterization/catalog tests pass).
  - Modify: `README.md` (cheat-sheet table add Units & conversions row; Details worth knowing section for suffixes/collision/prefixes/catalog/compound powers/Unicode/affine temperature/formatting/`to`/`->`/`to base`/`unit(...)`/physical constants composition/errors/offline; examples browser feature list mentions units; preserve every existing README needle and add new `readme_documents_units_and_conversions` test needles); optionally `packaging`/release notes if needed (none expected; no new deps/network).
  - Tests: help registry examples compile in fast suite; README needles; context/completions drift; curated examples tests; no UI feature code expected (units are calculator syntax/results); update tour/help only if tests/docs require; full local checks including shell tests if packaging untouched not needed.
- **Interfaces/decisions:**
  - Help entry examples must compile with parser and include all acceptance highlights (e.g. `5 m to ft`, `50 mph -> km/h`, `5 ft + 2 in to m`, `9.81 m/s^2 * 2 kg to N`, `1 eV to J`, `25 °C to °F`, `1 kWh to MJ`, `sqrt(9 m^2)`, `sin(90 deg)`, `#hbar * #c to eV nm`, `#k_B * 300 K to eV`, `phi * unit(m)`), within the 12-example cap; text note explicitly states collision rule, default SI base display, `to optimal` not supported, affine conversion semantics, exact/approx formatting, and offline physical catalog provenance (SI exact definitions/CODATA via `#name` SciPy runtime).
  - Help panel/browser Expose units entry offline; `unit` reserved/completable; context key `units` triggers when input contains unit suffixes/conversion/`unit(...)` (at minimum for `unit` calls/unit tokens; pinned tests). README keeps public-release/license/existing feature docs and adds clear units documentation; formulas catalog additions optional if clean.
  - Tests: `REQUIRED_KEYS`/all entries count/drift tests, every help example compiles and appears clickable, curated examples compile, README needle tests for units content, context/completions tests for `unit` and unit syntax, existing parser/worker tests unaffected; run fast `cargo test`, focused help tests, full checks, and report manual UI smoke status honestly.
- **Steps:**
  - [ ] **Step 1: RED docs/help tests.** Add required keys/cap/registry/context/completion/curated/README tests for units; run fast `cargo test` → RED.
  - [ ] **Step 2: Write help/README/examples → GREEN.** Add `units` registry entry/examples, vocabulary/context/completions updates, curated examples (and optional formula entries), README units documentation preserving existing needles; run focused/fast tests → GREEN.
  - [ ] **Step 3: Full verification + commit.** Run `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo clippy --all-targets --features sage-tests -- -D warnings`, `CARGO_BUILD_JOBS=$(nproc) cargo test --features sage-tests`, shell tests if applicable; report manual GUI smoke limitation; commit `docs(help): document units and conversions` on `feat/units`; write `task-48-report.md` with evidence/tests/concerns.


### Task 49: Step-by-step integration steps via SymPy manualintegrate

- **Goal:** Add `steps(int ...)` walkthrough syntax that renders SymPy `manualintegrate` rule trees as friendly step-by-step text and LaTeX, documenting and testing it end-to-end without changing existing integration behavior.
- **Files:**
  - Create: `src/sage/worker/45_integration_steps.py` ordered between `40_special.py` and `50_eval.py` in `src/sage/interpreter.rs` `WORKER_SCRIPT`; `tests/worker_protocol/integration_steps.rs` declared in `tests/worker_protocol.rs`; `src/mathlang/parser/tests/integration_steps.rs` declared in `src/mathlang/parser/tests/mod.rs`.
  - Modify: `src/mathlang/names.rs` + `names_tests.rs` (`steps` friendly/reserved vocabulary, helper target drift); `src/mathlang/mod.rs` (`integration_steps_input` helper), `src/app/{result_card,rail,desk,input}.rs` + tests (Show steps result action, click propagation, app pending-entry submission preserving editor input); `src/mathlang/parser/helpers.rs` (`command_arity("steps")` 1 arg signature `steps(int f dx)` + exports if needed), `src/mathlang/parser/core.rs` (`steps` call validation: exactly one `Expr::Integral` argument, positioned friendly diagnostics for wrong/non-integral/nested forms), `src/mathlang/parser/tests/`; `src/mathlang/latex.rs`/`latex_tests.rs` preview for `steps(...)` (generic call preview pin unless special-cased); `src/mathlang/sage.rs`/`sage_tests.rs` special `call_to_sage("steps", ...)` lowering integral args including definite bounds/var mapping, add `__localcas_integration_steps__` reserved target drift list; `src/mathlang/mod_tests.rs` compile acceptance; `src/sage/worker/50_eval.py` register helper in `_friendly_namespace()` and special-case `_LocalcasIntegrationSteps` in `_format_value`; worker `60_main.py` only if needed; help registry/context/examples/tests + README as below.
- **Interfaces/decisions:**
  - Syntax exactly `steps(int <integrand> d<var>)`, `steps(int <integrand> d<var>, <var>=<lower>..<upper>)`, `steps(int <lower>..<upper> <integrand> d<var>)` (all existing `Expr::Integral` parser forms), requiring one `Expr::Integral` argument. Parse `steps` through generic call parsing with arity 1 and custom argument validation; no new AST node (reuse `Expr::Call { name: "steps", args: [Integral] }`). `steps` is reserved via FRIENDLY_FUNCTIONS/help/context (`construct_key("steps") -> "int"`), and no other call form is accepted.
  - Lowering: `__localcas_integration_steps__(<integrand sage>, '<ident_to_sage var>', <lower or None>, <upper or None>)`; indefinite uses `None`, definite both bounds; integrand/var mapping via existing `expr_to_sage_ctx`/`ident_to_sage`. LaTeX preview pinned (document exact generic `\operatorname{steps}\left(\int ...\right)` from existing call renderer unless special-cased; tests pin actual exact string).
  - Worker: lazy `from sympy.integrals.manualintegrate import integral_steps` (and `manualintegrate` as fallback) inside helper; convert Sage integrand/variable via existing `_localcas_sympy...` utilities or `sympy.sympify` with safe symbol mapping; reject unit-bearing/internal unit symbols and non-scalars friendly. Walk rule tree: choose first viable `AlternativeRule` alternative; reject `DontKnowRule`/failures with friendly `ValueError` ("steps(...) could not find ...; try int(...) or simplify"); collect bounded ordered steps (cap e.g. 20 nodes/depth 6) with human-readable rule labels and details: `ConstantRule` constant rule, `ConstantTimesRule` pull out constant, `AddRule` split sum, `PowerRule` power rule, `ReciprocalRule` reciprocal rule, trig/exp/arctan/erf rules, `URule` substitution `u = ...`, `RewriteRule` rewrite as ..., `PartsRule`/`CyclicPartsRule` integration by parts (`u=..., dv=...`), fallback humanized class name; each step displays its sub-integrand and `rule.eval()` intermediate antiderivative; replace internal `_u` symbol display with `u` where practical. Indefinite final result = top-level rule.eval()/manualintegrate + `C`; definite final result evaluates antiderivative at bounds via SymPy substitution/limit with simplification, friendly error for divergent/un-evaluable bounds; include evaluation step. Format via existing `_localcas_sympy_to_sage` + unit formatting helpers. `_LocalcasIntegrationSteps` returns `to_latex()` (valid `\begin{aligned}...\end{aligned}` with escaped descriptions and typeset equations; final result line) and `__str__()` multi-line readable plain text; result dictionary `latex`/`text` populated by `_format_value`; helper registered in `_friendly_namespace`; worker errors polite and survival guaranteed.
  - Tests: parser accept/reject matrix with exact spans/messages (indefinite/definite/comma/bounds/whitespace/Greek, wrong arity, `steps(x^2)`, `steps(sin(x))`, `steps(int x dx, int y dy)`, `steps(steps(int x dx))`, malformed), exact lowering strings/latex preview/names/reserved target tests; real-Sage worker tests in `tests/worker_protocol/integration_steps.rs` for power/trig/reciprocal/parts/substitution/rewrite/cyclic/arctan/erf/definite/numeric bounds/symbolic bounds, text and latex content (multi-line/aligned, step labels, final result), replay/assignments/worker survival after unsupported/error/unit-bearing inputs, `steps(int x^2 dx)` contains `x^3/3` and `+ C`, definite `steps(int 0..1 x^2 dx)` result `1/3`, `steps(int 1/x dx)` contains `log`; existing tests green.
  - Show steps UI: add a `Show steps` button to `result_card::outcome_view`'s shared action row for completed successful Value results of bare top-level integral expressions (via `mathlang::integration_steps_input(input)` returning wrapped `steps(<trimmed input>)` or `None`); hide it for non-integrals, inputs already `steps(...)`, pending/cancelled/plot/raw/error entries. Wire the click request out of `outcome_view`/`result_card` through Rail `entry_card` and Desk `result_card` to a `LocalCasApp` submission method that reuses the normal compile/pending/bridge path for a new selected history entry without clearing/replacing the editor input, so worker errors land on that entry and the worker survives; add helper/UI/app tests (Rail and Desk click simulation, pending entry input/sage/kind/selection, editor input preserved, hidden cases).
  - Docs/help: extend `int` HelpEntry syntax with `steps(int ...)` line(s), examples adding `steps(int x^2 dx)` and a definite/parts example within existing 5-example cap (update cap if needed), summary/note explaining manualintegrate walkthrough, limitations/friendly errors, typesetting, Copy Sage lowering; add `steps` to `registry::FUNCTIONS` (reserved), `construct_key` -> `int`, context/completions tests; add curated integration-steps examples (`src/help/examples.rs`, `examples_tests.rs`); README integral/cheat-sheet/details + a `steps(...)` example preserving all existing needles and add a README test needle; update `src/help/tests.rs` pinned expectations accordingly.
  - Full checks: `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo clippy --all-targets --features sage-tests -- -D warnings`, fast `cargo test`, full `CARGO_BUILD_JOBS=$(nproc) cargo test --features sage-tests`; manual GUI smoke documented honestly (headless limitation acceptable).
- **Steps:**
  - [ ] **Step 1: RED tests.** Add parser/lowering/latex/names tests and real-Sage worker tests in `tests/worker_protocol/integration_steps.rs` plus help/README tests; run targeted tests (`cargo test --features sage-tests integration_steps` / `cargo test integration_steps`) -> RED.
  - [ ] **Step 2: Implement parser/lowering/worker -> GREEN.** Add `steps` arity/validation, lowering/LaTeX, worker part/helper/formatter, helper registration; iterate targeted tests until GREEN including error/survival/replay.
  - [ ] **Step 3: Help/examples/README -> GREEN.** Extend `int` help entry, registry FUNCTIONS/context/completions, curated examples, README docs/needles; run focused/fast help tests -> GREEN.
  - [ ] **Step 3b: Show steps UI -> GREEN.** Add `integration_steps_input` helper and unit tests; add `Show steps` button and click propagation through Rail/Desk to app submission preserving editor input; simulate clicks in app tests and cover hidden cases; update help/README/spec/plan wording and tests -> GREEN.
  - [ ] **Step 4: Full verification + commit.** Run full checks above; commit `feat(mathlang): add step-by-step integration walkthrough` (or logical commits) on branch; write `task-49-report.md` with TDD RED/GREEN evidence, test summary, concerns, report path.

### Task 50: Textbook-style typesetting polish for physical constants and multiplication (issue #65)

- **Goal:** Remove `#` from typeset physical constants, map common constants/aliases to conventional LaTeX symbols with readable slug fallback, keep explicit `*` as `\cdot` and implicit multiplication clean, and update catalog/tests/docs.
- **Files:**
  - Modify: `src/mathlang/latex.rs` (add `pub fn physical_constant_latex(name: &str) -> String` with conventional symbol/alias mappings and readable `\mathrm{...}` fallback escaping underscores; use it in `Expr::PhysicalConstant` instead of `format!("\\#{}", ident_to_latex(name))`; keep `identifier_latex` for any other callers), `src/constants/mod.rs` (`CatalogConstant` SciPy `latex` uses `physical_constant_latex(&entry.name)` instead of `\#` + `identifier_latex`), optionally `src/mathlang/latex.rs` tests for explicit/implicit multiplication.
  - Modify tests: `src/mathlang/latex_tests.rs` (update lines ~747-758 physical constant expectations, add conventional aliases/slug fallback and explicit `*` vs implicit tests), `src/mathlang/mod_tests.rs` (update `#` preview pins ~273,934-954), `src/constants/tests.rs` (update SciPy latex pins and add alias/fallback assertions), `src/app/browser/tests.rs` (update fixture `light_copy.latex` and any `\#` expectations), plus any other `\#` test pins found by `rg -n '\\#' src tests`.
  - Modify docs if needed: `README.md`, `src/help/registry.rs`, `src/help/tests.rs` only where preview wording says `\#`/typeset `#`; preserve all `#name` input syntax needles and existing feature docs.
- **Interfaces/decisions:**
  - Pinned conventional mappings: `c`/`speed_of_light` -> `c`; `hbar` -> `\hbar`; `mu_0` -> `\mu_{0}`; `epsilon_0` -> `\epsilon_{0}`; `h`/`Planck` -> `h`; `G`/`gravitational_constant` -> `G`; `g` -> `g`; `e`/`elementary_charge` -> `e`; `eV`/`electron_volt` -> `\mathrm{eV}`; `R`/`gas_constant` -> `R`; `alpha`/`fine_structure` -> `\alpha`; `N_A`/`Avogadro` -> `N_{A}`; `k`/`Boltzmann`/`k_B` -> `k_{B}`; `sigma`/`Stefan_Boltzmann` -> `\sigma`; `m_e`/`electron_mass` -> `m_{e}`; `m_p`/`proton_mass` -> `m_{p}`; `m_n`/`neutron_mass` -> `m_{n}`; `u`/`atomic_mass` -> `u`; `Rydberg` -> `R_{\infty}`; `Wien` -> `\mathrm{Wien}`. Any other valid slug aliases -> readable `\mathrm{...}` with `_` escaped as `\_` (no `#`, no raw unescaped underscores).
  - No change to raw `#name` input lexer/parser/lowering/worker evaluation; raw `sage:` untouched; no new deps; worker result LaTeX untouched (no global `\,` -> `\cdot` change). Explicit `*` preview must remain `\cdot`; implicit multiplication stays juxtaposition.
- **Steps:**
  - [ ] **Step 1: RED tests.** Update/add preview/catalog/browser tests for no-`#` symbols, alias mapping, slug fallback, explicit `*` `\cdot` vs implicit multiplication; run `cargo test` focused/fast -> RED.
  - [ ] **Step 2: Implement + GREEN.** Add `physical_constant_latex`, wire preview and catalog, update call sites/tests/docs; run `cargo test` focused/fast -> GREEN.
  - [ ] **Step 3: Full verification + commit.** Run `cargo fmt --all -- --check`, clippy default + `--features sage-tests`, fast `cargo test`, `CARGO_BUILD_JOBS=$(nproc) cargo test --features sage-tests`, `rg -n '\\#' src tests` sweep; commit `feat(typeset): polish constants and multiplication previews` on `feat/typesetting`; write report with evidence/concerns.


### Task 51: Typeset constant values in the Constants detail browser (issue #63)

- **Goal:** Show a typeset value (with units) in the right-hand detail preview of the Constants tab instead of the typeset constant symbol, while keeping symbol metadata and Copy LaTeX unchanged.
- **Files:**
  - Modify: `src/constants/mod.rs` (add a pure helper/method such as `CatalogConstant::value_latex(&self) -> String` or reusable `constant_value_latex(value: &str, units: Option<&str>) -> String`; format numeric/Sage approximation values, scientific notation, `i`/`infinity` specials, and safely convert raw SciPy unit strings to LaTeX superscripts/subscripts/escaped text), `src/mathlang/latex.rs` if shared LaTeX escaping helper belongs there, `src/app/browser/constants.rs` (detail preview calls the value-LaTeX helper instead of `constant.latex`; keep field list/Copy LaTeX/Copy name/value/units/Sage/Python/Insert untouched), `src/app/browser/tests.rs` (update expected preview LaTeX request for fixture constants), `src/constants/tests.rs` (pin value formatting cases), `README.md`/`src/help/registry.rs`/`src/help/tests.rs` only if a small note about the value preview is useful.
- **Interfaces/decisions:**
  - Value formatting rules: trim trailing `.0` from numeric strings (`299792458.0` -> `299792458`); convert `e` scientific notation to `mantissa \times 10^{exp}`; preserve significant digits from the runtime `value`; static Sage decimal approximations ending with `...` render the digits followed by `\ldots`; special values `i` -> `\mathrm{i}` and `infinity` -> `\infty`; dimensions absent -> value only; units appended with `\,` and converted safely (for example `m s^-1` -> `\mathrm{m}\,\mathrm{s}^{-1}`, `J Hz^-1` -> `\mathrm{J}\,\mathrm{Hz}^{-1}`, `(GeV/c^2)^-2` handled without raw braces/LaTeX injection, `C_90` -> `\mathrm{C}_{90}`, `ohm` -> `\Omega`, `degC`/`degF` handled consistently with unit LaTeX, unknown tokens escaped as `\mathrm{...}` with escaped underscores). Unknown/malformed unit strings must never panic or emit raw user text.
  - The typeset symbol `constant.latex` remains the source for the LaTeX field and Copy LaTeX; preview value must not change Sage/Python/copy payloads or Insert behavior.
  - Tests: pure formatting tests for every static Sage constant value and representative SciPy values/units (dimensionless, scientific, compound/derived, underscore-containing units); browser detail test asserts the preview renderer receives/typesets value LaTeX rather than symbol `\pi`/symbol name.
- **Steps:**
  - [ ] **Step 1: RED tests.** Add constants `value_latex` formatting tests and browser preview assertions in `src/constants/tests.rs` and `src/app/browser/tests.rs`; run fast `cargo test` -> RED.
  - [ ] **Step 2: Implement + GREEN.** Add value-LaTeX helper, wire detail preview, update docs/tests; run focused/fast tests -> GREEN.
  - [ ] **Step 3: Full checks + commit.** Run `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo clippy --all-targets --features sage-tests -- -D warnings`, `cargo test`, `CARGO_BUILD_JOBS=$(nproc) cargo test --features sage-tests`; commit `fix(app): typeset constant values in Constants detail`; write report.

### Task 52: Use built-in constants in curated examples and docs (issue #64)

- **Goal:** Replace hardcoded numerical physical constants in curated Examples-browser entries (and corresponding Help/README showcase input strings) with built-in constants `#g`, `#h`, `#m_e`, `#c` and runtime SciPy slug built-ins (`#fermi_coupling_constant`, `#rydberg_constant_times_hc_in_ev`) where semantically equivalent.
- **Files:**
  - Modify: `src/help/examples.rs` (update curated examples and descriptions: `physics-kinematics` -> `1/2*#g*(3 s)^2 to m`, `physics-pendulum` -> `2*pi*sqrt(2 m/#g)`, `unit-force-newton` -> `#g * 2 kg to N` (or keep units acceptance if explicitly documented; prefer built-in constants with description updated), `hep-relativistic-energy` -> `#m_e * #c^2 / sqrt(1 - 0.6^2)`, `hep-compton-shift` -> `#h / (#m_e * #c) * (1 - cos(pi/3))`, `hep-higgs-vev` -> `1/sqrt(sqrt(2)*#fermi_coupling_constant)`, `hep-rydberg-transition` -> `#rydberg_constant_times_hc_in_ev*(1/2^2 - 1/3^2)`; audit other curated inputs for hardcoded physical constants such as 9.81/299792458/6.62607015/9.1093837/1.1663787/13.6), `src/help/registry.rs` examples containing hardcoded `9.81` (update units entry example and note if needed), `README.md` matching showcase examples/needle text updated consistently (preserve all other feature docs and needles; explain these examples use built-in constants), `src/help/examples_tests.rs`, `src/help/tests.rs`, `src/formulas/tests.rs` or other tests pinning old strings updated deliberately; add/augment curated example test asserting the updated inputs are present and compile and that no curated physics example uses the hardcoded stale constants (`9.1093837`, `6.62607015`, `299792458`, `9.81`, `1.1663787`, `13.6`) where a built-in exists.
  - Optionally update formula-library `friend_example` strings only where the built-in constant keeps dimensions/semantics valid (do not change dimensionless illustrative formula examples that would become incompatible quantities; preserve formula invariants/tests).
- **Interfaces/decisions:**
  - Result semantics: `#g` is standard acceleration of gravity with units `m s^-2`, so `#g * 2 kg to N` yields newtons, `1/2*#g*(3 s)^2 to m` yields meters, and `2*pi*sqrt(2 m/#g)` yields seconds; `#m_e`, `#h`, `#c` have SI units so relativistic energy yields joules and Compton shift meters; `#fermi_coupling_constant` yields GeV for the Higgs vev and `#rydberg_constant_times_hc_in_ev` yields eV for the hydrogen transition. Descriptions/README credit built-in constants (`#g`, `#m_e`, `#c`, `#h`, `#fermi_coupling_constant`, `#rydberg_constant_times_hc_in_ev`).
  - All curated examples must still compile via existing `every_example_compiles_through_mathlang`; no sample should rely on a dependently typed mismatch. Keep existing HEP numeric expectation tests passing or update them deliberately if input semantics changed (energy value same in SI units).
  - Do not modify weather/math constants unrelated to #64; scope changes to examples/docs/tests.
- **Steps:**
  - [ ] **Step 1: RED tests.** Update curated example expectations/docs needles to use built-in constants and add compile/presence tests; run fast `cargo test` -> RED.
  - [ ] **Step 2: Implement + GREEN.** Update `examples.rs`, registry/README strings and tests; run focused/fast tests; optionally run worker HEP/unit checks -> GREEN.
  - [ ] **Step 3: Full checks + commit.** Run fmt, clippy default + `--features sage-tests`, fast `cargo test`, full `CARGO_BUILD_JOBS=$(nproc) cargo test --features sage-tests`; commit `docs(examples): use built-in constants in physics examples`; write report.

### Task 53: Guided-tour callout settling repaint (user-reported animation bug)

- **Goal:** The guided-tour callout expands/repositions automatically on start and step changes without requiring mouse movement, while stopping repaint requests once settled.
- **Files:**
  - Modify: `src/app/tour/overlay.rs` (in `tour_overlay_ui`, after measuring `callout_response.response.rect.size()`, compare it against the size used for layout; if measured is positive and differs beyond a small epsilon, store it and call `ctx.request_repaint()`; leave `changed_state()` repaint behavior and backdrop/click-through unchanged), `src/app/tour/tests.rs` (add regression tests using `ctx.run_ui` frames with no input events: a frame where measured size changes requests repaint and updates stored size; a subsequent frame with stable size does not request repaint due to size, and callout geometry/position reflects updated size; existing click repaint and backdrop tests remain).
- **Interfaces/decisions:**
  - No new animation timers/constants beyond size-change epsilon; `tour_callout_size` remains the shared measured-size state. `start_tour`/step changes already reset/invalidate layout as needed; fix must work within the existing two-pass egui area sizing.
  - Avoid repaint loops: stable measured size must not call `ctx.request_repaint()`.
  - Tests may use a tiny headless `Context` harness; assert `ctx.requested_repaint_last_pass()` reflects the size-change request on the relevant frame and that no request occurs once stable.
- **Steps:**
  - [ ] **Step 1: RED test.** Add no-input frame regression test in `src/app/tour/tests.rs` that fails before fix because size change does not request repaint; run focused `cargo test` -> RED.
  - [ ] **Step 2: Fix + GREEN.** Add change detection/repaint in `overlay.rs`; run focused/fast tests -> GREEN.
  - [ ] **Step 3: Full checks + commit.** Run fmt, clippy default + `--features sage-tests`, fast `cargo test`, full `CARGO_BUILD_JOBS=$(nproc) cargo test --features sage-tests`; commit `fix(tour): repaint when callout size settles`; write report; manual GUI smoke noted (headless environment).

### Task 54: Top-level `==` equation auto-solve shorthand (issue #39, part 1)

- **Goal:** Make a top-level `==` equation auto-solve for its single unknown while preserving assignment `=`, `solve(...)`, systems, ODE/PDE shorthand and declared constants.
- **Files:**
  - Modify: `src/mathlang/parser/{mod.rs,core.rs,helpers.rs,ode.rs,pde.rs}` (top-level `==` routing after PDE/ODE detection; refine ODE trigger to prime-bearing top-level syntax only; `parse_maybe_equation` treats both `Equals` and `DoubleEquals`; positioned diagnostics for bare/malformed/mixed/extra equation operators and leftover `==`), `src/mathlang/parser/tests/` (new `equations.rs` or extend core tests + `mod.rs` declaration) for AST/span/diagnostic matrix, `src/mathlang/{sage_tests.rs,latex_tests.rs,mod_tests.rs}` for lowering/preview/compile results, `src/sage/worker/20_validation.py` (`_localcas_solve_auto` excludes `_SYMBOLIC_CONSTANTS` in addition to unit variables and suggests explicit solve/system forms in its friendly error), `tests/worker_protocol.rs` + new `tests/worker_protocol/equations.rs` (or extend `core.rs`), `src/help/registry.rs` solve/quick-start examples, `README.md` solve/cheat-sheet details, corresponding tests in `src/help/tests.rs`/`src/help/examples_tests.rs` as needed.
- **Interfaces/decisions:**
  - Top-level `==` parses to the canonical single-argument solve expression `Expr::Call { name: "solve", args: [Expr::Equation { lhs, rhs, span }], span }`; no new AST/Calculation variant. Source text stays `CompiledCalculation.input`; preview uses normal solve-call LaTeX (`\operatorname{solve}\left(...\right)`); lowering is `__localcas_solve_auto__(lhs==rhs)`; existing solve result/Copy Sage/worker behavior applies.
  - `=` remains assignment/constant declaration; `solve(...)`/`nsolve`/`find_root`/transforms equation arguments accept both `=` and `==` through `parse_maybe_equation` (with `=` existing behavior unchanged). `solve(x^2 == -1, x)`, `solve([x + y == 3, x - y == 1], [x, y])`, and top-level `x^2 == -1` all work.
  - `has_top_level_ode_syntax` must not route ordinary `==` equations to ODE parsing; ODE shorthand with prime (`y' == ...`, `y'' + ... == ...`, initial conditions) and PDE suffix shorthand (`u_t == ...`) keep priority. Leftover diagnostics distinguish `=` assignment hint vs `==` top-level equation hint vs extra equation operators.
  - Worker auto-solve uses effective free variables (excluding unit variables and declared `_SYMBOLIC_CONSTANTS`); zero or multiple unknowns return friendly ValueErrors mentioning found variables and `solve(equation, x)` / `solve([equations], [variables])`; worker survives. Acceptance: `x^2 == -1` solves to complex roots `x = -i, i` (or existing complex typesetting equivalent pinned in tests), `x^2 - 5x + 6 == 0` -> `x = 2, 3`, `a = const` + `x^2 == a` solves for x, `a = 5` still assignment, multi/zero unknown friendly errors.
- **Steps:**
  - [ ] **Step 1: RED tests.** Add parser/span/diagnostic/lowering/preview/compile tests and real-Sage worker tests for acceptance/errors/constants/replay/survival; update help/README assertions; run focused/fast tests -> RED.
  - [ ] **Step 2: Implement parser/lowering/worker/help/docs -> GREEN.** Implement routing/equation parser/worker filter/errors, solve/help/README docs; run focused/fast tests and targeted real-Sage `cargo test --features sage-tests --test worker_protocol equations` -> GREEN.
  - [ ] **Step 3: Full checks + commit.** Run fmt, clippy default + `--features sage-tests`, fast `cargo test`, full `CARGO_BUILD_JOBS=$(nproc) cargo test --features sage-tests`; commit `feat(mathlang): add top-level equation auto-solve shorthand`; write `task-54-report.md`.

### Task 55: MATLAB-style semicolon matrices and column vectors (issue #39, part 2)

- **Goal:** Support `[1;2;3]`, `[1,2;3,4]`, and `[1,0,0;0,1,0;0,0,1]` matrix row syntax inside single brackets while preserving existing vector (`[1,2,3]`) and nested matrix (`[[...]]`) syntax and operations.
- **Files:**
  - Modify: `src/mathlang/parser/literals.rs` (parse semicolon rows in single-bracket literal when top-level `;` present; produce `Expr::Matrix`; preserve existing `parse_vector`/`parse_matrix_literal` behavior for non-semicolon/nested forms), `src/mathlang/parser/helpers.rs` diagnostics (`unexpected_semicolon_diagnostic` mentions matrix rows and binomial shortcut), `src/mathlang/parser/tests/vectors_matrices.rs` or new `matrix_semicolon.rs` (+ tests mod declaration), `src/mathlang/{latex_tests.rs,sage_tests.rs,mod_tests.rs}` for exact preview/lowering/compile, `tests/worker_protocol/matrices.rs` (shape-aware ops/systems/eigen/det/inverse for semicolon literals), help `src/help/registry.rs` matrix/vector entries and README matrix docs + help tests/needles.
- **Interfaces/decisions:**
  - Single-bracket grammar: semicolons at top level of `[...]` split rows; commas separate entries in each row. `[1;2;3]` -> `Expr::Matrix { rows: [[1],[2],[3]] }` (3x1); `[1,2;3,4]` -> 2x2; `[1,2,3]` remains `Expr::Vector`; nested `[[1,2],[3,4]]` unchanged; single-column matrix operations use existing worker matrix helpers. Semicolon inside `(...)` still binomial `(n;k)`; `(5; 2)` and `[1; 2]` coexist.
  - Positioned friendly diagnostics: empty row/leading/trailing/double semicolon (`[;1]`, `[1;]`, `[1;;2]`), empty entries (`[1,,2]`, `[,1;2,3]`), ragged rows (reuse/adapt equal-length message with row numbers/spans), non-scalar entries (nested vectors/matrices reuse existing scalar-entries message). No silent fallback to vector/other parse.
  - Existing lowering/preview for `Expr::Matrix` (`matrix(SR, [[...], ...])`, `\begin{pmatrix}...\end{pmatrix}`) and existing matrix shape operations are reused; help/README examples include `[1,0;0,1] * [x; y]`, `[1;2;3]`, `det`, `inverse`, `eigenvalues`.
- **Steps:**
  - [ ] **Step 1: RED tests.** Add parser accept/reject matrix tests exact spans/messages, lowering/preview/compile tests, worker shape-operation tests, help/README assertions; run focused tests -> RED.
  - [ ] **Step 2: Implement -> GREEN.** Add single-bracket semicolon parsing, diagnostics, docs/examples; run focused/fast + targeted worker matrices -> GREEN.
  - [ ] **Step 3: Full checks + commit.** Run fmt, clippy default + `--features sage-tests`, fast `cargo test`, full `CARGO_BUILD_JOBS=$(nproc) cargo test --features sage-tests`; commit `feat(mathlang): add MATLAB semicolon matrix literals`; write `task-55-report.md`.

### Task 56: Paren-free `plot` prefix shorthand (issue #39, part 3)

- **Goal:** Support top-level `plot <expr> <lower> <upper>` and `plot <expr> <lower>..<upper>` with inferred single free plot variable, while preserving `plot(expr)` and `plot(expr, x=a..b)`.
- **Files:**
  - Modify: `src/mathlang/parser/{mod.rs,core.rs,calculus.rs,helpers.rs}` (detect top-level prefix plot when first token `plot` not followed by `(`, split/parse bounds without implicit-multiplication capture, infer variable from expression free identifiers excluding built-ins/reserved names, build existing `Expr::Plot` with full span, diagnostics), parser tests `src/mathlang/parser/tests/calculus.rs` or new `plot_prefix.rs` (+ mod declaration), `src/mathlang/{latex_tests.rs,sage_tests.rs,mod_tests.rs}`, `tests/worker_protocol/plots.rs` (real-Sage prefix plotting/range/error/replay), help `src/help/registry.rs` quick_start/plot-related entry examples and README plot docs + help tests/needles.
- **Interfaces/decisions:**
  - Syntax: `plot x^2 0 2` -> existing `Expr::Plot` var `x`, lower 0, upper 2; `plot x^2 0..2` same; `plot sin(t)^2 -pi pi` infers `t`; existing `plot(x^2)`/`plot(x^2, y=0..2)` unchanged. Prefix form is whole top-level input (use call form inside assignments/other expressions).
  - Bound grammar: optional unary `+`/`-` applied to numeric literal, identifier/built-in constant (`inf`, `pi`, etc.), physical constant (`#...`), or parenthesized full scalar expression; bounds must be scalar and dimensionless (no unit quantities/structural vectors/matrices/equations). Expression must be scalar and have exactly one free variable excluding built-in constants/reserved names; zero/multiple free variables positioned friendly diagnostic with explicit `plot(expr, x=lower..upper)` suggestion.
  - No implicit multiplication capture: `plot x^2 0 2` must not parse as `plot * ...`, `x^2*0*2`, etc.; expression splitting/bounds parsing must be deterministic. Diagnostics for missing/malformed bounds (`plot`, `plot x^2`, `plot x^2 0`, `plot x^2 0..`, `plot x^2 ..2`, extra tokens), span ranges pinned in tests. Reveal bounds as numbers/constants in preview/lowering: `plot(x**2, (x, 0, 2))`, existing Plot LaTeX; worker plot image/style/replay behavior unchanged.
- **Steps:**
  - [ ] **Step 1: RED tests.** Add parser accept/reject/span/inference tests, lowering/preview/compile tests, real-Sage worker prefix plot/replay/error tests, help/README assertions; run focused tests -> RED.
  - [ ] **Step 2: Implement -> GREEN.** Add prefix parser/bounds/variable inference/diagnostics, docs/examples; run focused/fast + targeted worker plots -> GREEN.
  - [ ] **Step 3: Full checks + commit.** Run fmt, clippy default + `--features sage-tests`, fast `cargo test`, full `CARGO_BUILD_JOBS=$(nproc) cargo test --features sage-tests`; commit `feat(mathlang): add paren-free plot prefix shorthand`; write `task-56-report.md`.

### Task 57: Canonical offline Guide content and parser/search backend (issue #39, part 4)

- **Goal:** Add comprehensive canonical Markdown guide/reference docs under `docs/guide/` with compile/worker-checked clickable examples and a pure embedded parser/search/topic model.
- **Files:**
  - Create: `docs/guide/` canonical files (e.g. `getting-started.md`, `syntax-and-operators.md`, `constants-and-units.md`, `calculus-and-steps.md`, `algebra-solve-systems.md`, `vectors-matrices.md`, `complex-numbers.md`, `combinatorics-and-distributions.md`, `statmechanics-and-formulas.md`, `plots-and-numerics.md`, `ode-pde-transforms.md`, `raw-sage-and-diagnostics.md`, `browser-settings-export.md`; each topic includes canonical syntax/alternatives/assumptions/Sage equivalents/pitfalls and >=2 valid `localcas` fenced examples covering every feature listed in the spec), `src/help/guide.rs` + `src/help/guide_tests.rs` (or `src/help/tests.rs` additions) embedding docs with `include_str!`, parsing simple Markdown subset (headings/paragraphs/bullets/inline/fenced code), model `GuideDocument`/`GuideSection`/`GuideExample`, topic/search helpers, coverage checklist, example validation; `tests/worker_protocol/guide.rs` + `tests/worker_protocol.rs` module declaration (single worker sequential evaluation of all guide `localcas` examples; examples designed order-safe).
  - Modify: `src/help/mod.rs` re-export guide API, `src/help/tests.rs`/`examples_tests.rs` coverage/drift tests, `README.md` add Guide documentation section/links to `docs/guide/` + in-app Guide (preserve existing README needles).
- **Interfaces/decisions:**
  - All guide `localcas` fenced blocks are compilable friendly inputs and evaluated successfully by real Sage in one worker protocol test; docs cannot drift from compiler/worker. No new dependencies; embedded via `include_str!`/`LazyLock`. Each guide topic has at least 2 clickable examples and all major feature categories (operators/precedence, constants/catalog, units, calculus/steps, solve/`==`/systems, matrices including semicolon/vector calculus/complex, combinatorics/distributions/statmech, plots/numerics/Taylor, ODE/PDE/transforms, raw Sage/errors, browser/settings/export) appear in coverage assertions; README links canonical files and in-app guide.
  - Markdown parser produces stable section ids/slugs and block model suitable for both UI rendering and tests; search matches title/topic/body/example text case-insensitively; topic filter enumerates guide topics; malformed/unsupported markdown does not panic; include guide source files list constant for tests.
- **Steps:**
  - [ ] **Step 1: RED tests.** Add guide parser/model/search/coverage/compile tests and real-Sage `tests/worker_protocol/guide.rs`; README/help assertions; run fast tests -> RED.
  - [ ] **Step 2: Write docs + backend -> GREEN.** Create docs/guide content, embed/parse/search/model, fix examples until compile and worker tests pass; update README/help; run focused/fast + targeted worker guide -> GREEN.
  - [ ] **Step 3: Full checks + commit.** Run fmt, clippy default + `--features sage-tests`, fast `cargo test`, full `CARGO_BUILD_JOBS=$(nproc) cargo test --features sage-tests`; commit `docs(guide): add canonical in-app guide and reference content`; write `task-57-report.md`.

### Task 58: In-app Guide tab, Help panel entry point, and README links (issue #39, part 5)

- **Goal:** Expose the embedded offline guide in the shared browser with search/topic filtering, clickable examples, scheme-aware rendering, and Help panel entry points in Rail and Desk.
- **Files:**
  - Modify: `src/app/browser/{state.rs,mod.rs}` (`BrowserTab::Guide`, guide query/topic/selected section state, `open_guide`, search/topic helpers, `BrowserAction` load input/close semantics), create `src/app/browser/guide.rs` + tests in `src/app/browser/tests.rs` (guide tab UI/sidebar/search/filter/detail renderer with headings/bullets/inline/fenced code and clickable `localcas` example buttons loading input without auto-run; virtualization; scheme-aware style; empty/no-results handling), `src/app/help_panel.rs` (`HelpActions.open_guide`, `Guide & reference` button), `src/app/{rail.rs,chrome.rs,desk.rs,mod.rs}` wiring both Rail/Desk help panels to `browser.open_guide()`, help panel/browser/app tests, README/help in-app guide access docs and tests (`src/help/tests.rs`).
- **Interfaces/decisions:**
  - Guide opened from Help panel's `Guide & reference` button (`HelpActions.open_guide` -> browser tab Guide, open window) in both Rail and Desk; browser tab labels Examples / Formulas / Constants / Guide (window title updated consistently with tests/docs); F1/Help button still opens help panel, and Guide tab is always available offline from browser.
  - Guide tab UI: search field + topic filter, virtualized section list, selected section detail; clickable example buttons set `BrowserAction { load_input: Some(example), close: true, .. }` so app loads input and closes browser without submitting/auto-running (existing apply_browser_action semantics); no new dependencies/webview/network; scheme-aware colors via egui visuals/RaTeX only as needed; body text/selectable code follow existing browser patterns.
  - Tests: pure guide state/search/filter/select/click action tests; egui render tests for Guide tab with fixtures/embedded guide, clicking example yields load_input and close; Help panel button sets open_guide in both layout help actions; app wiring opens Guide tab; README links/needles; full checks green; manual GUI smoke noted honestly.
- **Steps:**
  - [ ] **Step 1: RED tests.** Add browser/guide/help panel/app tests for tab, search/topic, click load action, HelpActions open_guide, README/docs assertions; run fast `cargo test` -> RED.
  - [ ] **Step 2: Implement UI/integration -> GREEN.** Add Guide tab/renderer/state, Help panel button and Rail/Desk/App wiring, docs/README updates; run focused/fast tests -> GREEN.
  - [ ] **Step 3: Full checks + commit.** Run fmt, clippy default + `--features sage-tests`, fast `cargo test`, full `CARGO_BUILD_JOBS=$(nproc) cargo test --features sage-tests`; commit `feat(app): add in-app Guide tab and Help entry point`; write `task-58-report.md`.
