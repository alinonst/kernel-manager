//! 系统操作后端：安装管线编排、来源检测与事件流。
//!
//! GUI 与命令行模式（`--install=`）共用 [`run_install`] 安装管线，
//! 通过 [`Event`] 通道向后端消费者推送日志、阶段与进度。

pub mod aur;
pub mod grub;
pub mod pacman;
pub mod system;

use crate::catalog::{KernelBranch, Kind, branch};
use crate::util::LogFn;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

/// 日志级别（对应 UI 日志区配色）。
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Level {
    Info,
    Ok,
    Warn,
    Err,
}

/// 后端 → UI 事件流。
#[derive(Debug)]
pub enum Event {
    /// 一行日志（级别 + 内容）
    Log { level: Level, msg: String },
    /// 进入新阶段（阶段序号 / 总阶段数 / 描述）
    Stage {
        current: usize,
        total: usize,
        label: String,
    },
    /// 整体进度（0.0 ~ 1.0，阶段边界更新）
    Progress { fraction: f32 },
    /// 安装结束（成功/失败 + 摘要）
    Finished { ok: bool, summary: String },
}

/// 软件包来源类别（检测结果）。
#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    /// 位于已启用的官方仓库（记录仓库名，如 core/extra）
    Official { repo: String },
    /// 位于已启用的 CachyOS 仓库
    CachyosRepo,
    /// CachyOS 分支但源尚未启用，需要添加
    NeedsCachyos,
    /// 存在于 AUR
    Aur,
    /// 任何源中都不可用
    Missing,
}

impl Source {
    /// 来源的中文标签。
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

/// 单个分支的检测结果（展示于 UI 列表）。
#[derive(Clone, Debug)]
pub struct Detected {
    /// 分支 id
    pub branch_id: &'static str,
    /// 探测到的来源
    pub source: Source,
    /// 源中可用版本（pacman -Si 或 AUR RPC）
    pub version: Option<String>,
    /// 已安装版本（pacman -Q；未安装为 None）
    pub installed: Option<String>,
}

/// 检测单个分支（使用默认 AUR 官方地址）。
pub fn detect(b: &'static KernelBranch) -> Detected {
    detect_with_aur_base(b, "https://aur.archlinux.org")
}

/// 检测全部分支（默认 AUR 地址）。
pub fn detect_all() -> Vec<Detected> {
    crate::catalog::BRANCHES.iter().map(detect).collect()
}

/// 检测全部分支（自定义 AUR 镜像地址）。
pub fn detect_all_with_aur_base(aur_base: &str) -> Vec<Detected> {
    crate::catalog::BRANCHES
        .iter()
        .map(|b| detect_with_aur_base(b, aur_base))
        .collect()
}

/// 检测单个分支的核心逻辑：
///
/// 1. `pacman -Si` → 已启用仓库中有 → `Official`（仓库名含 cachyos 时视为 `CachyosRepo`）
/// 2. 无且为 CachyOS 分支 → `NeedsCachyos`（安装时会自动添加源）
/// 3. 其他 → 查询 AUR RPC → 存在为 `Aur`，否则 `Missing`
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

/// 安装选项。
pub struct Options {
    /// 是否同时安装 `-headers` 头文件包
    pub with_headers: bool,
    /// 安装完成后是否更新引导加载器
    pub update_grub: bool,
    /// 用户指定的版本：包名 → 版本串（仅对 pacman/CachyOS 源生效）
    pub versions: std::collections::HashMap<String, String>,
    /// AUR 根地址（默认官方，可配置镜像）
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

/// 安装任务句柄：持有事件接收端，UI 轮询消费。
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

/// 构造日志回调：把每一行包装成 `Event::Log` 发送到事件通道。
fn emitter(tx: Sender<Event>) -> LogFn {
    Arc::new(move |line: &str| {
        let _ = tx.send(Event::Log {
            level: Level::Info,
            msg: line.to_string(),
        });
    })
}

/// 安装计划中的单个软件包。
#[derive(Clone)]
pub struct PkgSpec {
    /// 基础包名（不含版本）
    pub base: String,
    /// 用户指定版本（None = 跟随源最新）
    pub ver: Option<String>,
}

impl PkgSpec {
    /// 生成安装参数：`base` 或 `base=ver`（pacman 指定版本语法）。
    pub fn spec(&self) -> String {
        match &self.ver {
            Some(v) => format!("{}={}", self.base, v),
            None => self.base.clone(),
        }
    }
}

/// 安装计划分组：pacman 直装包 / AUR 包 / 需要的源与刷新动作。
struct PlanGroup {
    pacman_pkgs: Vec<PkgSpec>,
    aur_pkgs: Vec<PkgSpec>,
    needs_cachyos: bool,
    needs_refresh: bool,
}

/// 分析每个选中软件包的来源并编排计划：
///
/// - 已启用仓库中存在 → `pacman_pkgs`（保留用户指定版本）
/// - CachyOS 分支但仓库未启用 → `pacman_pkgs` + 标记需要添加源
/// - 其余 → `aur_pkgs`（AUR 不保留历史版本，ver 恒为 None），并附带 `-headers` 包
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

/// 执行完整安装管线（在后台线程运行）。
///
/// 阶段编排：
/// 1. 分析安装来源（build_plan）
/// 2. 添加缺失的 CachyOS 源（国内镜像优先 + 签名密钥）
/// 3. 刷新仓库 → pacman 批量安装（含头文件）
/// 4. AUR 包逐个构建安装
/// 5. 更新引导加载器
///
/// 任一阶段失败即发送 `Finished { ok: false }` 并终止。
pub fn run_install(selected: Vec<String>, opts: Options, tx: Sender<Event>) {
    std::thread::spawn(move || {
        let stages_total = 5;
        // 阶段通知辅助：发送 Stage + 对应进度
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
        // 失败通知辅助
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

        // 阶段 2：仅在需要添加 CachyOS 源时执行
        if plan.needs_cachyos {
            stage(2, "添加 CachyOS 软件源与密钥", &tx);
            let log = emitter(tx.clone());
            // 国内镜像（USTC）优先，全部失败则回退官方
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
            let m = mirror.unwrap_or_else(|| {
                pacman::CACHYOS_MIRRORS
                    .first()
                    .copied()
                    .unwrap_or("https://mirror.cachyos.org/repo/$arch/$repo")
                    .to_string()
            });
            if let Err(e) = pacman::add_cachyos_repo(&m, &log) {
                fail(&tx, format!("添加 CachyOS 源失败: {e}"));
                return;
            }
            if let Err(e) = pacman::setup_cachyos_keyring(&log) {
                fail(&tx, format!("配置 CachyOS 密钥失败: {e}"));
                return;
            }
        } else if !plan.pacman_pkgs.is_empty() {
            // 有 pacman 包时同样需要刷新数据库
            plan.needs_refresh = true;
        }

        // 阶段 3：刷新仓库 + pacman 安装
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
            // 头文件：刷新后重新探测仓库（此时 CachyOS 源可能已添加），版本与内核保持一致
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

        // 阶段 4：AUR 包逐个构建安装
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

        // 阶段 5：更新引导加载器（GRUB / systemd-boot）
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

/// 按分支 id 获取分支定义列表（供 UI 与测试使用）。
pub fn selected_branches(ids: &[String]) -> Vec<&'static KernelBranch> {
    ids.iter().filter_map(|i| branch(i)).collect()
}
