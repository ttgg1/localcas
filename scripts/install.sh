#!/bin/sh
# localcas installer for Linux x86_64.
#
# Installs the prebuilt release binary to ${PREFIX:-$HOME/.local/bin}/localcas,
# the desktop entry to
# ${XDG_DATA_HOME:-$HOME/.local/share}/applications/localcas.desktop, the
# icon to
# ${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor/scalable/apps/localcas.svg,
# and the license to
# ${XDG_DATA_HOME:-$HOME/.local/share}/licenses/localcas/LICENSE
# without requiring root. The SHA-256 checksum is verified before extracting,
# and any failure exits non-zero without installing anything.
#
# Environment variables:
#   PREFIX                    Install prefix (default: $HOME/.local/bin).
#   XDG_DATA_HOME             Data directory for the desktop entry, icon, and
#                             license (default: $HOME/.local/share).
#   LOCALCAS_RELEASE_BASE_URL Release asset base URL. When set, both
#                             localcas-x86_64-unknown-linux-gnu.tar.gz and
#                             SHA256SUMS are downloaded unauthenticated from
#                             this base (file:// is supported). Used for
#                             local/offline installs and mirrors.
#   GH_TOKEN / GITHUB_TOKEN   Used as "Authorization: Bearer $TOKEN" when the
#                             repository override is unset and an
#                             authenticated `gh` CLI is unavailable. Optional:
#                             public release downloads work without a token.
#   LOCALCAS_OS               Test-only override for `uname -s` (used to
#                             exercise the non-Linux refusal; defaults to
#                             `uname -s`).
#   LOCALCAS_ARCH             Test-only override for `uname -m` (used to
#                             exercise the non-x86_64 refusal; defaults to
#                             `uname -m`).
#
# Download flow when LOCALCAS_RELEASE_BASE_URL is unset:
#   1. If `gh` is installed and authenticated, use
#      `gh release download nightly --repo ttgg1/localcas`.
#   2. Else if GH_TOKEN or GITHUB_TOKEN is set, download with curl/wget and an
#      Authorization: Bearer header.
#   3. Else download directly from the public GitHub release URL with curl or
#      wget (no authentication required).
set -eu

ASSET="localcas-x86_64-unknown-linux-gnu.tar.gz"
CHECKSUMS="SHA256SUMS"
REPO="ttgg1/localcas"
TAG="nightly"
DEFAULT_RELEASE_BASE_URL="https://github.com/ttgg1/localcas/releases/download/nightly"

die() {
  printf 'localcas install: %s\n' "$*" >&2
  exit 1
}

os="${LOCALCAS_OS:-$(uname -s)}"
if [ "$os" != "Linux" ]; then
  die "unsupported operating system '$os'; localcas release binaries are Linux only"
fi

arch="${LOCALCAS_ARCH:-$(uname -m)}"
if [ "$arch" != "x86_64" ]; then
  die "unsupported architecture '$arch'; localcas release binaries are Linux x86_64 only"
fi

install_dir="${PREFIX:-$HOME/.local/bin}"
while [ "$install_dir" != "/" ] && [ "${install_dir%/}" != "$install_dir" ]; do
  install_dir=${install_dir%/}
done
data_home="${XDG_DATA_HOME:-$HOME/.local/share}"
while [ "$data_home" != "/" ] && [ "${data_home%/}" != "$data_home" ]; do
  data_home=${data_home%/}
done

tmpdir=""
tmp_bin=""
tmp_desktop=""
tmp_icon=""
tmp_license=""
installed_bin=""
installed_desktop=""
installed_icon=""
installed_license=""
success=0
cleanup() {
  if [ -n "${tmpdir:-}" ]; then
    rm -rf "$tmpdir"
  fi
  if [ -n "${tmp_bin:-}" ] && [ -e "$tmp_bin" ]; then
    rm -f "$tmp_bin"
  fi
  if [ -n "${tmp_desktop:-}" ] && [ -e "$tmp_desktop" ]; then
    rm -f "$tmp_desktop"
  fi
  if [ -n "${tmp_icon:-}" ] && [ -e "$tmp_icon" ]; then
    rm -f "$tmp_icon"
  fi
  if [ -n "${tmp_license:-}" ] && [ -e "$tmp_license" ]; then
    rm -f "$tmp_license"
  fi
  if [ "$success" != 1 ]; then
    if [ -n "${installed_bin:-}" ] && [ -e "$installed_bin" ]; then
      rm -f "$installed_bin"
    fi
    if [ -n "${installed_desktop:-}" ] && [ -e "$installed_desktop" ]; then
      rm -f "$installed_desktop"
    fi
    if [ -n "${installed_icon:-}" ] && [ -e "$installed_icon" ]; then
      rm -f "$installed_icon"
    fi
    if [ -n "${installed_license:-}" ] && [ -e "$installed_license" ]; then
      rm -f "$installed_license"
    fi
  fi
}
trap cleanup 0

tmpdir=$(mktemp -d "${TMPDIR:-/tmp}/localcas-install.XXXXXX") ||
  die "could not create a temporary directory"

select_downloader() {
  if command -v curl >/dev/null 2>&1; then
    downloader=curl
  elif command -v wget >/dev/null 2>&1; then
    downloader=wget
  else
    die "curl or wget is required to download localcas release assets"
  fi
}

mode=""
base_url=""
token=""
downloader=""

if [ -n "${LOCALCAS_RELEASE_BASE_URL:-}" ]; then
  mode="url"
  base_url=${LOCALCAS_RELEASE_BASE_URL%/}
  select_downloader
elif command -v gh >/dev/null 2>&1 && gh auth status >/dev/null 2>&1; then
  mode="gh"
else
  token="${GH_TOKEN:-${GITHUB_TOKEN:-}}"
  if [ -n "$token" ]; then
    mode="token"
  else
    mode="url"
  fi
  base_url=${DEFAULT_RELEASE_BASE_URL%/}
  select_downloader
fi

# Fetch an unauthenticated asset from the selected base URL.
fetch() {
  url=$1
  dest=$2
  case "$downloader" in
    curl)
      curl -fsSL -o "$dest" "$url" || die "failed to download $url"
      ;;
    wget)
      case "$url" in
        file://*)
          # GNU wget does not support file:// URLs; copy the local path.
          cp "${url#file://}" "$dest" ||
            die "failed to download $url"
          ;;
        *)
          wget -q -O "$dest" "$url" || die "failed to download $url"
          ;;
      esac
      ;;
  esac
}

# Fetch an asset with a GitHub bearer token.
fetch_authenticated() {
  url=$1
  dest=$2
  auth_token=$3
  case "$downloader" in
    curl)
      curl -fsSL -H "Authorization: Bearer $auth_token" -o "$dest" "$url" ||
        die "failed to download $url"
      ;;
    wget)
      wget -q --header="Authorization: Bearer $auth_token" -O "$dest" "$url" ||
        die "failed to download $url"
      ;;
  esac
}

case "$mode" in
  gh)
    gh release download "$TAG" --repo "$REPO" --pattern "$ASSET" \
      --dir "$tmpdir" >/dev/null ||
      die "failed to download $ASSET from release '$TAG' with gh (is gh authenticated?)"
    gh release download "$TAG" --repo "$REPO" --pattern "$CHECKSUMS" \
      --dir "$tmpdir" >/dev/null ||
      die "failed to download $CHECKSUMS from release '$TAG' with gh"
    ;;
  token)
    fetch_authenticated "$base_url/$ASSET" "$tmpdir/$ASSET" "$token"
    fetch_authenticated "$base_url/$CHECKSUMS" "$tmpdir/$CHECKSUMS" "$token"
    ;;
  url)
    fetch "$base_url/$ASSET" "$tmpdir/$ASSET"
    fetch "$base_url/$CHECKSUMS" "$tmpdir/$CHECKSUMS"
    ;;
esac

[ -f "$tmpdir/$ASSET" ] ||
  die "release asset $ASSET was not downloaded"
[ -f "$tmpdir/$CHECKSUMS" ] ||
  die "release asset $CHECKSUMS was not downloaded"

expected=""
sum=""
name=""
rest=""
while read -r sum name rest; do
  [ -n "${sum:-}" ] || continue
  name=${name#\*}
  name=${name#./}
  if [ "$name" = "$ASSET" ]; then
    expected=$sum
    break
  fi
done < "$tmpdir/$CHECKSUMS"

[ -n "$expected" ] ||
  die "$CHECKSUMS does not contain an entry for $ASSET"

actual_line=$(sha256sum "$tmpdir/$ASSET") ||
  die "failed to compute SHA-256 of $ASSET"
actual=${actual_line%% *}

if [ "$expected" != "$actual" ]; then
  die "SHA-256 checksum mismatch for $ASSET (expected $expected, got $actual)"
fi

mkdir -p "$tmpdir/extract"
tar -xzf "$tmpdir/$ASSET" -C "$tmpdir/extract" ||
  die "failed to extract $ASSET"
src="$tmpdir/extract/localcas"
desktop_src="$tmpdir/extract/localcas.desktop.in"
icon_src="$tmpdir/extract/localcas.svg"
license_src="$tmpdir/extract/LICENSE"
[ -f "$src" ] ||
  die "archive $ASSET does not contain localcas at its root"
[ -f "$desktop_src" ] ||
  die "archive $ASSET does not contain desktop entry template localcas.desktop.in at its root"
[ -f "$icon_src" ] ||
  die "archive $ASSET does not contain icon localcas.svg at its root"
[ -f "$license_src" ] ||
  die "archive $ASSET does not contain license file LICENSE at its root"

# Format an absolute path as a Desktop Entry Exec argument. Quoting/escaping
# follows the freedesktop Desktop Entry spec: quote when the path contains
# reserved characters or whitespace, escape \, ", `, and $ inside quotes, and
# escape % as %% field code. A literal backslash is escaped twice in the file:
# once for the Desktop Entry string value (\\ -> \) and once for Exec quoting
# (\\ -> \), so the file contains \\\\ and desktop-file-validate accepts it.
desktop_exec_arg() {
  raw=$1
  need_quotes=0
  out=""
  rest_path=$raw
  bs='\\\\'
  dq='\"'
  bt='\`'
  dl='\$'
  while [ -n "$rest_path" ]; do
    ch=${rest_path%"${rest_path#?}"}
    rest_path=${rest_path#?}
    case "$ch" in
      [A-Za-z0-9_./:+,=@-]) ;;
      *) need_quotes=1 ;;
    esac
    case "$ch" in
      '%') out="${out}%%" ;;
      '\') out="${out}${bs}" ;;
      '"') out="${out}${dq}" ;;
      '`') out="${out}${bt}" ;;
      '$') out="${out}${dl}" ;;
      *) out="${out}${ch}" ;;
    esac
  done
  if [ "$need_quotes" = 1 ]; then
    printf '"%s"' "$out"
  else
    printf '%s' "$out"
  fi
}

render_desktop() {
  template=$1
  exec_arg=$2
  out_file=$3
  replaced=0
  : > "$out_file" || die "could not stage desktop entry"
  while IFS= read -r line || [ -n "$line" ]; do
    out_line=""
    rest_line=$line
    while case "$rest_line" in *@EXEC@*) true ;; *) false ;; esac; do
      replaced=1
      out_line="${out_line}${rest_line%%@EXEC@*}${exec_arg}"
      rest_line=${rest_line#*@EXEC@}
    done
    printf '%s\n' "${out_line}${rest_line}" >> "$out_file" ||
      die "could not stage desktop entry"
  done < "$template"
  [ "$replaced" = 1 ] ||
    die "desktop template $template does not contain @EXEC@"
}

bin_dest="$install_dir/localcas"
desktop_dir="$data_home/applications"
icon_dir="$data_home/icons/hicolor/scalable/apps"
license_dir="$data_home/licenses/localcas"
desktop_dest="$desktop_dir/localcas.desktop"
icon_dest="$icon_dir/localcas.svg"
license_dest="$license_dir/LICENSE"

exec_arg=$(desktop_exec_arg "$bin_dest") ||
  die "could not format desktop Exec path"
render_desktop "$desktop_src" "$exec_arg" "$tmpdir/localcas.desktop"

# Stage every file before moving any into place so a failed copy/chmod leaves
# the destination directories untouched.
mkdir -p "$install_dir" "$desktop_dir" "$icon_dir" "$license_dir" ||
  die "could not create installation directories"
tmp_bin="$install_dir/.localcas.tmp.$$"
tmp_desktop="$desktop_dir/.localcas.desktop.tmp.$$"
tmp_icon="$icon_dir/.localcas.svg.tmp.$$"
tmp_license="$license_dir/.localcas-LICENSE.tmp.$$"
cp "$src" "$tmp_bin" ||
  die "could not copy localcas into $install_dir"
cp "$tmpdir/localcas.desktop" "$tmp_desktop" ||
  die "could not stage desktop entry in $desktop_dir"
cp "$icon_src" "$tmp_icon" ||
  die "could not stage icon in $icon_dir"
cp "$license_src" "$tmp_license" ||
  die "could not stage license in $license_dir"
chmod 755 "$tmp_bin" ||
  die "could not make $tmp_bin executable"
chmod 644 "$tmp_desktop" ||
  die "could not set permissions on $tmp_desktop"
chmod 644 "$tmp_icon" ||
  die "could not set permissions on $tmp_icon"
chmod 644 "$tmp_license" ||
  die "could not set permissions on $tmp_license"

mv -f "$tmp_bin" "$bin_dest" ||
  die "could not install $bin_dest"
installed_bin=$bin_dest
tmp_bin=""
mv -f "$tmp_desktop" "$desktop_dest" ||
  die "could not install $desktop_dest"
installed_desktop=$desktop_dest
tmp_desktop=""
mv -f "$tmp_icon" "$icon_dest" ||
  die "could not install $icon_dest"
installed_icon=$icon_dest
tmp_icon=""
mv -f "$tmp_license" "$license_dest" ||
  die "could not install $license_dest"
installed_license=$license_dest
tmp_license=""
success=1

# Refresh desktop/icon caches when the tools are present; best-effort only.
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$desktop_dir" >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q -t "$data_home/icons/hicolor" >/dev/null 2>&1 ||
    true
fi

printf 'localcas installed to %s\n' "$bin_dest"
printf 'desktop entry installed to %s\n' "$desktop_dest"
printf 'icon installed to %s\n' "$icon_dest"
printf 'license installed to %s\n' "$license_dest"
case ":${PATH:-}:" in
  *":$install_dir:"*) ;;
  *)
    printf 'Note: %s is not on your PATH. Add it with:\n  export PATH="%s:$PATH"\n' \
      "$install_dir" "$install_dir"
    ;;
esac
