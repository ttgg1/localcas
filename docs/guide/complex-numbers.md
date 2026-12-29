# Complex numbers and phasors

Localcas supports the imaginary unit, complex arithmetic, conjugate and part helpers, argument, absolute value, and phasor helpers. These operations are supported on both SageMath and SymPy and also on Maxima (where `i`/`I` lowers to `%i`), Qalculate! (where `i`/`I` lowers to `i`, `conjugate`/`conj` to `conj`, `real_part`/`re` to `re`, `imag_part`/`im` to `im`, `arg` to `arg`, and `polar`/`rect` to `exp`/`cos`/`sin` formulas), PARI/GP (where `i`/`I` lowers to `I`, `conjugate`/`conj` to `conj`, `real_part`/`re` to `real`, `imag_part`/`im` to `imag`, `arg` to `arg`, and numeric `polar`/`rect` to `exp`/`cos`/`sin` formulas), and GNU Octave (where `i`/`I` lowers to `1i`, `conjugate`/`conj` to `conj`, `real_part`/`re` to `real`, `imag_part`/`im` to `imag`, `arg` to `arg`, and `polar`/`rect` to parenthesized `((r)*exp(1i*(theta)))` / `((r)*cos(theta)+1i*(r)*sin(theta))` formulas with parenthesized operands), and Julia (where `i`/`I` lowers to `im`, `conjugate`/`conj` to `conj`, `real_part`/`re` to `real`, `imag_part`/`im` to `imag`, `arg` to `angle`, and `polar`/`rect` to parenthesized `((r)*exp(im*(theta)))` / `((r)*cos(theta)+im*(r)*sin(theta))` formulas with parenthesized operands); raw `sage:` input requires SageMath and is rejected as raw backend code on SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia.

## Canonical syntax

- Imaginary unit: `i` or `I`, as in `(1 + 2i) * (3 - i)`, `2i`, and `exp(i*pi)`.
- Absolute value: `abs(3 + 4i)`.
- Argument: `arg(z)`, for example `arg(i)`.
- Conjugate: `conjugate(z)` and alias `conj(z)`.
- Real and imaginary parts: `real_part(z)` and alias `re(z)`, `imag_part(z)` and alias `im(z)`.
- Polar phasor: `polar(r, theta)` builds `r*exp(I*theta)`.
- Rectangular phasor: `rect(r, theta)` builds `r*cos(theta) + I*r*sin(theta)`.
- Expressions may combine complex numbers with normal variables, calculus, solve, plots, and transforms where supported by the active backend (Qalculate! supports complex arithmetic and phasors with calculus and single-equation solve, but not plots or transforms; GNU Octave supports numeric complex arithmetic and phasors with matrices/vectors and assignments, but not symbolic variables, calculus, solve, plots, or transforms; Julia supports numeric complex arithmetic and phasors with matrices/vectors/combinatorics and assignments, but not symbolic variables, calculus, solve, plots, or transforms).

## Alternatives and assumptions

- Both `i` and `I` denote the imaginary unit in friendly input; implicit multiplication works naturally with `2i`, `i theta`, and `i(theta)`.
- `i` and `I` are reserved: they cannot be assignment targets, symbolic constant names, variable bindings in integrals, derivatives, limits, sums/products, `taylor`, `plot`, `solve`, numerical methods, ODEs, PDEs, or transforms.
- A friendly diagnostic suggests using another variable name such as `j` or raw `sage: var('i')` to create a literal symbolic variable named `i`.
- `j` remains an ordinary variable and is not an imaginary suffix in friendly input.
- `exp(i*pi)` simplifies to `-1`; symbolic `exp(i*theta)` stays in exponential form.
- Declared symbolic constants such as `phi = const` stay symbolic in complex expressions.
- `polar` and `rect` require scalar operands. Vector/matrix literals are rejected at parse time, and non-scalar runtime values produce a friendly worker error.
- Unary helpers (`abs`, `arg`, `conjugate`/`conj`, `real_part`/`re`, `imag_part`/`im`) reject vector/matrix operands with a friendly worker error; helper arity is enforced at parse time.
- Raw `sage:` input is unchanged on SageMath and uses Sage's `I` and `var('i')` semantics directly; on SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia raw backend code is rejected with an unsupported diagnostic naming SageMath in Settings. On PARI/GP, complex numbers and numeric phasors work, but symbolic transcendental calls such as `exp(i*theta)` (and `polar`/`rect` with symbolic/assigned free arguments) are rejected in favor of numeric or constant arguments; named Sage constants are rejected, free variables are ASCII GP identifiers, and output is normalized without GP syntax leaks (`I^2` → `-1`, `(1 + 2*I)^2` → `-3 + 4*I`). On GNU Octave, numeric complex numbers and phasors work with `1i`, `conj`, `real`, `imag`, `arg`, `polar`, and `rect`, while symbolic evaluation, named Sage constants, calculus, solve, units/constants, plots, raw code, and symbolic constant declarations are unsupported with GNU Octave diagnostics naming SageMath in Settings; output is normalized without Octave syntax leaks. On Julia, numeric complex numbers and phasors work with `im`, `conj`, `real`, `imag`, `angle`, `polar`, and `rect`, while symbolic evaluation, named Sage constants, calculus, solve, units/constants, plots, raw code, and symbolic constant declarations are unsupported with Julia diagnostics naming SageMath in Settings; output is normalized without Julia syntax leaks.

## Sage equivalents

- `(1 + 2i) * (3 - i)` lowers to `(1+2*I)*(3-I)`.
- `abs(3 + 4i)` lowers to `abs(3+4*I)`; `arg(i)` lowers to `arg(I)`.
- `conjugate(3 + 4i)` lowers to `conjugate(3+4*I)`; aliases lower to `conjugate`, `real_part`, and `imag_part`.
- `polar(r, theta)` lowers to `r*exp(I*theta)`. On Maxima, `i`/`I` lowers to `%i`, `conjugate` stays `conjugate`, `real_part`/`imag_part` map to `realpart`/`imagpart`, `arg` maps to `carg`, and `polar`/`rect` map to `polarform`/`rectform` of `r*%e^(%i*(theta))`. On Qalculate!, `i`/`I` lowers to `i`, `conjugate`/`conj` to `conj`, `real_part`/`re` to `re`, `imag_part`/`im` to `im`, `arg` to `arg`, `polar(r, theta)` to `r*exp(i*theta)`, and `rect(r, theta)` to `r*cos(theta)+i*r*sin(theta)`. On PARI/GP, `i`/`I` lowers to `I`, `conjugate`/`conj` to `conj`, `real_part`/`re` to `real`, `imag_part`/`im` to `imag`, `arg` to `arg`, numeric `polar(r, theta)` to `r*exp(I*(theta))`, and numeric `rect(r, theta)` to `r*cos(theta)+I*r*sin(theta)` (copied with `Copy PARI/GP`). On GNU Octave, `i`/`I` lowers to `1i`, `conjugate`/`conj` to `conj`, `real_part`/`re` to `real`, `imag_part`/`im` to `imag`, `arg` to `arg`, `polar(r, theta)` to `((r)*exp(1i*(theta)))`, and `rect(r, theta)` to `((r)*cos(theta)+1i*(r)*sin(theta))`; compound operands stay parenthesized, e.g. `polar(1 + 2, pi/3)` → `((1+2)*exp(1i*(pi/3)))` and `rect(1 + 1, 0)` → `((1+1)*cos(0)+1i*(1+1)*sin(0))` (copied with `Copy Octave`). On Julia, `i`/`I` lowers to `im`, `conjugate`/`conj` to `conj`, `real_part`/`re` to `real`, `imag_part`/`im` to `imag`, `arg` to `angle`, `polar(r, theta)` to `((r)*exp(im*(theta)))`, and `rect(r, theta)` to `((r)*cos(theta)+im*(r)*sin(theta))`; compound operands stay parenthesized, e.g. `polar(1 + 2, pi/3)` → `((1+2)*exp(im*(pi/3)))` and `rect(1 + 1, 0)` → `((1+1)*cos(0)+im*(1+1)*sin(0))` (copied with `Copy Julia`).
- `rect(r, theta)` lowers to `r*cos(theta) + I*r*sin(theta)`.
- Previews render `i` as `\mathrm{i}` and use normal Sage-compatible LaTeX.

## Pitfalls and diagnostics

- Assigning to `i` (`i = 5`) or `I = const` is rejected with an imaginary-unit diagnostic; use `j` or raw Sage.
- Using `i` as a binding variable in `int x di`, `d/di`, `lim i->0`, `sum ..., i=1..2`, `solve`, `plot`, `nint`, `find_root`, `nsolve`, `taylor`, `ode`, or transforms gives a positioned diagnostic explaining the imaginary unit.
- `j` is not a friendly imaginary suffix or alias; `j + 1` is an ordinary symbolic expression.
- `polar`/`rect` with vector or matrix literals are rejected at parse time rather than producing a non-scalar worker error.
- `abs` remains Sage's `abs`; non-scalar arguments produce Sage's usual friendly worker error and the worker survives.
- `arg(0)` and branch conventions follow the active backend's complex functions (`Sage`/SymPy on their backends, Maxima `carg` on Maxima, Qalculate! `arg` on Qalculate!, PARI/GP `arg` on PARI/GP, GNU Octave `arg` on GNU Octave); use raw `sage:` on SageMath for special branch or formatting needs. Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia have no raw input escape hatch. Qalculate! phasor arguments use its free/bound namespace (`x`, `y`, `z`, `n` unassigned; assign other names first), and Qalculate! rejects `approx(...)` and named Sage constants other than `pi`, `e`, `i`/`I`, `golden_ratio`, `catalan`, and `inf`. PARI/GP supports numeric complex/phasor expressions and rejects symbolic transcendentals such as `exp(i*theta)`, named Sage constants, and free variables that collide with GP keywords/functions/helpers; its output is normalized (for example `arg(3 + 4*I)` → `0.927295218001612`). GNU Octave also supports complex numbers and phasors (numeric expressions) with `1i`/`conj`/`real`/`imag`/`arg`/`polar`/`rect`, rejects symbolic evaluation, named Sage constants, and unsupported families with GNU Octave diagnostics naming SageMath in Settings, and normalizes output without Octave syntax leaks. Julia supports numeric complex numbers and phasors with `im`/`conj`/`real`/`imag`/`angle`/`polar`/`rect`, rejects symbolic evaluation, named Sage constants, and unsupported families with Julia diagnostics naming SageMath in Settings, and normalizes output without Julia syntax leaks.
- Symbolic variables such as `theta` remain symbolic in `exp(i*theta)`, `polar`, and `rect`.

## Examples

Multiply complex numbers:

```localcas
(1 + 2i) * (3 - i)
```

Compute a complex absolute value:

```localcas
abs(3 + 4i)
```

Simplify a complex exponential:

```localcas
exp(i*pi)
```

Compute a complex argument:

```localcas
arg(i)
```

Compute a complex conjugate:

```localcas
conjugate(3 + 4i)
```

Extract a real part:

```localcas
re(3 + 4i)
```

Extract an imaginary part:

```localcas
im(3 + 4i)
```

Build a polar phasor:

```localcas
polar(2, pi/3)
```

Build a rectangular phasor:

```localcas
rect(2, pi/3)
```

Keep a symbolic complex exponential:

```localcas
exp(i*theta)
```
