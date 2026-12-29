# Differential equations and transforms

Localcas solves common ordinary differential equations with prime shorthand or explicit `ode(...)`, solves first-order partial differential equations with textbook suffix shorthand, and evaluates Laplace/Fourier transforms. ODEs, PDEs, and transforms require the default SageMath backend; the separate SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia backends disable ODE solving, PDE solving, and integral transforms and reject them before worker dispatch with an unsupported diagnostic naming SageMath in Settings. On SageMath these features run inside the SageMath worker even when that worker uses SymPy libraries (`dsolve`, `pdsolve`, transforms) internally.

## Canonical syntax

- ODE prime shorthand: `y' == k*y`, `y'' + omega^2 y == 0`, and `y' == k*y, y(0) == 1`.
- ODE with explicit independent variable: `y'(t) == -lambda*y(t)`.
- ODE with initial conditions: `y'' + omega^2 y == 0, y(0) == 1, y'(0) == 0`.
- Explicit ODE form: `ode(equation, y, x)` and optional conditions, for example `ode(y' = k*y, y, x)` or `ode(y' = k*y, y, x, y(0) = 1)`.
- PDE suffix shorthand in a top-level `==` equation: `u_t + c*u_x == 0`, `u_t == a*u_x`, `u_x + u_y == 0`, and `u_t == 0`.
- Repeated and mixed PDE suffixes: `u_tt`, `u_xx`, and `u_xy` describe higher or mixed partial derivatives; `u(x, t)` names the dependent function.
- Laplace transform: `laplace(expr, t, s)` and `laplace(exp(-a*t), t, s)`.
- Inverse Laplace transform: `inverse_laplace(expr, s, t)`, for example `inverse_laplace(1/(s + a), s, t)`.
- Fourier transform: `fourier(expr, x, k)`, for example `fourier(exp(-x^2), x, k)`.
- Inverse Fourier transform: `inverse_fourier(expr, k, x)`, for example `inverse_fourier(sqrt(pi)*exp(-k^2/4), k, x)`.

## Alternatives and assumptions

- `'` is a postfix derivative on the dependent name: `y'` means first derivative with respect to default independent variable `x`, `y''` is second order, and `y'(t)`/`y''(t)` name an explicit independent variable `t`.
- Prime is distinct from factorial `!`. A top-level prime-bearing differential equation with `==` auto-solves; prime-bearing input routes to the ODE shorthand, while PDE suffix detection keeps priority.
- Initial conditions are comma-separated after the equation and use `==` in shorthand or `=`/`==` in `ode(...)` (do not mix operators). Conditions have form `y(point) == value` or `y'(point) == value`, and their count and derivative orders must match the ODE order.
- Supported ODE scope is first-order linear ODEs and linear constant-coefficient second-order ODEs (homogeneous or with simple forcing). Nonlinear terms, variable-coefficient second-order equations, higher-order equations, systems, malformed primes/conditions, conflicting independent variables, reserved names, and `i`/`I` bindings get diagnostics or friendly worker errors.
- ODE non-dependent symbols such as `k`, `omega`, and `lambda`, and declared symbolic constants such as `phi = const`, remain symbolic parameters. ODEs are solved with SymPy's `dsolve` because Sage 10.10's `desolve` is brittle for unconstrained second-order parameters.
- PDE suffix interpretation is contextual: it applies only to top-level `==` equations containing a `base_<suffix>` identifier whose suffix uses letters `x`, `y`, `z`, `t`. Bare `u` in the same equation refers to the dependent field; independent variables are inferred from suffixes in canonical order `x, y, z, t` filtered to those present.
- Ordinary identifiers such as `v_0`, `T_1`, and `x_max`, non-PDE expressions, assignments (`u_t = 5`), `solve(...)`, ODE prime shorthand (`y' == ...`), and raw `sage:` keep their existing meaning. Reserved names and `i`/`I` bases are rejected with positioned diagnostics.
- Malformed or inconsistent PDE suffixes, multiple dependent fields, and initial/boundary conditions (not supported in this first cut) give positioned diagnostics. Symbolic parameters and declared constants (`c = const`, `alpha = const`) stay symbolic.
- Only first-order PDEs are currently supported through SymPy 1.14 `pdsolve` in two independent variables. Higher-order PDEs such as `u_t == alpha*u_xx` parse and preview normally but fail at solve time with a friendly error stating that only first-order PDEs are currently supported; raw `sage:` remains the escape hatch.
- Transforms take three arguments: first argument a scalar expression; next two plain variable-name bindings, distinct and not reserved names or `i`/`I`. Equations, vectors, matrices, and lists are rejected at parse time; runtime non-scalars give a friendly worker error.
- The source variable may be absent from a constant input such as `laplace(1, t, s)`, but the target variable must be fresh: it cannot appear free in the input expression or be a declared symbolic constant, and declared constants cannot be source or target variables. Other free symbols and declared constants stay symbolic parameters.
- Laplace is the one-sided transform `∫_0^∞ f(t)e^{-st}dt`. Inverse Laplace uses the causal convention on `t >= 0`: a pure `Heaviside(t)` factor from SymPy's result is stripped. Fourier uses the physics non-unitary angular-frequency convention `F(k) = ∫ f(x)e^{-ikx}dx` with inverse `f(x) = (1/(2π))∫F(k)e^{ikx}dk`.
- All four transforms evaluate through SymPy 1.14 (Sage 10.10 has only partial `laplace`/`inverse_laplace` and no symbolic `fourier`) and format results through the normal Sage/LaTeX pipeline. This applies to the SageMath backend; the separate SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia backends do not expose transforms and reject `laplace`, `inverse_laplace`, `fourier`, and `inverse_fourier`.
- ODEs (`y' == ...`, `ode(...)`), PDE suffix equations, and transforms are rejected on the separate SymPy backend with `unsupported by SymPy backend: ODE solving; select SageMath in Settings for ODE solving.`, corresponding PDE, or integral transforms diagnostics. Maxima rejects them with corresponding `unsupported by Maxima backend: ...; select SageMath in Settings for ...` diagnostics; for example `y' == k*y` gives `unsupported by Maxima backend: ODE solving; select SageMath in Settings for ODE solving.`, PDE suffix shorthand gives the PDE solving diagnostic, and `laplace(...)` gives the integral transforms diagnostic. Qalculate! rejects them with corresponding `unsupported by Qalculate! backend: ...; select SageMath in Settings for ...` diagnostics, including ODE solving, PDE solving, and integral transforms. PARI/GP rejects them with corresponding `unsupported by PARI/GP backend: ...; select SageMath in Settings for ...` diagnostics, including ODE solving, PDE solving, and integral transforms, before worker dispatch. GNU Octave rejects them with corresponding `unsupported by GNU Octave backend: ...; select SageMath in Settings for ...` diagnostics, including ODE solving, PDE solving, and integral transforms, before worker dispatch. Julia rejects them with corresponding `unsupported by Julia backend: ...; select SageMath in Settings for ...` diagnostics, including ODE solving, PDE solving, and integral transforms, before worker dispatch.

## Sage equivalents

- ODE shorthand lowers to `__localcas_ode__(...)` using SymPy `dsolve`; the Sage reference equivalent is `desolve(diff(y(x), x) == k*y(x), y(x))`. PARI/GP rejects ODE/PDE shorthand and `ode(...)` before lowering dispatch with ODE/PDE solving diagnostics naming SageMath in Settings; GP equality metadata uses `==` while assignment uses `=`. GNU Octave likewise rejects ODE/PDE shorthand and `ode(...)` before lowering dispatch with GNU Octave ODE/PDE solving diagnostics naming SageMath in Settings. Julia likewise rejects ODE/PDE shorthand and `ode(...)` before lowering dispatch with Julia ODE/PDE solving diagnostics naming SageMath in Settings.
- PDE shorthand lowers to `__localcas_pde__(...)` using SymPy `pdsolve`; the Sage/SymPy reference is `pdsolve(Eq(Derivative(Function('u')(x, t), t) + c*Derivative(Function('u')(x, t), x), 0), Function('u')(x, t))`.
- `laplace(expr, t, s)` corresponds to SymPy `laplace_transform(expr, t, s, noconds=True)`; Sage reference `laplace(expr, t, s)`.
- `inverse_laplace(F, s, t)` corresponds to `inverse_laplace_transform(F, s, t)`.
- `fourier(f, x, k)` corresponds to `fourier_transform(f, x, k/(2*pi))`.
- `inverse_fourier(F, k, x)` corresponds to `inverse_fourier_transform(F, k, x/(2*pi))/(2*pi)`.

## Pitfalls and diagnostics

- Do not mix `=` and `==` in `ode(...)` equations or initial conditions; malformed or mixed equation operators give positioned parser diagnostics.
- Nonlinear, variable-coefficient second-order, higher-order, or system ODEs are outside supported scope and produce positioned or friendly worker errors.
- Initial condition count and orders must match the ODE order (one for first order, `y` and `y'` for second order).
- Higher-order PDEs such as `u_t == alpha*u_xx` parse and preview but fail at solve time with the first-order-only message. Initial/boundary conditions for PDEs are not supported in this first cut.
- Suffix shorthand is contextual: `v_0`, `T_1`, and `x_max` are ordinary identifiers, and `u_t = 5` is an assignment, not a PDE.
- Transforms reject non-scalar first arguments and malformed, missing, or extra arguments with positioned diagnostics.
- The target variable must be fresh and distinct from the source; declared symbolic constants cannot be source or target variables. `laplace(exp(t^2), t, s)` and `fourier(exp(x^3), x, k)` are unsupported/unevaluated forms and return a friendly error naming the command and form rather than a raw traceback.
- The worker survives transform and ODE/PDE errors on SageMath; raw `sage:` remains the escape hatch on SageMath, while SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia reject raw backend code. Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia have no ODE, PDE, or transform support and no raw escape hatch; select SageMath in Settings for these families. Qalculate! diagnostics name `Qalculate!`, PARI/GP diagnostics name `PARI/GP`, GNU Octave diagnostics name `GNU Octave`, and Julia diagnostics name `Julia`, and all point to SageMath in Settings; their unsupported ODE/PDE/transform constructs fail before worker dispatch.
- Selecting SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, or Julia in Settings shows these families as unavailable in the Settings capability summary and Help panel; select SageMath in Settings to use ODE, PDE, and transform commands. GNU Octave is numeric-only and Julia is numeric/exact-rational-focused (no symbolic evaluation, calculus, solve, ODE/PDE, or transforms), and both use base/default local stdlibs without shelling out to SymPy.
- Fourier convention is non-unitary angular frequency with `e^{-ikx}` and a `1/(2π)` inverse factor, while Laplace is one-sided and inverse Laplace strips Heaviside for causal `t >= 0`.
- This transform cut covers basic SymPy-evaluable scalar forms; general piecewise, distributional, or assumption-dependent forms may be unsupported.

## Examples

Solve a first-order ODE with prime shorthand:

```localcas
y' == k*y
```

Solve with an initial condition:

```localcas
y' == k*y, y(0) == 1
```

Solve a second-order harmonic ODE:

```localcas
y'' + omega^2 y == 0
```

Solve with two initial conditions:

```localcas
y'' + omega^2 y == 0, y(0) == 1, y'(0) == 0
```

Solve with an explicit independent variable:

```localcas
y'(t) == -lambda*y(t)
```

Use the explicit `ode` command:

```localcas
ode(y' = k*y, y, x)
```

Solve a first-order transport PDE:

```localcas
u_t + c*u_x == 0
```

Solve a first-order PDE with a parameter:

```localcas
u_t == a*u_x
```

Solve a two-variable first-order PDE:

```localcas
u_x + u_y == 0
```

Solve a constant-time-derivative PDE:

```localcas
u_t == 0
```

Compute a Laplace transform of a constant:

```localcas
laplace(1, t, s)
```

Compute a Laplace transform with a symbolic parameter:

```localcas
laplace(exp(-a*t), t, s)
```

Compute an inverse Laplace transform:

```localcas
inverse_laplace(1/(s + a), s, t)
```

Compute a Fourier transform:

```localcas
fourier(exp(-x^2), x, k)
```

Compute an inverse Fourier transform:

```localcas
inverse_fourier(sqrt(pi)*exp(-k^2/4), k, x)
```
