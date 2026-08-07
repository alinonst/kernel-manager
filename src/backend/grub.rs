use crate::util::{LogFn, exists, run_stream};

pub struct Bootloader {
    pub kind: &'static str,
    pub config: String,
}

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
        if std::path::Path::new("/boot/grub").exists() {
            return Some(Bootloader {
                kind: "GRUB",
                config: "/boot/grub/grub.cfg".to_string(),
            });
        }
    }
    if exists("bootctl") && std::path::Path::new("/boot/loader/entries").exists() {
        return Some(Bootloader {
            kind: "systemd-boot",
            config: String::new(),
        });
    }
    None
}

pub fn update(log: &LogFn) -> Result<(), String> {
    let bl = detect().ok_or("未检测到 GRUB 或 systemd-boot，无法更新引导")?;
    match bl.kind {
        "GRUB" => {
            log(&format!("更新 GRUB 配置: {}", bl.config));
            let code =
                run_stream("grub-mkconfig", &["-o", &bl.config], |l| log(l)).map_err(|e| e)?;
            if code != 0 {
                return Err(format!("grub-mkconfig 退出码 {code}"));
            }
            log("GRUB 已更新");
        }
        _ => {
            log("检测到 systemd-boot，刷新引导条目");
            let code = run_stream("bootctl", &["update"], |l| log(l)).map_err(|e| e)?;
            if code != 0 {
                return Err(format!("bootctl 退出码 {code}"));
            }
        }
    }
    Ok(())
}
