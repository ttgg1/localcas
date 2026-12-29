# Vectors and matrices

Localcas supports vector literals and vector calculus, nested and MATLAB-style semicolon matrices, matrix algebra, eigenvalues and eigenvectors, and linear systems. These operations are supported on both SageMath and SymPy; matrices and linear systems are also supported on Maxima, while vectors and vector calculus are unavailable on Maxima and fail before worker dispatch with `unsupported by Maxima backend: vectors; select SageMath in Settings for vectors.` Qalculate! does not support matrices, vectors, vector calculus, or solve systems; those constructs fail before worker dispatch with `unsupported by Qalculate! backend: matrices; select SageMath in Settings for matrices.` or `unsupported by Qalculate! backend: vectors; select SageMath in Settings for vectors.` PARI/GP supports matrices (literals, `det`, `transpose`, `inverse`, `rank`, `trace`, `charpoly`, and `eigenvalues`) but rejects `rref`/`eigenvectors` as not implemented and rejects vectors, vector calculus, and solve systems with `unsupported by PARI/GP backend: vectors; select SageMath in Settings for vectors.` or `unsupported by PARI/GP backend: solving equations; select SageMath in Settings for solving equations.` GNU Octave supports matrix literals (`[[...]]` and semicolon rows lower to `[row; row]`), matrix multiplication, `det`, `transpose`, `inverse` (`inv`), `rank`, `trace`, `rref`, and `eigenvalues` (`eig`), plus vector literals lowered to column vectors (`transpose([...])`) with `dot(u, v)`, `cross`, and `norm`; use `dot(u, v)` because Octave's `u * v` differs in semantics from the friendly vector product. GNU Octave rejects `eigenvectors`/`charpoly` and vector calculus commands (`grad`, `div`, `curl`, `laplacian`) as unmapped functions and rejects solve systems with `unsupported by GNU Octave backend: solving equations; select SageMath in Settings for solving equations.` Julia supports numeric/exact matrix and vector literals (space-separated matrix cells `[1 2; 3 4]`; single-column matrices keep their 2-D shape with Julia's trailing `;;` separator, so `[1; 2; 3]` lowers to `[1; 2; 3;;]` and `[[1]]` lowers to `[1;;]`), `det`, `transpose`, `inverse` (`inv`), `rank`, `trace` (`tr`), `eigenvalues` (`eigvals`), and vectors (`[1, 2, 3]`) with `dot`, `cross`, and `norm`; it rejects `gamma`/`erf`/`rref`/`eigenvectors`/`charpoly` and vector calculus commands as unmapped functions and rejects solve systems with `unsupported by Julia backend: solving equations; select SageMath in Settings for solving equations.` The numeric representation and display follow the active backend, and `Copy Sage`/`Copy SymPy`/`Copy Maxima`/`Copy Qalculate`/`Copy PARI/GP`/`Copy Octave`/`Copy Julia` copy the entry's active-backend lowering. Switching backends preserves completed history with provenance badges, cancels pending entries, and re-lowers the live preview.

## Canonical syntax

- Vector literal: `[1, 2, 3]` or symbolic `[x, y, z]`; components act as scalars.
- Vector dot product: explicit `dot(u, v)` or `u * v` between vectors, for example `[1,2,3]*[x,y,z]`.
- Vector cross product: explicit `cross(u, v)` or the vector-literal shortcut `u x v` / `u×v`, for example `[1,2,3] x [1,2,3]`.
- Vector norm: `norm(u)`, for example `norm([3, 4])`.
- Vector calculus: `grad(f, coords)`, `div(F, coords)`, `curl(F, coords)`, and `laplacian(f, coords)`, for example `grad(x^2*y + z^3, [x,y,z])`.
- Nested matrix literal: `[[1, 2], [3, 4]]`.
- MATLAB semicolon rows: `[1, 2; 3, 4]` is a 2x2 matrix, `[1; 2; 3]` is a 3x1 column matrix, and `[1,0,0;0,1,0;0,0,1]` is the identity.
- Matrix operations: `det(M)`, `transpose(M)`, `inverse(M)`, `rank(M)`, `trace(M)`, `rref(M)`, `eigenvalues(M)`, `eigenvectors(M)`, and `charpoly(M)`.
- Matrix-vector and matrix-matrix products use `*`: `[1, 0; 0, 1] * [x; y]`.
- Solve linear systems with equation and variable lists: `solve([x + y = 3, x - y = 1], [x, y])`.
- Successful matrix result cards with a known unit-free shape show a wrapped **Next steps** row derived from the input AST (or an assignment's right-hand side): square matrices offer `det`, `inverse`, `eigenvalues`, and `transpose`; non-square matrices offer `transpose` only (for example `[1,2;3,4]` derives `det([1,2;3,4])`, `inverse([1,2;3,4])`, `eigenvalues([1,2;3,4])`, and `transpose([1,2;3,4])`; `[1;2;3]` derives `transpose([1;2;3])`).

## Alternatives and assumptions

- `[1, 2, 3]` is a vector, whereas `[1; 2; 3]` is a 3x1 column matrix. Nested rows `[[...], [...]]` and semicolon rows `[a, b; c, d]` produce the same matrix AST, evaluated over Sage's symbolic ring on SageMath, as SymPy matrices on SymPy, as Maxima `matrix(...)` lists on Maxima, and as GP matrices (`[a, b; c, d]`) on PARI/GP. Maxima rejects vector literals and vector calculus commands (`dot`, `cross`, `norm`, `grad`, `div`, `curl`, `laplacian`) before worker dispatch. Qalculate! rejects vector literals, vector calculus, matrix literals/commands, and solve systems before worker dispatch with Qalculate! diagnostics naming SageMath in Settings; Qalculate! only solves single equations with one unknown. PARI/GP supports matrix literals (`[[1,2],[3,4]]` / `[1,2;3,4]`) and matrix operations lowered to `matdet`, `mattranspose`, `([...])^-1`, `matrank`, `trace`, `charpoly`, and `polroots(charpoly(...))`; `rref` and `eigenvectors` are rejected as not implemented, and vector literals, vector calculus, and solve systems are rejected before worker dispatch with PARI/GP diagnostics naming SageMath in Settings. GNU Octave supports matrix literals (`[[1,2],[3,4]]` and `[1,2;3,4]` both lower to `[1, 2; 3, 4]`), `det`, `transpose`, `inverse` (`inv`), `rank`, `trace`, `rref`, and `eigenvalues` (`eig`), and column vectors (`[1, 2, 3]` lowers to `transpose([1, 2, 3])`) with `dot`, `cross`, and `norm`; `eigenvectors` and `charpoly` are unmapped and rejected in lowering, vector calculus commands (`grad`, `div`, `curl`, `laplacian`) are unmapped, and solve systems are rejected with GNU Octave diagnostics naming SageMath in Settings. Julia supports matrix literals (`[[1,2],[3,4]]` and `[1,2;3,4]` both lower to `[1 2; 3 4]`, space-separated cells required by Julia syntax; single-column literals use Julia's `;;` separator to keep 2-D shape, so `[1;2;3]` lowers to `[1; 2; 3;;]` and `[[1]]` lowers to `[1;;]`), `det`, `transpose`, `inverse` (`inv`), `rank`, `trace` (`tr`), and `eigenvalues` (`eigvals`), plus vectors (`[1, 2, 3]`) with `dot`, `cross`, and `norm`; `rref`, `eigenvectors`, `charpoly`, and vector calculus commands are unmapped and rejected in lowering, and solve systems are rejected with Julia diagnostics naming SageMath in Settings.
- In single-bracket literals, commas separate entries within a row and top-level semicolons separate rows. Rows must be non-empty and equal length, and entries must be scalar friendly expressions.
- Existing nested matrix row syntax and diagnostics are preserved. `[1,2;3,4]`, `[[1,2],[3,4]]`, and `[1,2,3]` coexist with the binomial shortcut `(5; 2)`.
- Vector `+` and `-` are elementwise. `u * v` between two vectors is the dot product; scalar scaling works on either side (`2*[1,2,3]`, `[1,2,3]*2`, `x*[1,2,3]`).
- The cross-product shortcut `x` or `×` applies only between vector literals. For vector variables use `cross(u, v)`; `x` stays an ordinary variable everywhere else.
- `grad`, `div`, `curl`, and `laplacian` accept explicit coordinate lists. The coordinate list may be omitted only when the expression or vector field has exactly one free symbol, for example `grad(x^2)`.
- Declared symbolic constants count as free symbols in vector calculus, so after `phi = const` write `grad(phi*x^2, [x])`; `div`/`curl` require explicit coordinates whose length matches the vector field dimension.
- `det`, `inverse`, `trace`, `eigenvalues`, `eigenvectors`, and `charpoly` require square matrices; `inverse` also requires a nonsingular matrix. `transpose`, `rank`, and `rref` accept rectangular matrices.
- Matrix `+` and `-` are elementwise between matrices of the same shape; scalar scaling works on either side. Integer division and rational entries stay exact; decimals stay approximate.
- `div(...)` is the divergence function; `/` remains division. Semicolon inside parentheses continues to mean the binomial shortcut `(n; k)`.
- Matrix **Next steps** actions are derived only for expressions with a known unit-free matrix shape, including matrix literals, same-shape sums/differences, scalar scales, compatible products, `transpose`, `inverse`, and `rref`; unknown or mismatched shapes, unit-bearing entries, vectors, determinant/eigenvalue results, and non-value outcomes show no matrix actions. Matrix commands work on Maxima (`det` lowers to `determinant`, `inverse` to `invert`, `trace` to `lc_trace`, `rref` to `lc_rref`, and `charpoly` to `lc_charpoly`), while vector actions are absent because vectors are unsupported there. On PARI/GP, `det`/`inverse`/`eigenvalues`/`transpose` matrix next steps work (lowered to `matdet`, `([...])^-1`, `polroots(charpoly(...))`, and `mattranspose`), `rref`/`eigenvectors` are rejected as not implemented, and all scalar next steps and **Convert to…** are hidden. On GNU Octave, matrix next steps (`det`/`inverse`/`eigenvalues`/`transpose`, lowered to `det`, `inv`, `eig`, and `transpose`) work, all scalar next steps and **Convert to…** are hidden, and `eigenvectors`/`charpoly` and vector calculus commands are rejected in lowering. On Julia, matrix next steps (`det`/`inverse`/`eigenvalues`/`transpose`, lowered to `det`, `inv`, `eigvals`, and `transpose`) work, all scalar next steps and **Convert to…** are hidden, and `rref`/`eigenvectors`/`charpoly` and vector calculus commands are rejected in lowering. Each button shows its derived expression as a tooltip and submits `command(source)` (using the assignment RHS when applicable) as a new pending, selected history entry through the normal bridge path without clearing or replacing editor input, diagnostics, assist popups, or focus; a worker error from a derived action (for example a singular `inverse(...)`) is shown in that new entry while the worker survives. **Next steps** rows wrap in narrow Rail and Desk windows and work in active color schemes.

## Sage equivalents

- Vector: `vector([...])`; products lower to `u.dot_product(v)`, `u.cross_product(v)`, and `u.norm()`.
- Vector calculus: `f.gradient(coords)`, `F.div(coords)`, `F.curl(coords)`, and `sum(diff(f, v, 2) for v in coords)`.
- Matrix literal: `matrix(SR, [[...], [...]])`.
- Operations: `M.det()`, `M.transpose()`, `M.inverse()`, `M.rank()`, `M.trace()`, `M.rref()`, `M.eigenvalues()`, `M.eigenvectors_right()`, and `M.charpoly()`.
- Systems: `solve([...], [...], solution_dict=True)`. Maxima lowers matrices to `matrix([...], ...)`, determinant to `determinant`, inverse to `invert`, trace to `lc_trace`, rref to `lc_rref`, and systems to `solve([...], [...])` with localized variables. Qalculate! rejects all vector, matrix, and system constructs before lowering dispatch; its Copy Qalculate label is never used for unsupported structures. PARI/GP lowers matrices to GP `[a, b; c, d]`, `det` to `matdet(...)`, `transpose` to `mattranspose(...)`, `inverse` to `([...])^-1`, `rank` to `matrank(...)`, `trace` to `trace(...)`, `charpoly` to `charpoly(...)`, and `eigenvalues` to `polroots(charpoly(...))`; copied via `Copy PARI/GP`. `rref`/`eigenvectors` are rejected as not implemented, and vectors/solve systems are rejected before dispatch. GNU Octave lowers vectors to `transpose([<args>])`, matrices to `[a, b; c, d]`, `det` to `det(...)`, `transpose` to `transpose(...)`, `inverse` to `inv(...)`, `rank` to `rank(...)`, `trace` to `trace(...)`, `rref` to `rref(...)`, `eigenvalues` to `eig(...)`, `dot` to `dot(...)`, `cross` to `cross(...)`, and `norm` to `norm(...)`; copied via `Copy Octave`. Use `dot(u, v)` for vector dot products because Octave's `u * v` differs in semantics; `eigenvectors`/`charpoly`, vector calculus commands, and solve systems are rejected before dispatch. Julia lowers vectors to `[<args>]`, matrices to `[a b; c d]` (space-separated cells), single-column matrices to `[a; b;;]` (`[[1]]` to `[1;;]`), `det` to `det(...)`, `transpose` to `transpose(...)`, `inverse` to `inv(...)`, `rank` to `rank(...)`, `trace` to `tr(...)`, `eigenvalues` to `eigvals(...)`, `dot` to `dot(...)`, `cross` to `cross(...)`, and `norm` to `norm(...)`; copied via `Copy Julia`. `rref`/`eigenvectors`/`charpoly`, vector calculus commands, and solve systems are rejected before dispatch.

## Pitfalls and diagnostics

- Empty rows, trailing semicolons, empty entries, and ragged rows in semicolon or nested matrices get positioned diagnostics, for example `[;1]`, `[1;;2]`, `[1;2;]`, `[1,,2]`, and ragged rows.
- Non-scalar entries, nested vectors, and matrix-valued commands as entries are rejected; vectors reject nested vector entries and vector powers.
- On Julia, `[1; 2; 3]` stays a 3x1 column matrix (`[1; 2; 3;;]`) and `[[1]]` stays a 1x1 matrix (`[1;;]`), so shape-sensitive operations see 2-D matrices while `[1, 2, 3]` remains a 1-D vector.
- The cross shortcut does not accept numeric operands: `[1,2,3] x 2` and `2 x [1,2,3]` are rejected, while `[1,2,3] x y` remains implicit multiplication by `x` and `y`.
- `div(...)` is divergence, not determinant or division; use `det(...)` for determinants and `/` for division.
- Mismatched shapes and wrong operand types, scalar added to a matrix, or rectangular `det`/`inverse`/`eigen*` produce friendly worker errors and the worker survives.
- `grad`/`laplacian` on an expression with zero or several free variables require explicit coordinates; `phi = const` counts as a free symbol.
- `[1,2,3] x [1,2,3]` is a cross product because both operands are vector literals; with vector variables use `cross(u, v)`.
- Semicolon contexts are unambiguous: `[1; 2]` is a column matrix and `(5; 2)` is a binomial coefficient.
- Matrix **Next steps** are hidden for pending/cancelled/error/plot/raw results, parse failures, and matrices with no derived action; `Show steps` and copy actions remain unchanged. Matrix actions derive `command(source)` from the input (or assignment RHS), so they never inspect a previous result or require extra worker calls; any worker error from the derived command is reported in the new history entry and the worker survives. On Maxima, vector literals and vector calculus fail before worker dispatch while matrix operations remain available; select SageMath for vectors. On Qalculate!, vectors, matrices, and solve systems are all unsupported and fail before worker dispatch with Qalculate! diagnostics naming SageMath in Settings, so no matrix/vector actions are produced there. On PARI/GP, matrices and matrix next steps (`det`/`inverse`/`eigenvalues`/`transpose`) work, `rref`/`eigenvectors` are rejected as not implemented, vectors and solve systems are rejected before worker dispatch, scalar next steps and **Convert to…** are hidden, and matrix results are normalized without GP `~`/`Mat(...)` syntax leaks. On GNU Octave, matrices and matrix next steps (`det`/`inverse`/`eigenvalues`/`transpose`) work, `eigenvectors`/`charpoly` and vector calculus commands (`grad`/`div`/`curl`/`laplacian`) are unmapped and rejected in lowering, solve systems are rejected under solving equations, all scalar next steps and **Convert to…** are hidden, and matrix/vector output is normalized without Octave syntax leaks; use `dot(u, v)` for vector dot products because `u * v` differs in Octave. On Julia, matrices and matrix next steps (`det`/`inverse`/`eigenvalues`/`transpose`) work, `rref`/`eigenvectors`/`charpoly` and vector calculus commands (`grad`/`div`/`curl`/`laplacian`) are unmapped and rejected in lowering, solve systems are rejected under solving equations, all scalar next steps and **Convert to…** are hidden, and matrix/vector output is normalized without Julia syntax leaks; use `dot(u, v)` for vector dot products.

## Examples

Create a vector:

```localcas
[1, 2, 3]
```

Compute a vector dot product with symbolic components:

```localcas
[1,2,3]*[x,y,z]
```

Compute a cross product with the literal shortcut:

```localcas
[1,2,3] x [1,2,3]
```

Compute an explicit dot product:

```localcas
dot([1,2,3], [4,5,6])
```

Compute an explicit cross product:

```localcas
cross([1,0,0], [0,1,0])
```

Compute a vector norm:

```localcas
norm([3,4])
```

Compute a gradient:

```localcas
grad(x^2*y + z^3, [x,y,z])
```

Compute a divergence:

```localcas
div([x^2*y, y*z, z^2], [x,y,z])
```

Compute a curl:

```localcas
curl([x^2*y, y*z, z^2], [x,y,z])
```

Compute a Laplacian:

```localcas
laplacian(x^2*y + z^3, [x,y,z])
```

Create a nested matrix:

```localcas
[[1, 2], [3, 4]]
```

Create a MATLAB-style semicolon matrix:

```localcas
[1, 2; 3, 4]
```

Create a column matrix:

```localcas
[1; 2; 3]
```

Multiply a semicolon matrix by a column matrix:

```localcas
[1, 0; 0, 1] * [x; y]
```

Compute a determinant:

```localcas
det([1, 2; 3, 4])
```

Compute an inverse matrix:

```localcas
inverse([1, 2; 3, 4])
```

Compute eigenvalues:

```localcas
eigenvalues([2, -1; -1, 2])
```
