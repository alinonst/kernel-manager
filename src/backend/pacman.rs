//! pacman 后端：仓库探测、CachyOS 源添加、签名密钥、安装与刷新。
//!
//! 注意：所有 pacman 调用均追加 `--color never` 并设置 `LC_ALL=C`，
//! 以保证在不同 locale（如中文系统）与终端颜色设置下输出可稳定解析。

use crate::util::{LogFn, run_env, run_quiet_env, run_stream_env};
use std::time::Duration;

/// CachyOS 官方签名密钥 ID（经 keyserver 实测确认）。
pub const CACHYOS_KEY_ID: &str = "F3B607488DB35A47";

/// 拉取 CachyOS 密钥时可用的 keyserver 列表（按优先级）。
pub const CACHYOS_KEYSERVERS: &[&str] =
    &["keyserver.ubuntu.com", "pgp.mit.edu", "keyring.debian.org"];

/// CachyOS 仓库镜像列表（国内源优先：中科大 USTC 经实测可用；清华不镜像 CachyOS）。
pub const CACHYOS_MIRRORS: &[&str] = &[
    "https://mirrors.ustc.edu.cn/cachyos/repo/$arch/$repo",
    "https://mirror.cachyos.org/repo/$arch/$repo",
    "https://nl.cachyos.org/repo/$arch/$repo",
    "https://aur.cachyos.org/repo/$arch/$repo",
    "https://build.cachyos.org/repo/$arch/$repo",
];

/// pacman 统一运行环境：强制 C 语言 locale 保证输出为英文键名。
pub const PACMAN_ENV: &[(&str, &str)] = &[("LC_ALL", "C")];

/// 顺序探测 CachyOS 镜像，返回第一个可达的 `Server` 行模板。
///
/// 探测方式：请求 `<镜像>/repo/x86_64/cachyos/cachyos.db` 并确认有响应体。
pub fn probe_cachyos_mirror() -> Option<String> {
    for m in CACHYOS_MIRRORS {
        let probe = m.replace("$arch", "x86_64").replace("$repo", "cachyos") + "/cachyos.db";
        if crate::util::probe_url(&probe, Duration::from_secs(6)) {
            return Some(m.to_string());
        }
    }
    None
}

/// 从 `pacman -Si` 输出中提取指定键的值（如 Repository / Version）。
///
/// 由于 `LC_ALL=C`，输出形如 `Repository : extra`。
pub fn parse_si(out: &str, key: &str) -> Option<String> {
    for line in out.lines() {
        let line = line.trim();
        if let Some((k, v)) = line.split_once(':')
            && k.trim() == key
        {
            return Some(v.trim().to_string());
        }
    }
    None
}

/// 查询软件包信息：返回 `(仓库名, 版本)`，未找到返回 `Ok(None)`。
///
/// 合并了两次 `pacman -Si` 查询为一次，减少子进程开销。
pub fn package_info(pkg: &str) -> Result<Option<(String, Option<String>)>, String> {
    let out = run_env("pacman", &["--color", "never", "-Si", pkg], PACMAN_ENV)?;
    let repo = parse_si(&out, "Repository");
    let version = parse_si(&out, "Version");
    Ok(repo.map(|r| (r, version)))
}

/// 查询软件包所在仓库名。
pub fn pacman_repo_of(pkg: &str) -> Result<Option<String>, String> {
    Ok(package_info(pkg)?.map(|(r, _)| r))
}

/// 查询软件包当前可用版本。
pub fn pacman_version_of(pkg: &str) -> Result<Option<String>, String> {
    Ok(package_info(pkg)?.and_then(|(_, v)| v))
}

/// 查询软件包是否已安装及版本（`pacman -Q`）。
pub fn installed_version(pkg: &str) -> Option<String> {
    run_env("pacman", &["--color", "never", "-Q", pkg], PACMAN_ENV)
        .ok()
        .and_then(|out| out.trim().split_once(' ').map(|(_, v)| v.to_string()))
}

/// 判断仓库是否已在 pacman.conf 中启用。
pub fn repo_enabled(name: &str) -> bool {
    std::fs::read_to_string("/etc/pacman.conf")
        .map(|c| c.lines().any(|l| l.trim() == format!("[{name}]")))
        .unwrap_or(false)
}

/// 生成 `[cachyos]` 源配置段文本。
pub fn cachyos_section() -> String {
    "\n[cachyos]\nInclude = /etc/pacman.d/cachyos-mirrorlist\nSigLevel = Required DatabaseOptional\n".to_string()
}

/// 判断 pacman.conf 文本中是否已包含 `[name]` 仓库段。
pub fn conf_has_repo(conf: &str, name: &str) -> bool {
    conf.lines().any(|l| l.trim() == format!("[{name}]"))
}

/// 向系统添加 CachyOS 源。
///
/// 流程：备份 pacman.conf（带时间戳）→ 追加 `[cachyos]` 段 →
/// 写入 `/etc/pacman.d/cachyos-mirrorlist`（指向选定的镜像）。
/// 若源已存在则跳过。
pub fn add_cachyos_repo(mirror: &str, log: &LogFn) -> Result<(), String> {
    let conf = std::fs::read_to_string("/etc/pacman.conf")
        .map_err(|e| format!("读取 /etc/pacman.conf 失败: {e}"))?;
    if conf_has_repo(&conf, "cachyos") {
        log("cachyos 源已存在，跳过添加");
        return Ok(());
    }
    let bak = format!(
        "/etc/pacman.conf.kernel-manager.bak.{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0)
    );
    std::fs::copy("/etc/pacman.conf", &bak).map_err(|e| format!("备份 pacman.conf 失败: {e}"))?;
    log(&format!("已备份 pacman.conf ({bak})"));
    std::fs::write("/etc/pacman.conf", format!("{conf}{}", cachyos_section()))
        .map_err(|e| format!("写入 /etc/pacman.conf 失败: {e}"))?;
    let mirrorlist = format!("Server = {mirror}\n");
    std::fs::write("/etc/pacman.d/cachyos-mirrorlist", mirrorlist)
        .map_err(|e| format!("写入 mirrorlist 失败: {e}"))?;
    log(&format!("已启用 cachyos 源，镜像: {mirror}"));
    Ok(())
}

/// 配置 CachyOS 签名密钥（`pacman-key --recv-keys` + `--lsign-key`）。
///
/// 依次尝试多个 keyserver；密钥已存在时跳过。失败时返回最后一个错误。
pub fn setup_cachyos_keyring(log: &LogFn) -> Result<(), String> {
    let keys =
        run_env("pacman-key", &["--list-keys", CACHYOS_KEY_ID], PACMAN_ENV).unwrap_or_default();
    if keys.contains(CACHYOS_KEY_ID) {
        log("CachyOS 密钥已存在");
        return Ok(());
    }
    let mut last_err = String::new();
    for server in CACHYOS_KEYSERVERS {
        log(&format!("从 {server} 拉取 CachyOS 签名密钥…"));
        let l = log.clone();
        match run_stream_env(
            "pacman-key",
            &["--recv-keys", CACHYOS_KEY_ID, "--keyserver", server],
            PACMAN_ENV,
            move |line| l(line),
        ) {
            Ok(0) => {
                run_quiet_env("pacman-key", &["--lsign-key", CACHYOS_KEY_ID], PACMAN_ENV)
                    .map_err(|e| format!("本地信任密钥失败: {e}"))?;
                log("CachyOS 密钥已信任");
                return Ok(());
            }
            Ok(code) => last_err = format!("recv-keys 退出码 {code}"),
            Err(e) => last_err = e,
        }
    }
    Err(format!("所有 keyserver 均失败: {last_err}"))
}

/// 刷新软件仓库数据库（`pacman -Sy`）。
pub fn refresh() -> Result<(), String> {
    run_quiet_env(
        "pacman",
        &["--color", "never", "-Sy", "--noconfirm"],
        PACMAN_ENV,
    )
    .map_err(|e| format!("刷新软件源失败: {e}"))
}

/// 批量安装软件包（`pacman -S --noconfirm --needed`）。
///
/// `pkgs` 中的条目可为普通包名或 `pkg=version` 形式（指定版本，需版本仍存在于源/缓存）。
pub fn pacman_install(pkgs: &[String], log: &LogFn) -> Result<(), String> {
    let mut args = vec!["--color", "never", "-S", "--noconfirm", "--needed"];
    args.extend(pkgs.iter().map(|s| s.as_str()));
    let code = {
        let l = log.clone();
        run_stream_env("pacman", &args, PACMAN_ENV, move |line| l(line))?
    };
    if code != 0 {
        return Err(format!("pacman 安装失败（退出码 {code}）"));
    }
    Ok(())
}

/// 生成头文件包名（`linux-zen` → `linux-zen-headers`）。
pub fn header_pkg(pkg: &str) -> String {
    format!("{pkg}-headers")
}

/// 判断头文件包是否存在于已启用的仓库中。
pub fn headers_available(pkg: &str) -> bool {
    pacman_repo_of(&header_pkg(pkg)).ok().flatten().is_some()
}
