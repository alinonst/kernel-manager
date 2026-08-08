# Kernel Manager · 内核管理器

[![License: AGPL-3.0](https://img.shields.io/badge/License-AGPL--3.0-blue.svg)](LICENSE)
[![CI](https://github.com/kernel-manager/kernel-manager/actions/workflows/ci.yml/badge.svg)](https://github.com/kernel-manager/kernel-manager/actions/workflows/ci.yml)

**Kernel Manager** 是一个用于 Arch Linux（及衍生发行版）的 Linux 内核与内核分支自动化管理工具。它拥有精简、深色、动画流畅的图形界面，帮助你一次性完成多颗内核的**配置软件源 → 下载 → 安装 → 更新 GRUB** 全流程。

AUR 包：[`kernel-manager-git`](https://aur.archlinux.org/packages/kernel-manager-git)

---

## 功能特性

- 🗂️ **全内核目录**：内置官方仓库（`linux` / `linux-lts` / `linux-zen` / `linux-hardened`）、CachyOS 仓库（`linux-cachyos` 系列）与 AUR（`linux-xanmod` / `linux-mainline` / `linux-lqx` 等）全部内核分支，每个分支可展开查看版本信息与来源。
- ✅ **批量勾选**：可一次勾选多颗内核，最后统一配源、下载、安装、更新 GRUB。
- 🔍 **智能来源判定**：自动探测软件包位于哪个 pacman 仓库（兼容 CachyOS、EndeavourOS 等不同 Arch 发行版预置的源）；官方源可用则直接 `pacman` 安装；不在已启用仓库中则自动添加对应源（**优先国内镜像**：中科大 USTC）并配置签名密钥；仍不可用则回退 AUR（优先使用已安装的 `paru` / `yay`，否则 `makepkg` 构建）。
- 🔑 **自动 keyring**：添加 CachyOS 源时自动拉取并本地信任官方签名密钥（`F3B607488DB35A47`）。
- 🧱 **自动更新引导**：安装后自动运行 `grub-mkconfig` 更新 GRUB（兼容 systemd-boot）。
- ⏻ **可选重启**：安装完成后可选择自动重启系统（带 10 秒倒计时可取消）。
- 🎨 **深色精制 UI**：精简深色配色、丝滑动画（渐变勾选、平滑进度、脉冲加载、流光装饰线），自动加载系统中文字体。

## 安装

### 方式一：AUR（推荐）

```bash
# 使用任意 AUR 助手
paru -S kernel-manager-git
# 或
yay -S kernel-manager-git
```

### 方式二：从源码构建

```bash
git clone https://github.com/kernel-manager/kernel-manager.git
cd kernel-manager
cargo build --release
# 运行（首次会自动通过 pkexec 请求管理员权限）
./target/release/kernel-manager
```

## 使用方法

1. 启动程序（首次启动会通过 `pkexec` 请求 root 权限，安装类操作需要管理员权限）。
2. 在左侧勾选需要安装的内核分支（可多选），展开分支可查看可用版本与来源：
   - **版本选择**：官方源 / CachyOS 源分支可指定自定义版本（`pacman` 的 `pkg=version` 语法，仅当该版本仍存在于源中或本地缓存时可用）；AUR 分支不保留历史版本，仅跟随源最新。
3. 确认「安装计划」，按需开关：安装头文件 / 安装后更新 GRUB / 完成后自动重启。
4. 点击「安装所选内核」，程序将自动完成：
   - 来源分析（官方源 / CachyOS 源 / AUR）
   - 添加缺失的软件源（优先国内镜像）与签名密钥
   - 刷新仓库、批量下载安装（含 `-headers` 头文件）
   - 更新 GRUB，按需重启

> 安全提示：修改 `/etc/pacman.conf` 前会自动备份为 `pacman.conf.kernel-manager.bak.<时间戳>`。

## 命令行模式

```bash
# 无头安装（与 GUI 共用同一安装管线，需要 root）
kernel-manager --install=linux-zen,linux-cachyos
# 指定版本
kernel-manager --install=linux-cachyos-hardened@7.0.12-3
# 诊断：输出全部内核分支的检测结果
kernel-manager --probe
```

## 设置

- **AUR 源地址**：AUR 官方不提供国内镜像；若你使用第三方镜像/代理加速，可在设置中填写镜像根地址（检测与安装均使用该地址），配置持久化保存。

## 支持的发行版

- Arch Linux
- CachyOS、EndeavourOS、Archman 等基于 Arch 的发行版（运行时自动适配各发行版预置的软件源）

## 内核目录（数据实时校验）

| 类别 | 内核分支 |
| --- | --- |
| 官方仓库 | `linux`、`linux-lts`、`linux-zen`、`linux-hardened` |
| CachyOS 仓库 | `linux-cachyos`、`linux-cachyos-lts`、`linux-cachyos-hardened`、`linux-cachyos-bore`、`linux-cachyos-eevdf`、`linux-cachyos-server`、`linux-cachyos-rt-bore`、`linux-cachyos-bmq`、`linux-cachyos-cacule`、`linux-cachyos-rc`、`linux-cachyos-deckify` |
| AUR | `linux-xanmod`、`linux-xanmod-lts`、`linux-xanmod-edge`、`linux-xanmod-rt`、`linux-mainline`、`linux-lqx`、`linux-rt-lts61` |

目录数据基于 2026-08 实测：所有包名均通过 `pacman -Si` / AUR RPC / CachyOS 仓库 db 实时校验，且程序运行时会再次动态探测，确保准确性、可用性、时效性。

## 国内镜像（自动选择，失败自动回退官方）

- **CachyOS 仓库**：中科大 `mirrors.ustc.edu.cn/cachyos/repo/$arch/$repo` → 官方 `mirror.cachyos.org` 等
- **密钥服务器**：`keyserver.ubuntu.com` → `pgp.mit.edu` → `keyring.debian.org`

## 技术栈

- Rust（edition 2024），GUI 基于 [egui / eframe](https://github.com/emilk/egui)
- 进程管理：标准 `pacman` / `pacman-key` / `makepkg` / `git` / `grub-mkconfig`
- 数据源：`pacman -Si`、AUR RPC v5、仓库 db 探测

## 开发

```bash
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release
```

## AUR 打包

仓库根目录自带 `PKGBUILD`（`kernel-manager-git`）。发布新版本后：

```bash
makepkg --printsrcinfo > .SRCINFO   # 重新生成 .SRCINFO
makepkg -si                         # 本地验证打包
git add PKGBUILD .SRCINFO && git push   # 推送到 AUR 仓库
```

## 许可证

[AGPL-3.0](LICENSE) — 完整协议文本取自 [GNU 官网](https://www.gnu.org/licenses/agpl-3.0.txt)。
