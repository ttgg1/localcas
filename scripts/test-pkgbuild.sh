#!/bin/sh
# Test suite for the repository-root PKGBUILD.
# Run from the repository root (or anywhere): sh scripts/test-pkgbuild.sh
set -eu

script_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
repo_root=$(CDPATH= cd -- "$script_dir/.." && pwd)
pkgbuild="$repo_root/PKGBUILD"

fail() {
  printf 'FAIL: %s\n' "$*" >&2
  exit 1
}

[ -f "$pkgbuild" ] || fail "PKGBUILD not found at $pkgbuild"

bash -n "$pkgbuild" || fail "bash -n PKGBUILD failed"

work=$(mktemp -d "${TMPDIR:-/tmp}/localcas-pkgbuild-test.XXXXXX")
cleanup() {
  rm -rf "$work"
}
trap cleanup 0

# 1. Exercise package() directly with a fake extracted source tree.
srcdir="$work/srcdir"
pkgdir="$work/pkgdir"
mkdir -p "$srcdir" "$pkgdir"
printf '%s\n' '#!/bin/sh' 'echo fake-localcas-package-harness' \
  > "$srcdir/localcas"
chmod 755 "$srcdir/localcas"

bash -c '
  set -euo pipefail
  srcdir=$1
  pkgdir=$2
  pkgbuild=$3
  source "$pkgbuild"
  if ! declare -F package >/dev/null; then
    echo "PKGBUILD does not define package()" >&2
    exit 1
  fi
  package
' _ "$srcdir" "$pkgdir" "$pkgbuild" || fail "package() harness failed"

installed="$pkgdir/usr/bin/localcas"
[ -f "$installed" ] || fail "package() did not create $installed"
[ -x "$installed" ] || fail "package() output is not executable"
cmp -s "$srcdir/localcas" "$installed" ||
  fail "package() output content differs from srcdir/localcas"

# 2. Run a real makepkg build in a temporary copy against a fake file://
#    release tarball (non-root, skipping dependency checks as appropriate).
asset="localcas-x86_64-unknown-linux-gnu.tar.gz"
release="$work/release"
archive_src="$work/archive-src"
mkdir -p "$release" "$archive_src"
printf '%s\n' '#!/bin/sh' 'echo fake-localcas-makepkg' \
  > "$archive_src/localcas"
chmod 755 "$archive_src/localcas"
tar -czf "$release/$asset" -C "$archive_src" localcas

builddir="$work/makepkg"
mkdir -p "$builddir"
cp "$pkgbuild" "$builddir/PKGBUILD"

makepkg_log="$work/makepkg.log"
if ! (cd "$builddir" &&
  LOCALCAS_RELEASE_BASE_URL="file://$release" \
    makepkg --nodeps --noconfirm) >"$makepkg_log" 2>&1; then
  cat "$makepkg_log" >&2
  fail "makepkg build failed"
fi

pkg=""
for candidate in "$builddir"/localcas-*.pkg.tar.*; do
  if [ -f "$candidate" ]; then
    pkg=$candidate
    break
  fi
done
[ -n "$pkg" ] || {
  cat "$makepkg_log" >&2
  fail "makepkg did not produce a package"
}

if command -v bsdtar >/dev/null 2>&1; then
  listing=$(bsdtar -tf "$pkg")
else
  listing=$(tar --zstd -tf "$pkg")
fi
printf '%s\n' "$listing" | grep -qx 'usr/bin/localcas' ||
  fail "built package does not contain usr/bin/localcas"

# 3. namcap is informational only and never fails the test script.
if command -v namcap >/dev/null 2>&1; then
  printf 'namcap output (informational only):\n'
  namcap "$pkg" || true
fi

printf 'All PKGBUILD tests passed (%s).\n' "$(basename -- "$pkg")"
