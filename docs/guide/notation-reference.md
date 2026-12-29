# Notation reference

Friendly input is whitespace-insensitive, single-line math. The live preview above the input shows how your input is parsed, and every result can be copied as LaTeX, Typst (via local pandoc), or as its equivalent backend code (`Copy Sage`, `Copy SymPy`, `Copy Maxima`, `Copy Qalculate`, `Copy PARI/GP`, `Copy Octave`, or `Copy Julia`). The examples below assume the default SageMath backend; SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia support the subsets listed in CAS backends and reject unsupported constructs with a friendly diagnostic instead of claiming they work.

## Canonical syntax


Friendly input is whitespace-insensitive, single-line math. The live preview
above the input shows how your input is parsed, and every result can be copied
as LaTeX, Typst (via local pandoc), or as its equivalent backend code (`Copy
Sage`, `Copy SymPy`, `Copy Maxima`, `Copy Qalculate`, `Copy PARI/GP`, `Copy
Octave`, or `Copy Julia`). The
examples below assume the default SageMath backend; SymPy, Maxima, Qalculate!,
PARI/GP, GNU Octave, and Julia support the
subsets listed in [CAS backends](backends.md) and reject unsupported
constructs with a friendly diagnostic instead of claiming they work.

- **Integral** (indefinite or definite): `int x^2 sin(x) dx`, `int x^2 dx, x=0..pi`, `int 0..pi sin(x) dx`, `int 1/(1+x^2) dx, x=-inf..inf` — `integrate(x**2*sin(x), x)`, `integrate(sin(x), (x, 0, pi))`
- **Step-by-step integration**: `steps(int x^2 dx)`, `steps(int 0..1 x^2 dx)`, `steps(int x*exp(x) dx)` — `__localcas_integration_steps__(x**2, 'x', None, None)`, `__localcas_integration_steps__(x**2, 'x', 0, 1)`
- **Derivative**: `d/dx (x^3 e^x)`, `d/dθ sin(θ)` — `diff(x**3*e**x, x)`
- **Limit**: `lim x->0 sin(x)/x`, `lim x->-inf 1/x`, `lim x->(pi/2) sin(x)` — `limit(sin(x)/x, x=0)`
- **Taylor series**: `taylor(sin(x))` → `x - x^3/6`, `taylor(ln(x), x=1)`, `taylor(exp(x), x=0, 5)` — `f.taylor(x, a, n)`
- **Numerical methods**: `nint(sin(x), x=0..pi)` → `2.0`, `nint x^2 0..4`, `nint(exp(-x^2), x=-inf..inf)`, `find_root(x^2 = 4, x=0..3)`, `find_root(x^2 - 4, x=0..3)`, `nsolve(cos(x) = x, x=0.7)` — `numerical_integral(sin(x), 0, pi)[0]`, `find_root(x**2-4, 0, 3)`, `sympy.nsolve(cos(x)-x, Symbol('x'), 0.7)`
- **Differential equations**: `y' == k*y` → `y(x) = C1*e^(k*x)`, `y' == k*y, y(0) == y0` → `y(x) = y0*e^(k*x)`, `y'(t) == -lambda*y(t)`, `y'' + omega^2 y == 0`, `y'' + omega^2 y == 0, y(0) == 1, y'(0) == 0` → `y(x) = cos(omega*x)`, `ode(y' = k*y, y, x)` — `dsolve(Eq(Function('y')(x).diff(x), k*Function('y')(x)), Function('y')(x))` (SymPy); Sage reference `desolve(diff(y(x), x) == k*y(x), y(x))`
- **Partial differential equations**: `u_t + c*u_x == 0` → `u(x, t) = F(x - c*t)`, `u_t == a*u_x`, `u_x + u_y == 0` → `u(x, y) = F(x - y)`, `u_t == 0` → `u(x, t) = F(x)`, `u_t == alpha*u_xx` (higher-order: parses/previews, solve reports first-order-only error) — `pdsolve(Eq(Derivative(Function('u')(x, t), t) + c*Derivative(Function('u')(x, t), x), 0), Function('u')(x, t))` (SymPy)
- **Laplace & Fourier transforms**: `laplace(1, t, s)` → `1/s`, `laplace(exp(-a*t), t, s)` → `1/(a + s)`, `inverse_laplace(1/(s + a), s, t)` → `exp(-a*t)`, `fourier(exp(-x^2), x, k)` → `sqrt(pi)*exp(-k^2/4)`, `inverse_fourier(sqrt(pi)*exp(-k^2/4), k, x)` → `exp(-x^2)` — `laplace_transform(expr, t, s, noconds=True)`, `inverse_laplace_transform(F, s, t)`, `fourier_transform(f, x, k/(2*pi))`, `inverse_fourier_transform(F, k, x/(2*pi))/(2*pi)` (SymPy); Sage reference `laplace(expr, t, s)`
- **Sum / product**: `sum 1/n^2, n=1..inf`, `prod n, n=1..5` — `sum(1/n**2, n, 1, oo)`, `product(n, n, 1, 5)`
- **Solve**: `solve(x^2 - 5x + 6 = 0, x)`, `solve(x^2 = 4)`, `solve(x^2 = 4, x)`, `x^2 - 5x + 6 == 0` (top-level auto-solve), `x^2 == -1`, `solve(x^2 == 4)`, `solve([x + y == 3, x - y == 1], [x, y])` — `solve(x**2-5*x+6==0, x)`, `__localcas_solve_auto__(x**2==-1)`
- **Algebra**: `simplify(x + x)`, `factor(x^2 - 1)`, `expand((x+1)^2)` — `simplify(x+x)`, `factor(x**2-1)`, `expand((x+1)**2)`
- **Combinatorics and factorials**: `binom(5, 2)` → `10`, `choose(5, 2)`, `(5; 2)` → `10`, `5!` → `120`, `n!`, `multinomial(3, 1, 2)` → `60`, `perm(5, 2)` → `20`, `arrangements(5, 2)`, `falling_factorial(5, 2)`, `rising_factorial(5, 2)`, `gamma(5)` → `24` — `binomial(5, 2)`, `factorial(5)`, `multinomial(3, 1, 2)`, `falling_factorial(5, 2)`, `rising_factorial(5, 2)`, `gamma(5)`
- **Probability distributions**: `normal(0, 1, x)`, `gaussian(0, sigma, 0)`, `binomial(10, 1/2, 5)` → `63/256`, `poisson(2, 3)` → `4/3*e^(-2)`, `exponential(2, x)`, `uniform(0, 2, 1)`, `geometric(1/2, 3)`; companions `normal_cdf(0, 1, 0)` → `1/2`, `binomial_cdf(10, 1/2, 5)` → `319/512`, `<family>_mean`, `<family>_variance`, `<family>_stddev` — closed-form Sage SR expressions; e.g. `normal` PDF `exp(-((x-mu)^2)/(2*sigma^2))/(sqrt(2*pi)*sigma)` and binomial CDF `sum(binomial(n,j)*p^j*(1-p)^(n-j), j, 0, k)`
- **Statistics and statistical mechanics**: `mean([1, 2, 3, 4])` → `5/2`, `variance([1, 2, 3, 4])` → `5/4`, `stddev([1, 2, 3, 4])` → `sqrt(5)/2`; `boltzmann(E, T)`, `fermi_dirac(0, 0, T)` → `1/2`, `bose_einstein(E, mu, T)` (support `E > mu`), `maxwell_boltzmann(m, T, v)` (`T > 0`, `m > 0`), `partition([[0, 1], [1, 3]], T)` → `1 + 3*exp(-1/T)` — `sum_i v_i/n` (population variance `1/n`), `exp(-E/T)`, `1/(exp((E-mu)/T)+1)`, `1/(exp((E-mu)/T)-1)`, `sqrt(2/pi)*(m/T)^(3/2)*v^2*exp(-m*v^2/(2*T))`, `sum_i g_i*exp(-E_i/T)` with `k_B = 1` energy-scale convention
- **Numeric approximation**: `approx(pi)`, `approx(pi, 10)` — `N(pi, digits=10)`
- **Plot**: `plot(sin(x))`, `plot(sin(x), x=-5..5)`, `plot x^2 0 2`, `plot sin(t)^2 -pi pi` — `plot(sin(x), (x, -5, 5), legend_label="sin(x)")`, `plot(x**2, (x, 0, 2), legend_label="x^2")`
- **Assignment**: `a = 5` then `a^2` — `a = 5`
- **Symbolic constant**: `phi = const`, then `d/dx (phi x^2)`, `int phi x dx` — `phi = var('phi')`
- **Built-in Sage constants**: `pi`/`π`, `e`, `golden_ratio` → `\phi`, `euler_gamma` → `\gamma_E`, `catalan` → `G`, `log2` → `\log(2)`, `khinchin` → `K_0`, `glaisher` → `A`, `twinprime` → `C_2`, `mertens` → `B_1`, `inf`/`oo`/`infinity`/`∞` → `\infty`; `approx(golden_ratio, 12)` → `1.61803398875` — `pi`, `e`, `golden_ratio`, `euler_gamma`, `catalan`, `log2`, `khinchin`, `glaisher`, `twinprime`, `mertens`, `oo`, `N(golden_ratio, digits=12)`
- **Physical constants (`#name`)**: `#c` → `299792458 m/s`, `#hbar * #c`, `#e / #m_e`, `#k_B`, `#epsilon_0`, `#speed_of_light`, `#speed_of_light_in_vacuum`; bare `e`, `c`, `h`, `G`, `k`, `R`, `m_e` keep their existing meanings — `__localcas_physical_constant__('c')` resolved at runtime via `scipy.constants`
- **Units & conversions**: `5 m to ft` → `16.40419948 ft`, `50 mph -> km/h` → `80.4672 km/h`, `5 ft + 2 in to m` → `1.5748 m`, `#g * 2 kg to N` → `19.6133 N`, `1 eV to J` → `1.602176634e-19 J`, `25 °C to °F` → `77 degF`, `1 kWh to MJ` → `3.6 MJ`, `sqrt(9 m^2)` → `3 m`, `sin(90 deg)` → `1`, `#hbar * #c to eV nm`, `#k_B * 300 K to eV`, `phi * unit(m)`, `unit(m)`, `2 eV to base` — `__localcas_quantity__(5, 'm')`, `__localcas_unit__('m')`, `__localcas_convert__(__localcas_quantity__(5, 'm'), 'ft')`, `'base'` target for `to base`
- **Vectors & vector calculus**: `[1, 2, 3]`, `[x, y, z]`, `[phi, 0, 1]`; dot `[1,2,3]*[x,y,z]` or `dot([1,2,3], [x,y,z])`; cross `[x,y,z] x [1,2,3]` (or `×`) or `cross(u, v)`; `norm([1,2,3])`; `grad(x^2*y + z^3, [x,y,z])`, `div([x^2*y, y*z, z^2], [x,y,z])`, `curl([x^2*y, y*z, z^2], [x,y,z])`, `laplacian(x^2*y + z^3, [x,y,z])` — `vector([...])`, `.dot_product(v)`, `.cross_product(v)`, `.norm()`, `.gradient(coords)`, `.div(coords)`, `.curl(coords)`, `sum(diff(f, v, 2) for v in coords)`
- **Matrices & linear systems**: `[[1, 2], [3, 4]]`, `[1, 2; 3, 4]`, `[1;2;3]`, `[1,0,0;0,1,0;0,0,1]`, `[1,0;0,1] * [x; y]`; `[[x, y], [1, phi]]`; `det([[1,2],[3,4]])`, `transpose(M)`, `inverse(M)`, `rank(M)`, `trace(M)`, `rref(M)`, `eigenvalues(M)`, `eigenvectors(M)`, `charpoly(M)`; `solve([x + y = 3, x - y = 1], [x, y])` — `matrix(SR, [[...], [...]]), M.det(), M.transpose(), M.inverse(), M.rank(), M.trace(), M.rref(), M.eigenvalues(), M.eigenvectors_right(), M.charpoly(), solve([...], [...], solution_dict=True)`
- **Complex numbers & phasors**: `(1 + 2i) * (3 - i)`, `2i`, `abs(3 + 4i)`, `exp(i*pi)`, `arg(i)`, `conjugate(3 + 4i)`, `conj`, `real_part`/`re`, `imag_part`/`im`; `polar(2, pi/3)`, `rect(2, pi/3)` — `(1+2*I)*(3-I)`, `abs(3+4*I)`, `exp(I*pi)`, `arg(I)`, `conjugate(3+4*I)`, `real_part(3+4*I)`, `imag_part(3+4*I)`, `2*exp(I*pi/3)`, `2*cos(pi/3) + I*2*sin(pi/3)`
- **Raw Sage escape hatch**: `sage: factor(x^2 - 1)` — sent to Sage as-is (with Sage preparsing)

Details worth knowing:

- **Implicit multiplication** works by juxtaposition: `2x`, `x sin(x)`,
  `(x+1)(x-1)`, `2(x+1)`. It has the same precedence as `*` and `/` and is
  left-associative, so `1/2x` means `(1/2)*x`.
- **Powers and unary minus**: `^` binds tighter than unary minus, so
  `-x^2` means `-(x^2)`. `^` is right-associative.
- **Paren-free prefix plot shorthand**: as a whole top-level input,
  `plot <expr> <lower> <upper>` and `plot <expr> <lower>..<upper>` plot the
  scalar expression over the inferred single free variable, e.g.
  `plot x^2 0 2`, `plot x^2 0..2`, and `plot sin(t)^2 -pi pi` lower to
  `plot(x**2, (x, 0, 2), legend_label="x^2")` style
  `plot(expr, (var, lower, upper), legend_label="...")` calls.
  Each bound is a bound atom: optional unary `+`/`-` on a number,
  identifier/constant (`inf`, `pi`, etc.), physical constant, or a
  parenthesized scalar expression such as `(2*pi)`. Bounds must be scalar and
  dimensionless; unit quantities and structural vectors/matrices/lists are
  rejected with positioned diagnostics. Whitespace-separated bounds are split
  deterministically, so implicit multiplication cannot swallow them. The
  expression must be scalar and have exactly one free variable after excluding
  built-in/reserved constants; zero or multiple free variables give a friendly
  diagnostic pointing to the explicit form `plot(expr, x=lower..upper)`.
  Prefix plot is whole-input top-level shorthand; use call syntax
  `plot(expr, x=lower..upper)` inside assignments or other expressions, and
  existing `plot(expr)` default-range and call forms are unchanged.
  Successful scalar unit-free result cards whose input has one free variable
  also offer a **Plot** next step that derives `plot(expr, var=-5..5)` using
  that actual free variable; plot outcomes themselves show no **Next steps**
  row.
- **Interactive plot windows**: successful friendly plot results on SageMath
  carry structured plot data and show **Open interactive plot** on their
  result cards; pending/cancelled/error entries, raw `sage:` plots, legacy or
  custom workers without `plot_data`, and missing/corrupt cache entries (after
  restart or when not already loaded in memory) never open an empty window and
  stay PNG-only. The separate per-entry window
  (`Plot — <input>`, immediate viewport native OS window with embedded
  fallback in headless contexts) has pan/zoom/box zoom/double-click reset,
  **Reset view**, **Auto-fit**, **Equal aspect**, **Grid**, hover
  coordinate/nearest-series readouts, series visibility toggles, and a
  parameter panel. Multi-series plots use `plot([sin(x), cos(x)], x=-5..5)`;
  discovered free parameters in the expression and bounds (excluding plot
  variable, reserved constants/functions, and current session variables)
  default to `1`, use an expanding `-5..=5` step `0.1` slider and finite text
  entry with inline validation preserving the last valid curve, and reset per
  parameter/all. Valid edits debounce ~`180 ms`, coalesce latest, discard stale
  responses, show `Pending — updating plot…`, and on backend error hide stale
  geometry while keeping the window/params and showing `Plot error: <message>`
  with **Retry**/**Reset**; copy actions copy the read-only summary with sorted
  substitutions (for example `a = 2, b = 1`), visible CSV (`series,x,y`), or
  legacy PNG path, never mutate history/selection/editor, and stored PNGs and
  exports stay unchanged. See **Interactive plot window** under Layouts, help,
  and shortcuts and the [Plots and numerics](plots-and-numerics.md)
  guide.
- **Constants and names**: `pi`/`π`, `inf`/`∞`, `e`, and Greek letters such as
  `θ`, `ω` are accepted; Greek letters map to their ASCII names for Sage.
  Variables do not need to be declared — unbound symbols become symbolic
  variables automatically. Previously assigned names keep their values.
- **Symbolic constants**: `name = const` declares a symbolic constant such as
  `phi = const` (rejected with a PARI/GP diagnostic; PARI/GP supports only
  value assignments; GNU Octave and Julia also reject symbolic constant declarations
  because they are numeric-focused). Symbolic constants stay symbolic in results instead of
  becoming values, including through `d/dx`, `int`, and `lim`; for
  example `d/dx (phi x^2)` keeps `phi`. Built-in names (`pi`, `e`, `inf`,
  `golden_ratio`, function and command names) and reserved `__` worker names
  can't be declared as constants or used as ordinary assignment targets (e.g.
  `matrix = 5` is rejected). Redeclaring a constant is harmless, and a later
  `name = <expression>` assignment replaces it with a value. Qalculate! rejects
  constant declarations (`phi = const`) with a positioned Qalculate! diagnostic
  naming SageMath in Settings while still supporting value assignments. PARI/GP
  rejects `phi = const` too and supports value assignments.
- **Built-in Sage constants**: friendly notation recognizes the exact Sage
  symbolic constants `pi`/`π`, `e`, `golden_ratio` (`\phi` preview),
  `euler_gamma` (`\gamma_E`), `catalan` (`G`), `log2` (`\log(2)`),
  `khinchin` (`K_0`), `glaisher` (`A`), `twinprime` (`C_2`), `mertens`
  (`B_1`), `inf`/`oo`/`infinity`/`∞` (`\infty`, with unary minus for
  `-infinity`), and imaginary `i`/`I`. They are copied from Sage's own
  namespace and evaluated exactly/symbolically through Sage (no hardcoded
  numeric approximations in Rust); use `approx(golden_ratio, 12)` →
  `1.61803398875` or `approx(const, digits)` for decimals. They work with
  `diff`/`d/dx`, `int`, `lim`, `simplify`, `solve`, `taylor`, plots, and
  session replay. `phi` is **not** reserved: `phi = const` (and Greek `φ`) is
  an ordinary user symbolic constant that coexists with `golden_ratio`.
  Built-in constants (including `golden_ratio`, `euler_gamma`, `catalan`,
  `log2`, `khinchin`, `glaisher`, `twinprime`, `mertens`, `infinity`) cannot be
  assigned, declared with `name = const`, or used as binding variables in
  integrals, derivatives, limits, sums/products, taylor, plot, solve, numerical
  methods, ODEs, PDEs, or transforms; `i`/`I` keep their imaginary-unit
  diagnostics. There are no uppercase Sage class aliases (`GoldenRatio`),
  no `NaN`, and no `golden`/`phi` aliases; use raw `sage:` as the escape hatch
  on SageMath. On the SymPy backend the same friendly built-in names are
  available: `pi`, `e`, `golden_ratio`, `euler_gamma`, `catalan`, and `log2`
  map to SymPy constants, while `khinchin`, `glaisher`, `twinprime`, and
  `mertens` use mpmath values at default precision when available (otherwise
  stay symbolic). On the Maxima backend only basic `pi`, `e`, `i`/`I`, and
  `inf` map to Maxima `%pi`, `%e`, `%i`, and `inf`; the named Sage constants are
  rejected with an unsupported diagnostic. On the Qalculate! backend only
  `pi`/`π`, `e`, `i`/`I`, `golden_ratio` (lowered to Qalculate `golden`),
  `catalan`, and `inf`/`oo`/`infinity` (lowered to `infinity`) are supported;
  other named Sage constants (`euler_gamma`, `log2`, `khinchin`, `glaisher`,
  `twinprime`, `mertens`) are rejected with a Qalculate! diagnostic. On the
  PARI/GP backend only `pi`/`π` (GP `Pi`), `e` (GP `exp(1)`), `i`/`I` (GP `I`),
  and `inf`/`oo`/`infinity` (GP `oo`) are supported; named Sage constants are
  rejected with a PARI/GP diagnostic. On the GNU Octave backend only `pi`,
  `e` (`exp(1)`), `i`/`I` (`1i`), and `inf`/`oo`/`infinity` (`Inf`) are mapped;
  named Sage constants are not mapped or usable there. On the Julia backend
  only `pi`, `e` (`exp(1)`), `i`/`I` (`im`), and `inf`/`oo`/`infinity`
  (`Inf`) are mapped; named Sage constants are not mapped or usable there.
  Symbolic transcendental
  functions with
  free symbolic variables are rejected in PARI/GP lowering (use numeric or
  constant arguments, or SageMath in Settings).
- **Physical constants (`#name`)**: prefix a physical constant with `#`
  to keep it distinct from ordinary variables: `#c` → `299792458 m/s`,
  `#hbar * #c`, `#e / #m_e`, `#k_B`, `#epsilon_0`. On SageMath and SymPy,
  supported names are the exact SciPy aliases `c`/`speed_of_light`, `mu_0`,
  `epsilon_0`, `h`/`Planck`, `hbar`, `G`/`gravitational_constant`, `g`,
  `e`/`elementary_charge`, `eV`/`electron_volt`, `R`/`gas_constant`,
  `alpha`/`fine_structure`, `N_A`/`Avogadro`, `k`/`Boltzmann`/`k_B`,
  `sigma`/`Stefan_Boltzmann`, `Wien`, `Rydberg`, `m_e`/`electron_mass`,
  `m_p`/`proton_mass`, `m_n`/`neutron_mass`, and `u`/`atomic_mass`, or
  case-sensitive lowercase normalized slugs of any
  `scipy.constants.physical_constants` key (runs of non-`[a-z0-9]` become `_`;
  e.g. `#speed_of_light_in_vacuum`, `#electron_mass`). On Qalculate!, `#name`
  resolves only the curated Qalculate! catalog's 19 verified physical constants
  plus the 5 supported mathematical constants: `#c`/`#speed_of_light`,
  `#h`/`#Planck`, `#hbar`, `#G`/`#gravitational_constant`, `#g`,
  `#e`/`#elementary_charge`, `#eV`, `#R`/`#gas_constant`,
  `#alpha`/`#fine_structure`, `#N_A`/`#Avogadro`,
  `#k`/`#Boltzmann`/`#k_B`, `#sigma`/`#Stefan_Boltzmann`, `#Rydberg`,
  `#m_e`, `#m_p`, `#m_n`, `#u`/`#atomic_mass`, `#epsilon_0`, and `#mu_0`;
  `#Wien`, unknown/unavailable names, and non-curated slugs are rejected in
  lowering with a Qalculate! diagnostic naming SageMath in Settings. `#` is a
  single-atom prefix, not a comment or operator,
  and must immediately precede an ASCII name with no whitespace (`#c` works,
  `# c` is malformed); `#` alone, `##`, non-ASCII names, uppercase/malformed
  slugs, unknown simple names, and `#i`/`#I` (use bare `i`/`I`) get positioned
  parser diagnostics, and unknown `#foo_bar` slugs give a friendly worker
  error naming the constant. **Collision table**: bare `c`, `h`, `G`, `k`,
  `R`, `m_e`, `m_p`, `m_n`, `u`, `alpha`, `sigma`, `eV`, `Planck`, `N_A`,
  `Wien`, `Rydberg`, etc. remain ordinary variables/parameters; bare `e` is
  Euler's number (`#e` is elementary charge); bare `i`/`I` are the imaginary
  unit; bare `pi`/`π` remain pi; physical constants always require `#`.
  Physical constants are **approximate** runtime floats resolved by the worker
  lazily from the installed `scipy.constants` database (with its units,
  uncertainties, and CODATA provenance; exact mathematical constants remain
  bare/Sage). Unit-bearing `#name` constants carry their SciPy units (`#c` is
  `m/s`, `#g` is `m/s^2`, `#hbar` is `s J`, `#k_B` is `J/K`) so they compose
  with friendly unit conversions such as `#hbar * #c to eV nm` and
  `#k_B * 300 K to eV`;
  dimensionless constants remain ordinary scalars. Values/arithmetic,
  `approx`, calculus, plots, session replay, and Copy Sage work on SageMath;
  `#name` values, arithmetic, and `approx` work on SymPy as scalar floats
  without unit metadata because units and plots require SageMath. On
  Qalculate!, `#name` values are curated static catalog values with units and
  work with unit composition, conversions, and Qalculate!'s supported
  arithmetic/calculus; `approx` and plots are unsupported there. Maxima has
  no physical constants: `#name` is rejected with a capability diagnostic
  naming SageMath in Settings, and the Constants catalog shows a friendly
  unavailable note with no rows. PARI/GP also has no physical constants:
  `#name` is rejected before worker dispatch, the Constants catalog shows
  `Physical constants are unavailable in the PARI/GP backend; select SageMath
  in Settings for physical constants.` with no stale Sage, SciPy, or
  Qalculate! rows, and the `#` picker stays empty with the capability note.
  GNU Octave also has no physical constants: `#name` is rejected before worker
  dispatch, the Constants catalog shows `Physical constants are unavailable in
  the GNU Octave backend; select SageMath in Settings for physical constants.`
  with no stale Sage, SciPy, or Qalculate! rows, and the `#` picker stays empty
  with the capability note. On
  SageMath and SymPy the constants are also
  available in the runtime SciPy constants catalog loaded from the active
  backend's Python (no numeric SciPy values or physical-constant tables are
  hardcoded in Rust/JSON for those runtime catalogs); Qalculate! uses its own
  curated built-in catalog in Rust with static values, titles, descriptions,
  units, and `Qalculate! built-in catalog` provenance, with no Sage or SciPy
  rows. `#` syntax is `case-sensitive` and no sampling/rvs helpers are
  provided. If SciPy is missing on SageMath/SymPy, `#name` evaluation gives a
  friendly error stating that SciPy (`scipy.constants`) could not be imported
  and the worker survives while Sage constants remain usable; the Constants
  catalog instead shows an unavailable warning naming the active backend's
  Python. Raw `sage:` code is untouched on SageMath and rejected on SymPy,
  Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia.
- **Constants picker (`#`)**: typing `#` opens an in-place, searchable
  constants picker that filters aliases, titles, slugs, symbols, values, and
  descriptions as you type. Selecting a physical constant inserts its
  conventional short alias (`#c`, `#hbar`, `#k_B`, `#N_A`, ...); selecting a
  specific alias row (for example `#speed_of_light`) inserts that alias, and
  constants without a preferred alias use the fallback `#slug`.
  On SageMath and SymPy, static Sage mathematical constants remain listed and
  insertable when SciPy is absent, with a friendly unavailable note for
  physical constants. On Maxima the `#` picker stays empty with the Maxima
  capability note and no static Sage rows. On Qalculate! the `#` picker lists
  the built-in Qalculate! catalog's mathematical and physical entries with
  preferred aliases and fallback `#slug`, and needs no SciPy load. On PARI/GP,
  GNU Octave, and Julia the `#` picker stays empty with the physical-constants
  capability note and no stale rows.
- **Units and conversions**: numeric literals followed by a unit expression
  are quantities (`5 m`, `5m`, `5 m/s^2`, `100 km/h`), evaluated against an
  offline exact-factor catalog. **Collision rule**: on SageMath, SymPy, and
  Maxima, bare identifiers keep their ordinary variable/constant meaning (`m`,
  `s`, `G`, `phi`, etc.; `i`/`I` remain imaginary units), and a unit is
  recognized only after a numeric literal, inside a conversion target, or
  inside the explicit `unit(...)` escape — so `5 m` is five meters while `5*m`
  multiplies by variable `m`, `x m` stays implicit variable multiplication, and
  `unit(m)` is the quantity 1 m (`2 * unit(m)` and `phi * unit(m)` stay
  symbolic while carrying units). On Qalculate!, free identifiers colliding
  with its units (including prefixed spellings), physical constants, or
  functions are rejected in lowering before dispatch, so use `5 m`/`unit(m)`
  quantities and assigned non-colliding names for symbols. PARI/GP and GNU
  Octave reject all unit quantities, `unit(...)`, conversions, and physical
  constants before worker dispatch with their own capability diagnostics naming
  SageMath in Settings. Unit expressions support implicit or `*` multiplication,
  `/`, parentheses (`J/(kg K)`), integer or rational powers (`m^2`, `s^-1`,
  `m^(1/2)`), and attached exponent shorthands (`m2`, `s-1`) whose exponent
  must be adjacent to its unit with no whitespace (`m 2` and `5 m 2` are not
  exponent shorthand); whitespace between unit factors, operators, and
  parentheses is otherwise ignored. Immediate SI prefixes (`km`, `mm`, `cm`,
  `µm`/`μm`/`um`, `nm`,
  `MeV`, `GeV`, `kPa`, `ns`, `kWh`, `kcal`, ...), plural/long aliases
  (`meters`, `feet`, `seconds`, ...), and common non-SI/physics units are
  included: SI base and derived units plus `min`, `h`, `day`, `L`, `t`, `ft`,
  `in`, `yd`, `mi`, `lb`, `eV` family, `Å`/`angstrom`, `fm`, `barn`,
  `u`/`amu`, `au`, `ly`, `pc`, `bar`, `atm`, `torr`/`mmHg`, `cal`/`kcal`,
  `erg`, `dyn`, `G`/`gauss`, `Mx`, `Oe`, `deg`/`rad`/`arcmin`/`arcsec`, `sr`,
  `rpm`, `mph`, and `kWh`. Unicode symbols are accepted (`Ω`/`ohm`, `Å`,
  `µ`/`μ` micro prefixes, `°`, `°C`, `°F`). Conversions use `to` or `->` at
  the end of an expression (`5 m to ft`, `50 mph -> km/h`); the target may be
  a unit expression, `base` (SI base units), or `optimal` (`to optimal` is
  deferred / not implemented yet and reports a positioned friendly diagnostic
  suggesting `to base` or an explicit unit). Conversion and arithmetic require
  matching dimensions: incompatible dimensions (`5 m to s`), incompatible
  arithmetic (`5 m + 2 s`), malformed or unknown units, and non-scalar
  quantities give positioned parser diagnostics or friendly worker errors
  while the worker survives. Base dimensions are length, mass, time, current,
  temperature, amount, and luminous intensity; angles (`rad`, `deg`, `°`) are
  dimensionless factors (`sin(90 deg)` gives `1`), trig accepts
  dimensionless/angle arguments, and `exp`/`log`/`ln` and other transcendentals
  require dimensionless arguments. `sqrt` and powers carry dimensions
  (`sqrt(9 m^2)` gives `3 m`; rational exponents are supported). Affine
  Celsius/Fahrenheit literals convert to Kelvin internally for arithmetic
  (`25 °C` is `298.15 K`); conversions to/from `°C`/`°F` apply the affine
  offset (`25 °C to °F` gives `77 degF`), and compound units containing affine
  temperature units are rejected. Results without an explicit `to` display SI
  base units after addition/dimension normalization by default; explicit
  conversions display the requested target unit. Results render with units in
  text using ASCII canonical ids (`16.40419948 ft`, `1.602176634e-19 J`,
  `77 degF`) and in LaTeX (`16.40419948\,\mathrm{ft}`,
  `\mathrm{m}/\mathrm{s}^{2}`, `77\,{}^\circ\mathrm{F}`, `\Omega`), using
  exact terminating decimals where possible, scientific notation for extreme
  magnitudes, and 10 significant digits for repeating rational conversions;
  `approx`/`N` preserve units while approximating the numeric coefficient.
  Symbolic Sage constants compose with units, and `#name` physical constants
  carry runtime SciPy unit metadata (`#c` is `m/s`, `#hbar` is `s J`, `#k_B`
  is `J/K`) so `#hbar * #c to eV nm` and `#k_B * 300 K to eV` work;
  dimensionless `#name` constants stay ordinary scalars. Copy Sage lowers
  quantities/conversions to the internal `__localcas_quantity__`,
  `__localcas_unit__`, and `__localcas_convert__` helpers, while raw `sage:`
  is untouched. Provenance is offline with no network: the exact-factor unit
  catalog uses exact SI definitions and defined conversion factors (for
  example `1 in = 0.0254 m`, `1 eV = 1.602176634e-19 J`, `1 kWh = 3.6 MJ`,
  `0 °C = 273.15 K`), while `#name` physical constants are approximate runtime
  values with CODATA provenance from the installed SciPy `scipy.constants`
  database. On Qalculate!, `#name` physical constants are curated static values
  from the built-in `Qalculate! built-in catalog` (no Sage or SciPy rows), with
  units and titles/descriptions derived from the same metadata table used by
  lowering. **Units and conversions are supported on SageMath and Qalculate!**: on SymPy,
  Maxima, PARI/GP, GNU Octave, and Julia, unit quantities, `unit(...)`, conversions,
  and unit-bearing physical-constant composition are rejected before worker
  dispatch, unit picker rows are withheld with a capability note, and the
  result-card **Convert to…** action is omitted (GNU Octave and Julia also hide all
  scalar next steps while matrix actions remain). Qalculate! supports unit quantities,
  `unit(...)`, conversions, `to base`, affine temperatures (`degC` lowers to
  `celsius`, `degF` to `fahrenheit`), unit gauss (`G` -> `gauss`; physical
  `#G` -> `G`), unit pickers, conversion quick fixes, and **Convert to…**;
  incompatible dimensions such as `5 m to s` and `5 m + 2 s` are rejected
  before `qalc` with Qalculate! diagnostics. Qalculate! results use exact
  rational output (`fractions exact`), for example `5 m to ft` renders
  `(6250/381) ft`.
- **Unit and conversion picker**: unit suggestions open automatically after
  `unit(` and after `to ` / `-> ` with trailing whitespace; `Ctrl+Space` at a
  unit position such as `9.81 ` opens the full searchable unit picker grouped
  by category, and typing while it is open continues filtering. Conversion
  target pickers filter to dimension-compatible units when the left-hand
  dimension is reliably inferred (`5 m to ` shows length units including `ft`,
  `in`, and `km`; `100 km/h to ` shows speed; temperature shows temperature
  units). When the dimension is unknown, all units are shown grouped by
  category and searchable, and filtering never guesses a wrong category.
  Successful quantity result cards with a known dimension and compatible
  units also offer a **Convert to…** next step (for example `5 m`, or the
  inner `5 m` of an existing `5 m to ft` conversion) that opens the
  app-level result-card compatible-unit picker described below; quantities
  with unknown dimensions or no compatible units show no conversion action.
- **Result-card Next steps**: successful `Outcome::Value` result cards show
  the same action rows in Rail history cards and the Desk result card, after
  the copy actions and **Show steps** button: a wrapped **Next steps** row
  whose buttons are derived from the input AST only (no extra worker or
  network calls, and every derived expression must compile through the
  friendly parser; buttons show their derived input in the hover tooltip).
  - **Scalar, unit-free expressions** with exactly one free variable (ignoring
    the imaginary unit) offer **Plot**, **Differentiate**, **Integrate**, and
    **Solve = 0** in that order, skipping actions whose derived input does not
    compile. For example `x^2 - 1` offers **Plot** (`plot(x^2 - 1, x=-5..5)`),
    **Differentiate** (`d/dx (x^2 - 1)`), **Integrate**
    (`int (x^2 - 1) dx`), and **Solve = 0** (`x^2 - 1 == 0`); `t^2` derives
    its range and differential with `t`, and single-character Greek variables
    such as `θ` work too. **Differentiate** and **Integrate** appear only
    when the variable is a single-character differential variable (one ASCII
    letter or Greek letter); multi-character names such as `theta` keep
    **Plot** and **Solve = 0** only. Expressions with zero or multiple free
    variables, matrix/vector/equation/control forms, unit-bearing expressions,
    physical constants, and operator forms such as `solve(...)`, `steps(...)`,
    `plot(...)`, ODE/PDE shorthand, and transforms offer no scalar actions.
  - **Quantities** with a known dimension offer **Convert to…** when at least
    one compatible unit exists. Clicking it opens an app-level picker anchored
    at the button (clicking again toggles it closed) with a search field and
    rows reusing the offline unit picker metadata, grouped by category and
    filtered to dimension-compatible units only, with signature, description,
    and example hover metadata and selected-row details. The search field
    takes focus when the picker opens and exposes a persistent accessible name
    and description, so typing filters, `Up`/`Down` move the highlighted row
    and scroll it into view, and `Enter` accepts without a pointer click;
    selected-row metadata renders outside the scrolling list so it stays
    visible in long lists and narrow windows. Choosing a row submits
    `source to unit` (for example `5 m to ft` from `5 m`) as a new pending,
    selected history entry through the normal bridge path; editor input,
    diagnostics, and assist popups stay untouched, and editor focus returns on
    close. Escape dismisses the picker without clearing editor input or
    disturbing the editor assist popup; an outside click, new submission,
    selection change, or entry invalidation (entry removed, outcome no longer a
    value, raw/plot kind, action mismatch, or no compatible rows) also closes
    it. The picker is clamped inside narrow windows and works in Rail and Desk
    layouts and active light/dark/editor color schemes.
  - **Matrices** with a known unit-free shape offer matrix actions after
    deriving `command(source)` from the input expression (or the right-hand
    side of an assignment): square matrices offer `det`, `inverse`,
    `eigenvalues`, and `transpose`, while non-square matrices offer
    `transpose` only (for example `[1,2;3,4]` derives `det([1,2;3,4])`,
    `inverse([1,2;3,4])`, `eigenvalues([1,2;3,4])`, and
    `transpose([1,2;3,4])`; `[1;2;3]` derives `transpose([1;2;3])`). Matrices
    with unknown, mismatched, or unit-bearing entries show no matrix actions.
  - **Hidden and failure states**: the **Next steps** row is hidden entirely
    for pending, cancelled, error, plot, and raw `sage:` outcomes and kinds,
    parse failures, constant declarations, and when no valid derived action
    exists or compiles; quantities with unknown dimensions or no compatible
    units hide their conversion action. Clicking a derived next-step action (like **Show
    steps** and **Convert to…** selection) submits a new pending, selected
    history entry through the normal bridge path without replacing or clearing
    the current editor input, diagnostics, assist popup, or focus. Worker
    errors from a derived action (for example a singular `inverse(...)`) are
    shown in that new history entry while the worker survives for the next
    calculation. Existing copy actions and **Show steps** remain unchanged.
- **Inline and error-card quick fixes**: deterministic quick-fix buttons
  appear inline in the input card with the active input diagnostic and hint,
  and on error result cards next to the backend copy action (**Copy Sage** on
  SageMath entries, **Copy SymPy** on SymPy entries, **Copy Maxima** on Maxima
  entries, **Copy Qalculate** on Qalculate! entries, **Copy PARI/GP** on
  PARI/GP entries, **Copy Octave** on GNU Octave entries, **Copy Julia** on Julia entries). Each button is a native,
  keyboard-accessible control with a hover tooltip that states the exact
  rewrite and that the input is only rewritten and will not be evaluated until
  you press Enter or submit. Clicking one rewrites the editor at the exact
  token or span (UTF-8 safe), places the cursor after the replacement, clears
  stale popup/history-cursor state, refreshes the live preview and
  diagnostics, and focuses the editor. It never evaluates or submits, and does
  not change history or change selection.
  Suggestions are deterministic, deduplicated, capped at three per rule, and
  derived only from local parsing, diagnostics, and the existing
  unit/Help/constants catalogs; no extra worker calls, network access,
  or new dependencies are used, and every candidate rewrite must compile
  through the friendly parser before it is offered. Rules:
  - **Unit and name typos**: in unit positions such as `unit(fot)` or
    `5 m to fot`, `fot` offers `Replace fot with ft` (rewriting `unit(fot)`
    to `unit(ft)` and `5 m to fot` to `5 m to ft`), while `unit(kgg)` offers
    `Replace kgg with kg` (rewriting to `unit(kg)`); an unknown simple physical constant such as
    `#spe` offers `Replace with #c` (rewriting to `#c`) from the active loaded
    constants catalog (SciPy runtime on SageMath/SymPy or the built-in
    Qalculate! catalog on Qalculate!; PARI/GP, GNU Octave, and Julia have no loaded
    catalog and skip constant fixes); an unknown command/function such as `simplfy(x)` offers
    `Replace simplfy with simplify` (rewriting to `simplify(x)`) using only the
    Help command/function registry. Candidates must pass the similarity
    threshold and compile; short queries, unrelated catalogs, and
    missing-catalog constant fixes are skipped.
  - **Delimiter repair**: unclosed opening delimiters append their closer
    (`(2 + 3` offers `Add )` and rewrites to `(2 + 3)`, `[1, 2` offers
    `Add ]` and rewrites to `[1, 2]`), and an unambiguous unmatched extra
    closer is removed (`2)` offers `Remove )` and rewrites to `2`, `[1, 2]]`
    offers `Remove ]` and rewrites to `[1, 2]`). Mismatched delimiters such
    as `(2]` are never rewritten into invalid input.
  - **Equation operator**: a top-level single `=` that is not an assignment
    offers `Use == to solve` (for example `x^2 = 4` rewrites to
    `x^2 == 4`); valid leading assignments (`x = 4`, `phi = const`),
    explicit `solve(...)` calls, and nested equals are never offered this fix.
  - **Conversion dimension mismatch**: on an error result card for an
    incompatible conversion such as `5 m to s`, quick fixes offer
    dimension-compatible target units only (`Replace s with m` rewrites to
    `5 m to m`, `Replace s with km` rewrites to `5 m to km`, and
    `Replace s with cm` rewrites to `5 m to cm`) and rewrite only the target
    span; unknown source dimensions and compatible conversions show no fix.
  - **Auto-solve unknown count**: on an error result card for a top-level `==`
    equation with two or more free unknowns (after filtering session names
    and constants), such as `x + y == 3`, each unknown gets a button:
    `Solve for x` rewrites the whole trimmed input to `solve(x + y == 3, x)`
    and `Solve for y` rewrites it to `solve(x + y == 3, y)`. Zero-unknown and
    single-unknown auto-solve equations, explicit `solve(...)`, and
    assignments show no solve quick fix.
  - **Unknown physical constant**: a runtime unknown `#slug` error such as
    `#sped_of_light` offers `Replace with #c` (rewriting to `#c`) from the
    active loaded constants catalog only (SciPy runtime on SageMath/SymPy or
    the built-in Qalculate! catalog on Qalculate!; unavailable on PARI/GP and
    GNU Octave),
    rewriting the exact `#token` span. If the active constants catalog is unavailable, the input is
    raw `sage:`, or no candidate passes the threshold, no fix is shown.
  Valid assignments (`x = 4`, `phi = const`), explicit `solve(...)` calls, and
  raw `sage:` input never show quick fixes (raw `sage:` suppresses all quick
  fixes). Quick-fix rows render with native egui controls, wrap in narrow
  windows, have accessible labels and hover tooltips, and work in Rail and
  Desk layouts and active light/dark/editor color schemes. Hovering a button
  does not steal focus from the editor; clicking it focuses the editor, and
  keyboard/mouse handling for popups and **Next steps** is unchanged.
- **Step-by-step integration**: `steps(...)` and **Show steps** require the
  SageMath backend (advanced Sage-only helpers); on SymPy, Maxima,
  Qalculate!, PARI/GP, GNU Octave, and Julia they are rejected or hidden. On SageMath, `steps(...)` wraps exactly one integral argument in any
  of the three `int` forms: `steps(int x^2 dx)`,
  `steps(int x^2 dx, x=0..1)`, and `steps(int 0..1 x^2 dx)` (for example
  `steps(int x*exp(x) dx)` for integration by parts). The worker runs SymPy's
  `manualintegrate` rule tree and lists each step with its rule label (constant
  rule, Power rule, reciprocal rule, trig/exp/arctan/erf rules, substitution
  `u = ...`, rewrite as ..., and integration by parts/cyclic parts), its
  sub-integrand, and the intermediate `rule.eval()` antiderivative. Alternative
  rules pick the first viable branch; unsupported integrands give a friendly
  error suggesting `try int(...) or simplify` and divergent or unevaluable
  definite bounds also give a friendly error. Indefinite results end in `+ C`;
  definite results evaluate the antiderivative at the bounds (including
  numeric and symbolic bounds) and include the evaluation step. Unit-bearing
  expressions and non-scalar integrands are rejected with friendly errors and
  the worker survives errors. Results render as multi-line plain text and as
  LaTeX in a `\begin{aligned}...\end{aligned}` aligned environment with escaped
  step descriptions and typeset equations. Completed successful top-level
  integral results also show a **Show steps** button in the shared result
  action row (Rail history cards and Desk result card): clicking it submits
  the wrapped `steps(...)` walkthrough as a new pending history entry without
  clearing or replacing the current editor input, hides it for non-integral
  results, entries already using `steps(...)`, and pending/cancelled/plot/raw
  entries, and shows worker errors in that new entry while the worker survives.
  **Show steps** stays separate from and unchanged by the wrapped **Next
  steps** row described above; both share the same derived-entry submission
  behavior that preserves editor input, diagnostics, assist popup, and focus.
  Copy Sage lowers `steps(...)` to
  `__localcas_integration_steps__(integrand, 'var', lower_or_None, upper_or_None)`
  where indefinite bounds and one-sided values are `None` (lower_or_None /
  upper_or_None). Wrong-arity, non-integral, or nested `steps(...)` calls give
  positioned parser diagnostics, while ordinary `int ...` integration behavior
  is unchanged.
- **Taylor series**: syntax is `taylor(expr)`, `taylor(expr, x=a)`, or
  `taylor(expr, x=a, n)`. Defaults are `a=0` (Maclaurin) and `n=3`; terms
  through degree `n` are returned as a truncated polynomial (no `O(...)`
  remainder), and `n` must be a non-negative integer. With one argument, the
  expansion variable is inferred only when `expr` has exactly one free symbol;
  otherwise pass it explicitly, e.g. `taylor(x*y, x=0)`. Declared symbolic
  constants stay symbolic, e.g. after `phi = const`,
  `taylor(sin(phi*x), x=0, 3)` keeps `phi`. Examples: `taylor(sin(x))` →
  `x - x^3/6`, `taylor(ln(x), x=1)`, `taylor(exp(x), x=0, 5)`.
- **Numerical methods**: `nint(expr, x=a..b)` computes a numerical definite
  integral through Sage's `numerical_integral` and returns only the numeric
  value (the error estimate is discarded): `nint(sin(x), x=0..pi)` → `2.0`,
  `nint(exp(-x^2), x=-inf..inf)` → `1.7724538509055139`. The prefix shorthand
  `nint <integrand> <a>..<b>` works too, e.g. `nint x^2 0..4` or
  `nint sin(x) 0..pi`: bounds are bound atoms (numbers, constants/variables,
  signed atoms such as `-inf`, or parenthesized expressions), and the
  integration variable is inferred when the integrand has exactly one free
  variable. With no or several free variables (including a symbolic constant
  in a multi-symbol integrand) it reports a positioned diagnostic directing to
  the explicit call form `nint(expr, x=a..b)`. The range is required (there
  are no default bounds), and in the explicit form bounds are ordinary
  expressions that may use `inf`/`-inf` while the variable is a validated
  binding name.
  `find_root(expr-or-equation, x=a..b)` finds a bracketed root through Sage's
  `find_root`; both `find_root(x^2 - 4, x=0..3)` and
  `find_root(x^2 = 4, x=0..3)` return `2.0`. The bracket needs a sign change;
  otherwise a friendly error is shown. `nsolve(equation, x=guess)` requires an
  equation with `=` or `==` and a numeric starting guess, and uses SymPy's `nsolve`
  because Sage 10.10 has no global `nsolve`:
  `nsolve(cos(x) = x, x=0.7)` → `0.739085133215161`; non-convergence or an
  invalid guess gives a friendly error suggesting another guess. Results are
  floating-point approximations shown at full precision; optional
  precision/digits is not supported in this first cut (use `approx` on a
  symbolic integral for decimal control). Reserved names, including `i`/`I`,
  are rejected as range/guess variable bindings. The declared variable must
  match the expression's free variable(s): a mismatch (for example
  `nint(x, t=0..2)` or `find_root(x^2 - 4, t=0..3)`) gives a friendly error
  naming the declared variable and found free variables. `nint` accepts
  constant integrands with no free variable such as `nint(1, x=0..1)`, while
  `find_root` and `nsolve` require the declared variable to appear
  (`nsolve(x^2 = 4, y=2)` is rejected before SymPy runs). Declared symbolic
  constants such as `phi = const` are treated as constants during variable
  validation (so `phi` is not reported as a mismatch), but numeric methods
  still need them to resolve to numbers; an unresolved symbolic constant
  gives a friendly error, and reassigning it to a number (`phi = 2`) makes it
  usable.
- **Differential equations**: ODEs require the SageMath backend; the separate
  SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia backends reject `y' == ...` and `ode(...)` with
  an unsupported diagnostic. `'` is a postfix derivative on the dependent
  name: `y'` is the first derivative with respect to the default independent
  variable `x`, `y''` is second order, and `y'(t)`/`y''(t)` name an explicit
  independent variable `t`. Prime is distinct from factorial `!`
  (postfix factorial is supported; see Combinatorics and factorials). A
  top-level differential equation with
  `==` auto-solves: `y' == k*y` → `y(x) = C1*e^(k*x)`,
  `y' == k*y, y(0) == y0` → `y(x) = y0*e^(k*x)` (literal
  `y(0) == 1` gives `e^(k*x)`), `y'(t) == -lambda*y(t)` solves with respect
  to `t`, and `y'' + omega^2 y == 0` returns the harmonic family (displayed
  in exponential form with `C1`/`C2`). Optional comma-separated initial
  conditions use `==`, e.g. `y'' + omega^2 y == 0, y(0) == 1, y'(0) == 0` →
  `y(x) = cos(omega*x)`; initial conditions must be `y(point) == value` or
  `y'(point) == value` and, when given, their count and derivative orders
  must match the ODE order (one for first order, `y` and `y'` for second
  order). The explicit form `ode(equation, y, x)` accepts `=` or `==` for
  the equation and initial conditions (do not mix operators) and supports
  optional initial conditions: `ode(y' = k*y, y, x, y(0) = 1)`. Supported
  scope is first-order linear ODEs and linear constant-coefficient
  second-order ODEs (homogeneous or with simple forcing); nonlinear terms,
  variable-coefficient second-order equations, higher-order equations,
  systems, malformed primes/initial conditions, conflicting independent
  variables, reserved names, and `i`/`I` bindings give positioned parser
  diagnostics or friendly worker errors. Algebraic equations with `==` and
  no derivative are handled by the top-level equation auto-solve shorthand for
  a single unknown (use `solve(equation, variable)` or
  `solve([equations], [variables])` for explicit control). Non-dependent symbols such as `k`,
  `omega`, and `lambda`, and declared symbolic constants such as
  `phi = const`, remain symbolic parameters. ODEs are solved with SymPy's
  `dsolve` because Sage 10.10's `desolve` is brittle for unconstrained
  second-order parameters; the equivalent Sage form for reference is
  `desolve(diff(y(x), x) == k*y(x), y(x))`.
- **Partial differential equations**: PDEs require the SageMath backend; the
  separate SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia backends reject PDE suffix shorthand
  with an unsupported diagnostic. Textbook suffix shorthand works inside
  top-level `==` PDE equations: `u_t` is ∂u/∂t, `u_x` is ∂u/∂x, repeated or
  mixed suffix letters mean higher or mixed partial derivatives (`u_tt`,
  `u_xx`, `u_xy`), and bare `u` in the same equation refers to the dependent
  function. The base name is the dependent field and independent variables are
  inferred from the suffixes present in canonical order `x, y, z, t` filtered
  to those present, e.g. `u_t + c*u_x == 0` uses `u(x, t)` and
  `u_x + u_y == 0` uses `u(x, y)`; `u_t == 0` also uses `u(x, t)` so its
  general solution is `F(x)`. Suffix interpretation is contextual: it applies
  only to top-level `==` equations containing at least one `base_<suffix>`
  identifier whose suffix uses only the letters `x`, `y`, `z`, `t`; ordinary
  identifiers such as `v_0`, `T_1`, and `x_max`, non-PDE expressions,
  assignments (`u_t = 5`), `solve(...)`, ODE prime shorthand (`y' == ...`),
  and raw `sage:` keep their existing meaning. Reserved names and `i`/`I`
  bases are rejected with positioned diagnostics; malformed or inconsistent
  suffixes, multiple dependent fields, and initial/boundary conditions (not
  supported in this first cut) also give positioned diagnostics. Symbolic
  parameters and declared symbolic constants (`c = const`, `alpha = const`)
  stay symbolic. **Only first-order PDEs are currently supported** through
  SymPy 1.14 `pdsolve` (in two independent variables): `u_t + c*u_x == 0` →
  `u(x, t) = F(x - c*t)`, `u_t == a*u_x` → `u(x, t) = F(x + a*t)` (equivalent
  to `F(a*t + x)`), `u_x + u_y == 0` → `u(x, y) = F(x - y)`, and
  `u_t == 0` → `u(x, t) = F(x)`. Higher-order PDEs such as heat
  `u_t == alpha*u_xx`, wave `u_tt == c^2*u_xx`, and Laplace
  `u_xx + u_yy == 0`, plus nonlinear or otherwise unsupported/failed
  `pdsolve` cases, parse and preview normally but fail at solve time with a
  friendly error stating that only first-order PDEs are currently supported;
  raw `sage:` remains the escape hatch. See SymPy's PDE documentation:
  https://docs.sympy.org/latest/modules/solvers/pde.html.
- **Laplace and Fourier transforms**: transforms require the SageMath backend;
  the separate SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia backends reject them with an
  unsupported diagnostic. Four
  three-argument commands are
  available: `laplace(expr, t, s)`, `inverse_laplace(expr, s, t)`,
  `fourier(expr, x, k)`, and `inverse_fourier(expr, k, x)`. The first argument
  must be a scalar expression (equations, vectors, matrices, and lists are
  rejected at parse time; runtime non-scalars give a friendly worker error).
  The next two arguments are plain variable-name bindings, must be distinct,
  and cannot be reserved names or `i`/`I`; malformed, missing, or extra
  arguments get positioned diagnostics. The source variable may be absent from
  a constant input such as `laplace(1, t, s)`, but the target variable must be
  fresh: it cannot appear free in the input expression or be a declared
  symbolic constant, and declared symbolic constants also cannot be source or
  target variables. Other free symbols and declared symbolic constants such as
  `phi = const` stay symbolic parameters.
  Laplace uses the standard one-sided transform `∫_0^∞ f(t)e^{-st}dt`:
  `laplace(1, t, s)` → `1/s`, `laplace(exp(-a*t), t, s)` → `1/(a + s)`,
  `laplace(t^2, t, s)` → `2/s^3`, and `laplace(sin(omega*t), t, s)` →
  `omega/(omega^2 + s^2)`. Inverse Laplace uses the causal convention on the
  domain `t >= 0`: a pure `Heaviside(t)` factor from SymPy's result is
  stripped, so `inverse_laplace(1/(s + a), s, t)` → `exp(-a*t)`,
  `inverse_laplace(1/s, s, t)` → `1`, and
  `inverse_laplace(s/(s^2 + omega^2), s, t)` → `cos(omega*t)`.
  Fourier uses the physics non-unitary angular-frequency convention
  `F(k) = ∫ f(x)e^{-ikx}dx` with inverse
  `f(x) = (1/(2π))∫F(k)e^{ikx}dk`: `fourier(exp(-x^2), x, k)` →
  `sqrt(pi)*exp(-k^2/4)` and
  `inverse_fourier(sqrt(pi)*exp(-k^2/4), k, x)` → `exp(-x^2)`. Localcas
  evaluates all four transforms with SymPy 1.14 (Sage 10.10 has only a partial
  `laplace`/`inverse_laplace` and no symbolic `fourier`) and formats results
  through the normal Sage/LaTeX result pipeline; equivalent SymPy calls are
  `laplace_transform(expr, t, s, noconds=True)`,
  `inverse_laplace_transform(F, s, t)`,
  `fourier_transform(f, x, k/(2*pi))`, and
  `inverse_fourier_transform(F, k, x/(2*pi))/(2*pi)`. Unsupported or
  unevaluated transform forms (for example `laplace(exp(t^2), t, s)` or
  `fourier(exp(x^3), x, k)`) return a friendly error naming the command and
  unsupported form rather than a raw traceback, and the worker survives; raw
  `sage:` remains the escape hatch. This first cut covers basic
  SymPy-evaluable scalar forms; general piecewise, distributional, or
  assumption-dependent forms may be unsupported.
- **Combinatorics and factorials**: `binom(n, k)` and `choose(n, k)` are
  aliases for Sage `binomial(n, k)`, and `(n; k)` is the parenthesized
  binomial shortcut requiring exactly two comma-free expressions separated by
  one `;` (whitespace-insensitive, nested expressions allowed, e.g.
  `(n + 1; 2)` and `(5; 2 + 1)`); ordinary `(expr)` is unchanged. The
  generalized and negative binomial coefficients stay exact: `binom(-3, 2)` → `6`,
  `binom(5, -1)` → `0`, and `binom(-1/2, k)` remains an exact rational
  symbolic coefficient without float contamination. `factorial(n)` and
  postfix `n!` compute factorials (`5!` → `120`, `0!` → `1`); postfix `!`
  binds tighter than `^` (precedence: `-n!` is `-(n!)`, `2n!` is `2*(n!)`,
  `n!^2` is `(n!)^2`, and `(n!)!` is allowed). Prefix or lone `!` and double
  factorial `n!!` are rejected with positioned diagnostics; double factorial is
  out of scope for this cut (use `(n!)!` or `factorial(n)*factorial(n-1)`).
  `multinomial(k1, k2, ...)` takes comma-separated numeric parts (at least
  two) and matches Sage `multinomial`; symbolic or invalid parts give a
  friendly worker error suggesting numeric parts or `binom(n, k)` for two
  symbolic parts. `perm(n, k)` and `arrangements(n, k)` alias
  `falling_factorial(n, k)` (`perm(5, 2)` → `20`); `falling_factorial`,
  `rising_factorial`, and `gamma` are also available, e.g. `gamma(5)` → `24`
  and `gamma(1/2)` → `sqrt(pi)`. `gamma(x)` calls Sage's gamma function
  internally, while Greek `γ` normalizes to `gamma` and remains an ordinary
  variable (`γ = 2`, `gamma*x`) that does not collide with the helper.
  Combinatorics helpers reject vectors, matrices, lists, and equations with
  positioned parser diagnostics; runtime non-scalars give friendly worker
  errors. Double factorial and Stirling numbers are out of scope. Combinatorics,
  factorials, and `gamma` also work on PARI/GP (lowered to GP `binomial`,
  postfix `!`, and factorial-product formulas; GP `gamma` is numeric);
  probability distributions remain unsupported there, and GNU Octave rejects
  combinatorics and factorials as an unsupported capability.
- **Probability distributions**: distribution helpers require the SageMath
  backend; the SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia backends reject them with an
  unsupported diagnostic.
  Direct scalar PDF/PMF helpers with companion
  `<family>_cdf`, `<family>_mean`, `<family>_variance`, and `<family>_stddev`
  functions (no distribution objects; help category Statistics). Families are
  `normal` (also the `gaussian` PDF alias), `binomial`, `poisson`,
  `exponential`, `uniform`, and `geometric`; `gaussian(mu, sigma, x)` has no
  `gaussian_*` companions, so use `normal_*` for its CDF/statistics. Examples:
  `normal(0, 1, x)`, `gaussian(0, sigma, 0)` → exact
  `1/(sqrt(2*pi)*sigma)` (canonical Sage display `1/2*sqrt(2)/(sqrt(pi)*sigma)`),
  `binomial(10, 1/2, 5)` → `63/256`, `poisson(2, 3)` → `4/3*e^(-2)`,
  `normal_cdf(0, 1, 0)` → `1/2`, `binomial_cdf(10, 1/2, 5)` → `319/512`,
  `exponential(2, x)`, `uniform(0, 2, 1)`, `geometric(1/2, 3)`, and
  `normal_mean(0, sigma)`. `binomial(n, p, k)` is the 3-argument PMF, while
  `binom(n, k)` and `choose(n, k)` remain 2-argument binomial coefficients
  (wrong-arity `binomial` points to them). Closed forms are algebraic on their
  documented support conventions without Piecewise truncation: exponential
  support `x >= 0`, uniform support `a <= x <= b`, geometric support `k >= 1`,
  and binomial/Poisson support `k >= 0`. Discrete CDFs use an exact finite sum
  for concrete nonnegative integer `k` and a symbolic Sage sum for symbolic
  `k`; concrete negative or non-integer `k` gives a friendly error. Parameters
  may be symbolic, including `lambda`/Greek `λ` (lowered as the Sage symbol
  `lambda`), exact rationals stay exact, and `approx`/`N` and plots work on
  returned expressions. All arguments are scalar (vectors, matrices, lists,
  and equations are rejected with positioned parser diagnostics or friendly
  worker errors, and the worker survives); sampling/`rvs` is deferred in v1.
- **Statistics and statistical mechanics**: list statistics and
  statistical-mechanics helpers require the SageMath backend; the SymPy,
  Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia backends reject `mean`/`variance`/`stddev` as statistics and
  `boltzmann`, `fermi_dirac`, `bose_einstein`, `maxwell_boltzmann`, and
  `partition` as advanced Sage-only helpers. List statistics `mean(v)`,
  `variance(v)`, and `stddev(v)` take one vector/list of scalar values and use
  the population convention `1/n` (population variance divides by `n`), e.g.
  `mean([1, 2, 3, 4])` → `5/2`, `variance([1, 2, 3, 4])` → `5/4`,
  `stddev([1, 2, 3, 4])` → `sqrt(5)/2` (canonical display
  `1/2*sqrt(5)`). Values may be exact rationals or symbolic expressions;
  symbolic constants stay symbolic, and runtime non-vectors, empty lists,
  matrices, strings, and non-scalar entries give friendly worker errors while
  the worker survives. Statistical-mechanics helpers use the `k_B = 1`
  energy scale convention: `T` denotes `k_B * T_physical` (no `k_B` constant is
  added). `boltzmann(E, T)` = `exp(-E/T)`;
  `fermi_dirac(E, mu, T)` = `1/(exp((E-mu)/T)+1)`;
  `bose_einstein(E, mu, T)` = `1/(exp((E-mu)/T)-1)` with support `E > mu`;
  `maxwell_boltzmann(m, T, v)` =
  `sqrt(2/pi)*(m/T)^(3/2)*v^2*exp(-m*v^2/(2*T))` with `m > 0` and `T > 0`;
  and `partition(levels, T)` accepts `levels` as a bracket matrix literal of
  `[energy, degeneracy]` rows (at least one row, exactly two columns) and
  returns `Z(T) = sum_i g_i*exp(-E_i/T)`, e.g.
  `partition([[0, 1], [1, 3]], T)` → `1 + 3*exp(-1/T)`. All arguments are
  scalar except the partition levels matrix; malformed partition shapes are
  rejected with positioned parser diagnostics, and runtime non-scalars plus
  concrete `T <= 0` (or mass `m <= 0` for Maxwell-Boltzmann) give friendly
  worker errors while symbolic `T`/`m` stay symbolic and the worker survives.
  Symbolic constants such as `phi = const` compose, and `approx`/`N` and
  plots work on returned expressions (for example
  `plot(maxwell_boltzmann(1, 1, v), v=0..3)`). There are no distribution
  objects and no `mean_energy` or `expectation` helper; the canonical average
  energy relation is `U = T^2 * d/dT ln Z` using existing differentiation, e.g.
  `T^2*d/dT ln(partition([[0, 1], [1, 3]], T))`. `maxwell_speed`,
  `mean_energy`, and `expectation` are deferred in v1.
- **Bounds and limit targets** (leading integral bounds and limit targets)
  must be a bound atom: a number, identifier/constant, signed atom, or a
  parenthesized expression (e.g. `int 0..(2*pi) x dx`, `lim x->(pi/2) sin(x)`).
  The comma form `int f dx, x=a..b` accepts any expressions as bounds.
- **Equations**: a leading `name = expression` is a session assignment
  (`a = 5` remains an assignment), and `name = const` declares a symbolic
  constant. A top-level equation written with `==` (no assignment `=`, no
  ODE/PDE shorthand) auto-solves for its single unknown through the existing
  single-argument solve machinery: `x^2 == -1` returns the complex roots
  `x = -i, i` (typeset as the existing solve result), `x^2 - 5x + 6 == 0`
  returns the quadratic roots `x = 2, 3` (existing solve result order/typeset),
  and after `a = const` the equation `x^2 == a` solves symbolically for `x`.
  Unknown inference excludes assigned values, unit variables, and declared
  symbolic constants; zero or multiple free unknowns give a friendly error
  naming the variable(s) and suggesting `solve(equation, x)` or
  `solve([equations], [variables])`. `CompiledCalculation.input` keeps the
  source text, the live preview uses the normal solve-call LaTeX,
  `__localcas_solve_auto__(lhs==rhs)` is the Copy Sage lowering, and results,
  replay, worker survival, and errors behave like existing `solve(...)`.
  Inside `solve(...)`, `ode(...)`, `find_root(...)`, and `nsolve(...)`,
  equations accept `=` or `==` (for example `solve(x^2 == 4)`,
  `solve([x + y == 3, x - y == 1], [x, y])`, `find_root(x^2 == 4, x=0..3)`,
  and `nsolve(cos(x) == x, x=0.7)`), while `=` and `==` remain distinct
  tokens with positioned diagnostics for malformed, mixed, or extra equation
  operators. Top-level ODE shorthand still uses `==` with prime notation
  (for example `y' == k*y`), and PDE suffix shorthand keeps priority.
  `solve(equation)` infers the variable only when exactly one free symbol
  remains (assigned names count as values, so after `a = 5` the equation
  `a*x^2 = 4` has one free symbol `x`); with several free symbols it returns a
  friendly error asking you to pass the variable, e.g.
  `solve(x + y = 1, x)`. PARI/GP rejects `solve(...)`, `nsolve(...)`, equation
  lists, and top-level `==` auto-solve before worker dispatch with a PARI/GP
  diagnostic naming SageMath in Settings; GP lowering metadata still uses `==`
  for the GP equality operator, while `=` remains the assignment operator.
  GNU Octave likewise rejects `solve(...)`, `nsolve(...)`, equation lists, and
  top-level `==` auto-solve under solving equations with a GNU Octave
  diagnostic naming SageMath in Settings. Julia likewise rejects `solve(...)`,
  `nsolve(...)`, equation lists, and top-level `==` auto-solve under solving
  equations with a Julia diagnostic naming SageMath in Settings.
- **Vectors and vector calculus**: `[a, b, c]` creates a Sage vector;
  components may be any scalar friendly expressions (including symbolic
  constants, e.g. `[phi, 0, 1]`; nested vectors are rejected, and vector
  powers are unsupported — use `norm(u)`, `dot(u, u)`, or components).
  Vector `+`/`-` is elementwise, `*` between two vectors
  is the dot product (`[1,2,3]*[1,2,3]` → `14`, `[1,2,3]*[x,y,z]` →
  `x + 2y + 3z`), and scalar scaling works on either side (`2*[1,2,3]`,
  `[1,2,3]*2`, `x*[1,2,3]`, `[1,2,3]*x`). Explicit `dot(u, v)`,
  `cross(u, v)`, and `norm(u)` are also available. The cross-product shortcut
  is `u x v` (or `u×v`) only between vector literals, with or without spaces
  (`[1,2,3] x [1,2,3]`, `[1,2,3]x[1,2,3]`, `[x,y,z] x [1,2,3]`); `x` stays
  an ordinary variable everywhere else, so use `cross(u, v)` for vector
  variables and `*` for scalar multiplication. Numeric cross misuse such as
  `[1,2,3] x 2` or `2 x [1,2,3]` is rejected with a friendly diagnostic, while
  `[1,2,3] x y` remains implicit multiplication by `x` and `y`. `grad(f, [x, y, z])`,
  `div(F, [x, y, z])`, `curl(F, [x, y, z])`, and `laplacian(f, [x, y, z])`
  compute vector calculus (`div(...)` is a function; `/` remains division).
  The coordinate list may be omitted only when the expression (or vector
  field) has exactly one free symbol, e.g. `grad(x^2)`. Declared symbolic
  constants (`name = const`) count as free symbols, so after `phi = const`
  write `grad(phi*x^2, [x])`; `div`/`curl` also require the coordinate list
  length to match the vector field dimension (e.g. a 3-component field needs
  explicit `[x, y, z]`). Otherwise pass coordinates explicitly such as
  `[x, y, z]`. Symbolic constants stay symbolic through vector calculus, e.g.
  `grad(phi*x^2, [x])`. SymPy also supports vectors, while Maxima, Qalculate!,
  and PARI/GP reject vectors and vector calculus before worker dispatch with
  their own diagnostics naming SageMath in Settings. GNU Octave supports
  vector literals lowered to column vectors with `dot`, `cross`, and `norm`
  (use `dot(u, v)` because Octave `u * v` differs in semantics), but vector
  calculus commands (`grad`, `div`, `curl`, `laplacian`) are not mapped and are
  rejected in lowering. Julia supports vector literals (`[1, 2, 3]` stays
  `[1, 2, 3]`) with `dot`, `cross`, and `norm`, while vector calculus commands
  (`grad`, `div`, `curl`, `laplacian`) are unmapped and rejected in lowering.
- **Matrices and linear systems**: matrices can be written with nested
  bracket rows or MATLAB-style semicolon-separated rows inside single
  brackets. `[[1, 2], [3, 4]]` and `[1, 2; 3, 4]` both create the same 2x2
  Sage matrix over the symbolic ring; `[1;2;3]` is a 3x1 column matrix (not
  a vector), and `[1,0,0;0,1,0;0,0,1]` is the 3x3 identity. In semicolon
  literals commas separate entries within a row and top-level semicolons
  separate rows; rows must be non-empty and equal length, entries must be
  scalar expressions, and leading/trailing/double semicolons, empty entries,
  ragged rows, and nested vectors/matrices get positioned diagnostics.
  `[1, 2, 3]` remains a vector literal, and semicolons inside parentheses
  remain the binomial shortcut `(n; k)`, so `(5; 2)` and `[1; 2]` coexist
  unambiguously. For nested-bracket literals rows are non-empty
  comma-separated bracket lists of equal length, and entries may be any
  scalar friendly expressions (ragged, empty, or nested row literals get
  positioned diagnostics; matrix-valued commands are rejected as entries).
  Matrix `+`/`-` is elementwise only between matrices with the same shape;
  matrix `+`/`-` scalar or vector produces a friendly error instead of
  shifting the diagonal, and scalar scaling works on either side (`2*M`,
  `M*2`, `x*M`, `M*x`). `*` is shape-aware via Sage: matrix × vector yields
  a vector (`[[1,2],[3,4]]*[x,y]` → `(x + 2y, 3x + 4y)`), matrix × matrix
  is matrix multiplication (`[1,0;0,1] * [x; y]` is the 2x1 column matrix
  with entries `x` and `y`), and vector × vector remains the dot product
  shortcut.
  Integer division and rational entries stay exact in matrices,
  determinants, inverses, and systems (e.g. `x + 1/2` stays `x + 1/2`, not
  `x + 0.5`); decimal literals stay approximate and `approx(...)` works as
  before.
  `det(M)`, `transpose(M)`, `inverse(M)`, `rank(M)`, `trace(M)`, `rref(M)`,
  `eigenvalues(M)`, `eigenvectors(M)`, and `charpoly(M)` are available;
  `det`, `inverse`, `trace`, `eigenvalues`, `eigenvectors`, and `charpoly`
  require square matrices, `inverse` also requires a nonsingular matrix, and
  `transpose`, `rank`, and `rref` accept rectangular matrices. Mismatched
  shapes and wrong operand types produce friendly errors from the worker.
  Semicolon literals compose with the same operations, e.g.
  Successful matrix result cards with a known unit-free shape show **Next
  steps** matrix actions derived from the input AST (or an assignment's
  right-hand side): `det`, `inverse`, `eigenvalues`, and `transpose` for
  square matrices, and `transpose` only for non-square matrices, with the
  derived expression displayed in each tooltip. Matrix actions are hidden for
  unknown shapes, mismatched products/operations, unit-bearing entries, and
  non-value outcomes; errors from a derived action (such as a singular
  `inverse`) appear in the new history entry while the worker survives.
  `det([1, 2; 3, 4])` → `-2`, `inverse([1, 2; 3, 4])`, and
  `eigenvalues([2, -1; -1, 2])` → `{1, 3}`;
  `eigenvalues([[2,-1],[-1,2]])` displays as `{1, 3}`;
  `det([[x, y], [1, phi]])` stays symbolic as `phi*x - y`; `inverse` and
  `rref` return matrices typeset as matrices. Solve linear systems with a list
  of equations and a list of variables: `solve([x + y = 3, x - y = 1], [x, y])`
  → `x = 2, y = 1`; symbolic parameters/constants stay symbolic when the
  variable list is passed explicitly (the omitted-variable-list form infers
  all free symbols in the equations, including declared constants, so pass
  `[x, y]` for parameterized systems). Single equations use
  `solve(equation, variable)` with one variable and reject vector variable
  lists (including assigned vectors/matrices). Inconsistent, underdetermined,
  or malformed systems return friendly errors; consistent redundant
  overdetermined equations are accepted. `div(...)` remains the divergence
  function, unrelated to determinants or division (`/` is division). PARI/GP
  supports matrix literals and `det`, `transpose`, `inverse`, `rank`, `trace`,
  `charpoly`, and `eigenvalues` (lowered to `matdet`, `mattranspose`, `^-1`,
  `matrank`, `trace`, `charpoly`, and `polroots(charpoly(...))`); `rref` and
  `eigenvectors` are rejected as not implemented, matrices are stored in GP
  and normalized before display, solve systems are rejected, and vectors above
  remain unsupported. GNU Octave supports matrix literals lowered to
  `[row; row]`, matrix multiplication, `det`, `transpose`, `inverse` (`inv`),
  `rank`, `trace`, `rref`, and `eigenvalues` (`eig`), with matrix **Next
  steps** available; `eigenvectors` and `charpoly` are unmapped and rejected
  in lowering, solve systems are rejected under solving equations, and all
  scalar next steps remain hidden. Julia supports space-separated matrix
  literals (`[1 2; 3 4]`, with single-column matrices preserved as 2-D via
  `[1; 2; 3;;]` and `[[1]]` as `[1;;]`), matrix multiplication, `det`, `transpose`,
  `inverse` (`inv`), `rank`, `trace` (`tr`), and `eigenvalues` (`eigvals`) with
  matrix **Next steps** available; `rref`, `eigenvectors`, and `charpoly` are
  unmapped and rejected in lowering, solve systems are rejected under solving
  equations, and all scalar next steps remain hidden.
- **Complex numbers and phasors**: both `i` and `I` denote the imaginary
  unit in friendly input, so `(1 + 2i) * (3 - i)` → `5i + 5`, `2i`, and
  `abs(3 + 4i)` → `5` work with normal implicit multiplication (`2i`, `i θ`,
  and `i(θ)`). `i`/`I` are reserved: they cannot be assignment targets
  (`i = 5`), symbolic constant names (`I = const`), or variable names in
  integrals (`int x di`), derivatives (`d/di`), limits (`lim i->0`),
  sums/products (`sum ..., i=1..2`), `taylor`, `plot`, `solve`, `nint`,
  `find_root`, `nsolve`, or ODE dependent/independent variables (`ode(...)`,
  `y'(i)`); the parser
  reports a positioned diagnostic explaining the imaginary unit and suggesting
  another variable name such as `j`, or raw `sage: var('i')` to create a
  literal symbolic variable named `i`. `j` remains an ordinary variable, and
  raw `sage:` input is unchanged. `exp(i*pi)` simplifies to `-1` while
  `exp(i*theta)` stays symbolic; declared constants such as `phi = const`
  stay symbolic in complex expressions. Helpers: `arg(z)`, `conjugate(z)`
  (alias `conj`), `real_part(z)` (alias `re`), and `imag_part(z)` (alias
  `im`) lower to Sage's `arg`, `conjugate`, `real_part`, and `imag_part`;
  these unary helpers reject vector/matrix operands with a friendly error from
  the worker. Phasor helpers `polar(r, theta)` → `r*exp(I*theta)` and
  `rect(r, theta)` → `r*cos(theta) + I*r*sin(theta)` require scalar operands:
  vector/matrix literals are rejected at parse time, and non-scalar runtime
  values (vectors, matrices, lists, or equations) produce a friendly error
  from the worker. Previews render `i` as `\mathrm{i}` (e.g. `2i` →
  `2\mathrm{i}`), and `abs` applies to complex values (it remains Sage's
  built-in `abs`, so non-scalar `abs` arguments give Sage's usual error).
  Helper arity is enforced at parse time (`polar`/`rect` take two arguments;
  unary helpers take one). PARI/GP supports complex numbers and numeric phasors
  (`i`/`I` lowers to GP `I`, `conjugate`/`conj` to `conj`, `real_part`/`re` to
  `real`, `imag_part`/`im` to `imag`, `arg` to `arg`, and `polar`/`rect` to
  `exp`/`cos`/`sin` formulas); symbolic `exp(i*theta)` and other symbolic
  transcendental calls are rejected because GP returns truncated series, and
  named Sage constants are rejected. GNU Octave also supports complex numbers
  and phasors: `i`/`I` lower to `1i`, `conjugate`/`conj` to `conj`,
  `real_part`/`re` to `real`, `imag_part`/`im` to `imag`, `arg` to `arg`,
  `polar(r, theta)` to `((r)*exp(1i*(theta)))`, and `rect(r, theta)` to
  `((r)*cos(theta)+1i*(r)*sin(theta))` with compound operands parenthesized.
- **Raw Sage**: raw backend code requires the SageMath backend; the SymPy,
  Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia backends reject `sage:` input
  with
  `unsupported by SymPy backend: raw backend code; select SageMath in Settings
  for raw backend code.` (or the corresponding Maxima, Qalculate!, PARI/GP,
  GNU Octave, or Julia diagnostic; GNU Octave reserves the `octave:` prefix
  and Julia reserves the `julia:` prefix while both still reject raw code).
  On SageMath, lines starting with `sage:`
  are sent to Sage with Sage's
  preparser applied and share the same session namespace. They have no
  friendly LaTeX preview; the result is typeset via Sage's `latex()` when
  possible, otherwise plain text/stdout is shown. Raw statements that produce
  no value (such as `print(...)` or `rawvar = 2`) show only their stdout, not a
  `None` result.
- **Not in friendly notation (use `sage:`)**: multiple statements, function
  definitions, general lists/matrices (other than vector and matrix literals),
  inequalities, nonlinear systems.
- **Cancellation**: each running calculation has a **Cancel** button. A
  cancelled running calculation is killed and the worker restarts, replaying
  previously recorded assignments and successful raw Sage state (variables,
  functions, etc.) in order in a strict namespace so dependencies fail loudly
  instead of becoming symbolic placeholders. If a replay entry still fails, it
  is reported and dropped, affected queued work gets an error outcome, and
  later calculations continue normally. Queued calculations run in order.


## Alternatives and assumptions

- The capability subsets of SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia apply to every construct in this reference. Unsupported constructs fail before worker dispatch with a positioned diagnostic naming the feature and SageMath in Settings; select SageMath in Settings to use them.

## Sage equivalents

- Each canonical syntax row lists its equivalent SageMath lowering above; `Copy Sage` and the backend copy actions copy the compiled lowering for the active entry's backend.

## Pitfalls and diagnostics

- Use `sage:` for multiple statements, definitions, inequalities, and general Sage programming; friendly input is single-line math.
- Unsupported feature families on non-SageMath backends fail before worker dispatch with a positioned diagnostic naming the feature and SageMath in Settings.
- Cancellation kills and restarts the active worker and replays recorded assignments; failed replay entries are reported and dropped.

## Examples

Evaluate a friendly integral:

```localcas
int x^2 dx
```

Evaluate a unit conversion:

```localcas
5 m to ft
```

Evaluate a matrix determinant:

```localcas
det([[1, 2], [3, 4]])
```
