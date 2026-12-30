#!/bin/sh
# Test suite for the repository-root PKGBUILD.
# Run from the repository root (or anywhere): sh scripts/test-pkgbuild.sh
set -eu

unset LOCALCAS_VERSION LOCALCAS_RELEASE_BASE_URL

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
if grep -qE 'releases/download/(nightly|v?0\.1\.0)' "$pkgbuild"; then
  fail "PKGBUILD source URL is pinned to a static nightly/0.1.0 release"
fi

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

# 1a. Source URL selection and cache keys: default tracks the latest stable
#     release with a fresh cache filename per invocation; pinned/mirror builds
#     use version-qualified filenames so switching versions cannot reuse a
#     stale downloaded tarball.
asset="localcas-x86_64-unknown-linux-gnu.tar.gz"
default_source_1=$(
  env -u LOCALCAS_VERSION -u LOCALCAS_RELEASE_BASE_URL bash -c '
    set -euo pipefail
    source "$1"
    printf "%s\n" "${source[0]}"
  ' _ "$pkgbuild"
)
default_source_2=$(
  env -u LOCALCAS_VERSION -u LOCALCAS_RELEASE_BASE_URL bash -c '
    set -euo pipefail
    source "$1"
    printf "%s\n" "${source[0]}"
  ' _ "$pkgbuild"
)
case $default_source_1 in
  localcas-latest-*-x86_64-unknown-linux-gnu.tar.gz::*) ;;
  *) fail "default source entry is $default_source_1, expected cache-busted latest filename::URL" ;;
esac
[ "${default_source_1#*::}" = "https://github.com/ttgg1/localcas/releases/latest/download/$asset" ] ||
  fail "default source URL is ${default_source_1#*::}, expected GitHub releases/latest/download asset"
[ "$default_source_1" != "$default_source_2" ] ||
  fail "default latest source cache filename is not refreshed between runs"

pinned_source=$(
  env -u LOCALCAS_RELEASE_BASE_URL LOCALCAS_VERSION=v0.1.6 bash -c '
    set -euo pipefail
    source "$1"
    printf "%s\n" "${source[0]}"
  ' _ "$pkgbuild"
)
[ "$pinned_source" = "localcas-0.1.6-x86_64-unknown-linux-gnu.tar.gz::https://github.com/ttgg1/localcas/releases/download/v0.1.6/$asset" ] ||
  fail "LOCALCAS_VERSION source entry is $pinned_source, expected version-qualified v0.1.6 source"

pinned_source_next=$(
  env -u LOCALCAS_RELEASE_BASE_URL LOCALCAS_VERSION=0.1.7 bash -c '
    set -euo pipefail
    source "$1"
    printf "%s\n" "${source[0]}"
  ' _ "$pkgbuild"
)
[ "$pinned_source_next" != "$pinned_source" ] ||
  fail "pinned source cache filename does not change with LOCALCAS_VERSION"

mirror_source=$(
  LOCALCAS_RELEASE_BASE_URL=file:///tmp/localcas-mirror/ LOCALCAS_VERSION=0.1.6 bash -c '
    set -euo pipefail
    source "$1"
    printf "%s\n" "${source[0]}"
  ' _ "$pkgbuild"
)
[ "$mirror_source" = "localcas-0.1.6-x86_64-unknown-linux-gnu.tar.gz::file:///tmp/localcas-mirror/$asset" ] ||
  fail "mirror source entry is $mirror_source, expected version-qualified file:// asset URL"

# 1b. pkgver() derives the localcas version offline from LOCALCAS_VERSION,
#     queries the GitHub API for latest, falls back to the latest-release
#     redirect, and never invokes curl for a file:// mirror/override.
pkgver_override=$(
  env LOCALCAS_RELEASE_BASE_URL=file:///tmp/localcas-mirror LOCALCAS_VERSION=v0.1.6 \
    bash -c '
      set -euo pipefail
      source "$1"
      declare -F pkgver >/dev/null || {
        echo "PKGBUILD does not define pkgver()" >&2
        exit 1
      }
      pkgver
    ' _ "$pkgbuild"
)
[ "$pkgver_override" = "0.1.6" ] ||
  fail "pkgver() with LOCALCAS_VERSION=v0.1.6 returned $pkgver_override, expected 0.1.6"

curl_log="$work/curl.log"
no_network_bin="$work/no-network-bin"
mkdir -p "$no_network_bin"
cat > "$no_network_bin/curl" <<EOF
#!/bin/sh
printf '%s\n' "\$*" >> "$curl_log"
exit 99
EOF
chmod +x "$no_network_bin/curl"

: > "$curl_log"
pkgver_offline=$(
  env LOCALCAS_VERSION=v0.1.6 LOCALCAS_RELEASE_BASE_URL=file:///tmp/localcas-mirror \
    PATH="$no_network_bin:$PATH" bash -c '
      set -euo pipefail
      source "$1"
      pkgver
    ' _ "$pkgbuild"
)
[ "$pkgver_offline" = "0.1.6" ] ||
  fail "pkgver() with LOCALCAS_VERSION=v0.1.6 returned $pkgver_offline, expected 0.1.6"
[ ! -s "$curl_log" ] ||
  fail "pkgver() invoked curl despite LOCALCAS_VERSION override: $(cat "$curl_log")"

: > "$curl_log"
if env -u LOCALCAS_VERSION LOCALCAS_RELEASE_BASE_URL=file:///tmp/localcas-mirror \
  PATH="$no_network_bin:$PATH" bash -c '
    set -euo pipefail
    source "$1"
    pkgver
  ' _ "$pkgbuild" >"$work/pkgver-missing.out" 2>"$work/pkgver-missing.err"; then
  fail "pkgver() should fail when LOCALCAS_RELEASE_BASE_URL is set without LOCALCAS_VERSION"
fi
[ ! -s "$curl_log" ] ||
  fail "pkgver() invoked curl for file:// mirror without LOCALCAS_VERSION: $(cat "$curl_log")"
grep -q 'LOCALCAS_VERSION' "$work/pkgver-missing.err" ||
  fail "pkgver() missing-version error does not mention LOCALCAS_VERSION"

: > "$curl_log"
if env LOCALCAS_VERSION='bad version!' LOCALCAS_RELEASE_BASE_URL=file:///tmp/localcas-mirror \
  PATH="$no_network_bin:$PATH" bash -c '
    set -euo pipefail
    source "$1"
    pkgver
  ' _ "$pkgbuild" >"$work/pkgver-invalid.out" 2>"$work/pkgver-invalid.err"; then
  fail "pkgver() should reject an invalid LOCALCAS_VERSION"
fi
[ ! -s "$curl_log" ] ||
  fail "pkgver() invoked curl for invalid LOCALCAS_VERSION: $(cat "$curl_log")"
grep -q 'invalid LOCALCAS_VERSION' "$work/pkgver-invalid.err" ||
  fail "pkgver() invalid-version error does not say invalid LOCALCAS_VERSION"

# 1c. Real makepkg invocation must reject an invalid LOCALCAS_VERSION while
#     sourcing PKGBUILD, before any download or network request.
invalid_builddir="$work/makepkg-invalid"
mkdir -p "$invalid_builddir"
cp "$pkgbuild" "$invalid_builddir/PKGBUILD"
: > "$curl_log"
if (
  cd "$invalid_builddir" &&
  env -u LOCALCAS_RELEASE_BASE_URL \
    PATH="$no_network_bin:$PATH" \
    LOCALCAS_VERSION='bad version!' \
    makepkg --nodeps --noconfirm
) >"$work/makepkg-invalid.log" 2>&1; then
  fail "makepkg should reject an invalid LOCALCAS_VERSION"
fi
[ ! -s "$curl_log" ] ||
  fail "makepkg invoked curl for invalid LOCALCAS_VERSION: $(cat "$curl_log")"
grep -q 'invalid LOCALCAS_VERSION' "$work/makepkg-invalid.log" ||
  fail "makepkg invalid-version failure does not show invalid LOCALCAS_VERSION error"
if grep -q 'Downloading' "$work/makepkg-invalid.log"; then
  fail "makepkg attempted a download before rejecting invalid LOCALCAS_VERSION"
fi

api_mock_bin="$work/api-mock-bin"
mkdir -p "$api_mock_bin"
cat > "$api_mock_bin/curl" <<'EOF'
#!/bin/sh
for arg in "$@"; do
  case $arg in
    *api.github.com/repos/ttgg1/localcas/releases/latest)
      printf '%s\n' '{"tag_name":"v0.1.6","name":"localcas v0.1.6"}'
      exit 0
      ;;
  esac
done
exit 9
EOF
chmod +x "$api_mock_bin/curl"
pkgver_api=$(
  env -u LOCALCAS_VERSION -u LOCALCAS_RELEASE_BASE_URL PATH="$api_mock_bin:$PATH" bash -c '
    set -euo pipefail
    source "$1"
    pkgver
  ' _ "$pkgbuild"
)
[ "$pkgver_api" = "0.1.6" ] ||
  fail "pkgver() GitHub API path returned $pkgver_api, expected 0.1.6"

redirect_mock_bin="$work/redirect-mock-bin"
mkdir -p "$redirect_mock_bin"
cat > "$redirect_mock_bin/curl" <<'EOF'
#!/bin/sh
for arg in "$@"; do
  case $arg in
    *api.github.com/repos/ttgg1/localcas/releases/latest)
      exit 7
      ;;
    *github.com/ttgg1/localcas/releases/latest)
      printf '%s' 'https://github.com/ttgg1/localcas/releases/tag/v0.1.6'
      exit 0
      ;;
  esac
done
exit 8
EOF
chmod +x "$redirect_mock_bin/curl"
pkgver_redirect=$(
  env -u LOCALCAS_VERSION -u LOCALCAS_RELEASE_BASE_URL PATH="$redirect_mock_bin:$PATH" bash -c '
    set -euo pipefail
    source "$1"
    pkgver
  ' _ "$pkgbuild"
)
[ "$pkgver_redirect" = "0.1.6" ] ||
  fail "pkgver() redirect fallback returned $pkgver_redirect, expected 0.1.6"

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
  LOCALCAS_VERSION="v0.1.6" \
    makepkg --nodeps --noconfirm) >"$makepkg_log" 2>&1; then
  cat "$makepkg_log" >&2
  fail "makepkg build failed"
fi

pkg=""
for candidate in "$builddir"/localcas-0.1.6-1-*.pkg.tar.*; do
  if [ -f "$candidate" ]; then
    pkg=$candidate
    break
  fi
done
[ -n "$pkg" ] || {
  cat "$makepkg_log" >&2
  fail "makepkg did not produce a localcas-0.1.6-1 package"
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
grep -qx 'pkgver = 0.1.6-1' "$extract_dir/.PKGINFO" ||
  fail "built package metadata does not declare pkgver = 0.1.6-1"
grep -qx 'license = GPL-3.0-or-later' "$extract_dir/.PKGINFO" ||
  fail "built package metadata does not declare license = GPL-3.0-or-later"

# 2b. Rebuild the same makepkg directory with LOCALCAS_VERSION=0.1.7 after
#     replacing the mirror tarball (same upstream URL basename, new bytes).
#     The version-qualified source cache filename must not reuse the cached
#     0.1.6 tarball while packaging a 0.1.7 package.
printf '%s\n' '#!/bin/sh' 'echo fake-localcas-makepkg-0.1.7' \
  > "$archive_src/localcas"
chmod 755 "$archive_src/localcas"
tar -czf "$release/$asset" -C "$archive_src" \
  localcas localcas.desktop.in localcas.svg LICENSE
[ -f "$builddir/localcas-0.1.6-x86_64-unknown-linux-gnu.tar.gz" ] ||
  fail "version-qualified 0.1.6 source cache file missing from $builddir"

makepkg_log_next="$work/makepkg-next.log"
if ! (cd "$builddir" &&
  LOCALCAS_RELEASE_BASE_URL="file://$release" \
  LOCALCAS_VERSION="0.1.7" \
    makepkg --nodeps --noconfirm) >"$makepkg_log_next" 2>&1; then
  cat "$makepkg_log_next" >&2
  fail "makepkg version-switch build failed"
fi

pkg_next=""
for candidate in "$builddir"/localcas-0.1.7-1-*.pkg.tar.*; do
  if [ -f "$candidate" ]; then
    pkg_next=$candidate
    break
  fi
done
[ -n "$pkg_next" ] || {
  cat "$makepkg_log_next" >&2
  fail "makepkg version-switch did not produce a localcas-0.1.7-1 package"
}
[ -f "$builddir/localcas-0.1.7-x86_64-unknown-linux-gnu.tar.gz" ] ||
  fail "version-qualified 0.1.7 source cache file missing from $builddir"

extract_dir_next="$work/extracted-next"
mkdir -p "$extract_dir_next"
if command -v bsdtar >/dev/null 2>&1; then
  bsdtar -xf "$pkg_next" -C "$extract_dir_next" ||
    fail "could not extract version-switch package for inspection"
else
  tar --zstd -xf "$pkg_next" -C "$extract_dir_next" ||
    fail "could not extract version-switch package for inspection"
fi
cmp -s "$archive_src/localcas" "$extract_dir_next/usr/bin/localcas" ||
  fail "version-switch build packaged a stale binary instead of the 0.1.7 tarball"
grep -qx 'pkgver = 0.1.7-1' "$extract_dir_next/.PKGINFO" ||
  fail "version-switch package metadata does not declare pkgver = 0.1.7-1"

# 2c. Repeated default-latest builds in one makepkg directory against mocked
#     GitHub release responses must refetch the current latest asset each time
#     (because the default latest source cache filename changes per build).
make_fake_archive() {
  source_dir=$1
  out_tar=$2
  marker=$3
  mkdir -p "$source_dir"
  printf '%s\n' '#!/bin/sh' "echo $marker" > "$source_dir/localcas"
  chmod 755 "$source_dir/localcas"
  cp "$desktop_template" "$source_dir/localcas.desktop.in"
  cp "$icon_src" "$source_dir/localcas.svg"
  cp "$license_src" "$source_dir/LICENSE"
  tar -czf "$out_tar" -C "$source_dir" \
    localcas localcas.desktop.in localcas.svg LICENSE
}
latest_a_src="$work/latest-a-src"
latest_b_src="$work/latest-b-src"
make_fake_archive "$latest_a_src" "$work/latest-a.tar.gz" "fake-localcas-latest-0.1.6"
make_fake_archive "$latest_b_src" "$work/latest-b.tar.gz" "fake-localcas-latest-0.1.7"

latest_curl_bin="$work/latest-curl-bin"
mkdir -p "$latest_curl_bin"
cat > "$latest_curl_bin/curl" <<'EOF'
#!/bin/sh
dest=""
prev=""
last=""
for arg in "$@"; do
  if [ "$prev" = "-o" ]; then
    dest=$arg
  fi
  case $arg in
    https://api.github.com/repos/ttgg1/localcas/releases/latest)
      printf '{"tag_name":"%s"}\n' "$FAKE_LATEST_TAG"
      exit 0
      ;;
  esac
  prev=$arg
  last=$arg
done
case $last in
  https://github.com/ttgg1/localcas/releases/latest/download/localcas-x86_64-unknown-linux-gnu.tar.gz)
    [ -n "$dest" ] || exit 2
    [ -f "$FAKE_LATEST_ASSET" ] || exit 3
    cp "$FAKE_LATEST_ASSET" "$dest" || exit 4
    exit 0
    ;;
esac
exit 5
EOF
chmod +x "$latest_curl_bin/curl"

latest_conf="$work/makepkg-latest.conf"
sed "s|https::/usr/bin/curl|https::${latest_curl_bin}/curl|" \
  /etc/makepkg.conf > "$latest_conf"
grep -qF "https::${latest_curl_bin}/curl" "$latest_conf" ||
  fail "could not configure mocked https downloader for latest-build test"

latest_builddir="$work/makepkg-latest"
mkdir -p "$latest_builddir"
cp "$pkgbuild" "$latest_builddir/PKGBUILD"

latest_log_a="$work/makepkg-latest-a.log"
if ! (cd "$latest_builddir" &&
  env -u LOCALCAS_VERSION -u LOCALCAS_RELEASE_BASE_URL \
    PATH="$latest_curl_bin:$PATH" \
    FAKE_LATEST_ASSET="$work/latest-a.tar.gz" \
    FAKE_LATEST_TAG="v0.1.6" \
    makepkg --config "$latest_conf" --nodeps --noconfirm) >"$latest_log_a" 2>&1; then
  cat "$latest_log_a" >&2
  fail "repeated latest-build test (0.1.6) failed"
fi
latest_pkg_a=""
for candidate in "$latest_builddir"/localcas-0.1.6-1-*.pkg.tar.*; do
  if [ -f "$candidate" ]; then
    latest_pkg_a=$candidate
    break
  fi
done
[ -n "$latest_pkg_a" ] || {
  cat "$latest_log_a" >&2
  fail "latest-build test did not produce a localcas-0.1.6-1 package"
}
latest_extract_a="$work/extracted-latest-a"
mkdir -p "$latest_extract_a"
if command -v bsdtar >/dev/null 2>&1; then
  bsdtar -xf "$latest_pkg_a" -C "$latest_extract_a" ||
    fail "could not extract latest-build 0.1.6 package"
else
  tar --zstd -xf "$latest_pkg_a" -C "$latest_extract_a" ||
    fail "could not extract latest-build 0.1.6 package"
fi
cmp -s "$latest_a_src/localcas" "$latest_extract_a/usr/bin/localcas" ||
  fail "latest-build 0.1.6 package content mismatch"
grep -qx 'pkgver = 0.1.6-1' "$latest_extract_a/.PKGINFO" ||
  fail "latest-build 0.1.6 package metadata mismatch"

latest_log_b="$work/makepkg-latest-b.log"
if ! (cd "$latest_builddir" &&
  env -u LOCALCAS_VERSION -u LOCALCAS_RELEASE_BASE_URL \
    PATH="$latest_curl_bin:$PATH" \
    FAKE_LATEST_ASSET="$work/latest-b.tar.gz" \
    FAKE_LATEST_TAG="v0.1.7" \
    makepkg --config "$latest_conf" --nodeps --noconfirm) >"$latest_log_b" 2>&1; then
  cat "$latest_log_b" >&2
  fail "repeated latest-build test (0.1.7) failed"
fi
latest_pkg_b=""
for candidate in "$latest_builddir"/localcas-0.1.7-1-*.pkg.tar.*; do
  if [ -f "$candidate" ]; then
    latest_pkg_b=$candidate
    break
  fi
done
[ -n "$latest_pkg_b" ] || {
  cat "$latest_log_b" >&2
  fail "repeated latest-build test did not produce a localcas-0.1.7-1 package"
}
latest_source_count=$(ls "$latest_builddir"/localcas-latest-*-x86_64-unknown-linux-gnu.tar.gz 2>/dev/null | wc -l)
[ "$latest_source_count" -eq 2 ] || {
  cat "$latest_log_b" >&2
  fail "expected 2 cache-busted latest source archives after 2 builds, found $latest_source_count"
}
latest_extract_b="$work/extracted-latest-b"
mkdir -p "$latest_extract_b"
if command -v bsdtar >/dev/null 2>&1; then
  bsdtar -xf "$latest_pkg_b" -C "$latest_extract_b" ||
    fail "could not extract latest-build 0.1.7 package"
else
  tar --zstd -xf "$latest_pkg_b" -C "$latest_extract_b" ||
    fail "could not extract latest-build 0.1.7 package"
fi
cmp -s "$latest_b_src/localcas" "$latest_extract_b/usr/bin/localcas" ||
  fail "repeated latest build reused stale 0.1.6 content instead of fresh 0.1.7 tarball"
grep -qx 'pkgver = 0.1.7-1' "$latest_extract_b/.PKGINFO" ||
  fail "latest-build 0.1.7 package metadata mismatch"

# 3. namcap is informational only and never fails the test script.
if command -v namcap >/dev/null 2>&1; then
  printf 'namcap output (informational only):\n'
  namcap "$pkg" || true
fi

printf 'All PKGBUILD tests passed (%s).\n' "$(basename -- "$pkg")"
