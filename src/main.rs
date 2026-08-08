//! Kernel Manager 二进制入口。
//!
//! 程序本体（GUI、后端、主题等）都实现在 `kernel-manager` 库中，
//! 这里只做一层薄封装，便于同时产出库与二进制目标。

fn main() -> eframe::Result {
    // 直接进入 GUI 应用入口（含命令行参数解析与提权逻辑）
    kernel_manager::app::entry()
}
