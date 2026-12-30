# Maintainer: localcas contributors
pkgname=localcas
# Placeholder replaced by pkgver() with the latest stable release version
# (or LOCALCAS_VERSION when pinning/using a local mirror).
pkgver=0.0.0
pkgrel=1
pkgdesc="Native desktop calculator front end for a local SageMath installation"
arch=('x86_64')
url="https://github.com/ttgg1/localcas"
license=('GPL-3.0-or-later')
provides=('localcas')
# Runtime dependencies from `ldd target/release/localcas` (glibc, libgcc_s,
# libm) plus the locally installed SageMath used by the worker process.
depends=('glibc' 'gcc-libs' 'sagemath')
# No makedepends: this package repackages the prebuilt release binary.

# By default this tracks the latest stable GitHub release via the
# `releases/latest/download` redirect; pkgver() derives the matching package
# version from the GitHub API (with the release redirect as a fallback).
#
# Environment overrides:
#   LOCALCAS_VERSION=<version>          Pin a specific release tag (leading `v`
#                                       accepted), e.g. LOCALCAS_VERSION=0.1.6.
#                                       Uses that release's download URL and sets
#                                       pkgver to the same version, with no
#                                       network query in pkgver().
#   LOCALCAS_RELEASE_BASE_URL=<base>    Fetch the asset from a mirror or local
#                                       directory (file:// supported), instead
#                                       of GitHub. Requires LOCALCAS_VERSION so
#                                       pkgver() stays offline and matches the
#                                       mirrored tarball.
#
# Example offline/mirror build after downloading
# localcas-x86_64-unknown-linux-gnu.tar.gz into /path/to/dir:
#
#   LOCALCAS_RELEASE_BASE_URL=file:///path/to/dir \
#     LOCALCAS_VERSION=0.1.6 makepkg -si
#
# Pinned/mirrored builds use a version-qualified makepkg source filename so
# switching LOCALCAS_VERSION cannot reuse a cached tarball from another
# release. Default latest builds use a unique cache filename per makepkg
# invocation so makepkg always downloads the current latest release instead of
# reusing a stale cached tarball (the downloaded archive still extracts flat
# into $srcdir and contains localcas, localcas.desktop.in, localcas.svg, and
# LICENSE at its root).
_localcas_asset="localcas-x86_64-unknown-linux-gnu.tar.gz"
if [[ -n ${LOCALCAS_VERSION:-} ]]; then
  _localcas_version=${LOCALCAS_VERSION#v}
  if [[ ! $_localcas_version =~ ^[0-9][0-9A-Za-z._+]*$ ]]; then
    printf 'localcas: invalid LOCALCAS_VERSION=%q; expected a release version such as 0.1.6 (leading v allowed)\n' "$LOCALCAS_VERSION" >&2
    return 1
  fi
fi
if [[ -n ${LOCALCAS_RELEASE_BASE_URL:-} ]]; then
  _localcas_release_base=${LOCALCAS_RELEASE_BASE_URL%/}
elif [[ -n ${LOCALCAS_VERSION:-} ]]; then
  _localcas_release_base="https://github.com/ttgg1/localcas/releases/download/v${_localcas_version}"
else
  _localcas_release_base="https://github.com/ttgg1/localcas/releases/latest/download"
fi
if [[ -n ${LOCALCAS_VERSION:-} ]]; then
  _localcas_source_name="localcas-${_localcas_version}-x86_64-unknown-linux-gnu.tar.gz"
else
  _localcas_source_name="localcas-latest-$(date -u +%Y%m%d%H%M%S%N)-$$-${RANDOM}-x86_64-unknown-linux-gnu.tar.gz"
fi
source=("${_localcas_source_name}::${_localcas_release_base}/${_localcas_asset}")

# The latest release URL (and user mirrors) rotate whenever a new release is
# published, so a fixed SHA-256 cannot be embedded without pinning a version.
# makepkg checksum verification is intentionally skipped; for reproducible
# verification, pin LOCALCAS_VERSION and compare the tarball against the
# release's published SHA256SUMS (as scripts/install.sh does), or point
# LOCALCAS_RELEASE_BASE_URL at a directory whose contents you control.
sha256sums=('SKIP')

pkgver() {
  local version=""
  local api_url="https://api.github.com/repos/ttgg1/localcas/releases/latest"
  local latest_url="https://github.com/ttgg1/localcas/releases/latest"

  if [[ -n ${LOCALCAS_VERSION:-} ]]; then
    version=${LOCALCAS_VERSION#v}
    if [[ ! $version =~ ^[0-9][0-9A-Za-z._+]*$ ]]; then
      printf 'localcas: invalid LOCALCAS_VERSION=%q; expected a release version such as 0.1.6 (leading v allowed)\n' "$LOCALCAS_VERSION" >&2
      return 1
    fi
    printf '%s\n' "$version"
    return 0
  elif [[ -n ${LOCALCAS_RELEASE_BASE_URL:-} ]]; then
    printf '%s\n' \
      'localcas: LOCALCAS_RELEASE_BASE_URL is set; set LOCALCAS_VERSION (for example LOCALCAS_VERSION=0.1.6) so pkgver matches the downloaded release without network access.' >&2
    return 1
  else
    local payload=""
    if payload=$(curl -fsSL --proto '=https' --connect-timeout 10 --max-time 30 \
      -H 'Accept: application/vnd.github+json' \
      -H 'User-Agent: localcas-makepkg' "$api_url" 2>/dev/null); then
      version=$(printf '%s\n' "$payload" |
        sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' |
        head -n 1)
    fi
    if [[ -z $version ]]; then
      local redirect_url=""
      redirect_url=$(curl -fsSL --proto '=https' --connect-timeout 10 --max-time 30 \
        -o /dev/null -w '%{url_effective}' "$latest_url" 2>/dev/null) || redirect_url=""
      if [[ $redirect_url =~ /releases/tag/([^/?#]+)/?$ ]]; then
        version=${BASH_REMATCH[1]}
      fi
    fi
  fi

  version=${version#v}
  if [[ ! $version =~ ^[0-9][0-9A-Za-z._+]*$ ]]; then
    printf 'localcas: could not determine latest stable release version (got %q); set LOCALCAS_VERSION to override\n' "$version" >&2
    return 1
  fi
  printf '%s\n' "$version"
}

package() {
  install -Dm755 "$srcdir/localcas" "$pkgdir/usr/bin/localcas"
  install -d "$pkgdir/usr/share/applications"
  sed 's|@EXEC@|/usr/bin/localcas|g' "$srcdir/localcas.desktop.in" \
    > "$pkgdir/usr/share/applications/localcas.desktop"
  chmod 644 "$pkgdir/usr/share/applications/localcas.desktop"
  install -Dm644 "$srcdir/localcas.svg" \
    "$pkgdir/usr/share/icons/hicolor/scalable/apps/localcas.svg"
  install -Dm644 "$srcdir/LICENSE" \
    "$pkgdir/usr/share/licenses/localcas/LICENSE"
}
