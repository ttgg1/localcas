#!/bin/sh
# Test suite for scripts/install.sh.
# Run from the repository root (or anywhere): sh scripts/test-install.sh
set -eu

# Keep tests deterministic even if the caller exported these variables.
unset GH_TOKEN GITHUB_TOKEN LOCALCAS_RELEASE_BASE_URL LOCALCAS_OS LOCALCAS_ARCH

script_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
repo_root=$(CDPATH= cd -- "$script_dir/.." && pwd)
install_sh="$repo_root/scripts/install.sh"
SH_BIN=$(command -v sh)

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

asset="localcas-x86_64-unknown-linux-gnu.tar.gz"
release="$work/release"
archive_src="$work/archive-src"
mkdir -p "$release" "$archive_src"
cat > "$archive_src/localcas" <<'EOF'
#!/bin/sh
echo "localcas dummy binary"
EOF
chmod 755 "$archive_src/localcas"
tar -czf "$release/$asset" -C "$archive_src" localcas
(cd "$release" && sha256sum "$asset" > SHA256SUMS)

# Expect install.sh to fail without installing a binary.
run_should_fail() {
  label=$1
  prefix=$2
  shift 2
  log="$work/fail-$label.log"
  if (unset GH_TOKEN GITHUB_TOKEN; PREFIX="$prefix" "$@") >"$log" 2>&1; then
    cat "$log" >&2
    fail "$label: install.sh unexpectedly succeeded"
  fi
  if [ -e "$prefix/localcas" ]; then
    cat "$log" >&2
    fail "$label: binary was installed despite failure"
  fi
}

# 1. Success via explicit unauthenticated file:// release base URL.
prefix="$work/prefix-success"
success_log="$work/success.log"
if ! (unset GH_TOKEN GITHUB_TOKEN; PREFIX="$prefix" \
  LOCALCAS_RELEASE_BASE_URL="file://$release" \
  "$SH_BIN" "$install_sh") >"$success_log" 2>&1; then
  cat "$success_log" >&2
  fail "success: install.sh exited non-zero"
fi
[ -f "$prefix/localcas" ] || fail "success: installed binary missing"
[ -x "$prefix/localcas" ] || fail "success: installed binary is not executable"
cmp -s "$archive_src/localcas" "$prefix/localcas" ||
  fail "success: installed binary content differs"
grep -q "PATH" "$success_log" ||
  fail "success: expected a PATH hint when install dir is not on PATH"

# 1a. wget-only PATH fallback still installs from an explicit file:// base URL.
wget_bin="$work/bin-wget"
make_bin_dir "$wget_bin" curl
wget_prefix="$work/prefix-wget"
if ! (unset GH_TOKEN GITHUB_TOKEN; PREFIX="$wget_prefix" PATH="$wget_bin" \
  LOCALCAS_RELEASE_BASE_URL="file://$release" \
  "$SH_BIN" "$install_sh") >"$work/wget-install.log" 2>&1; then
  cat "$work/wget-install.log" >&2
  fail "wget: install.sh exited non-zero"
fi
[ -x "$wget_prefix/localcas" ] ||
  fail "wget: installed binary missing or not executable"
cmp -s "$archive_src/localcas" "$wget_prefix/localcas" ||
  fail "wget: installed binary content differs"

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
gh_log="$work/gh.log"
: > "$gh_log"
if ! (unset GH_TOKEN GITHUB_TOKEN; PREFIX="$gh_prefix" PATH="$gh_bin" \
  GH_LOG="$gh_log" STUB_RELEASE="$release" \
  "$SH_BIN" "$install_sh") >"$work/gh-install.log" 2>&1; then
  cat "$work/gh-install.log" >&2
  fail "gh: install.sh exited non-zero"
fi
[ -x "$gh_prefix/localcas" ] ||
  fail "gh: installed binary missing or not executable"
cmp -s "$archive_src/localcas" "$gh_prefix/localcas" ||
  fail "gh: installed binary content differs"
grep -q -- "release download nightly --repo ttgg1/localcas" "$gh_log" ||
  fail "gh: expected gh release download for nightly"

# 2. Corrupted SHA256SUMS must fail before extracting/installing.
bad_release="$work/release-bad-checksum"
mkdir -p "$bad_release"
cp "$release/$asset" "$bad_release/$asset"
printf '0000000000000000000000000000000000000000000000000000000000000000  %s\n' \
  "$asset" > "$bad_release/SHA256SUMS"
run_should_fail checksum "$work/prefix-checksum" \
  env LOCALCAS_RELEASE_BASE_URL="file://$bad_release" "$SH_BIN" "$install_sh"
grep -qi "checksum" "$work/fail-checksum.log" ||
  fail "checksum: error should mention checksum mismatch"

# 3. Missing tarball asset must fail.
missing_release="$work/release-missing-asset"
mkdir -p "$missing_release"
cp "$release/SHA256SUMS" "$missing_release/SHA256SUMS"
run_should_fail missing-asset "$work/prefix-missing-asset" \
  env LOCALCAS_RELEASE_BASE_URL="file://$missing_release" "$SH_BIN" "$install_sh"
grep -qi "download" "$work/fail-missing-asset.log" ||
  fail "missing-asset: error should mention download failure"

# 4. Non-Linux host must be refused (LOCALCAS_OS test override).
run_should_fail non-linux "$work/prefix-non-linux" \
  env LOCALCAS_OS=Darwin LOCALCAS_RELEASE_BASE_URL="file://$release" \
  "$SH_BIN" "$install_sh"
grep -qi "Linux" "$work/fail-non-linux.log" ||
  fail "non-linux: error should mention Linux"

# 4b. Non-x86_64 Linux host must be refused (LOCALCAS_ARCH test override).
run_should_fail non-x86_64 "$work/prefix-non-x86_64" \
  env LOCALCAS_ARCH=aarch64 LOCALCAS_RELEASE_BASE_URL="file://$release" \
  "$SH_BIN" "$install_sh"
grep -qi "x86_64" "$work/fail-non-x86_64.log" ||
  fail "non-x86_64: error should mention x86_64"

# 5. No release override, no gh on PATH, no token env: clear auth error.
no_gh_bin="$work/bin-no-gh"
make_bin_dir "$no_gh_bin"
run_should_fail missing-auth "$work/prefix-missing-auth" \
  env PATH="$no_gh_bin" "$SH_BIN" "$install_sh"
grep -q "GH_TOKEN" "$work/fail-missing-auth.log" ||
  fail "missing-auth: error should explain how to authenticate"

# 6. Missing download tool (no curl and no wget on PATH).
no_dl_bin="$work/bin-no-download"
make_bin_dir "$no_dl_bin" curl wget
run_should_fail missing-tool "$work/prefix-missing-tool" \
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
  token_curl_log="$work/curl-$token_var.log"
  : > "$token_curl_log"
  if ! (unset GH_TOKEN GITHUB_TOKEN; \
    env "$token_var=test-secret-token" PREFIX="$token_prefix" PATH="$token_bin" \
      CURL_LOG="$token_curl_log" STUB_RELEASE="$release" STUB_ASSET="$asset" \
      "$SH_BIN" "$install_sh") >"$work/token-$token_var.log" 2>&1; then
    cat "$work/token-$token_var.log" >&2
    fail "token ($token_var): install.sh exited non-zero"
  fi
  [ -x "$token_prefix/localcas" ] ||
    fail "token ($token_var): installed binary missing or not executable"
  cmp -s "$archive_src/localcas" "$token_prefix/localcas" ||
    fail "token ($token_var): installed binary content differs"
  grep -q -- "Authorization: Bearer test-secret-token" "$token_curl_log" ||
    fail "token ($token_var): Authorization header was not passed to curl"
done

printf 'All install script tests passed.\n'
