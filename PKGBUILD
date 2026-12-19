# Maintainer: localcas maintainers (placeholder)
pkgname=localcas
pkgver=0.1.0
pkgrel=1
pkgdesc="Native desktop calculator front end for a local SageMath installation"
arch=('x86_64')
url="https://github.com/ttgg1/localcas"
# TODO: Replace with the chosen SPDX license identifier once the project picks
# a license and adds a LICENSE file. No project license exists yet.
license=('LicenseRef-proprietary')
provides=('localcas')
# Runtime dependencies from `ldd target/release/localcas` (glibc, libgcc_s,
# libm) plus the locally installed SageMath used by the worker process.
depends=('glibc' 'gcc-libs' 'sagemath')
# No makedepends: this package repackages the prebuilt release binary.

# By default this builds against the release URL above. To build from an
# already-downloaded tarball (mirror, offline build, or a release fetched with
# an authenticated gh CLI such as `gh release download nightly --repo
# ttgg1/localcas -p localcas-x86_64-unknown-linux-gnu.tar.gz -D /path/to/dir`),
# point makepkg at the directory:
#
#   LOCALCAS_RELEASE_BASE_URL=file:///path/to/dir makepkg -si
#
# LOCALCAS_RELEASE_BASE_URL can also point at any mirror/release base URL.
# The tarball extracts flat into $srcdir and contains localcas,
# localcas.desktop.in, and localcas.svg at its root.
source=("${LOCALCAS_RELEASE_BASE_URL:-https://github.com/ttgg1/localcas/releases/download/nightly}/localcas-x86_64-unknown-linux-gnu.tar.gz")
# TODO: For stable releases, pin the actual SHA-256 of the release tarball
# instead of skipping verification. The nightly tarball is rebuilt daily, so
# its checksum changes on every run.
sha256sums=('SKIP')

package() {
  install -Dm755 "$srcdir/localcas" "$pkgdir/usr/bin/localcas"
  install -d "$pkgdir/usr/share/applications"
  sed 's|@EXEC@|/usr/bin/localcas|g' "$srcdir/localcas.desktop.in" \
    > "$pkgdir/usr/share/applications/localcas.desktop"
  chmod 644 "$pkgdir/usr/share/applications/localcas.desktop"
  install -Dm644 "$srcdir/localcas.svg" \
    "$pkgdir/usr/share/icons/hicolor/scalable/apps/localcas.svg"
}
