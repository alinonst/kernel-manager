//! 引导加载器检测与更新（GRUB 优先，兼容 systemd-boot）。

use crate::util::{LogFn, exists, run_stream};

/// 检测到的引导加载器信息。
pub struct Bootloader {
    /// 类型："GRUB" 或 "systemd-boot"
    pub kind: &'static str,
    /// GRUB 配置文件路径（systemd-boot 时为空字符串）
    pub config: String,
}

/// 检测系统使用的引导加载器。
///
/// 规则：
/// 1. 存在 `grub-mkconfig` 且找到 `grub.cfg`（/boot 或 /efi）→ GRUB
/// 2. 否则若存在 `bootctl` 且 /boot/loader/entries 存在 → systemd-boot
///    （优先于 GRUB 目录兜底，避免 systemd-boot 系统上残留的 /boot/grub 导致误判）
/// 3. GRUB 目录存在但配置文件尚未生成 → GRUB（grub-mkconfig -o 会创建配置）
/// 4. 均不满足返回 `None`
pub fn detect() -> Option<Bootloader> {
    if exists("grub-mkconfig") {
        for path in ["/boot/grub/grub.cfg", "/efi/grub/grub.cfg"] {
            if std::path::Path::new(path).exists() {
                return Some(Bootloader {
                    kind: "GRUB",
                    config: path.to_string(),
                });
            }
        }
    }
    if exists("bootctl") && std::path::Path::new("/boot/loader/entries").exists() {
        return Some(Bootloader {
            kind: "systemd-boot",
            config: String::new(),
        });
    }
    // 兜底：GRUB 目录存在但配置文件尚未生成
    if exists("grub-mkconfig") && std::path::Path::new("/boot/grub").exists() {
        return Some(Bootloader {
            kind: "GRUB",
            config: "/boot/grub/grub.cfg".to_string(),
        });
    }
    None
}

/// 重新生成引导配置。
///
/// - GRUB：`grub-mkconfig -o <config>`
/// - systemd-boot：`bootctl update`
pub fn update(log: &LogFn) -> Result<(), String> {
    let bl = detect().ok_or("未检测到 GRUB 或 systemd-boot，无法更新引导")?;
    match bl.kind {
        "GRUB" => {
            log(&format!("更新 GRUB 配置: {}", bl.config));
            let l = log.clone();
            let code = run_stream("grub-mkconfig", &["-o", &bl.config], move |line| l(line))?;
            if code != 0 {
                return Err(format!("grub-mkconfig 退出码 {code}"));
            }
            log("GRUB 已更新");
        }
        _ => {
            log("检测到 systemd-boot，刷新引导条目");
            let l = log.clone();
            let code = run_stream("bootctl", &["update"], move |line| l(line))?;
            if code != 0 {
                return Err(format!("bootctl 退出码 {code}"));
            }
        }
    }
    Ok(())
}
