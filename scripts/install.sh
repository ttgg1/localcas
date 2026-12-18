#!/bin/sh
# localcas installer for Linux x86_64.
#
# Installs the prebuilt release binary to ${PREFIX:-$HOME/.local/bin}/localcas
# without requiring root, verifies SHA-256 before extracting, and exits
# non-zero without installing anything on failure.
#
# Environment variables:
#   PREFIX                    Install prefix (default: $HOME/.local/bin).
#   LOCALCAS_RELEASE_BASE_URL Release asset base URL. When set, both
#                             localcas-x86_64-unknown-linux-gnu.tar.gz and
#                             SHA256SUMS are downloaded unauthenticated from
#                             this base (file:// is supported). Used for
#                             local/offline installs and mirrors.
#   GH_TOKEN / GITHUB_TOKEN   Used as "Authorization: Bearer $TOKEN" when the
#                             repository override is unset and an
#                             authenticated `gh` CLI is unavailable. The
#                             GitHub repo ttgg1/localcas is private, so
#                             unauthenticated GitHub downloads fail.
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
#   3. Else fail with an authentication explanation.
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

tmpdir=""
tmp_target=""
cleanup() {
  if [ -n "${tmpdir:-}" ]; then
    rm -rf "$tmpdir"
  fi
  if [ -n "${tmp_target:-}" ] && [ -e "$tmp_target" ]; then
    rm -f "$tmp_target"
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
    base_url=${DEFAULT_RELEASE_BASE_URL%/}
    select_downloader
  else
    die "cannot download from the private repository $REPO without authentication.
Authenticate the GitHub CLI (gh auth login), set GH_TOKEN or GITHUB_TOKEN,
or set LOCALCAS_RELEASE_BASE_URL to a release asset base URL (for example a
local directory served with file:// after gh release download)."
  fi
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
[ -f "$src" ] ||
  die "archive $ASSET does not contain localcas at its root"

mkdir -p "$install_dir" ||
  die "could not create install directory $install_dir"
tmp_target="$install_dir/.localcas.tmp.$$"
cp "$src" "$tmp_target" ||
  die "could not copy localcas into $install_dir"
chmod 755 "$tmp_target" ||
  die "could not make $tmp_target executable"
mv -f "$tmp_target" "$install_dir/localcas" ||
  die "could not install $install_dir/localcas"
tmp_target=""

printf 'localcas installed to %s/localcas\n' "$install_dir"
case ":${PATH:-}:" in
  *":$install_dir:"*) ;;
  *)
    printf 'Note: %s is not on your PATH. Add it with:\n  export PATH="%s:$PATH"\n' \
      "$install_dir" "$install_dir"
    ;;
esac
