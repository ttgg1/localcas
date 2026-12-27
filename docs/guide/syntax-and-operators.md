# Syntax and operators

Friendly input is whitespace-insensitive single-line math with live typesetting. This topic documents arithmetic operators, operator precedence, implicit multiplication, grouping, names, and unicode input.

## Canonical syntax

- Binary arithmetic uses `+`, `-`, `*`, `/`, and `^` for powers, with ordinary parentheses `(...)` for grouping.
- Implicit multiplication uses juxtaposition: `2x`, `x sin(x)`, `(x+1)(x-1)`, `2(x+1)`, and `2 pi`.
- Unary signs work as expected: `-x`, `+x`, `-x^2`, and `-sin(x)`.
- Powers are right-associative: `2^3^2` parses as `2^(3^2)`.
- Postfix factorial `n!` is supported and binds tighter than `^`; use `(n!)!` for nested factorials.
- Greek letters such as `θ`, `ω`, `π`, `φ`, and `λ` are accepted and map to their ASCII names for Sage.
- The unicode cross-product operator `×` is accepted between vector literals: `[1,2,3] × [1,0,0]`.
- Function calls use parentheses: `sin(x)`, `ln(x)`, `sqrt(x)`, and `abs(x)`.
- Deterministic quick-fix buttons appear inline with the active input diagnostic and on error result cards. Delimiter diagnostics offer `Add )`, `Add ]`, `Remove )`, or `Remove ]` where unambiguous (for example `(2 + 3` offers `Add )`, `[1, 2` offers `Add ]`, `2)` offers `Remove )`, and `[1, 2]]` offers `Remove ]`); mismatched delimiters such as `(2]` are never repaired into invalid input. Name typos such as `fot` offer `Replace fot with ft` and `kgg` offer `Replace kgg with kg`, while a top-level single-`=` equation `x^2 = 4` offers `Use == to solve` and rewrites to `x^2 == 4`.
- Clicking a quick-fix button rewrites the editor at the exact token or span, refreshes preview and diagnostics, and focuses the editor; it does not auto-evaluate, submit, change history, or change selection. Buttons have hover tooltips stating the rewrite and that the input will not be evaluated until Enter or submit, use native keyboard-accessible controls, wrap in narrow windows, and work in Rail and Desk layouts and active light/dark/editor color schemes. Valid assignments (`x = 4`), symbolic constants (`phi = const`), explicit `solve(...)`, and raw `sage:` input show no quick fixes; raw `sage:` suppresses all quick fixes, and suggestions use no new worker calls or dependencies.

## Alternatives and assumptions

- Implicit multiplication has the same precedence as `*` and `/` and is left-associative, so `1/2x` means `(1/2)*x` and `a/b c` means `(a/b)*c`.
- `^` binds tighter than unary minus, so `-x^2` means `-(x^2)`, while `(-x)^2` squares the negated value.
- `!` binds tighter than `^`, so `-n!` is `-(n!)`, `2n!` is `2*(n!)`, and `n!^2` is `(n!)^2`.
- Whitespace is ignored for arithmetic, but adjacency rules matter for units: attached unit exponents such as `m2` and `s-1` require no whitespace, while `5 m 2` is not exponent shorthand.
- Identifiers may contain letters, digits after the first character, and underscores; unbound identifiers become symbolic variables automatically.
- Names are case-sensitive; `pi` and `π` both denote pi, while `x` and `X` are different variables.
- The input is a single line. Use `sage:` for multiple statements, definitions, inequalities, or general programming.

## Sage equivalents

- `2x + 3` lowers to `2*x + 3`.
- `-x^2` lowers to `-(x**2)` because power binds tighter than unary minus.
- `1/2x` lowers to `1/2*x` with left-associative implicit multiplication.
- `2^3^2` lowers to `2**(3**2)`.
- `5!` lowers to `factorial(5)`.
- Greek `θ` lowers to `theta`, and `π` lowers to `pi`.

## Pitfalls and diagnostics

- `1/2x` is not `1/(2x)`; parenthesize the denominator explicitly when that is intended.
- `-x^2` is not `(-x)^2`; use parentheses to negate before squaring.
- Prefix or lone `!` and double factorial `n!!` are rejected with positioned diagnostics; double factorial is out of scope (use `(n!)!` or `factorial(n)*factorial(n-1)`).
- Semicolons have context-specific meanings: inside `[...]` they separate matrix rows, while inside `(...)` they form the binomial shortcut `(n; k)`.
- Stray or malformed operators produce positioned parser diagnostics rather than being passed to Sage.
- A leading `name = expression` is a session assignment, and `name = const` is a symbolic constant declaration; use `==` for a top-level equation or `solve(...)` explicitly. The inline `Use == to solve` quick fix is offered for a top-level single-`=` equation such as `x^2 = 4`, never for valid assignments or constant declarations, and clicking it rewrites only to `x^2 == 4` without evaluating or submitting.
- Missing closing parentheses or brackets are reported as positioned parser diagnostics. Inline quick fixes append the matching closer (`Add )` for `(2 + 3`, `Add ]` for `[1, 2`) or remove an unambiguous extra closer (`Remove )` for `2)`, `Remove ]` for `[1, 2]]`); every candidate must compile before it is shown, and invalid spans or mismatched delimiters offer no fix. Quick-fix buttons are deterministic, deduplicated, capped at three per rule, and never auto-evaluate, submit, change history, or change selection; raw `sage:` suppresses them.

## Examples

Check implicit multiplication and division grouping:

```localcas
1/2x
```

Check power precedence over unary minus:

```localcas
-x^2
```

Multiply parenthesized expressions with juxtaposition:

```localcas
(x+1)(x-1)
```

Evaluate a right-associative power:

```localcas
2^3^2
```

Use a Greek variable in a function call:

```localcas
sin(θ)
```
