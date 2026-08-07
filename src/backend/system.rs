use crate::util::run_quiet;

pub fn reboot() -> Result<(), String> {
    run_quiet("systemctl", &["reboot"]).map_err(|e| format!("重启失败: {e}"))
}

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

pub fn uname() -> String {
    std::fs::read_to_string("/proc/sys/kernel/osrelease")
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}
