# Combinatorics and probability distributions

Localcas provides binomial coefficients, factorials, permutations, multinomial coefficients, the gamma function, and closed-form probability distribution PDF/PMF helpers with CDF and moment companions. Combinatorics and factorials work on SageMath, SymPy, Maxima, Qalculate!, and PARI/GP, while the gamma function works on GNU Octave (not Julia); Julia supports combinatorics/factorials (`factorial(big(...))`, `binomial(big(...), ...)`) and rejects `gamma`/`erf` as unmapped functions, while GNU Octave disables combinatorics/factorials and both GNU Octave and Julia reject probability distributions before worker dispatch with their own unsupported diagnostics naming SageMath in Settings. Probability distribution helpers require the SageMath backend (the SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia backends disable distributions and reject them before worker dispatch with an unsupported diagnostic naming SageMath in Settings).

## Canonical syntax

- Binomial coefficients: `binom(n, k)`, `choose(n, k)`, and the parenthesized shortcut `(n; k)`, for example `binom(5, 2)` or `(5; 2)`.
- Factorials: `factorial(n)` and postfix `n!`, for example `5!`.
- Multinomial coefficient: `multinomial(k1, k2, ...)`, for example `multinomial(3, 1, 2)`.
- Permutations and falling/rising factorials: `perm(n, k)`, `arrangements(n, k)`, `falling_factorial(n, k)`, and `rising_factorial(n, k)`.
- Gamma function: `gamma(x)`, for example `gamma(5)` or `gamma(1/2)`.
- Distribution PDF/PMF families: `normal(mu, sigma, x)`, `gaussian(mu, sigma, x)`, `binomial(n, p, k)`, `poisson(lambda, k)`, `exponential(lambda, x)`, `uniform(a, b, x)`, and `geometric(p, k)`.
- Distribution companions: `<family>_cdf`, `<family>_mean`, `<family>_variance`, and `<family>_stddev`, for example `normal_cdf(0, 1, 0)` and `normal_mean(0, sigma)`.
- Closed forms stay exact and symbolic where possible, for example `binomial(10, 1/2, 5)` gives `63/256` and `poisson(2, 3)` gives `4/3*e^(-2)`.

## Alternatives and assumptions

- `(n; k)` requires exactly two comma-free expressions separated by one `;`; whitespace is ignored and nested expressions are allowed, such as `(n + 1; 2)` and `(5; 2 + 1)`. Ordinary `(expr)` is unchanged.
- Generalized and negative binomial coefficients stay exact: `binom(-3, 2)` is `6`, `binom(5, -1)` is `0`, and `binom(-1/2, k)` stays an exact rational symbolic coefficient without float contamination.
- Postfix `!` binds tighter than `^`: `-n!` is `-(n!)`, `2n!` is `2*(n!)`, `n!^2` is `(n!)^2`, and `(n!)!` is allowed. Prefix or lone `!` and double factorial `n!!` are rejected with positioned diagnostics; double factorial is out of scope (use `(n!)!` or `factorial(n)*factorial(n-1)`).
- Stirling numbers are out of scope.
- `multinomial(k1, k2, ...)` takes at least two comma-separated numeric parts; symbolic or invalid parts give a friendly worker error suggesting numeric parts or `binom(n, k)` for two symbolic parts.
- `perm(n, k)` and `arrangements(n, k)` alias `falling_factorial(n, k)`.
- `gamma(x)` calls Sage's gamma function; Greek `γ` normalizes to the ordinary variable `gamma` (`γ = 2`, `gamma*x`) and does not collide with the helper.
- `gaussian(mu, sigma, x)` is the normal PDF alias and intentionally has no `gaussian_*` companions; use `normal_*` for its CDF and statistics.
- `binomial(n, p, k)` is a 3-argument PMF, while `binom(n, k)` and `choose(n, k)` are 2-argument binomial coefficients; wrong-arity `binomial` points to them.
- Distribution helpers are direct scalar PDF/PMF functions, not distribution objects. Support conventions are closed-form without Piecewise truncation: exponential `x >= 0`, uniform `a <= x <= b`, geometric `k >= 1`, and binomial/Poisson `k >= 0`. Distribution families and their companions are unavailable on SymPy and Maxima and Qalculate!, PARI/GP, GNU Octave, and Julia (GNU Octave supports `gamma` but rejects combinatorics/factorials with a capability diagnostic; Julia supports `binom`/`choose`/`factorial`/postfix `!` with `big` lowering but rejects `gamma`/`perm`/`multinomial` and other unmapped helpers); `binom`, `choose`, `factorial`, `multinomial`, `perm`, `falling_factorial`, `rising_factorial`, `gamma`, and postfix factorial remain available on both SymPy and Maxima and on Qalculate!. Qalculate! lowers binomial calls to `comb` in the same argument order (for example `binom(n, j)` -> `comb(n, j)`; note bare `k` collides with a reserved Qalculate! physical-constant alias, so use concrete arguments or an assigned non-reserved name such as `j`), `perm(n, j)`/`arrangements(n, j)` to `perm(n, j)`, `falling_factorial(n, j)` to `factorial(n)/factorial(n-j)`, `rising_factorial(n, j)` to `gamma(n+j)/gamma(n)`, and `multinomial(...)` to factorial/gamma formulas, and rejects non-scalar structure arguments before dispatch. The generic `comb(n, k)` lowering shape therefore needs a non-reserved second variable name on Qalculate!. PARI/GP also supports combinatorics, factorials, and `gamma`: `binom`/`choose`/`(n; k)` lower to GP `binomial(n, k)`, `factorial`/postfix `!` lower to GP `n!` (integer factorial, not GP `factorial()` which returns a real), `perm`/`arrangements`/`falling_factorial` lower to falling factorial products or ratio formulas, `rising_factorial` to rising products/ratio, `multinomial(...)` to a factorial formula, and `gamma` to GP `gamma` (numeric); probability distributions remain unsupported and are rejected before worker dispatch with a PARI/GP diagnostic naming SageMath in Settings. GP factor/combinatorics output is normalized without GP syntax leaks.
- Discrete CDFs use an exact finite sum for concrete non-negative integer `k` and a symbolic Sage sum for symbolic `k`; concrete negative or non-integer `k` gives a friendly error.
- Parameters may be symbolic, including `lambda` and Greek `λ` (lowered as symbol `lambda`), exact rationals stay exact, and `approx`/plots work on returned expressions.
- Sampling and `rvs` helpers are deferred in v1; there are no distribution objects.

## Sage equivalents

- `binom(5, 2)` and `(5; 2)` lower to `binomial(5, 2)`.
- `5!` lowers to `factorial(5)`.
- `multinomial(3, 1, 2)` lowers to `__localcas_multinomial__(3, 1, 2)`.
- `perm(5, 2)` lowers to `falling_factorial(5, 2)`.
- `rising_factorial(5, 2)` and `gamma(5)` lower to the corresponding Sage functions.
- Distribution PDFs lower to exact Symbolic Ring expressions, for example normal PDF `exp(-((x-mu)^2)/(2*sigma^2))/(sqrt(2*pi)*sigma)` and binomial CDF `sum(binomial(n,j)*p^j*(1-p)^(n-j), j, 0, k)`.
- Companion moments lower to their closed-form exact expressions. On Maxima, `binom`/`choose` lower to `binomial`, `perm`/`falling_factorial` to `lc_falling`, `rising_factorial` to `lc_rising`, `multinomial` to `lc_multinomial`, and `gamma` to `gamma`; `(n; k)` and postfix factorial lower to `factorial`/`binomial` forms. On Qalculate!, `binom`/`choose` and `(n; k)` lower to `comb`, `perm`/`arrangements` to `perm`, `factorial`/`5!` to `factorial`, `falling_factorial` to `factorial(n)/factorial(n-k)`, `rising_factorial` to `gamma(n+k)/gamma(n)`, and `multinomial` to factorial formulas; Qalculate! uses exact rational output. On PARI/GP, `binom`/`choose`/`(n; k)` lower to `binomial(n, k)`, `factorial`/postfix `!` to `n!`, `perm`/`arrangements`/`falling_factorial` to falling products or ratio formulas, `rising_factorial` to rising products/ratio, `multinomial` to factorial formulas, and `gamma` to `gamma(x)`; copied with `Copy PARI/GP`. GNU Octave rejects combinatorics, factorials (`5!`, `factorial(5)`), and `binom`/`choose` before worker dispatch under combinatorics with a GNU Octave diagnostic naming SageMath in Settings; `gamma(x)` remains available and lowers to Octave `gamma` (numeric). Julia lowers `5!`/`factorial(5)` to `factorial(big(5))` and `binom(n, k)`/`choose(n, k)` to `binomial(big(n), k)` for arbitrary-precision results, while `gamma`, `erf`, `perm`, `multinomial`, `falling_factorial`, and `rising_factorial` are unmapped and rejected in lowering with Julia diagnostics.

## Pitfalls and diagnostics

- Double factorial `n!!` and lone prefix `!` are parser diagnostics; use `(n!)!` or `factorial(n)*factorial(n-1)`.
- Reserved names, built-in constants, and `i`/`I` cannot be assignment targets, symbolic constant names, or bindings; `gamma` stays unreserved because Greek `γ` normalizes to the ordinary variable `gamma`.
- Combinatorics helpers reject vectors, matrices, lists, and equations with positioned parser diagnostics; runtime non-scalars give friendly worker errors.
- `multinomial` with symbolic parts fails at runtime with a friendly suggestion; `binom` accepts symbolic arguments.
- `(n; k)` with three parts, missing parts, or invalid separators is rejected; the same `;` inside `[...]` means matrix rows.
- `semicolon` inside parentheses and inside brackets are separate contexts: `(5; 2)` is binomial and `[1; 2]` is a column matrix.
- Symbolic Greek `γ` is an ordinary variable, whereas `gamma(x)` is the helper function.
- Wrong-arity `binomial` (for example two or four args) gives a friendly diagnostic pointing to `binom`/`choose` for coefficients.
- Concrete negative or non-integer `k` in discrete CDFs gives a friendly error; symbolic `k` returns a symbolic sum.
- All distribution arguments are scalar; vectors, matrices, lists, and equations are rejected, and the worker survives errors.
- `normal_cdf` uses the usual normal distribution; `gaussian` has no `gaussian_*` companions.
- Sampling/rvs is out of scope in v1.
- Choosing SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, or Julia lists probability distributions as unavailable in Settings and the Help panel; selecting SageMath in Settings enables the distribution family and companion helpers. Combinatorics helpers still work on Maxima, which has no raw input escape hatch and no physical constants catalog, on Qalculate!, which also has no raw input escape hatch, limits free/bound variables to `x`, `y`, `z`, and `n` (assign other non-colliding names first), and rejects free identifiers colliding with Qalculate! units, constants, or functions before dispatch, and on PARI/GP, which supports combinators/factorials/gamma but rejects distributions, raw code, solve/calculus, units, constants, and symbolic transcendentals with PARI/GP diagnostics naming SageMath in Settings; GP factor output is normalized without `Mat(...)`/matrix syntax. GNU Octave rejects both combinatorics/factorials and probability distributions with GNU Octave diagnostics naming SageMath in Settings (`gamma(x)` remains available); select SageMath in Settings for those helpers. Julia supports combinatorics/factorials and binomial helpers with arbitrary-precision `big` lowering, while probability distributions, statistics, and unmapped `gamma`/`erf`/`perm`/`multinomial` helpers are rejected with Julia diagnostics naming SageMath in Settings.

## Examples

Evaluate a binomial coefficient:

```localcas
binom(5, 2)
```

Use the aliases:

```localcas
choose(5, 2)
```

Use the parenthesized binomial shortcut:

```localcas
(5; 2)
```

Evaluate a factorial:

```localcas
5!
```

Evaluate a multinomial coefficient:

```localcas
multinomial(3, 1, 2)
```

Evaluate permutations and factorials:

```localcas
perm(5, 2)
```

```localcas
falling_factorial(5, 2)
```

```localcas
rising_factorial(5, 2)
```

```localcas
gamma(5)
```

Evaluate a normal PDF:

```localcas
normal(0, 1, x)
```

Evaluate the gaussian PDF alias:

```localcas
gaussian(0, sigma, 0)
```

Evaluate a binomial PMF:

```localcas
binomial(10, 1/2, 5)
```

Evaluate a Poisson PMF:

```localcas
poisson(2, 3)
```

Evaluate exponential, uniform, and geometric distributions:

```localcas
exponential(2, x)
```

```localcas
uniform(0, 2, 1)
```

```localcas
geometric(1/2, 3)
```

Evaluate distribution CDFs and moments:

```localcas
normal_cdf(0, 1, 0)
```

```localcas
binomial_cdf(10, 1/2, 5)
```

```localcas
normal_mean(0, sigma)
```

```localcas
normal_variance(0, sigma)
```
