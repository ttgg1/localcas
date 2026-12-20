#!/bin/sh
# Test suite for scripts/install.sh.
# Run from the repository root (or anywhere): sh scripts/test-install.sh
set -eu

# Keep tests deterministic even if the caller exported these variables.
unset GH_TOKEN GITHUB_TOKEN LOCALCAS_RELEASE_BASE_URL LOCALCAS_OS LOCALCAS_ARCH
unset XDG_DATA_HOME

script_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
repo_root=$(CDPATH= cd -- "$script_dir/.." && pwd)
install_sh="$repo_root/scripts/install.sh"
desktop_template="$repo_root/packaging/localcas.desktop.in"
icon_src="$repo_root/packaging/localcas.svg"
license_src="$repo_root/LICENSE"
SH_BIN=$(command -v sh)
# Capture the host validator before any test restricts PATH.
DESKTOP_VALIDATE=$(command -v desktop-file-validate 2>/dev/null || true)

work=$(mktemp -d "${TMPDIR:-/tmp}/localcas-install-test.XXXXXX")
cleanup() {
  rm -rf "$work"
}
trap cleanup 0

fail() {
  printf 'FAIL: %s\n' "$*" >&2
  exit 1
}

# Build a PATH directory with symlinks to the system utilities the installer
# needs. `gh` is intentionally never included so tests control its presence.
# Extra arguments name commands to omit (e.g. `curl wget`).
make_bin_dir() {
  dir=$1
  shift
  mkdir -p "$dir"
  for cmd in uname mktemp tar gzip sha256sum mkdir rmdir rm mv cp chmod cat \
    dirname basename curl wget; do
    skip=0
    if [ "$#" -gt 0 ]; then
      for omit in "$@"; do
        if [ "$cmd" = "$omit" ]; then
          skip=1
        fi
      done
    fi
    if [ "$skip" = 1 ]; then
      continue
    fi
    if cmd_path=$(command -v "$cmd" 2>/dev/null); then
      case "$cmd_path" in
        /*) ln -s "$cmd_path" "$dir/$cmd" ;;
      esac
    fi
  done
}

[ -f "$desktop_template" ] ||
  fail "missing desktop entry template: $desktop_template"
[ -f "$icon_src" ] || fail "missing icon asset: $icon_src"
[ -f "$license_src" ] || fail "missing license file: $license_src"

asset="localcas-x86_64-unknown-linux-gnu.tar.gz"
release="$work/release"
archive_src="$work/archive-src"
mkdir -p "$release" "$archive_src"
cat > "$archive_src/localcas" <<'EOF'
#!/bin/sh
echo "localcas dummy binary"
EOF
chmod 755 "$archive_src/localcas"
cp "$desktop_template" "$archive_src/localcas.desktop.in"
cp "$icon_src" "$archive_src/localcas.svg"
cp "$license_src" "$archive_src/LICENSE"
tar -czf "$release/$asset" -C "$archive_src" \
  localcas localcas.desktop.in localcas.svg LICENSE
(cd "$release" && sha256sum "$asset" > SHA256SUMS)

# Build additional fake release tarballs that omit one required asset.
make_partial_release() {
  dir=$1
  src=$2
  shift 2
  mkdir -p "$dir" "$src"
  for file in "$@"; do
    cp "$archive_src/$file" "$src/$file"
  done
  tar -czf "$dir/$asset" -C "$src" "$@"
  (cd "$dir" && sha256sum "$asset" > SHA256SUMS)
}

no_desktop_release="$work/release-no-desktop"
make_partial_release "$no_desktop_release" "$work/archive-no-desktop" \
  localcas localcas.svg LICENSE
no_icon_release="$work/release-no-icon"
make_partial_release "$no_icon_release" "$work/archive-no-icon" \
  localcas localcas.desktop.in LICENSE
no_license_release="$work/release-no-license"
make_partial_release "$no_license_release" "$work/archive-no-license" \
  localcas localcas.desktop.in localcas.svg

# Assert a desktop entry has the expected fields and validates.
assert_desktop_entry() {
  file=$1
  expected_exec=$2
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
  grep -qxF -- "$expected_exec" "$file" ||
    fail "desktop entry $file Exec mismatch: expected $expected_exec"
  if grep -qF -- '@EXEC@' "$file"; then
    fail "desktop entry $file still contains @EXEC@"
  fi
  if [ -n "$DESKTOP_VALIDATE" ]; then
    if ! "$DESKTOP_VALIDATE" "$file" >"$work/desktop-validate.log" 2>&1; then
      cat "$work/desktop-validate.log" >&2
      fail "desktop-file-validate rejected $file"
    fi
  fi
}

# Assert a successful install placed the binary, desktop entry, icon, and license.
assert_install() {
  label=$1
  prefix=$2
  data_home=$3
  expected_exec=$4
  [ -f "$prefix/localcas" ] ||
    fail "$label: installed binary missing at $prefix/localcas"
  [ -x "$prefix/localcas" ] ||
    fail "$label: installed binary is not executable"
  cmp -s "$archive_src/localcas" "$prefix/localcas" ||
    fail "$label: installed binary content differs"
  desktop_file="$data_home/applications/localcas.desktop"
  assert_desktop_entry "$desktop_file" "$expected_exec"
  icon_file="$data_home/icons/hicolor/scalable/apps/localcas.svg"
  [ -f "$icon_file" ] ||
    fail "$label: icon missing at $icon_file"
  [ ! -x "$icon_file" ] ||
    fail "$label: installed icon should not be executable"
  cmp -s "$archive_src/localcas.svg" "$icon_file" ||
    fail "$label: installed icon content differs"
  license_file="$data_home/licenses/localcas/LICENSE"
  [ -f "$license_file" ] ||
    fail "$label: license missing at $license_file"
  [ ! -x "$license_file" ] ||
    fail "$label: installed license should not be executable"
  license_mode=$(stat -c '%a' "$license_file") ||
    fail "$label: could not stat $license_file"
  [ "$license_mode" = "644" ] ||
    fail "$label: license mode is $license_mode, expected 644"
  cmp -s "$license_src" "$license_file" ||
    fail "$label: installed license content differs"
}

# Expect install.sh to fail without installing a binary, desktop file, icon, or license.
run_should_fail() {
  label=$1
  prefix=$2
  data_home=$3
  shift 3
  log="$work/fail-$label.log"
  home="$work/home-fail-$label"
  mkdir -p "$home"
  if (unset GH_TOKEN GITHUB_TOKEN XDG_DATA_HOME; \
    env HOME="$home" XDG_DATA_HOME="$data_home" PREFIX="$prefix" "$@") \
    >"$log" 2>&1; then
    cat "$log" >&2
    fail "$label: install.sh unexpectedly succeeded"
  fi
  if [ -e "$prefix/localcas" ]; then
    cat "$log" >&2
    fail "$label: binary was installed despite failure"
  fi
  if [ -e "$data_home/applications/localcas.desktop" ]; then
    cat "$log" >&2
    fail "$label: desktop entry was installed despite failure"
  fi
  if [ -e "$data_home/icons/hicolor/scalable/apps/localcas.svg" ]; then
    cat "$log" >&2
    fail "$label: icon was installed despite failure"
  fi
  if [ -e "$data_home/licenses/localcas/LICENSE" ]; then
    cat "$log" >&2
    fail "$label: license was installed despite failure"
  fi
}

# 1. Success via explicit unauthenticated file:// release base URL with a
#    custom XDG_DATA_HOME.
prefix="$work/prefix-success"
success_home="$work/home-success"
success_xdg="$work/xdg-success"
mkdir -p "$success_home"
success_log="$work/success.log"
if ! (unset GH_TOKEN GITHUB_TOKEN; \
  HOME="$success_home" XDG_DATA_HOME="$success_xdg" PREFIX="$prefix" \
  LOCALCAS_RELEASE_BASE_URL="file://$release" \
  "$SH_BIN" "$install_sh") >"$success_log" 2>&1; then
  cat "$success_log" >&2
  fail "success: install.sh exited non-zero"
fi
assert_install success "$prefix" "$success_xdg" "Exec=$prefix/localcas"
grep -q "PATH" "$success_log" ||
  fail "success: expected a PATH hint when install dir is not on PATH"
grep -qF "$success_xdg/applications/localcas.desktop" "$success_log" ||
  fail "success: output should report the installed desktop entry path"
grep -qF "$success_xdg/icons/hicolor/scalable/apps/localcas.svg" "$success_log" ||
  fail "success: output should report the installed icon path"
grep -qF "$success_xdg/licenses/localcas/LICENSE" "$success_log" ||
  fail "success: output should report the installed license path"

# 1a. wget-only PATH fallback from file:// with XDG_DATA_HOME unset installs
#     under the default $HOME/.local/share.
wget_bin="$work/bin-wget"
make_bin_dir "$wget_bin" curl
wget_home="$work/home-wget"
wget_prefix="$work/prefix-wget"
mkdir -p "$wget_home"
if ! (unset GH_TOKEN GITHUB_TOKEN XDG_DATA_HOME; \
  HOME="$wget_home" PREFIX="$wget_prefix" PATH="$wget_bin" \
  LOCALCAS_RELEASE_BASE_URL="file://$release" \
  "$SH_BIN" "$install_sh") >"$work/wget-install.log" 2>&1; then
  cat "$work/wget-install.log" >&2
  fail "wget: install.sh exited non-zero"
fi
assert_install wget "$wget_prefix" "$wget_home/.local/share" \
  "Exec=$wget_prefix/localcas"

# 1a2. Install prefix and XDG_DATA_HOME containing spaces: Exec must be a
#      quoted absolute path that desktop-file-validate accepts.
spaces_home="$work/home-spaces"
spaces_prefix="$work/prefix with spaces"
spaces_xdg="$work/xdg data"
mkdir -p "$spaces_home"
if ! (unset GH_TOKEN GITHUB_TOKEN XDG_DATA_HOME; \
  HOME="$spaces_home" XDG_DATA_HOME="$spaces_xdg" PREFIX="$spaces_prefix" \
  LOCALCAS_RELEASE_BASE_URL="file://$release" \
  "$SH_BIN" "$install_sh") >"$work/spaces-install.log" 2>&1; then
  cat "$work/spaces-install.log" >&2
  fail "spaces: install.sh exited non-zero"
fi
assert_install spaces "$spaces_prefix" "$spaces_xdg" \
  "Exec=\"$spaces_prefix/localcas\""

# 1a3. Reserved characters in the install prefix are escaped for Desktop Entry
#      Exec rules ($, backtick, %, double quote, and backslash).
special_home="$work/home-special"
special_prefix="$work/prefix\$ tick\` pct% quote\" slice\\x"
special_xdg="$work/xdg-special"
mkdir -p "$special_home"
if ! (unset GH_TOKEN GITHUB_TOKEN XDG_DATA_HOME; \
  HOME="$special_home" XDG_DATA_HOME="$special_xdg" PREFIX="$special_prefix" \
  LOCALCAS_RELEASE_BASE_URL="file://$release" \
  "$SH_BIN" "$install_sh") >"$work/special-install.log" 2>&1; then
  cat "$work/special-install.log" >&2
  fail "special: install.sh exited non-zero"
fi
expected_special_exec='Exec="'"$work"'/prefix\$ tick\` pct%% quote\" slice\\\\x/localcas"'
assert_install special "$special_prefix" "$special_xdg" "$expected_special_exec"

# 1b. gh path: no release override, no token, stub authenticated gh CLI.
gh_bin="$work/bin-gh"
make_bin_dir "$gh_bin" gh
cat > "$gh_bin/gh" <<'EOF'
#!/bin/sh
if [ -n "${GH_LOG:-}" ]; then
  printf '%s\n' "$*" >> "$GH_LOG"
fi
if [ "$1" = "auth" ] && [ "$2" = "status" ]; then
  exit 0
fi
if [ "$1" = "release" ] && [ "$2" = "download" ]; then
  pattern=""
  dir=""
  prev=""
  for arg in "$@"; do
    if [ "$prev" = "--pattern" ]; then
      pattern=$arg
    fi
    if [ "$prev" = "--dir" ]; then
      dir=$arg
    fi
    prev=$arg
  done
  if [ -n "$pattern" ] && [ -n "$dir" ]; then
    cp "$STUB_RELEASE/$pattern" "$dir/$pattern"
    exit 0
  fi
fi
printf 'stub gh: unexpected args: %s\n' "$*" >&2
exit 1
EOF
chmod 755 "$gh_bin/gh"

gh_prefix="$work/prefix-gh"
gh_home="$work/home-gh"
gh_xdg="$work/xdg-gh"
gh_log="$work/gh.log"
mkdir -p "$gh_home"
: > "$gh_log"
if ! (unset GH_TOKEN GITHUB_TOKEN XDG_DATA_HOME; \
  HOME="$gh_home" XDG_DATA_HOME="$gh_xdg" PREFIX="$gh_prefix" \
  PATH="$gh_bin" GH_LOG="$gh_log" STUB_RELEASE="$release" \
  "$SH_BIN" "$install_sh") >"$work/gh-install.log" 2>&1; then
  cat "$work/gh-install.log" >&2
  fail "gh: install.sh exited non-zero"
fi
assert_install gh "$gh_prefix" "$gh_xdg" "Exec=$gh_prefix/localcas"
grep -q -- "release download nightly --repo ttgg1/localcas" "$gh_log" ||
  fail "gh: expected gh release download for nightly"

# 2. Corrupted SHA256SUMS must fail before extracting/installing.
bad_release="$work/release-bad-checksum"
mkdir -p "$bad_release"
cp "$release/$asset" "$bad_release/$asset"
printf '0000000000000000000000000000000000000000000000000000000000000000  %s\n' \
  "$asset" > "$bad_release/SHA256SUMS"
run_should_fail checksum "$work/prefix-checksum" "$work/xdg-checksum" \
  env LOCALCAS_RELEASE_BASE_URL="file://$bad_release" "$SH_BIN" "$install_sh"
grep -qi "checksum" "$work/fail-checksum.log" ||
  fail "checksum: error should mention checksum mismatch"

# 3. Missing tarball asset must fail.
missing_release="$work/release-missing-asset"
mkdir -p "$missing_release"
cp "$release/SHA256SUMS" "$missing_release/SHA256SUMS"
run_should_fail missing-asset "$work/prefix-missing-asset" \
  "$work/xdg-missing-asset" \
  env LOCALCAS_RELEASE_BASE_URL="file://$missing_release" \
  "$SH_BIN" "$install_sh"
grep -qi "download" "$work/fail-missing-asset.log" ||
  fail "missing-asset: error should mention download failure"

# 3b. Archive missing the desktop template (with valid checksum) must fail
#     without installing anything.
run_should_fail missing-desktop "$work/prefix-missing-desktop" \
  "$work/xdg-missing-desktop" \
  env LOCALCAS_RELEASE_BASE_URL="file://$no_desktop_release" \
  "$SH_BIN" "$install_sh"
grep -qi "desktop" "$work/fail-missing-desktop.log" ||
  fail "missing-desktop: error should mention the missing desktop template"

# 3c. Archive missing the icon (with valid checksum) must fail without
#     installing anything.
run_should_fail missing-icon "$work/prefix-missing-icon" \
  "$work/xdg-missing-icon" \
  env LOCALCAS_RELEASE_BASE_URL="file://$no_icon_release" \
  "$SH_BIN" "$install_sh"
grep -qi "icon" "$work/fail-missing-icon.log" ||
  fail "missing-icon: error should mention the missing icon"

# 3d. Archive missing the license (with valid checksum) must fail without
#     installing anything.
run_should_fail missing-license "$work/prefix-missing-license" \
  "$work/xdg-missing-license" \
  env LOCALCAS_RELEASE_BASE_URL="file://$no_license_release" \
  "$SH_BIN" "$install_sh"
grep -qi "license" "$work/fail-missing-license.log" ||
  fail "missing-license: error should mention the missing license"

# 4. Non-Linux host must be refused (LOCALCAS_OS test override).
run_should_fail non-linux "$work/prefix-non-linux" "$work/xdg-non-linux" \
  env LOCALCAS_OS=Darwin LOCALCAS_RELEASE_BASE_URL="file://$release" \
  "$SH_BIN" "$install_sh"
grep -qi "Linux" "$work/fail-non-linux.log" ||
  fail "non-linux: error should mention Linux"

# 4b. Non-x86_64 Linux host must be refused (LOCALCAS_ARCH test override).
run_should_fail non-x86_64 "$work/prefix-non-x86_64" \
  "$work/xdg-non-x86_64" \
  env LOCALCAS_ARCH=aarch64 LOCALCAS_RELEASE_BASE_URL="file://$release" \
  "$SH_BIN" "$install_sh"
grep -qi "x86_64" "$work/fail-non-x86_64.log" ||
  fail "non-x86_64: error should mention x86_64"

# 5. Public default path: no release override, no gh on PATH, no token env
#    downloads directly from the public release URL with curl.
public_bin="$work/bin-public"
make_bin_dir "$public_bin" curl
cat > "$public_bin/curl" <<'EOF'
#!/bin/sh
out=""
prev=""
url=""
for arg in "$@"; do
  if [ "$prev" = "-o" ]; then
    out=$arg
  fi
  prev=$arg
  url=$arg
done
case "$url" in
  "https://github.com/ttgg1/localcas/releases/download/nightly/$STUB_ASSET")
    cp "$STUB_RELEASE/$STUB_ASSET" "$out"
    ;;
  "https://github.com/ttgg1/localcas/releases/download/nightly/SHA256SUMS")
    cp "$STUB_RELEASE/SHA256SUMS" "$out"
    ;;
  *)
    printf 'stub curl: unexpected URL %s\n' "$url" >&2
    exit 22
    ;;
esac
EOF
chmod 755 "$public_bin/curl"
public_prefix="$work/prefix-public"
public_home="$work/home-public"
public_xdg="$work/xdg-public"
mkdir -p "$public_home"
if ! (unset GH_TOKEN GITHUB_TOKEN XDG_DATA_HOME; \
  HOME="$public_home" XDG_DATA_HOME="$public_xdg" PREFIX="$public_prefix" \
  PATH="$public_bin" STUB_RELEASE="$release" STUB_ASSET="$asset" \
  "$SH_BIN" "$install_sh") >"$work/public-install.log" 2>&1; then
  cat "$work/public-install.log" >&2
  fail "public: install.sh exited non-zero"
fi
assert_install public "$public_prefix" "$public_xdg" \
  "Exec=$public_prefix/localcas"

# 6. Missing download tool (no curl and no wget on PATH).
no_dl_bin="$work/bin-no-download"
make_bin_dir "$no_dl_bin" curl wget
run_should_fail missing-tool "$work/prefix-missing-tool" \
  "$work/xdg-missing-tool" \
  env PATH="$no_dl_bin" LOCALCAS_RELEASE_BASE_URL="file://$release" \
  "$SH_BIN" "$install_sh"
grep -qi "curl or wget" "$work/fail-missing-tool.log" ||
  fail "missing-tool: error should mention curl/wget"

# 7. Token path: GH_TOKEN with no gh on PATH, stub curl records args/header.
token_bin="$work/bin-token"
make_bin_dir "$token_bin" gh curl
cat > "$token_bin/curl" <<'EOF'
#!/bin/sh
if [ -n "${CURL_LOG:-}" ]; then
  for arg in "$@"; do
    printf '%s\n' "$arg" >> "$CURL_LOG"
  done
fi
out=""
prev=""
url=""
for arg in "$@"; do
  if [ "$prev" = "-o" ]; then
    out=$arg
  fi
  prev=$arg
  url=$arg
done
case "$url" in
  */"$STUB_ASSET")
    cp "$STUB_RELEASE/$STUB_ASSET" "$out"
    ;;
  */SHA256SUMS)
    cp "$STUB_RELEASE/SHA256SUMS" "$out"
    ;;
  *)
    printf 'stub curl: unexpected URL %s\n' "$url" >&2
    exit 22
    ;;
esac
EOF
chmod 755 "$token_bin/curl"

for token_var in GH_TOKEN GITHUB_TOKEN; do
  token_prefix="$work/prefix-token-$token_var"
  token_home="$work/home-token-$token_var"
  token_xdg="$work/xdg-token-$token_var"
  token_curl_log="$work/curl-$token_var.log"
  mkdir -p "$token_home"
  : > "$token_curl_log"
  if ! (unset GH_TOKEN GITHUB_TOKEN XDG_DATA_HOME; \
    env "$token_var=test-secret-token" HOME="$token_home" \
      XDG_DATA_HOME="$token_xdg" PREFIX="$token_prefix" PATH="$token_bin" \
      CURL_LOG="$token_curl_log" STUB_RELEASE="$release" STUB_ASSET="$asset" \
      "$SH_BIN" "$install_sh") >"$work/token-$token_var.log" 2>&1; then
    cat "$work/token-$token_var.log" >&2
    fail "token ($token_var): install.sh exited non-zero"
  fi
  assert_install "token ($token_var)" "$token_prefix" "$token_xdg" \
    "Exec=$token_prefix/localcas"
  grep -q -- "Authorization: Bearer test-secret-token" "$token_curl_log" ||
    fail "token ($token_var): Authorization header was not passed to curl"
done

printf 'All install script tests passed.\n'
