//! Kernel Manager 库根模块。
//!
//! 模块划分：
//! - [`app`]：egui 图形界面（主窗口、侧栏、日志、设置）
//! - [`backend`]：系统操作后端（pacman / AUR / GRUB / 安装管线）
//! - [`catalog`]：内核分支目录（官方源 / CachyOS 源 / AUR）
//! - [`config`]：用户配置持久化
//! - [`theme`]：深色主题配色与动画辅助
//! - [`util`]：命令执行与网络探测等通用工具

pub mod app;
pub mod backend;
pub mod catalog;
pub mod config;
pub mod theme;
pub mod util;
