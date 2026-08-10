# Maintainer: alinonst <shitTXY158@outlook.com>
# AUR 包：kernel-manager-git
# 从 GitHub 克隆最新源码构建（VCS 包），pkgver 由 git describe 自动生成，
# 无 tag 时回退到提交计数，保证每次构建版本号单调递增。

pkgname=kernel-manager-git
pkgdesc="Automated Linux kernel and kernel-branch manager for Arch Linux (GUI, AGPL-3.0)"
pkgver=0.1.0.r0.ge35cfa3
pkgrel=1
arch=('x86_64')
url="https://github.com/alinonst/kernel-manager"
license=('AGPL-3.0-only')
# 构建依赖：git（拉取源码）、cargo/rust（编译）
makedepends=('git' 'cargo' 'rust')
# 运行依赖：pacman（核心操作）、polkit（提权）、字体。
# 注意：gcc/make/base-devel 属于构建工具，AUR 用户通过 makepkg 安装时必然已具备，
# 不应作为运行时硬依赖；makepkg 回退路径所需工具统一归入 optdepends 说明。
depends=(
  'pacman'
  'polkit'
  'fontconfig'
  'ttf-dejavu'
)
# 可选依赖：AUR 助手（推荐）、makepkg 构建工具组、引导加载器（GRUB/systemd-boot
# 二选一，工具会自动检测，缺省时仅跳过引导更新）、中文字体
optdepends=(
  'paru: recommended AUR helper for building kernel packages from the AUR'
  'yay: alternative AUR helper'
  'base-devel: required by the built-in makepkg fallback for AUR kernel packages (normally already installed)'
  'grub: GRUB bootloader update support (systemd-boot users do not need this)'
  'noto-fonts-cjk: CJK font for the Chinese interface'
)
provides=('kernel-manager')
conflicts=('kernel-manager')
# VCS 源：完整克隆 GitHub 仓库（保证 tag 可用，供 pkgver 引用），哈希校验由 git 自身完成
source=("$pkgname::git+https://github.com/alinonst/kernel-manager.git")
sha256sums=('SKIP')
validpgpkeys=()

# 版本号：v0.1.0-2-g<sha> -> 0.1.0.r2.g<sha>（遵循 AUR VCS 包规范）；
# 无 tag 时回退为 0.1.0.r<提交数>.g<短sha>，保证 pkgver 随提交严格递增，
# 避免 pacman 误判“已是最新版本”而拒绝更新。
pkgver() {
  cd "$pkgname"
  local desc
  if desc=$(git describe --long --tags 2>/dev/null); then
    printf '%s' "$desc" | sed 's/^v//;s/\([^-]*-g\)/r\1/;s/-/./g'
  else
    printf '0.1.0.r%s.g%s' "$(git rev-list --count HEAD)" "$(git rev-parse --short HEAD)"
  fi
}

# release 构建（--locked 保证与 Cargo.lock 一致）
build() {
  cd "$pkgname"
  # makepkg 开启 lto 选项时会向 CFLAGS/CXXFLAGS 注入 -flto=auto：
  # ring 0.17 的 C/汇编代码经 cc crate 编译为 GCC LTO 字节码后，
  # rust-lld 无法解析（undefined symbol: ring_core_*），
  # 此处仅对本次构建移除该 flag，不影响系统其他软件包。
  export CFLAGS="${CFLAGS//-flto=auto/}"
  export CXXFLAGS="${CXXFLAGS//-flto=auto/}"
  # 重映射源码路径，避免二进制内嵌 $srcdir 触发打包警告
  export RUSTFLAGS="${RUSTFLAGS} --remap-path-prefix=${srcdir}=/usr/src/debug/${pkgbase}"
  cargo build --release --locked
}

# 单元测试（tests/unit.rs 与库内测试）
check() {
  cd "$pkgname"
  cargo test --release --locked
}

# 安装：二进制 + 图标 + 桌面入口 + 许可证
package() {
  cd "$pkgname"
  install -Dm755 target/release/kernel-manager "$pkgdir/usr/bin/kernel-manager"
  install -Dm644 assets/icon.svg "$pkgdir/usr/share/pixmaps/kernel-manager.svg"
  install -Dm644 assets/kernel-manager.desktop "$pkgdir/usr/share/applications/kernel-manager.desktop"
  install -Dm644 LICENSE "$pkgdir/usr/share/licenses/$pkgname/LICENSE"
}
