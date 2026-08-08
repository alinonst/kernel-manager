# Maintainer: alinonst <shitTXY158@outlook.com>
# AUR 包：kernel-manager-git
# 从 GitHub 克隆最新源码构建（VCS 包），pkgver 由 git describe 自动生成。

pkgname=kernel-manager-git
pkgdesc="Automated Linux kernel and kernel-branch manager for Arch Linux (GUI, AGPL-3.0)"
pkgver=0.1.0.r0.ge35cfa3
pkgrel=1
arch=('x86_64')
url="https://github.com/alinonst/kernel-manager"
license=('AGPL-3.0-only')
# 构建依赖：git（拉取源码）、cargo/rust（编译）
makedepends=('git' 'cargo' 'rust')
# 运行依赖：pacman（核心操作）、grub（引导更新）、polkit（提权）、字体
depends=(
  'pacman'
  'grub'
  'polkit'
  'fontconfig'
  'ttf-dejavu'
  'gcc'
  'make'
)
# 可选依赖：AUR 助手（推荐）、base-devel（makepkg 构建 AUR 内核）、中文字体
optdepends=(
  'paru: recommended AUR helper for building kernel packages from the AUR'
  'yay: alternative AUR helper'
  'base-devel: required when installing AUR packages via makepkg without an AUR helper'
  'noto-fonts-cjk: CJK font for the Chinese interface'
)
provides=('kernel-manager')
conflicts=('kernel-manager')
# VCS 源：浅克隆 GitHub 仓库，哈希校验由 git 自身完成
source=("$pkgname::git+https://github.com/alinonst/kernel-manager.git")
sha256sums=('SKIP')
validpgpkeys=()

# 版本号：v0.1.0-2-g<sha> -> 0.1.0.r2.g<sha>（遵循 AUR VCS 包规范）
pkgver() {
  cd "$pkgname"
  git describe --long --tags 2>/dev/null | sed 's/^v//;s/\([^-]*-g\)/r\1/;s/-/./g' || echo "0.1.0"
}

# release 构建（--locked 保证与 Cargo.lock 一致）
build() {
  cd "$pkgname"
  cargo build --release --locked
}

# 安装：二进制 + 图标 + 桌面入口 + 许可证
package() {
  cd "$pkgname"
  install -Dm755 target/release/kernel-manager "$pkgdir/usr/bin/kernel-manager"
  install -Dm644 assets/icon.svg "$pkgdir/usr/share/pixmaps/kernel-manager.svg"
  install -Dm644 assets/kernel-manager.desktop "$pkgdir/usr/share/applications/kernel-manager.desktop"
  install -Dm644 LICENSE "$pkgdir/usr/share/licenses/$pkgname/LICENSE"
}
