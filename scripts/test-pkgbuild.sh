#!/bin/sh
# Test suite for the repository-root PKGBUILD.
# Run from the repository root (or anywhere): sh scripts/test-pkgbuild.sh
set -eu

script_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
repo_root=$(CDPATH= cd -- "$script_dir/.." && pwd)
pkgbuild="$repo_root/PKGBUILD"
desktop_template="$repo_root/packaging/localcas.desktop.in"
icon_src="$repo_root/packaging/localcas.svg"
license_src="$repo_root/LICENSE"

fail() {
  printf 'FAIL: %s\n' "$*" >&2
  exit 1
}

[ -f "$pkgbuild" ] || fail "PKGBUILD not found at $pkgbuild"
[ -f "$desktop_template" ] ||
  fail "missing desktop entry template: $desktop_template"
[ -f "$icon_src" ] || fail "missing icon asset: $icon_src"
[ -f "$license_src" ] || fail "missing license file: $license_src"

bash -n "$pkgbuild" || fail "bash -n PKGBUILD failed"
grep -qxF "license=('GPL-3.0-or-later')" "$pkgbuild" ||
  fail "PKGBUILD does not declare license=('GPL-3.0-or-later')"

work=$(mktemp -d "${TMPDIR:-/tmp}/localcas-pkgbuild-test.XXXXXX")
cleanup() {
  rm -rf "$work"
}
trap cleanup 0

assert_desktop_contents() {
  file=$1
  [ -f "$file" ] || fail "desktop entry missing at $file"
  grep -qxF -- '[Desktop Entry]' "$file" ||
    fail "desktop entry $file missing [Desktop Entry]"
  for line in \
    'Type=Application' \
    'Name=localcas' \
    'Comment=Native desktop calculator front end for local SageMath' \
    'Icon=localcas' \
    'Terminal=false' \
    'Categories=Science;Math;' \
    'Keywords=calculator;mathematics;SageMath;physics;' \
    'StartupNotify=true'; do
    grep -qxF -- "$line" "$file" ||
      fail "desktop entry $file missing line: $line"
  done
  grep -qxE -- 'Exec=(localcas|/usr/bin/localcas)' "$file" ||
    fail "desktop entry $file Exec is not localcas or /usr/bin/localcas"
  if grep -qF -- '@EXEC@' "$file"; then
    fail "desktop entry $file still contains @EXEC@"
  fi
  if command -v desktop-file-validate >/dev/null 2>&1; then
    desktop-file-validate "$file" || fail "desktop-file-validate rejected $file"
  fi
}

# 1. Exercise package() directly with a fake extracted source tree.
srcdir="$work/srcdir"
pkgdir="$work/pkgdir"
mkdir -p "$srcdir" "$pkgdir"
printf '%s\n' '#!/bin/sh' 'echo fake-localcas-package-harness' \
  > "$srcdir/localcas"
chmod 755 "$srcdir/localcas"
cp "$desktop_template" "$srcdir/localcas.desktop.in"
cp "$icon_src" "$srcdir/localcas.svg"
cp "$license_src" "$srcdir/LICENSE"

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

installed_desktop="$pkgdir/usr/share/applications/localcas.desktop"
assert_desktop_contents "$installed_desktop"
mode=$(stat -c '%a' "$installed_desktop") ||
  fail "could not stat $installed_desktop"
[ "$mode" = "644" ] ||
  fail "desktop entry mode is $mode, expected 644"

installed_icon="$pkgdir/usr/share/icons/hicolor/scalable/apps/localcas.svg"
[ -f "$installed_icon" ] || fail "package() did not create $installed_icon"
cmp -s "$srcdir/localcas.svg" "$installed_icon" ||
  fail "installed icon content differs from srcdir/localcas.svg"
icon_mode=$(stat -c '%a' "$installed_icon") ||
  fail "could not stat $installed_icon"
[ "$icon_mode" = "644" ] ||
  fail "icon mode is $icon_mode, expected 644"

installed_license="$pkgdir/usr/share/licenses/localcas/LICENSE"
[ -f "$installed_license" ] ||
  fail "package() did not create $installed_license"
cmp -s "$srcdir/LICENSE" "$installed_license" ||
  fail "installed license content differs from srcdir/LICENSE"
license_mode=$(stat -c '%a' "$installed_license") ||
  fail "could not stat $installed_license"
[ "$license_mode" = "644" ] ||
  fail "license mode is $license_mode, expected 644"

# 2. Run a real makepkg build in a temporary copy against a fake file://
#    release tarball (non-root, skipping dependency checks as appropriate).
asset="localcas-x86_64-unknown-linux-gnu.tar.gz"
release="$work/release"
archive_src="$work/archive-src"
mkdir -p "$release" "$archive_src"
printf '%s\n' '#!/bin/sh' 'echo fake-localcas-makepkg' \
  > "$archive_src/localcas"
chmod 755 "$archive_src/localcas"
cp "$desktop_template" "$archive_src/localcas.desktop.in"
cp "$icon_src" "$archive_src/localcas.svg"
cp "$license_src" "$archive_src/LICENSE"
tar -czf "$release/$asset" -C "$archive_src" \
  localcas localcas.desktop.in localcas.svg LICENSE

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
printf '%s\n' "$listing" | grep -qx 'usr/share/applications/localcas.desktop' ||
  fail "built package does not contain usr/share/applications/localcas.desktop"
printf '%s\n' "$listing" |
  grep -qx 'usr/share/icons/hicolor/scalable/apps/localcas.svg' ||
  fail "built package does not contain usr/share/icons/hicolor/scalable/apps/localcas.svg"
printf '%s\n' "$listing" |
  grep -qx 'usr/share/licenses/localcas/LICENSE' ||
  fail "built package does not contain usr/share/licenses/localcas/LICENSE"

extract_dir="$work/extracted"
mkdir -p "$extract_dir"
if command -v bsdtar >/dev/null 2>&1; then
  bsdtar -xf "$pkg" -C "$extract_dir" ||
    fail "could not extract built package for inspection"
else
  tar --zstd -xf "$pkg" -C "$extract_dir" ||
    fail "could not extract built package for inspection"
fi
assert_desktop_contents \
  "$extract_dir/usr/share/applications/localcas.desktop"
extracted_license="$extract_dir/usr/share/licenses/localcas/LICENSE"
[ -f "$extracted_license" ] ||
  fail "built package did not extract usr/share/licenses/localcas/LICENSE"
cmp -s "$license_src" "$extracted_license" ||
  fail "built package license content differs from repository LICENSE"
grep -qx 'pkgname = localcas' "$extract_dir/.PKGINFO" ||
  fail "built package metadata does not declare pkgname = localcas"
grep -qx 'license = GPL-3.0-or-later' "$extract_dir/.PKGINFO" ||
  fail "built package metadata does not declare license = GPL-3.0-or-later"

# 3. namcap is informational only and never fails the test script.
if command -v namcap >/dev/null 2>&1; then
  printf 'namcap output (informational only):\n'
  namcap "$pkg" || true
fi

printf 'All PKGBUILD tests passed (%s).\n' "$(basename -- "$pkg")"
