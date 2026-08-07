use crate::util::{LogFn, run_env, run_quiet, run_quiet_env, run_stream, run_stream_env};
use std::time::Duration;

pub const PACMAN_ENV: &[(&str, &str)] = &[("LC_ALL", "C")];

pub const CACHYOS_KEY_ID: &str = "F3B607488DB35A47";
pub const CACHYOS_KEYSERVERS: &[&str] =
    &["keyserver.ubuntu.com", "pgp.mit.edu", "keyring.debian.org"];

pub const CACHYOS_MIRRORS: &[&str] = &[
    "https://mirrors.ustc.edu.cn/cachyos/repo/$arch/$repo",
    "https://mirror.cachyos.org/repo/$arch/$repo",
    "https://nl.cachyos.org/repo/$arch/$repo",
    "https://aur.cachyos.org/repo/$arch/$repo",
    "https://build.cachyos.org/repo/$arch/$repo",
];

pub fn probe_cachyos_mirror() -> Option<String> {
    for m in CACHYOS_MIRRORS {
        let probe = m.replace("$arch", "x86_64").replace("$repo", "cachyos") + "/cachyos.db";
        if crate::util::probe_url(&probe, Duration::from_secs(6)) {
            return Some(m.to_string());
        }
    }
    None
}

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

pub fn package_info(pkg: &str) -> Result<Option<(String, Option<String>)>, String> {
    let out = run_env("pacman", &["--color", "never", "-Si", pkg], PACMAN_ENV)?;
    let repo = parse_si(&out, "Repository");
    let version = parse_si(&out, "Version");
    Ok(repo.map(|r| (r, version)))
}

pub fn pacman_repo_of(pkg: &str) -> Result<Option<String>, String> {
    Ok(package_info(pkg)?.map(|(r, _)| r))
}

pub fn pacman_version_of(pkg: &str) -> Result<Option<String>, String> {
    Ok(package_info(pkg)?.and_then(|(_, v)| v))
}

pub fn installed_version(pkg: &str) -> Option<String> {
    run_env("pacman", &["--color", "never", "-Q", pkg], PACMAN_ENV)
        .ok()
        .and_then(|out| out.trim().split_once(' ').map(|(_, v)| v.to_string()))
}

pub fn repo_enabled(name: &str) -> bool {
    std::fs::read_to_string("/etc/pacman.conf")
        .map(|c| c.lines().any(|l| l.trim() == format!("[{name}]")))
        .unwrap_or(false)
}

pub fn cachyos_section() -> String {
    "\n[cachyos]\nInclude = /etc/pacman.d/cachyos-mirrorlist\nSigLevel = Required DatabaseOptional\n".to_string()
}

pub fn conf_has_repo(conf: &str, name: &str) -> bool {
    conf.lines().any(|l| l.trim() == format!("[{name}]"))
}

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

pub fn setup_cachyos_keyring(log: &LogFn) -> Result<(), String> {
    let keys = crate::util::run("pacman-key", &["--list-keys", CACHYOS_KEY_ID]).unwrap_or_default();
    if keys.contains(CACHYOS_KEY_ID) {
        log("CachyOS 密钥已存在");
        return Ok(());
    }
    let mut last_err = String::new();
    for server in CACHYOS_KEYSERVERS {
        log(&format!("从 {server} 拉取 CachyOS 签名密钥…"));
        let l = log.clone();
        match run_stream(
            "pacman-key",
            &["--recv-keys", CACHYOS_KEY_ID, "--keyserver", server],
            move |line| l(line),
        ) {
            Ok(0) => {
                run_quiet("pacman-key", &["--lsign-key", CACHYOS_KEY_ID])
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

pub fn refresh() -> Result<(), String> {
    run_quiet_env(
        "pacman",
        &["--color", "never", "-Sy", "--noconfirm"],
        PACMAN_ENV,
    )
    .map_err(|e| format!("刷新软件源失败: {e}"))
}

pub fn pacman_install(pkgs: &[String], log: &LogFn) -> Result<(), String> {
    let mut args = vec!["-S", "--noconfirm", "--needed"];
    args.extend(pkgs.iter().map(|s| s.as_str()));
    let code = {
        let l = log.clone();
        run_stream_env("pacman", &args, PACMAN_ENV, move |line| l(line))
    }?;
    if code != 0 {
        return Err(format!("pacman 安装失败（退出码 {code}）"));
    }
    Ok(())
}

pub fn header_pkg(pkg: &str) -> String {
    format!("{pkg}-headers")
}

pub fn headers_available(pkg: &str) -> bool {
    pacman_repo_of(&header_pkg(pkg)).ok().flatten().is_some()
}
