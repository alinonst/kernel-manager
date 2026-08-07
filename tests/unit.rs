use kernel_manager::backend::aur::AurResponse;
use kernel_manager::backend::pacman::{CACHYOS_MIRRORS, header_pkg, parse_si};
use kernel_manager::catalog::{BRANCHES, Kind, branch};

#[test]
fn branches_are_unique() {
    let mut names: Vec<&str> = BRANCHES.iter().map(|b| b.pkg).collect();
    names.sort();
    let mut dedup = names.clone();
    dedup.dedup();
    assert_eq!(names, dedup, "存在重复的包名");
}

#[test]
fn branches_cover_all_kinds() {
    for kind in [Kind::Official, Kind::Cachyos, Kind::Aur] {
        assert!(
            BRANCHES.iter().any(|b| b.kind == kind),
            "缺少 {kind:?} 分支"
        );
    }
}

#[test]
fn branch_lookup() {
    assert_eq!(branch("zen").unwrap().pkg, "linux-zen");
    assert!(branch("不存在").is_none());
}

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

#[test]
fn parse_si_handles_multiline_values() {
    let sample = "Repository      : core\nDescription     : line1\n                 : line2\n";
    assert_eq!(parse_si(sample, "Repository").as_deref(), Some("core"));
    assert_eq!(parse_si(sample, "Description").as_deref(), Some("line1"));
}

#[test]
fn aur_response_parses() {
    let json = r#"{"resultcount":1,"results":[{"Name":"linux-xanmod","Version":"7.1.5-1","Description":"d"}]}"#;
    let body: AurResponse = serde_json::from_str(json).unwrap();
    assert_eq!(body.results.len(), 1);
    assert_eq!(body.results[0].name.as_deref(), Some("linux-xanmod"));
    assert_eq!(body.results[0].version.as_deref(), Some("7.1.5-1"));
}

#[test]
fn aur_response_empty() {
    let json = r#"{"resultcount":0,"results":[]}"#;
    let body: AurResponse = serde_json::from_str(json).unwrap();
    assert!(body.results.is_empty());
}

#[test]
fn header_pkg_naming() {
    assert_eq!(header_pkg("linux-zen"), "linux-zen-headers");
    assert_eq!(header_pkg("linux-cachyos"), "linux-cachyos-headers");
}

#[test]
fn mirror_urls_are_wellformed() {
    for m in CACHYOS_MIRRORS {
        assert!(m.starts_with("https://"), "{m}");
        assert!(m.contains("$arch") && m.contains("$repo"), "{m}");
    }
}

#[test]
fn conf_has_repo_detects_sections() {
    use kernel_manager::backend::pacman::conf_has_repo;
    let conf = "[options]\nArchitecture = auto\n\n[core]\nInclude = /etc/pacman.d/mirrorlist\n\n[cachyos]\nInclude = /etc/pacman.d/cachyos-mirrorlist\n";
    assert!(conf_has_repo(conf, "cachyos"));
    assert!(conf_has_repo(conf, "core"));
    assert!(!conf_has_repo(conf, "extra"));
}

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
