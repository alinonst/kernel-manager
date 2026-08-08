//! AUR 后端：版本查询（AUR RPC v5）、AUR 助手发现、makepkg 构建安装。
//!
//! 已知事实（2026-08 实测）：
//! - AUR 仓库不保留版本 tag（`git ls-remote --tags` 为空），因此 AUR 分支不支持指定历史版本；
//! - `makepkg` 拒绝以 root 运行，提权后须以普通用户构建再以 root 安装。

use crate::util::{
    LogFn, exists, run, run_stream, run_stream_env, run_stream_env_in, run_stream_in,
};
use serde::Deserialize;

/// AUR RPC v5 `type=info` 响应包装。
#[derive(Deserialize)]
pub struct AurResponse {
    pub results: Vec<AurResult>,
}

/// AUR 软件包信息条目（仅取需要的字段，其余忽略）。
#[derive(Deserialize)]
pub struct AurResult {
    #[serde(default, rename = "Name")]
    pub name: Option<String>,
    #[serde(default, rename = "Version")]
    pub version: Option<String>,
}

/// 查询 AUR 软件包最新版本（带一次重试）。
///
/// `base` 为 AUR 根地址（默认官方，可配置为第三方镜像）。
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

/// 判断软件包是否存在于 AUR。
pub fn aur_exists(pkg: &str, base: &str) -> bool {
    aur_version(pkg, base).is_some()
}

/// 头文件包名（AUR 包同样有 `-headers` 变体）。
pub fn header_pkg(pkg: &str) -> String {
    format!("{pkg}-headers")
}

/// 在 PATH 与常见用户目录（`~/bin`、`~/.cargo/bin`）中查找 AUR 助手完整路径。
///
/// 提权（pkexec）后 PATH 可能不包含用户目录，需要主动扫描 `/home/*`。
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

/// 发现可用的 AUR 助手（paru 优先，其次 yay）。
fn aur_helper() -> Option<String> {
    ["paru", "yay"].iter().find_map(|h| find_helper(h))
}

/// 确定用于 makepkg 构建的非 root 用户。
///
/// 优先级：`SUDO_USER` / `LOGNAME` 环境变量 → `/etc/passwd` 中第一个
/// uid≥1000 且拥有真实 shell 的用户（过滤 nologin/false）。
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

/// 安装 AUR 软件包。
///
/// 策略：
/// 1. 未指定版本且有 paru/yay → 使用 AUR 助手（`-S --noconfirm --needed`）
/// 2. 否则克隆 AUR git 仓库（`base/<pkg>.git`）后用 makepkg 构建：
///    - root 下：`chown` 包目录给普通用户 → `runuser` 以该用户 `makepkg` →
///      收集构建产物 → root `pacman -U` 安装
///    - 非 root 下：直接 `makepkg -si`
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
    // 不指定版本时浅克隆即可；指定版本（未支持）时需完整历史，此处保持浅克隆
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
        // makepkg 拒绝 root：chown 后以普通用户构建，再由 root 安装产物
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
        // 收集构建产物（*.pkg.tar.zst）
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
        let mut args = vec!["--color", "never", "-U", "--noconfirm", "--needed"];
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
