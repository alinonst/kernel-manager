use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, PartialEq)]
pub struct Config {
    pub aur_base: String,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            aur_base: "https://aur.archlinux.org".to_string(),
        }
    }
}

fn config_dir() -> std::path::PathBuf {
    if crate::util::is_root() {
        std::path::PathBuf::from("/etc/kernel-manager")
    } else {
        let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
        std::path::PathBuf::from(home).join(".config/kernel-manager")
    }
}

pub fn load() -> Config {
    let path = config_dir().join("config.json");
    std::fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str::<Config>(&s).ok())
        .unwrap_or_default()
}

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
