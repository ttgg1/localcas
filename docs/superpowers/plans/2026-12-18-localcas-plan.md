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
- Project must be a **private GitHub repository** under the user's account `ttgg1` (authenticated `gh`, repo scope, SSH).
- All orchestrator/implementer/reviewer subagents run on `opencode-go/deepseek-v4.1-flash` (DeepSeek V4.1 Flash 1214); commit after every task; push to the private GitHub repo as work progresses.
- **Packaging (v1, Linux x86_64 only):** ship an installable self-contained release binary distributed via GitHub Releases. A nightly GitHub Actions workflow (`.github/workflows/nightly.yml`; schedule + `workflow_dispatch` + push to `main`) builds `cargo build --release --locked` and publishes/updates a rolling `nightly` pre-release with assets `localcas-x86_64-unknown-linux-gnu.tar.gz` (binary `localcas` at archive root) and `SHA256SUMS`; `scripts/install.sh` downloads, verifies SHA-256, and installs to `${PREFIX:-$HOME/.local/bin}/localcas` (override `LOCALCAS_RELEASE_BASE_URL` for offline tests).
- `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` clean before completion.

## Review Focus

Inputs/failure modes implied by the spec that no single feature test naturally covers — each line gets a test in the owning task:

1. **Empty/whitespace input, `sage:` with no code, Unicode/greek input while typing** — must never panic; empty evaluates as a friendly diagnostic and `sage:`-only reports missing Sage code without calling the bridge. Tests in Tasks 5/6/10.
2. **User code writes to stdout / worker dies or is cancelled mid-request** — protocol frames must never be corrupted and the session must recover with assignments intact and queued work continuing in order. Tests in Tasks 7/8.
3. **Cursor inside a multi-byte character (π, θ, ∞) or at odd byte offsets** — help context, completion word extraction, and template insertion must clamp/skip without panicking or splitting UTF-8. Tests in Tasks 10/13.
4. **Corrupt/missing settings or history JSON and missing/corrupt plot PNG** — load with defaults/empty history and show a non-crashing error/placeholder, never panic. Tests in Tasks 9/11.
5. **Rapid Enter presses while a slow calculation runs, plus cancelling one of the queued entries** — every queued entry gets its own result/cancel outcome in order, with no id mixups or lost pending rows. Tests in Task 8.
6. **Release-install and nightly-publish hazards** — a checksum mismatch or failed download in `scripts/install.sh` must exit non-zero and leave no `localcas` installed, a non-Linux OS must be refused, and the nightly workflow must only publish a release after a successful `cargo build --release --locked`; overlapping runs must not race (concurrency group). Tests/verification in Task 16.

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
  - `pub struct CompletionState { pub candidates: Vec<Completion>, pub selected: usize, pub word_start: usize }`; UI trigger: while typing, if `completions(&word, &session_var_names)` nonempty show popup under input; Tab cycles forward (Shift+Tab back) or accepts when single; Enter accepts selected candidate (replacing `word_start..cursor` with candidate text) instead of evaluating; Esc closes popup before clearing input; clicking candidate accepts. Session var names derived from assignment history entries (`CalculationKind::Assignment { name }`).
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
- Produces: Desk view (`egui::SidePanel::left` history list newest-first, showing friendly input and status dot; clicking sets `session.select(Some(id))`, loads entry input into editor, clears diagnostics, focuses input; active highlighted); main desk with big centered preview; template button row using `help::templates()`; result card for selected entry (or latest entry if none selected): Pending → spinner + Cancel; Value → typeset result + stdout + Copy LaTeX/Copy Sage/Copy text; Plot → image; Error → message; Cancelled → muted; Copy uses `ctx.copy_text`. Help drawer: `SidePanel::right` shown when `help_open`, toggled by header Help button, `?` button, F1; uses shared `help_panel`. Header Settings opens a window/modal with Layout radio (`REPL + help rail` / `Calculator desk`) and Sage Python executable override text field, Save/Cancel; on Save update settings and call `save_settings(config_dir(), &settings)`; layout change immediately switches view without touching session/input/help/pending state. App loads saved layout at startup (already loaded in Task 12). Keyboard: F1 toggles help, `Ctrl+,` opens settings, `Ctrl+Shift+L` toggles layout (optional if simple). Ensure rail help placeholder from Task 12 is replaced by shared `help_panel`; history selection syncs between layouts; switching layout never respawns bridge or clears state.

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

### Task 16: Linux installable binary, install script, and nightly GitHub Actions release

**Files:**
- Create: `.github/workflows/nightly.yml`, `scripts/install.sh`, `scripts/test-install.sh`, `tests/install_script.rs`, `tests/cli_version.rs`
- Modify: `src/main.rs` (handle `--version`/`-V`), `README.md` (Install section)

**Interfaces:**
- `localcas --version` and `localcas -V` print `localcas <CARGO_PKG_VERSION>` on stdout and exit 0 before eframe/GUI init (no display needed); normal launch unchanged.
- `scripts/install.sh` (POSIX `sh`): installs the Linux x86_64 binary to `${PREFIX:-$HOME/.local/bin}/localcas` (e.g. `PREFIX=/usr/local`), no root required by default. Default release base URL `https://github.com/ttgg1/localcas/releases/download/nightly` with asset `localcas-x86_64-unknown-linux-gnu.tar.gz` and `SHA256SUMS`; `LOCALCAS_RELEASE_BASE_URL` overrides the base URL for offline/local tests (`file://` supported via curl). Refuses non-Linux OS (`uname -s` ≠ `Linux`), verifies SHA-256 before extracting/installing, exits non-zero and installs nothing on missing download tool (`curl` or `wget`), download failure, missing asset, or checksum mismatch. Prints a PATH hint when the install dir is not on `PATH`.
- `.github/workflows/nightly.yml`: name `nightly`; triggers `schedule` (`cron: "23 3 * * *"`), `workflow_dispatch`, and `push` on `branches: [main]`; top-level `permissions: contents: write`; `concurrency: { group: nightly, cancel-in-progress: true }`. Single job on `ubuntu-latest`: `actions/checkout@v4` → Rust toolchain (`dtolnay/rust-toolchain@stable`) → `cargo build --release --locked` → package `dist/localcas-x86_64-unknown-linux-gnu.tar.gz` containing `localcas` at archive root, plus `dist/SHA256SUMS` in `sha256sum` format → ensure pre-release `nightly` exists (`gh release view nightly` / `gh release create nightly --prerelease --title "Nightly build" ...`) and upload both assets with `gh release upload nightly ... --clobber`; update title/notes with commit SHA + date. `GH_TOKEN: ${{ github.token }}`. Release upload only runs after build+packaging succeed.

- [ ] **Step 1: CLI version flag (TDD).** Write `tests/cli_version.rs` running `env!("CARGO_BIN_EXE_localcas")` with `--version` and `-V`, asserting stdout `format!("localcas {}\n", env!("CARGO_PKG_VERSION"))`, stderr empty, exit 0 (no display env needed). RED → handle the flags in `src/main.rs` before launching the GUI → GREEN; full `cargo test` passes.

- [ ] **Step 2: Install script + tests (TDD).** Write `scripts/test-install.sh` (POSIX sh, `set -eu`) that builds a temp fake release dir containing a tar.gz with a dummy executable `localcas` and matching `SHA256SUMS`; runs `PREFIX=$tmp/prefix LOCALCAS_RELEASE_BASE_URL=file://$tmp/release sh scripts/install.sh` and asserts `$tmp/prefix/localcas` exists, is executable, and has the dummy content; then tests failure modes: corrupted SHA256SUMS → non-zero exit and no binary in a fresh prefix; missing asset → non-zero exit and no binary; unknown platform refusal can use a `LOCALCAS_OS=Darwin` test override or equivalent (builder's choice, documented in script) → non-zero exit. Add `tests/install_script.rs` invoking `sh scripts/test-install.sh` and asserting success. RED (script missing) → implement `scripts/install.sh` → GREEN.

- [ ] **Step 3: Nightly workflow.** Add `.github/workflows/nightly.yml` per Interfaces. Validate YAML parses (`python3 -c "import yaml,sys; yaml.safe_load(open(sys.argv[1]))" .github/workflows/nightly.yml`; if PyYAML unavailable, use another local parser or `ruby -ryaml`); execute the packaging/release command lines locally in a temp dir (notably `tar -czf` contents + `sha256sum` format) to confirm the asset layout matches `scripts/install.sh`'s expectations (run the local install script test against a locally generated equivalent of the workflow's dist artifacts).

- [ ] **Step 4: README Install section.** Document: prebuilt Linux x86_64 binary from the rolling `nightly` pre-release (updated nightly and on merge to `main`; Linux-only for now); `sh scripts/install.sh` (from a clone) and one-liner install via raw GitHub URL (`curl -fsSL https://raw.githubusercontent.com/ttgg1/localcas/main/scripts/install.sh | sh`), `PREFIX` override, PATH note; manual download via `gh release download nightly --repo ttgg1/localcas` + `tar` + `install -Dm755 localcas ~/.local/bin/localcas` with `sha256sum -c`; from source `cargo install --path . --locked` and `cargo build --release --locked`; nightly release notes/link; runtime prerequisites unchanged (local Sage + Sage-capable Python).

- [ ] **Step 5: Verification and commit.** Run `cargo test`, `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `sh scripts/test-install.sh`, and `cargo build --release --locked`; confirm `target/release/localcas --version` prints the version; commit: `git commit -am "feat: add Linux installer and nightly release workflow"`.

- [ ] **Step 6 (final finish, after merge to `main`).** Confirm the workflow run succeeds (`gh run list --workflow nightly.yml --repo ttgg1/localcas`), the `nightly` release exists as a pre-release with both assets (`gh release view nightly --repo ttgg1/localcas --json isPrerelease,assets,url`), and a downloaded asset matches `SHA256SUMS`.
