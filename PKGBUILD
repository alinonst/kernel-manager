# Maintainer: Kernel Manager Developers <kernel-manager@users.noreply.github.com>
# Contributor: Kernel Manager Developers <kernel-manager@users.noreply.github.com>

pkgname=kernel-manager-git
pkgdesc="Automated Linux kernel and kernel-branch manager for Arch Linux (GUI, AGPL-3.0)"
pkgver=0.1.0.r0.ge35cfa3
pkgrel=1
arch=('x86_64')
url="https://github.com/kernel-manager/kernel-manager"
license=('AGPL-3.0-only')
makedepends=('git' 'cargo' 'rust')
depends=(
  'pacman'
  'grub'
  'polkit'
  'fontconfig'
  'ttf-dejavu'
  'gcc'
  'make'
)
optdepends=(
  'paru: recommended AUR helper for building kernel packages from the AUR'
  'yay: alternative AUR helper'
  'base-devel: required when installing AUR packages via makepkg without an AUR helper'
  'noto-fonts-cjk: CJK font for the Chinese interface'
)
provides=('kernel-manager')
conflicts=('kernel-manager')
source=("$pkgname::git+https://github.com/kernel-manager/kernel-manager.git")
sha256sums=('SKIP')
validpgpkeys=()

pkgver() {
  cd "$pkgname"
  git describe --long --tags 2>/dev/null | sed 's/^v//;s/\([^-]*-g\)/r\1/;s/-/./g' || echo "0.1.0"
}

build() {
  cd "$pkgname"
  cargo build --release --locked
}

package() {
  cd "$pkgname"
  install -Dm755 target/release/kernel-manager "$pkgdir/usr/bin/kernel-manager"
  install -Dm644 assets/icon.svg "$pkgdir/usr/share/pixmaps/kernel-manager.svg"
  install -Dm644 assets/kernel-manager.desktop "$pkgdir/usr/share/applications/kernel-manager.desktop"
  install -Dm644 LICENSE "$pkgdir/usr/share/licenses/$pkgname/LICENSE"
}
