//! 单元测试：目录完整性、pacman 输出解析、AUR RPC 解析、配置段生成等纯逻辑。
//!
//! 系统依赖类逻辑（真实 pacman/grub 调用）在宿主环境通过 `--probe` 与 `--install=` 实测，
//! 不在本测试中执行。

use kernel_manager::backend::aur::AurResponse;
use kernel_manager::backend::pacman::{CACHYOS_MIRRORS, header_pkg, parse_si};
use kernel_manager::catalog::{BRANCHES, Kind, branch};

/// 目录中不允许出现重复包名。
#[test]
fn branches_are_unique() {
    let mut names: Vec<&str> = BRANCHES.iter().map(|b| b.pkg).collect();
    names.sort();
    let mut dedup = names.clone();
    dedup.dedup();
    assert_eq!(names, dedup, "存在重复的包名");
}

/// 三类来源（官方 / CachyOS / AUR）都必须有分支。
#[test]
fn branches_cover_all_kinds() {
    for kind in [Kind::Official, Kind::Cachyos, Kind::Aur] {
        assert!(
            BRANCHES.iter().any(|b| b.kind == kind),
            "缺少 {kind:?} 分支"
        );
    }
}

/// 按 id 查找分支。
#[test]
fn branch_lookup() {
    assert_eq!(branch("zen").unwrap().pkg, "linux-zen");
    assert!(branch("不存在").is_none());
}

/// `pacman -Si` 输出（LC_ALL=C 英文键名）解析。
#[test]
fn parse_si_extracts_keys() {
    let sample = "\
Name            : linux-zen
Repository      : extra
Version         : 6.15.3.zen1-1
Description     : Zen 内核
";
    assert_eq!(parse_si(sample, "Repository").as_deref(), Some("extra"));
    assert_eq!(
        parse_si(sample, "Version").as_deref(),
        Some("6.15.3.zen1-1")
    );
    assert_eq!(parse_si(sample, "Name").as_deref(), Some("linux-zen"));
    assert_eq!(parse_si(sample, "Size"), None);
}

/// 多行值（描述折行）时取首行。
#[test]
fn parse_si_handles_multiline_values() {
    let sample = "Repository      : core\nDescription     : line1\n                 : line2\n";
    assert_eq!(parse_si(sample, "Repository").as_deref(), Some("core"));
    assert_eq!(parse_si(sample, "Description").as_deref(), Some("line1"));
}

/// AUR RPC v5 响应（CamelCase 字段）解析。
#[test]
fn aur_response_parses() {
    let json = r#"{"resultcount":1,"results":[{"Name":"linux-xanmod","Version":"7.1.5-1","Description":"d"}]}"#;
    let body: AurResponse = serde_json::from_str(json).unwrap();
    assert_eq!(body.results.len(), 1);
    assert_eq!(body.results[0].name.as_deref(), Some("linux-xanmod"));
    assert_eq!(body.results[0].version.as_deref(), Some("7.1.5-1"));
}

/// AUR RPC 空结果解析。
#[test]
fn aur_response_empty() {
    let json = r#"{"resultcount":0,"results":[]}"#;
    let body: AurResponse = serde_json::from_str(json).unwrap();
    assert!(body.results.is_empty());
}

/// 头文件包命名规则。
#[test]
fn header_pkg_naming() {
    assert_eq!(header_pkg("linux-zen"), "linux-zen-headers");
    assert_eq!(header_pkg("linux-cachyos"), "linux-cachyos-headers");
}

/// 镜像 URL 模板必须包含 $arch/$repo 占位符且为 https。
#[test]
fn mirror_urls_are_wellformed() {
    for m in CACHYOS_MIRRORS {
        assert!(m.starts_with("https://"), "{m}");
        assert!(m.contains("$arch") && m.contains("$repo"), "{m}");
    }
}

/// pacman.conf 中仓库段的检测。
#[test]
fn conf_has_repo_detects_sections() {
    use kernel_manager::backend::pacman::conf_has_repo;
    let conf = "[options]\nArchitecture = auto\n\n[core]\nInclude = /etc/pacman.d/mirrorlist\n\n[cachyos]\nInclude = /etc/pacman.d/cachyos-mirrorlist\n";
    assert!(conf_has_repo(conf, "cachyos"));
    assert!(conf_has_repo(conf, "core"));
    assert!(!conf_has_repo(conf, "extra"));
}

/// `[cachyos]` 配置段的格式合法性（追加后应能被检测到）。
#[test]
fn cachyos_section_is_wellformed() {
    use kernel_manager::backend::pacman::{cachyos_section, conf_has_repo};
    let section = cachyos_section();
    assert!(section.contains("[cachyos]"));
    assert!(section.contains("Include = /etc/pacman.d/cachyos-mirrorlist"));
    assert!(section.contains("SigLevel"));
    assert!(conf_has_repo(
        &format!("[options]\nArchitecture = auto\n{section}"),
        "cachyos"
    ));
}
