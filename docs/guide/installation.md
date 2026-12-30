# Installation and prerequisites

localcas is a native desktop calculator front end for local computer algebra backends. Prebuilt Linux x86_64 binaries are published as a rolling `nightly` pre-release, and you can also build and run from source with Cargo. The runtime local CAS backends are not bundled; the default SageMath backend needs a local SageMath installation and Sage-capable Python.

## Canonical syntax

- Install the default SageMath backend first (tested with Sage 10.10), for example with `sudo pacman -S sagemath` (Arch Linux), `sudo apt install sagemath` (Debian/Ubuntu), or `sudo dnf install sagemath` (Fedora); verify with `sage --version` and `python3 -c 'import sage.all, sage.repl.preparse'`.
- Install the prebuilt Linux x86_64 nightly binary with `curl -fsSL https://raw.githubusercontent.com/ttgg1/localcas/main/scripts/install.sh | sh` or from a clone with `sh scripts/install.sh`; add `--install-sagemath` (or set `LOCALCAS_INSTALL_SAGEMATH=1`) to detect or install SageMath with the system package manager first.
- Build and install from source with `cargo install --path . --locked`, or build a release binary with `cargo build --release --locked`.
- Run the app from a source checkout with `cargo run`, or run the installed binary with `localcas`.

## Project status

`localcas` is in early development (version 0.1.0). Prebuilt **Linux x86_64**
binaries are published as a rolling `nightly` pre-release at
<https://github.com/ttgg1/localcas/releases/tag/nightly>, rebuilt nightly and
on every push to `main`. Other platforms are not packaged in v1. The runtime
prerequisites below still apply: the binary includes its helper code and fonts,
but the default SageMath backend needs a local SageMath installation and a
Sage-capable Python interpreter; the optional SymPy backend needs a local
Python that can import SymPy; the optional Maxima backend needs a local Maxima
executable and Python 3; the optional Qalculate! backend needs a local `qalc`
executable and Python 3; the optional PARI/GP backend needs a local `gp`
executable and Python 3; the optional GNU Octave backend needs a local
`octave-cli` executable and Python 3; the optional Julia backend needs a local
`julia` executable and Python 3. Custom backends need whatever local program their
user manifest declares (for example an executable script or command); no
network access is used.


## Prerequisites

- **Rust** (stable toolchain with Cargo) only for building from source.
- **Linux x86_64** for the prebuilt release binaries: only Linux x86_64
  binaries are packaged in v1, and `scripts/install.sh` refuses other
  operating systems and architectures (e.g. ARM Linux). From-source builds
  need a Linux desktop with the toolchain and Sage below.
- **A local SageMath installation** (tested with Sage 10.10) plus a Python
  interpreter that can `import sage.all` and
  `from sage.repl.preparse import preparse`. This is required for the default
  SageMath backend and all SageMath-specific features.
  - Install it with your distribution's package manager:

    ```sh
    # Arch Linux
    sudo pacman -S sagemath

    # Debian / Ubuntu
    sudo apt install sagemath

    # Fedora
    sudo dnf install sagemath
    ```

    On other systems, follow the official SageMath installation documentation
    at <https://doc.sagemath.org/html/en/installation/> or install it with
    conda (`conda install -c conda-forge sage`). Verify the installation with:

    ```sh
    sage --version
    python3 -c 'import sage.all, sage.repl.preparse'
    ```

    `scripts/install.sh --install-sagemath` (or
    `LOCALCAS_INSTALL_SAGEMATH=1 sh scripts/install.sh`) can also install the
    `sagemath` package automatically before installing localcas; see
    [Install script (from a clone)](#install-script-from-a-clone).
  - `localcas` discovers an interpreter automatically at startup by probing,
    in order: the Settings override, `sage -python`, `python3`, `python`, and
    `/usr/bin/python`, using the first one that can import `sage.all` and
    `sage.repl.preparse.preparse`.
  - On a typical Linux install where Sage is exposed through system Python
    (e.g. `/usr/bin/python` imports `sage.all`), discovery succeeds with no
    configuration.
  - If auto-discovery fails or you want a specific interpreter, open
    **Settings** (the header's **Settings** button or `Ctrl+,`) and set **Sage Python
    interpreter** to the path of a Python executable that can import
    `sage.all`. Saving Settings applies a change to the active backend's
    interpreter override by restarting or switching the worker. The header
    status pill shows the connection state (e.g. `● SageMath 10.10`),
    `SageMath not found — check Settings`, or `SageMath error — check
    Settings`; full details appear in the tooltip and Settings dialog.
- **Optional: local SymPy** (second backend) plus a Python interpreter that can
  `import sympy`. Select **SymPy** under **CAS backend** in **Settings**.
  - `localcas` discovers a SymPy interpreter automatically by probing, in
    order: the Settings override, `python3`, `python`, and `/usr/bin/python`,
    using the first one that can `import sympy`.
  - If auto-discovery fails or you want a specific interpreter, set **SymPy
    Python interpreter** in **Settings** to the path of a Python executable
    that can import `sympy`; leave it blank to auto-detect.
  - SciPy in that same interpreter is optional. When present, it supplies the
    runtime `#name` physical constants and the Constants catalog's SciPy
    entries. When absent, `#name` evaluation gives a friendly error stating
    that SciPy (`scipy.constants`) could not be imported, static mathematical
    constants remain usable, and the catalog shows an unavailable state with
    **Retry** and a message naming the active SymPy Python.
  - The SymPy backend supports a documented subset of features; see
    [CAS backends](backends.md) for the capability table and limitations.
    SymPy itself is not bundled; the installed package and Python must be
    present at runtime.
- **Optional: local Maxima** (third backend) plus a Python 3 interpreter for
  the proxy worker. Select **Maxima** under **CAS backend** in **Settings**.
  - `localcas` discovers Maxima by validating **Maxima executable** from
    Settings (or `LOCALCAS_MAXIMA_PATH`) with `maxima --version`, otherwise it
    tries `maxima` and `/usr/bin/maxima`. It then probes `python3`, `python`,
    and `/usr/bin/python` for a Python 3 proxy that launches a persistent
    local Maxima process. Set **Maxima executable** in **Settings** to override
    the executable path; leave it blank to auto-detect.
  - The header status pill shows `● Maxima 5.50.0` (or the detected
    `Maxima <version>`), `Maxima not found — check Settings` for
    discovery/spawn failures, or `Maxima error — check Settings` for other
    errors; full details appear in the tooltip and Settings.
  - The Maxima backend supports a documented subset of features; see
    [CAS backends](backends.md) for the capability table and limitations.
    Maxima itself is not bundled; the executable and Python 3 must be present
    at runtime.
- **Optional: local Qalculate!** (fourth backend) plus a Python 3 interpreter
  for the proxy worker. Select **Qalculate!** under **CAS backend** in
  **Settings**.
  - `localcas` discovers Qalculate! by validating **Qalculate! executable**
    from Settings (or `LOCALCAS_QALC_PATH`) with `qalc --version`, otherwise it
    tries `qalc` and `/usr/bin/qalc`. It then probes `python3`, `python`, and
    `/usr/bin/python` for a stdlib Python 3 proxy that runs one-shot `qalc`
    invocations in isolated temporary `HOME`/XDG directories with deterministic
    flags. Set **Qalculate! executable** in **Settings** to override the
    executable path; leave it blank to auto-detect. `LOCALCAS_QALC_VERSION` is
    passed to the proxy after validation as `Qalculate! <version>`.
  - The header status pill shows `● Qalculate! 5.13.1` (or the detected
    `Qalculate! <version>`), `Qalculate! not found — check Settings` for
    discovery/spawn failures (including `failed to find a Qalculate!
    interpreter`), or `Qalculate! error — check Settings` for other errors; full
    details appear in the tooltip and Settings.
  - The Qalculate! backend supports a documented subset of features; see
    [CAS backends](backends.md) for the capability table and limitations.
    Qalculate! itself is not bundled; the `qalc` executable and Python 3 must
    be present at runtime.
- **Optional: local PARI/GP** (fifth backend) plus a Python 3 interpreter for
  the proxy worker. Select **PARI/GP** under **CAS backend** in **Settings**.
  - `localcas` discovers PARI/GP by validating **PARI/GP executable** from
    Settings (or `LOCALCAS_GP_PATH`) with `gp --version`, otherwise it tries
    `gp` and `/usr/bin/gp`. It then probes `python3`, `python`, and
    `/usr/bin/python` for a stdlib Python 3 proxy that owns a persistent
    `gp -f -q` child process in an isolated temporary `HOME` with `LC_ALL=C`.
    Set **PARI/GP executable** in **Settings** to override the executable path;
    leave it blank to auto-detect. `LOCALCAS_GP_VERSION` passes the validated
    version label (`PARI/GP <version>`) to the proxy. Each evaluation is
    bounded by `LOCALCAS_GP_TIMEOUT_MS` (default `5000` ms); a timeout kills
    and restarts `gp` and replays recorded assignments.
  - The header status pill shows `● PARI/GP 2.19.1` (or the detected
    `PARI/GP <version>`), `PARI/GP not found — check Settings` for
    discovery/missing-interpreter failures (including `failed to find a
    PARI/GP interpreter`), or `PARI/GP error — check Settings` for spawn
    failures and other errors; full details appear in the tooltip and
    Settings.
  - The PARI/GP backend supports a documented subset of features; see
    [CAS backends](backends.md) for the capability table and limitations.
    PARI/GP itself is not bundled; the `gp` executable and Python 3 must be
    present at runtime.
- **Optional: local GNU Octave** (sixth backend, declared by the built-in
  manifest engine) plus a Python 3 interpreter for the proxy worker. Select
  **GNU Octave** under **CAS backend** in **Settings**.
  - `localcas` discovers GNU Octave by validating **GNU Octave executable**
    from Settings (or `LOCALCAS_OCTAVE_PATH`) with `octave-cli --version`,
    otherwise it tries `octave-cli` and `/usr/bin/octave-cli`; the version
    marker `GNU Octave` is shown as `GNU Octave <version>` (for example
    `GNU Octave 11.3.0`). It then probes `python3`, `python`, and
    `/usr/bin/python` for a stdlib Python 3 proxy that owns a persistent
    `octave-cli` process with `--quiet`, `--no-init-all`, `--no-history`, and
    `--no-line-editing` flags. Set **GNU Octave executable** in **Settings** to
    override the executable path; leave it blank to auto-detect.
    `LOCALCAS_OCTAVE_VERSION` passes the validated version label to the proxy.
    Each evaluation is bounded by `LOCALCAS_OCTAVE_TIMEOUT_MS` (default
    `5000` ms); a timeout kills and restarts `octave-cli` and replays recorded
    assignments.
  - The header status pill shows `● GNU Octave 11.3.0` (or the detected
    `GNU Octave <version>`), `GNU Octave not found — check Settings` for
    discovery/missing-interpreter failures (including `failed to find a GNU
    Octave interpreter`), or `GNU Octave error — check Settings` for spawn
    failures and other errors; full details appear in the tooltip and
    Settings.
  - The GNU Octave backend supports a documented numeric/matrix/vector/complex
    subset of features; see [CAS backends](backends.md) for the capability
    table and limitations. GNU Octave itself is not bundled; the `octave-cli`
    executable and Python 3 must be present at runtime.
- **Optional: local Julia** (seventh backend, declared by the built-in
  manifest engine) plus a Python 3 interpreter for the proxy worker. Select
  **Julia** under **CAS backend** in **Settings**.
  - `localcas` discovers Julia by validating **Julia executable** from
    Settings (or `LOCALCAS_JULIA_PATH`) with `julia --version`, otherwise it
    tries `julia` and `/usr/bin/julia`; the lowercase `julia` marker is shown
    as `Julia <version>` (for example `Julia 1.12.3`). It then probes
    `python3`, `python`, and `/usr/bin/python` for a stdlib Python 3 proxy that
    owns a persistent `julia` process with `--startup-file=no`,
    `--history-file=no`, `--quiet`, and `--color=no` flags and a generated
    driver script in a temporary directory. Set **Julia executable** in
    Settings to override the executable path; leave it blank to auto-detect.
    `LOCALCAS_JULIA_VERSION` passes the validated version label to the proxy.
    Each evaluation is bounded by `LOCALCAS_JULIA_TIMEOUT_MS` (default `5000`
    ms); a timeout kills and restarts `julia` and replays recorded assignments.
  - The Julia proxy preserves inherited `HOME`/`PATH`, forces
    `JULIA_LOAD_PATH=@stdlib`, `JULIA_NUM_THREADS=1`, and
    `JULIA_PKG_OFFLINE=true`, uses only base Julia stdlib (`LinearAlgebra`,
    `Base64`), installs no packages, and makes no network access.
  - The header status pill shows `● Julia 1.12.3` (or the detected
    `Julia <version>`), `Julia not found — check Settings` for
    discovery/missing-interpreter failures (including `failed to find a Julia
    interpreter`), or `Julia error — check Settings` for spawn failures and
    other errors; full details appear in the tooltip and Settings.
  - The Julia backend supports a documented numeric/exact-rational/matrix/
    vector/complex/combinatorics subset of features; see
    [CAS backends](backends.md) for the capability table and limitations.
    Julia itself is not bundled; the `julia` executable and Python 3 must be
    present at runtime.
- **Optional: `pandoc`** for **Copy Typst** and Typst/PDF history export
  (tested with pandoc 3.11). It calls `pandoc -f latex -t typst` locally to
  convert result LaTeX to Typst math. By default it runs `pandoc` from `PATH`;
  open **Settings** and set **Pandoc executable (Copy Typst)** to override the
  executable path (leave blank to use `pandoc` on `PATH`).
- **Optional: `typst`** for history **PDF** export (tested with Typst 0.15);
  localcas runs `typst compile` locally on the generated Typst document. A
  `typst` on `PATH` is used. localcas itself performs no network access, and
  the bundled template needs no downloads; however, a custom Typst template
  that imports a package (for example `@preview/...`) may cause `typst` to
  consult or download its own package cache.
- **Optional: `pdflatex`** (TeX Live) for compiling and validating LaTeX
  **`.tex`** export files yourself (or running the real-tool validation tests).
  LaTeX export itself writes the `.tex` document without invoking a compiler,
  so a syntactically invalid custom preamble is not caught until you compile
  the `.tex` with `pdflatex`/TeX.

None of the backends is bundled; the installed Sage, SymPy, Maxima,
Qalculate!, PARI/GP, GNU Octave, or Julia environment must be present at
runtime.


## Install

Prebuilt **Linux x86_64** binaries are published as a rolling `nightly`
pre-release at <https://github.com/ttgg1/localcas/releases/tag/nightly>. It is
rebuilt nightly and on every push to `main`, replacing the previous nightly
assets. Other platforms are not packaged in v1. The runtime prerequisites above
still apply: the binary includes its helper code and fonts, but you need a
local SageMath installation and a Sage-capable Python interpreter.

### Quick install

```sh
curl -fsSL https://raw.githubusercontent.com/ttgg1/localcas/main/scripts/install.sh | sh

# Or detect SageMath and install it first with the system package manager:
curl -fsSL https://raw.githubusercontent.com/ttgg1/localcas/main/scripts/install.sh | sh -s -- --install-sagemath
```

This downloads the rolling `nightly` Linux x86_64 release from GitHub,
verifies its checksum, and installs the binary, desktop entry, icon, and
license without root.

### Install script (from a clone)

```sh
git clone https://github.com/ttgg1/localcas.git
cd localcas
sh scripts/install.sh    # installs binary + desktop entry + icon + license (no root needed)
sh scripts/install.sh --install-sagemath   # also detect/install SageMath first
LOCALCAS_INSTALL_SAGEMATH=1 sh scripts/install.sh   # same, via environment
sh scripts/install.sh --help   # usage, options, and environment variables
```

`scripts/install.sh` accepts `--install-sagemath` (or
`LOCALCAS_INSTALL_SAGEMATH=1`; `true`/`yes`/`on` are also accepted) to detect
SageMath before installing localcas. Detection checks for a `sage` command on
`PATH` whose `sage --version` succeeds, or a `python3`/`python` on `PATH` that
can `import sage.all, sage.repl.preparse` (it does not hard-code
`/usr/bin/python`). If SageMath is already available, the script prints an
already-available message and does not invoke a package manager. If SageMath
is missing, it installs the `sagemath` package using the first supported
package manager found, with argv-only commands and no shell interpolation:

- pacman: `pacman -S --needed --noconfirm sagemath`
- apt-get: `apt-get update`, then `apt-get install -y sagemath`
- dnf: `dnf install -y sagemath`
- zypper: `zypper --non-interactive install sagemath`

The package-manager command runs directly when the script is run as root
(`uid 0`), otherwise through `sudo` (or `doas`) if available; if neither is
available or no supported package manager is found, the script fails clearly
with manual install instructions. An explicit SageMath installation failure
(or missing package manager/privilege tool) exits non-zero **before** installing
localcas, so no localcas files are written. Unknown options exit non-zero with
a clear error, and `-h`/`--help` prints usage.

Without `--install-sagemath`/`LOCALCAS_INSTALL_SAGEMATH=1`, SageMath is only
checked after a successful localcas install: if detected, the installer prints
a short `SageMath detected.` line; if missing, it prints a non-fatal `Note:`
with distro install commands (`sudo pacman -S sagemath`, `sudo apt install
sagemath`, `sudo dnf install sagemath`), a hint to re-run with
`--install-sagemath` or `LOCALCAS_INSTALL_SAGEMATH=1`, and the installation
guide URL. A missing SageMath never makes the default installer fail.

`scripts/install.sh` downloads the `nightly` release assets
(`localcas-x86_64-unknown-linux-gnu.tar.gz` and `SHA256SUMS`), verifies the
SHA-256 checksum before extracting, refuses non-Linux hosts and non-x86_64
architectures (e.g. ARM Linux), requires the archive to contain the binary
`localcas`, desktop template `localcas.desktop.in`, icon `localcas.svg`, and
license `LICENSE`, and exits non-zero without installing anything on failure
(missing asset, checksum mismatch, download failure, or missing
desktop/icon/license file).

On success it installs, without root:

- the binary to `${PREFIX:-$HOME/.local/bin}/localcas` (mode 755);
- the desktop entry to
  `${XDG_DATA_HOME:-$HOME/.local/share}/applications/localcas.desktop`, with
  `Exec=` set to the absolute installed binary path (`${PREFIX:-$HOME/.local/bin}/localcas`,
  quoted/escaped as needed when the path contains spaces or reserved
  characters) so the launcher works even when `~/.local/bin` is not on `PATH`;
- the icon to
  `${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor/scalable/apps/localcas.svg`
  (mode 644);
- the license to
  `${XDG_DATA_HOME:-$HOME/.local/share}/licenses/localcas/LICENSE` (mode 644).

With the default locations, **localcas** appears in your desktop application
menu after installation; launch it from there, or run `localcas` /
`~/.local/bin/localcas`. The installer prints the installed binary, desktop
entry, icon, and license paths. When available, the installer refreshes the
desktop and icon caches with `update-desktop-database` and
`gtk-update-icon-cache` (best-effort only).

- When `LOCALCAS_RELEASE_BASE_URL` is unset, downloads come from the public
  GitHub release URL. The script uses an authenticated `gh` CLI if available,
  otherwise `GH_TOKEN` or `GITHUB_TOKEN` if set, and otherwise downloads
  directly with curl or wget (no authentication is required).
- Set `PREFIX` to change the binary's install directory and `XDG_DATA_HOME` to
  change the data directory that holds the desktop entry, icon, and license,
  e.g.
  `PREFIX="$HOME/bin" XDG_DATA_HOME="$HOME/.local/share" sh scripts/install.sh`.
  When `XDG_DATA_HOME` is unset or empty, the script uses
  `$HOME/.local/share`. Both paths may contain spaces.
- Set `LOCALCAS_RELEASE_BASE_URL` to download both assets from another base
  URL (a mirror, or a local `file://` directory prepared with
  `gh release download`).
- If the install directory is not on your `PATH`, the script prints a hint;
  add it with e.g. `export PATH="$HOME/.local/bin:$PATH"`.

### Arch Linux / pacman (`PKGBUILD`)

The repository-root `PKGBUILD` packages the latest stable release tarball
(runtime dependencies: `glibc`, `gcc-libs`, `sagemath`). The built package
installs the binary as `/usr/bin/localcas`, the desktop entry as
`/usr/share/applications/localcas.desktop` (with `Exec=/usr/bin/localcas`),
the icon as
`/usr/share/icons/hicolor/scalable/apps/localcas.svg`, and the license as
`/usr/share/licenses/localcas/LICENSE`, so the launcher appears in your
application menu. From a clone of the repository, build and install the
package:

```sh
git clone https://github.com/ttgg1/localcas.git
cd localcas
makepkg -si
```

By default the source URL follows the GitHub `releases/latest/download`
redirect, so each build fetches the newest stable release asset without
editing `PKGBUILD`. After downloading and extracting it, `pkgver()` sets the
Arch package version automatically by querying the GitHub API for the latest
release tag (`https://api.github.com/repos/ttgg1/localcas/releases/latest`),
falling back to parsing the `releases/latest` redirect URL if the API is
unavailable. The rolling `nightly` pre-release is not used by this PKGBUILD;
`scripts/install.sh` and the manual steps above remain available for nightly
builds. Because makepkg caches downloads by source filename, latest-mode builds
use a unique cache filename per makepkg invocation so a repeated build
re-downloads the current latest release instead of reusing a stale tarball. Old
cached `localcas-latest-*.tar.gz` files can be removed from the build directory
at any time.

To pin a specific release (for reproducible builds, or to build offline or
from a mirror), set `LOCALCAS_VERSION` and/or `LOCALCAS_RELEASE_BASE_URL`:

```sh
# Pin the version used in both the download URL and pkgver.
LOCALCAS_VERSION=0.1.6 makepkg -si

# Mirror or offline directory containing
# localcas-x86_64-unknown-linux-gnu.tar.gz.
LOCALCAS_RELEASE_BASE_URL=file:///path/to/dir \
  LOCALCAS_VERSION=0.1.6 makepkg -si
```

A leading `v` in `LOCALCAS_VERSION` is accepted (`v0.1.6` and `0.1.6` are
equivalent), and an invalid value fails immediately while `PKGBUILD` is loaded,
before any download or network request, with an explicit `LOCALCAS_VERSION`
error. When `LOCALCAS_RELEASE_BASE_URL` is set, `LOCALCAS_VERSION` is required:
the mirror base URL cannot tell `pkgver()` which release it contains, so
`pkgver()` performs no network query and rejects a missing version with an
actionable error. A `file://` mirror therefore never touches the network during
`pkgver()`. Pinned and mirror builds use a version-qualified source cache
filename (`localcas-<version>-x86_64-unknown-linux-gnu.tar.gz`), so switching
`LOCALCAS_VERSION` downloads a separate cached tarball and cannot package the
wrong release; rebuilding the same pinned version reuses its cached archive
(use `makepkg -f` or remove that cached file if a mirror's contents changed).

Because the latest release URL (and user mirrors) change when a new release is
published, the PKGBUILD keeps `sha256sums=('SKIP')` rather than embedding a
stale hash. This is a deliberate tradeoff: makepkg will not verify the
tarball's integrity (or detect a changed mirror reusing an old cached file).
For verification, pin `LOCALCAS_VERSION` and compare the downloaded tarball
against that release's published `SHA256SUMS` (as `scripts/install.sh` does)
or use a mirror directory whose contents you control; alternatively add the
known checksum to `sha256sums` for a fixed local build.

### Manual download

The release tarball extracts `localcas`, `localcas.desktop.in`,
`localcas.svg`, and `LICENSE` at its root. After verifying the checksum,
install them all (or at least the binary, keeping `LICENSE` alongside it when
redistributing):

```sh
curl -fLO https://github.com/ttgg1/localcas/releases/download/nightly/localcas-x86_64-unknown-linux-gnu.tar.gz
curl -fLO https://github.com/ttgg1/localcas/releases/download/nightly/SHA256SUMS
sha256sum -c SHA256SUMS
tar -xzf localcas-x86_64-unknown-linux-gnu.tar.gz
install -Dm755 localcas "$HOME/.local/bin/localcas"
data_home="${XDG_DATA_HOME:-$HOME/.local/share}"
install -d "$data_home/applications" \
  "$data_home/icons/hicolor/scalable/apps" "$data_home/licenses/localcas"
sed "s|@EXEC@|\"$HOME/.local/bin/localcas\"|g" localcas.desktop.in \
  > "$data_home/applications/localcas.desktop"
chmod 644 "$data_home/applications/localcas.desktop"
install -Dm644 localcas.svg \
  "$data_home/icons/hicolor/scalable/apps/localcas.svg"
install -Dm644 LICENSE "$data_home/licenses/localcas/LICENSE"
```

If you install the binary elsewhere, adjust the desktop entry's `Exec=` path
accordingly (quote it if the path contains spaces).

### From source

```sh
cargo install --path . --locked
# or build a release binary without installing it:
cargo build --release --locked
# then use target/release/localcas
```

`cargo install` installs only the binary (by default to `~/.cargo/bin/localcas`);
it does not install the desktop entry, icon, or license. Use
`scripts/install.sh` or the manual steps above if you want an
application-menu launcher and the installed license copy; the repository-root
`LICENSE` is the project's full GPL-3.0-or-later license text.

Run `localcas --version` (or `-V`) to print the installed version without
opening a window (works headless).

### Uninstall

```sh
rm -f "${PREFIX:-$HOME/.local/bin}/localcas"
rm -f "${XDG_DATA_HOME:-$HOME/.local/share}/applications/localcas.desktop"
rm -f "${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor/scalable/apps/localcas.svg"
rm -f "${XDG_DATA_HOME:-$HOME/.local/share}/licenses/localcas/LICENSE"
```

For the Arch package use `pacman -R localcas`. You can refresh desktop/icon
caches with `update-desktop-database` / `gtk-update-icon-cache` if desired.

Uninstalling removes the application, desktop entry, icon, and license copy; it
does **not** remove your exported calculation-history documents (or settings,
history, and formulas) under your downloads/data/config directories. Exported
documents are user documents and remain on disk until you delete them yourself.

## Run from source

```sh
cargo run
```

The app opens a native desktop window. Calculations run in a background worker
process for the active CAS backend, so the UI stays responsive while the
backend computes.


## Alternatives and assumptions

- Prebuilt binaries are packaged only for Linux x86_64; from-source builds need a Linux desktop with the Rust toolchain and a local backend installation.
- `cargo install` installs only the binary; use `scripts/install.sh`, the Arch package, or the manual install steps for a desktop entry, icon, and installed license copy.
- `localcas` itself makes no network access at runtime; optional export tools such as Typst may consult their own package caches if you supply a custom template that imports packages.

## Sage equivalents

- Installation, packaging, and runtime prerequisites are local client concerns rather than math constructs, so there is no Sage math equivalent. The default SageMath backend requires a local SageMath installation and a Sage-capable Python interpreter; optional backends each require their own local executable or Python package as documented in Prerequisites.

## Pitfalls and diagnostics

- Uninstalling removes the application, desktop entry, icon, and license copy but does not remove exported calculation-history documents, settings, history, or formulas under your downloads/data/config directories.
- A missing or invalid backend appears as `<backend> not found — check Settings` with full details in the tooltip and Settings; open Settings (`Ctrl+,`) to set an interpreter or executable override.
- If downloads cannot be used for history export, localcas falls back to `$XDG_DATA_HOME/localcas`.

## Examples

Load a simple expression after installation:

```localcas
2 + 3
```

Load a friendly integral:

```localcas
int x^2 dx
```
