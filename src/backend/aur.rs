use crate::util::{
    LogFn, exists, run, run_stream, run_stream_env, run_stream_env_in, run_stream_in,
};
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

pub fn aur_version(pkg: &str, base: &str) -> Option<String> {
    let url = format!("{base}/rpc/?v=5&type=info&arg[]={pkg}");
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

pub fn aur_exists(pkg: &str, base: &str) -> bool {
    aur_version(pkg, base).is_some()
}

pub fn header_pkg(pkg: &str) -> String {
    format!("{pkg}-headers")
}

fn find_helper(helper: &str) -> Option<String> {
    if exists(helper) {
        return Some(helper.to_string());
    }
    for sub in ["", ".cargo/bin/", "bin/"] {
        if let Ok(rd) = std::fs::read_dir("/home") {
            for e in rd.filter_map(Result::ok) {
                let p = e.path().join(sub).join(helper);
                if p.exists() {
                    return Some(p.to_string_lossy().into_owned());
                }
            }
        }
    }
    None
}

fn aur_helper() -> Option<String> {
    ["paru", "yay"].iter().find_map(|h| find_helper(h))
}

fn find_build_user() -> Option<String> {
    for var in ["SUDO_USER", "LOGNAME"] {
        if let Ok(u) = std::env::var(var)
            && !u.is_empty()
            && u != "root"
        {
            return Some(u);
        }
    }
    let passwd = std::fs::read_to_string("/etc/passwd").ok()?;
    passwd.lines().find_map(|l| {
        let parts: Vec<&str> = l.split(':').collect();
        let ok = parts.len() >= 7
            && parts[2].parse::<u32>().map(|u| u >= 1000).unwrap_or(false)
            && !parts[6].ends_with("nologin")
            && !parts[6].ends_with("false");
        ok.then(|| parts[0].to_string())
    })
}

pub fn aur_install(
    pkg: &str,
    version: Option<&str>,
    base: &str,
    log: &LogFn,
) -> Result<(), String> {
    if version.is_none()
        && let Some(helper) = aur_helper()
    {
        log(&format!("使用 AUR 助手 {helper} 安装 {pkg} …"));
        let l = log.clone();
        return run_stream(
            &helper,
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
    log("未检测到 paru/yay 或指定了版本，使用 makepkg 构建 …");
    let dir = "/tmp/kernel-manager-aur";
    std::fs::create_dir_all(dir).map_err(|e| format!("创建 {dir} 失败: {e}"))?;
    let pkg_dir = format!("{dir}/{pkg}");
    let _ = std::fs::remove_dir_all(&pkg_dir);
    let mut clone_args = vec!["clone"];
    if version.is_none() {
        clone_args.extend(["--depth", "1"]);
    }
    let repo_url = format!("{base}/{pkg}.git");
    clone_args.push(&repo_url);
    clone_args.push(&pkg_dir);
    let l = log.clone();
    let code = run_stream("git", &clone_args, move |line| l(line))?;
    if code != 0 {
        return Err(format!("克隆 AUR 包 {pkg} 失败（退出码 {code}）"));
    }
    if crate::util::is_root() {
        let user = find_build_user().ok_or_else(|| {
            "无法确定用于构建 AUR 包的非 root 用户，请安装 paru 或 yay".to_string()
        })?;
        log(&format!("以用户 {user} 构建（makepkg 不允许 root 运行）…"));
        run("chown", &["-R", &user, &pkg_dir])
            .map_err(|e| format!("调整构建目录所有权失败: {e}"))?;
        let l = log.clone();
        let code = run_stream_env_in(
            Some(&pkg_dir),
            "runuser",
            &["-u", &user, "--", "makepkg", "--noconfirm"],
            crate::backend::pacman::PACMAN_ENV,
            move |line| l(line),
        )?;
        if code != 0 {
            return Err(format!("makepkg 构建 {pkg} 失败（退出码 {code}）"));
        }
        let built: Vec<String> = std::fs::read_dir(&pkg_dir)
            .map_err(|e| e.to_string())?
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.extension().map(|x| x == "pkg.tar.zst").unwrap_or(false))
            .map(|p| p.to_string_lossy().into_owned())
            .collect();
        if built.is_empty() {
            return Err("makepkg 未生成安装包文件".to_string());
        }
        log(&format!("安装 {} 个构建产物 …", built.len()));
        let mut args = vec!["-U", "--noconfirm", "--needed"];
        args.extend(built.iter().map(|p| p.as_str()));
        let l = log.clone();
        let code = run_stream_env(
            "pacman",
            &args,
            crate::backend::pacman::PACMAN_ENV,
            move |line| l(line),
        )?;
        if code != 0 {
            return Err(format!("pacman -U 安装 {pkg} 失败（退出码 {code}）"));
        }
    } else {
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
    }
    let _ = std::fs::remove_dir_all(&pkg_dir);
    Ok(())
}
