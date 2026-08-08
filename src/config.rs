//! 用户配置持久化。
//!
//! 保存路径：
//! - root 用户（经 pkexec 提权）：`/etc/kernel-manager/config.json`
//! - 普通用户：`~/.config/kernel-manager/config.json`

use serde::{Deserialize, Serialize};

/// 应用配置项。
#[derive(Serialize, Deserialize, Clone, PartialEq)]
pub struct Config {
    /// AUR 源根地址（默认官方，可改为第三方镜像/代理）
    pub aur_base: String,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            aur_base: "https://aur.archlinux.org".to_string(),
        }
    }
}

/// 配置文件所在目录（按运行用户区分，避免提权后写到 /root）。
fn config_dir() -> std::path::PathBuf {
    if crate::util::is_root() {
        std::path::PathBuf::from("/etc/kernel-manager")
    } else {
        let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
        std::path::PathBuf::from(home).join(".config/kernel-manager")
    }
}

/// 读取配置；文件不存在或解析失败时返回默认值。
pub fn load() -> Config {
    let path = config_dir().join("config.json");
    std::fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str::<Config>(&s).ok())
        .unwrap_or_default()
}

/// 保存配置；目录创建或写入失败时静默忽略（不阻断 UI）。
pub fn save(cfg: &Config) {
    let dir = config_dir();
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let path = dir.join("config.json");
    if let Ok(s) = serde_json::to_string_pretty(cfg) {
        let _ = std::fs::write(&path, s);
    }
}
