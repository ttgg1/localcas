<p align="center">
  <img src="packaging/localcas.svg" width="128" height="128" alt="localcas logo">
</p>

# localcas

**Friendly calculator math, typeset live and computed locally by SageMath (default), SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, or Julia.**

[![License: GPL-3.0-or-later](https://img.shields.io/badge/license-GPL--3.0--or--later-blue.svg)](LICENSE)
[![Release: nightly](https://img.shields.io/badge/release-nightly-blue.svg)](https://github.com/ttgg1/localcas/releases/tag/nightly)
[![Repository: ttgg1/localcas](https://img.shields.io/badge/repository-ttgg1%2Flocalcas-181717.svg)](https://github.com/ttgg1/localcas)

`localcas` is a native desktop calculator front end for local computer algebra backends. You type friendly calculator-style math (such as `int x^2 dx` or `solve(x^2 - 5x + 6 = 0, x)`), see it typeset live in LaTeX, and press Enter to evaluate it in the active backend's persistent local worker.

SageMath is the default backend and supports the full localcas feature set. Optional SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia backends support documented subsets, and custom schema v2 TOML manifests can add local backends without Rust changes. Calculations, discovery, manifests, and catalogs stay local; localcas makes no runtime network access.

## Features

- **Friendly math input and live preview**: integrals, derivatives, limits, Taylor series, numerical methods, ODEs/PDEs, transforms, sums/products, solve, algebra, combinatorics, distributions, statistics, units and conversions, vectors and vector calculus, matrices, complex numbers, plots, assignments, symbolic constants, and a raw `sage:` escape hatch on SageMath.
- **Local CAS backends**: SageMath (default), optional SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia, plus user-defined TOML manifests under `$XDG_CONFIG_HOME/localcas/manifests`; Settings provides a discoverable **CAS backend dropdown** and per-backend overrides.
- **Typeset results and contextual help**: RaTeX-rendered previews and results, compact cursor-aware Help with expandable **Details**, a guided first-run tour, backend provenance, result-card actions, and **Show steps** / **Next steps** where supported.
- **In-place assist and pickers**: inline help strip, deterministic quick fixes, `#` constants picker, unit and conversion pickers, `Ctrl+Space` completion popup with local usage ranking, capability filtering, and insertion skeletons.
- **Interactive plot windows**: per-entry `egui_plot` windows with pan/zoom, auto-fit, equal aspect, grid, series visibility, free-parameter sliders with debounced resampling, editable validated numeric range bounds with reset, live active-scheme theming, clipboard copy, and structured plot cache. Result-card plot pictures also have a drag-resize corner handle with session-local **Reset plot size** and keyboard/accessibility resizing.
- **Function Inspect view**: visible **Inspect** on suitable scalar result cards and the explicit `inspect(expr)` command open a themed, accessible analysis window with an output-first overview, per-form status/caveats for simplified/equivalent forms, a shared interactive `egui_plot` canvas/window (view/series/range controls and shape-coded markers) with bidirectional marker/card selection, derivatives and sign/concavity intervals, Taylor series, real/complex roots with approximate brackets/sign changes, real stationary points/extrema classified by the first nonzero derivative, finite limits/asymptotes (non-convergent limits stay explicit), symmetry/periodicity where supported, polynomial anatomy, notable values, per-result exact/numeric/structural/unsupported/not-computed provenance, explicit Not computed gaps, copy/parse-validated insert actions, bounded in-memory caching, and honest per-backend support (SageMath richest, SymPy symbolic subset, other backends clear unsupported notes).
- **Examples, Formulas, Constants, and Guide browser**: curated examples, 500+ standard formulas, per-backend constants catalogs, and an offline in-app Guide built from the canonical Markdown sources in [`docs/guide/`](docs/guide/).
- **History export and desktop integration**: PDF (Typst), Typst, or LaTeX history export with optional templates/preambles and clean typeset-only mode; two layouts, 12 color schemes, keyboard shortcuts, persistent history/settings, desktop entry, and icon.

## Setup

Requirements: a Linux desktop for the prebuilt Linux x86_64 binary (only Linux x86_64 release binaries are packaged; other platforms are not supported by v1 prebuilt releases) or a Rust/Cargo stable toolchain to build from source, plus a local CAS backend. SageMath is the default backend and supports the full feature set; localcas is tested with Sage 10.10. See [Installation and prerequisites](docs/guide/installation.md) for detailed prerequisites and all install/uninstall options.

### 1. Install SageMath (default backend)

Install SageMath with your distribution's package manager:

```sh
# Arch Linux
sudo pacman -S sagemath

# Debian / Ubuntu
sudo apt install sagemath

# Fedora
sudo dnf install sagemath
```

On other systems, follow the official SageMath installation documentation at <https://doc.sagemath.org/html/en/installation/> or install it with conda (`conda install -c conda-forge sage`). Verify SageMath and a Sage-capable Python with:

```sh
sage --version
python3 -c 'import sage.all, sage.repl.preparse'
```

If auto-discovery does not find SageMath, open **Settings** (`Ctrl+,`) and set **Sage Python interpreter** to the path of a Python executable that can import `sage.all` (the same interpreter auto-discovery finds; see the installation guide).

### 2. Install localcas

Prebuilt binaries are rolling **nightly** Linux x86_64 releases without root:

```sh
# Prebuilt nightly installer
curl -fsSL https://raw.githubusercontent.com/ttgg1/localcas/main/scripts/install.sh | sh

# Same installer with opt-in SageMath package installation
curl -fsSL https://raw.githubusercontent.com/ttgg1/localcas/main/scripts/install.sh | sh -s -- --install-sagemath
```

Or run the installer from a clone:

```sh
git clone https://github.com/ttgg1/localcas.git
cd localcas
sh scripts/install.sh
sh scripts/install.sh --install-sagemath   # detects or installs SageMath first
```

The installer detects SageMath via `sage --version` or a `python3`/`python` that can import `sage.all` and `sage.repl.preparse`. With `--install-sagemath` or `LOCALCAS_INSTALL_SAGEMATH=1`, it uses pacman, apt-get, dnf, or zypper (with `sudo`/`doas` when not root) to install the `sagemath` package first and exits non-zero without installing localcas if that explicit installation fails or no supported package manager is found. If SageMath is already available, the package manager is skipped. Without the flag, a missing SageMath prints a non-fatal setup note and localcas still installs. See the installation guide for `PREFIX`, `XDG_DATA_HOME`, and mirror/offline installer options.

Arch Linux users can instead build the packaged latest stable release from the repository `PKGBUILD` (it declares a `sagemath` dependency; the rolling `nightly` build uses the installer above):

```sh
git clone https://github.com/ttgg1/localcas.git
cd localcas
makepkg -si
```

Or build from source with Rust/Cargo:

```sh
cargo install --path . --locked
# or build a release binary without installing it:
cargo build --release --locked
# or run directly from a source checkout:
cargo run
```

### 3. Optional backends

SageMath is the default backend. Optional backends are discovered separately: SymPy needs a Python environment that can `import sympy` (for example `python3 -m pip install sympy` or your distro's SymPy package), while Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia need their local executables (`maxima`, `qalc`, `gp`, `octave-cli`, and `julia`) on `PATH` (plus Python 3 for their proxy workers). Package names and versions vary by distribution; see [CAS backends](docs/guide/backends.md) and the Prerequisites section of [Installation and prerequisites](docs/guide/installation.md).

### 4. Verify and run

```sh
localcas --version   # prints the installed version without opening a window
localcas backends    # probes installed backends and reports availability
localcas             # launches the GUI
```

`localcas backends` lists the backend entries and whether each is available; use **Settings** (`Ctrl+,`) to pick a backend or set the **Sage Python interpreter** (or other per-backend executable) override if auto-discovery fails. A missing backend shows `<backend> not found — check Settings` in the header status pill.

## CLI quick start

Any argument dispatches the headless CLI instead of the GUI:

```sh
localcas eval "1 + 1"
localcas eval "1 + 1" --backend sympy --json
localcas backends
localcas check "int x^2 dx"
localcas serve --stdio --backend sage
```

See [CLI and stdio protocol](docs/guide/cli-and-stdio-protocol.md) for commands, exit codes, protocol v1, and `serve --stdio`.

## Guide and reference

The offline **in-app Guide** and reference is compiled from canonical Markdown sources in [`docs/guide/`](docs/guide/) and opens from the **Guide** tab (the Guide tab in the Examples, Formulas, Constants & Guide browser) or the Help panel **Guide & reference** button. It has case-insensitive **Search**, a topic filter, and clickable `localcas` examples that load into the editor without auto-running. The topic index below links each canonical guide source.

- [Installation and prerequisites](docs/guide/installation.md)
- [Getting started](docs/guide/getting-started.md)
- [CAS backends](docs/guide/backends.md)
- [Notation reference](docs/guide/notation-reference.md)
- [Syntax and operators](docs/guide/syntax-and-operators.md)
- [Constants and units](docs/guide/constants-and-units.md)
- [Calculus and steps](docs/guide/calculus-and-steps.md) (includes the function **Inspect** view)
- [Algebra, solve, and systems](docs/guide/algebra-solve-systems.md)
- [Vectors and matrices](docs/guide/vectors-matrices.md)
- [Complex numbers](docs/guide/complex-numbers.md)
- [Combinatorics and distributions](docs/guide/combinatorics-and-distributions.md)
- [Statistical mechanics and formulas](docs/guide/statmechanics-and-formulas.md)
- [Plots and numerics](docs/guide/plots-and-numerics.md)
- [ODE, PDE, and transforms](docs/guide/ode-pde-transforms.md)
- [Raw Sage and diagnostics](docs/guide/raw-sage-and-diagnostics.md)
- [Browser, settings, and export](docs/guide/browser-settings-export.md)
- [CLI and stdio protocol](docs/guide/cli-and-stdio-protocol.md)
- [Testing and development](docs/guide/development.md)

Architecture and backend decisions live in [ADR 0001: Multiple local CAS backends](docs/adr/0001-multiple-cas-backends.md) and the original [design](docs/superpowers/specs/2026-12-18-localcas-design.md).

## Testing and development

Routine offline checks:

```sh
cargo build --offline
cargo test --offline
cargo fmt --all -- --check
cargo clippy --all-targets --offline -- -D warnings
```

See [Testing and development](docs/guide/development.md) for the gated real-backend suites, standalone packaging checks, contributing workflow, and issue-reporting guidance.

## Contributing and reporting issues

Issues and pull requests are welcome on GitHub: <https://github.com/ttgg1/localcas/issues>.

- Report bugs with the input (or example/formula), expected and actual behavior, OS/architecture, `localcas --version`, active CAS backend and version, and layout/color scheme when relevant.
- Feature requests should describe the math or workflow and an example input if possible.
- For pull requests and the full test workflow, see [Testing and development](docs/guide/development.md). Do not include secrets, credentials, or unrelated generated files.

Contributions are accepted under the project's GPL-3.0-or-later license; by submitting a pull request you agree your contribution is licensed under the same terms (see [`LICENSE`](LICENSE)).

## License

Copyright (C) 2026 localcas contributors.

`localcas` is free software: you can redistribute it and/or modify it under
the terms of the GNU General Public License as published by the Free Software
Foundation, either version 3 of the License, or (at your option) any later
version.

`localcas` is distributed in the hope that it will be useful, but **WITHOUT
ANY WARRANTY**; without even the implied warranty of MERCHANTABILITY or
FITNESS FOR A PARTICULAR PURPOSE. See the GNU General Public License for more
details.

You should have received a copy of the GNU General Public License along with
`localcas` (in the repository-root [`LICENSE`](LICENSE) file, installed by
`scripts/install.sh` to
`${XDG_DATA_HOME:-$HOME/.local/share}/licenses/localcas/LICENSE`, and by the
Arch package to `/usr/share/licenses/localcas/LICENSE`). If not, see
<https://www.gnu.org/licenses/>.

SPDX license identifier: `GPL-3.0-or-later`.
