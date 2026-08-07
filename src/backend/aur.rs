use crate::util::{LogFn, exists, run_stream, run_stream_in};
use serde::Deserialize;

#[derive(Deserialize)]
pub struct AurResponse {
    pub results: Vec<AurResult>,
}

#[derive(Deserialize)]
pub struct AurResult {
    #[serde(default, rename = "Name")]
    pub name: Option<String>,
    #[serde(default, rename = "Version")]
    pub version: Option<String>,
}

pub fn aur_version(pkg: &str) -> Option<String> {
    let url = format!("https://aur.archlinux.org/rpc/?v=5&type=info&arg[]={pkg}");
    for _ in 0..2 {
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(std::time::Duration::from_secs(12)))
            .build()
            .new_agent();
        let Ok(resp) = agent.get(&url).call() else {
            continue;
        };
        let Ok(body) = resp.into_body().read_to_string() else {
            continue;
        };
        let Ok(parsed) = serde_json::from_str::<AurResponse>(&body) else {
            continue;
        };
        if let Some(r) = parsed
            .results
            .into_iter()
            .find(|r| r.name.as_deref() == Some(pkg))
        {
            return r.version;
        }
    }
    None
}

pub fn aur_exists(pkg: &str) -> bool {
    aur_version(pkg).is_some()
}

fn aur_helper() -> Option<&'static str> {
    if exists("paru") {
        Some("paru")
    } else if exists("yay") {
        Some("yay")
    } else {
        None
    }
}

pub fn aur_install(pkg: &str, log: &LogFn) -> Result<(), String> {
    if let Some(helper) = aur_helper() {
        log(&format!("使用 AUR 助手 {helper} 安装 {pkg} …"));
        let l = log.clone();
        return run_stream(
            helper,
            &["-S", "--noconfirm", "--needed", pkg],
            move |line| l(line),
        )
        .and_then(|code| {
            if code == 0 {
                Ok(())
            } else {
                Err(format!("{helper} 安装 {pkg} 失败（退出码 {code}）"))
            }
        });
    }
    log("未检测到 paru/yay，使用 makepkg 构建 …");
    let dir = "/tmp/kernel-manager-aur";
    std::fs::create_dir_all(dir).map_err(|e| format!("创建 {dir} 失败: {e}"))?;
    let pkg_dir = format!("{dir}/{pkg}");
    let _ = std::fs::remove_dir_all(&pkg_dir);
    let l = log.clone();
    let code = run_stream(
        "git",
        &[
            "clone",
            "--depth",
            "1",
            &format!("https://aur.archlinux.org/{pkg}.git"),
            &pkg_dir,
        ],
        move |line| l(line),
    )?;
    if code != 0 {
        return Err(format!("克隆 AUR 包 {pkg} 失败（退出码 {code}）"));
    }
    let l = log.clone();
    let code = run_stream_in(
        Some(&pkg_dir),
        "makepkg",
        &["-si", "--noconfirm"],
        move |line| l(line),
    )?;
    if code != 0 {
        return Err(format!("makepkg 构建 {pkg} 失败（退出码 {code}）"));
    }
    let _ = std::fs::remove_dir_all(&pkg_dir);
    Ok(())
}
