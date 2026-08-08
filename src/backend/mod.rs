pub mod aur;
pub mod grub;
pub mod pacman;
pub mod system;

use crate::catalog::{KernelBranch, Kind, branch};
use crate::util::LogFn;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Level {
    Info,
    Ok,
    Warn,
    Err,
}

#[derive(Debug)]
pub enum Event {
    Log {
        level: Level,
        msg: String,
    },
    Stage {
        current: usize,
        total: usize,
        label: String,
    },
    Progress {
        fraction: f32,
    },
    Finished {
        ok: bool,
        summary: String,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    Official { repo: String },
    CachyosRepo,
    NeedsCachyos,
    Aur,
    Missing,
}

impl Source {
    pub fn label(&self) -> String {
        match self {
            Source::Official { repo } => format!("官方源 {repo}"),
            Source::CachyosRepo => "CachyOS 源".to_string(),
            Source::NeedsCachyos => "需添加 CachyOS 源".to_string(),
            Source::Aur => "AUR".to_string(),
            Source::Missing => "不可用".to_string(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Detected {
    pub branch_id: &'static str,
    pub source: Source,
    pub version: Option<String>,
    pub installed: Option<String>,
}

pub fn detect(b: &'static KernelBranch) -> Detected {
    detect_with_aur_base(b, "https://aur.archlinux.org")
}

pub fn detect_all() -> Vec<Detected> {
    crate::catalog::BRANCHES.iter().map(detect).collect()
}

pub fn detect_all_with_aur_base(aur_base: &str) -> Vec<Detected> {
    crate::catalog::BRANCHES
        .iter()
        .map(|b| detect_with_aur_base(b, aur_base))
        .collect()
}

pub fn detect_with_aur_base(b: &'static KernelBranch, aur_base: &str) -> Detected {
    let installed = pacman::installed_version(b.pkg);
    match pacman::package_info(b.pkg) {
        Ok(Some((repo, version))) => {
            let source = if repo.to_lowercase().contains("cachyos") {
                Source::CachyosRepo
            } else {
                Source::Official { repo }
            };
            Detected {
                branch_id: b.id,
                source,
                version,
                installed,
            }
        }
        _ => match b.kind {
            Kind::Cachyos => Detected {
                branch_id: b.id,
                source: Source::NeedsCachyos,
                version: None,
                installed,
            },
            _ => {
                let version = aur::aur_version(b.pkg, aur_base);
                let source = if version.is_some() {
                    Source::Aur
                } else {
                    Source::Missing
                };
                Detected {
                    branch_id: b.id,
                    source,
                    version,
                    installed,
                }
            }
        },
    }
}

pub struct Options {
    pub with_headers: bool,
    pub update_grub: bool,
    pub versions: std::collections::HashMap<String, String>,
    pub aur_base: String,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            with_headers: true,
            update_grub: true,
            versions: std::collections::HashMap::new(),
            aur_base: "https://aur.archlinux.org".to_string(),
        }
    }
}

pub struct Worker {
    pub rx: Receiver<Event>,
}

impl Default for Worker {
    fn default() -> Self {
        Self::new()
    }
}

impl Worker {
    pub fn new() -> Self {
        let (_tx, rx) = channel();
        Worker { rx }
    }
}

fn emitter(tx: Sender<Event>) -> LogFn {
    Arc::new(move |line: &str| {
        let _ = tx.send(Event::Log {
            level: Level::Info,
            msg: line.to_string(),
        });
    })
}

#[derive(Clone)]
pub struct PkgSpec {
    pub base: String,
    pub ver: Option<String>,
}

impl PkgSpec {
    pub fn spec(&self) -> String {
        match &self.ver {
            Some(v) => format!("{}={}", self.base, v),
            None => self.base.clone(),
        }
    }
}

struct PlanGroup {
    pacman_pkgs: Vec<PkgSpec>,
    aur_pkgs: Vec<PkgSpec>,
    needs_cachyos: bool,
    needs_refresh: bool,
}

fn build_plan(
    selected: &[String],
    with_headers: bool,
    versions: &std::collections::HashMap<String, String>,
    aur_base: &str,
    tx: &Sender<Event>,
) -> PlanGroup {
    let mut plan = PlanGroup {
        pacman_pkgs: Vec::new(),
        aur_pkgs: Vec::new(),
        needs_cachyos: false,
        needs_refresh: false,
    };
    for pkg in selected {
        let Some(b) = crate::catalog::BRANCHES.iter().find(|b| b.pkg == *pkg) else {
            continue;
        };
        let ver = versions
            .get(pkg)
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty());
        match pacman::pacman_repo_of(pkg) {
            Ok(Some(repo)) => {
                let _ = tx.send(Event::Log {
                    level: Level::Ok,
                    msg: match &ver {
                        Some(v) => format!("{pkg} 位于 {repo} 源，指定版本 {v}，使用 pacman 安装"),
                        None => format!("{pkg} 位于 {repo} 源，使用 pacman 安装"),
                    },
                });
                plan.pacman_pkgs.push(PkgSpec {
                    base: pkg.clone(),
                    ver,
                });
            }
            Ok(None) if b.kind == Kind::Cachyos => {
                let _ = tx.send(Event::Log {
                    level: Level::Warn,
                    msg: format!("{pkg} 不在已启用的仓库中，需要添加 CachyOS 源"),
                });
                plan.needs_cachyos = true;
                plan.needs_refresh = true;
                plan.pacman_pkgs.push(PkgSpec {
                    base: pkg.clone(),
                    ver,
                });
            }
            _ => {
                let _ = tx.send(Event::Log {
                    level: Level::Ok,
                    msg: format!("{pkg} 不在仓库中，将通过 AUR 安装"),
                });
                plan.aur_pkgs.push(PkgSpec {
                    base: pkg.clone(),
                    ver: None,
                });
                if with_headers && aur::aur_exists(&aur::header_pkg(pkg), aur_base) {
                    let _ = tx.send(Event::Log {
                        level: Level::Info,
                        msg: format!("将同时安装头文件包: {}", aur::header_pkg(pkg)),
                    });
                    plan.aur_pkgs.push(PkgSpec {
                        base: aur::header_pkg(pkg),
                        ver: None,
                    });
                }
            }
        }
    }
    plan
}

pub fn run_install(selected: Vec<String>, opts: Options, tx: Sender<Event>) {
    std::thread::spawn(move || {
        let stages_total = 5;
        let stage = |n: usize, label: &str, tx: &Sender<Event>| {
            let _ = tx.send(Event::Stage {
                current: n,
                total: stages_total,
                label: label.to_string(),
            });
            let _ = tx.send(Event::Progress {
                fraction: (n as f32 - 0.5) / stages_total as f32,
            });
        };
        let fail = |tx: &Sender<Event>, msg: String| {
            let _ = tx.send(Event::Log {
                level: Level::Err,
                msg: msg.clone(),
            });
            let _ = tx.send(Event::Finished {
                ok: false,
                summary: msg,
            });
        };

        stage(1, "分析安装来源", &tx);
        let aur_base = opts.aur_base.clone();
        let mut plan = build_plan(&selected, opts.with_headers, &opts.versions, &aur_base, &tx);

        if plan.needs_cachyos {
            stage(2, "添加 CachyOS 软件源与密钥", &tx);
            let log = emitter(tx.clone());
            let mirror = pacman::probe_cachyos_mirror();
            match &mirror {
                Some(m) => {
                    let _ = tx.send(Event::Log {
                        level: Level::Ok,
                        msg: format!("检测到可用镜像: {m}"),
                    });
                }
                None => {
                    let _ = tx.send(Event::Log {
                        level: Level::Warn,
                        msg: "所有镜像探测失败，尝试官方源".to_string(),
                    });
                }
            }
            let m = mirror.unwrap_or_else(|| pacman::CACHYOS_MIRRORS[1].to_string());
            if let Err(e) = pacman::add_cachyos_repo(&m, &log) {
                fail(&tx, format!("添加 CachyOS 源失败: {e}"));
                return;
            }
            if let Err(e) = pacman::setup_cachyos_keyring(&log) {
                fail(&tx, format!("配置 CachyOS 密钥失败: {e}"));
                return;
            }
        } else if !plan.pacman_pkgs.is_empty() {
            plan.needs_refresh = true;
        }

        if plan.needs_refresh {
            stage(3, "刷新软件仓库", &tx);
            if let Err(e) = pacman::refresh() {
                fail(&tx, e);
                return;
            }
        }

        if !plan.pacman_pkgs.is_empty() {
            stage(
                3,
                &format!("pacman 安装内核 ({} 个包)", plan.pacman_pkgs.len()),
                &tx,
            );
            let mut pkgs: Vec<String> = plan.pacman_pkgs.iter().map(|p| p.spec()).collect();
            if opts.with_headers {
                let bases = plan.pacman_pkgs.clone();
                for p in &bases {
                    if !p.base.ends_with("-headers") && pacman::headers_available(&p.base) {
                        let h = match &p.ver {
                            Some(v) => format!("{}-headers={v}", p.base),
                            None => format!("{}-headers", p.base),
                        };
                        if !pkgs.contains(&h) {
                            let _ = tx.send(Event::Log {
                                level: Level::Info,
                                msg: format!("将同时安装头文件包: {h}"),
                            });
                            pkgs.push(h);
                        }
                    }
                }
            }
            let log = emitter(tx.clone());
            if let Err(e) = pacman::pacman_install(&pkgs, &log) {
                fail(&tx, e);
                return;
            }
        }

        if !plan.aur_pkgs.is_empty() {
            stage(
                4,
                &format!("AUR 构建安装 ({} 个包)", plan.aur_pkgs.len()),
                &tx,
            );
            for spec in &plan.aur_pkgs {
                let _ = tx.send(Event::Log {
                    level: Level::Info,
                    msg: format!("准备安装 {}", spec.spec()),
                });
                let log = emitter(tx.clone());
                if let Err(e) = aur::aur_install(&spec.base, spec.ver.as_deref(), &aur_base, &log) {
                    fail(&tx, format!("AUR 安装 {} 失败: {e}", spec.base));
                    return;
                }
            }
        }

        if opts.update_grub {
            stage(5, "更新引导加载器 (GRUB)", &tx);
            let log = emitter(tx.clone());
            if let Err(e) = grub::update(&log) {
                fail(&tx, e);
                return;
            }
        }

        let _ = tx.send(Event::Progress { fraction: 1.0 });
        let _ = tx.send(Event::Finished {
            ok: true,
            summary: "全部完成！请重新启动以使用新内核。".to_string(),
        });
    });
}

pub fn selected_branches(ids: &[String]) -> Vec<&'static KernelBranch> {
    ids.iter().filter_map(|i| branch(i)).collect()
}
