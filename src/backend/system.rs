//! 系统级操作：重启、发行版与当前内核信息。

use crate::util::run_quiet;

/// 重启系统（需要 root）。
pub fn reboot() -> Result<(), String> {
    run_quiet("systemctl", &["reboot"]).map_err(|e| format!("重启失败: {e}"))
}

/// 读取当前发行版名称（来自 /etc/os-release 的 NAME 字段）。
pub fn distro() -> String {
    std::fs::read_to_string("/etc/os-release")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("NAME="))
                .map(|l| l.trim_start_matches("NAME=").trim_matches('"').to_string())
        })
        .unwrap_or_else(|| "未知发行版".to_string())
}

/// 当前运行内核版本（/proc/sys/kernel/osrelease）。
pub fn uname() -> String {
    std::fs::read_to_string("/proc/sys/kernel/osrelease")
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}
