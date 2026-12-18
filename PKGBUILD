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

# The GitHub repository is private. To build from the latest nightly tarball,
# download it with an authenticated gh CLI and point makepkg at the directory:
#
#   gh release download nightly --repo ttgg1/localcas \
#     -p localcas-x86_64-unknown-linux-gnu.tar.gz -D /path/to/dir
#   LOCALCAS_RELEASE_BASE_URL=file:///path/to/dir makepkg -si
#
# LOCALCAS_RELEASE_BASE_URL can also point at any mirror/release base URL.
source=("${LOCALCAS_RELEASE_BASE_URL:-https://github.com/ttgg1/localcas/releases/download/nightly}/localcas-x86_64-unknown-linux-gnu.tar.gz")
# TODO: For stable releases, pin the actual SHA-256 of the release tarball
# instead of skipping verification. The nightly tarball is rebuilt daily, so
# its checksum changes on every run.
sha256sums=('SKIP')

package() {
  install -Dm755 "$srcdir/localcas" "$pkgdir/usr/bin/localcas"
}
