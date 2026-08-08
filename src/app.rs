//! egui 图形界面：主窗口、分支侧栏、安装计划、执行区、进度与日志。
//!
//! 应用状态机：
//! - 启动时后台线程执行全分支检测（[`KernelManagerApp::trigger_detection`]）
//! - 安装任务在后台线程跑 [`backend::run_install`]，本模块通过事件通道轮询消费
//!   （[`KernelManagerApp::poll_worker`]），日志、阶段、进度实时渲染
//! - 重启倒计时（[`KernelManagerApp::countdown`]）与完成弹窗均为纯 UI 状态

use crate::backend::system;
use crate::backend::{self, Detected, Event, Level, Options, Source, Worker};
use crate::catalog::{BRANCHES, Kind};
use crate::theme::{
    self, ACCENT, BORDER, CYAN, GREEN, PANEL, PANEL_SOFT, RED, TEXT, TEXT_DIM, VIOLET, YELLOW,
};
use eframe::egui::{
    self, Align, Color32, ComboBox, CornerRadius, FontId, Id, Layout, RichText, ScrollArea, Sense,
    Stroke, Vec2,
};
use std::sync::Arc;

/// 程序入口：解析命令行参数（--version / --help / --probe / --install= / --no-elevate），
/// 非 root 时通过 pkexec 重新提权启动，随后创建 egui 主窗口。
pub fn entry() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("kernel-manager {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!(
            "kernel-manager {} — Arch Linux 内核与内核分支自动化管理工具\n\n用法:\n  kernel-manager            启动图形界面\n  kernel-manager --no-elevate  不以管理员权限启动（只读模式）\n  kernel-manager --version  显示版本\n  kernel-manager --help     显示帮助\n",
            env!("CARGO_PKG_VERSION")
        );
        return Ok(());
    }
    // 无头安装模式：--install=pkg1,pkg2@版本（与 GUI 共用 run_install 管线）
    if let Some(arg) = args.iter().find_map(|a| a.strip_prefix("--install=")) {
        let mut pkgs: Vec<String> = Vec::new();
        let mut versions: std::collections::HashMap<String, String> =
            std::collections::HashMap::new();
        for item in arg.split(',') {
            let item = item.trim();
            if item.is_empty() {
                continue;
            }
            // 支持 "包名@版本" 语法（仅对 pacman/CachyOS 源生效）
            if let Some((pkg, ver)) = item.split_once('@') {
                pkgs.push(pkg.trim().to_string());
                versions.insert(pkg.trim().to_string(), ver.trim().to_string());
            } else {
                pkgs.push(item.to_string());
            }
        }
        if pkgs.is_empty() {
            println!("未指定要安装的软件包，用法: --install=linux-zen,linux-cachyos@7.1.6-1");
            return Ok(());
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let cfg = crate::config::load();
        backend::run_install(
            pkgs,
            Options {
                with_headers: true,
                update_grub: true,
                versions,
                aur_base: cfg.aur_base,
            },
            tx,
        );
        // 同步消费事件流：日志直接打印，阶段标记分隔，完成即退出
        for ev in rx.iter() {
            match ev {
                Event::Log { level, msg } => {
                    let tag = match level {
                        Level::Ok => "OK",
                        Level::Warn => "!!",
                        Level::Err => "ER",
                        Level::Info => "· ",
                    };
                    println!("[{tag}] {msg}");
                }
                Event::Stage {
                    current,
                    total,
                    label,
                } => {
                    println!("== 阶段 {current}/{total}: {label} ==");
                }
                Event::Finished { summary, .. } => {
                    println!("== 完成: {summary} ==");
                    return Ok(());
                }
                Event::Progress { .. } => {}
            }
        }
        return Ok(());
    }
    // 诊断模式：输出全部内核分支的检测结果 + 引导加载器 + 镜像探测 + 字体
    if args.iter().any(|a| a == "--probe") {
        println!("{:24} {:<18} {:<14} 已安装", "分支", "来源", "可用版本");
        for d in backend::detect_all() {
            println!(
                "{:24} {:<18} {:<14} {}",
                d.branch_id,
                d.source.label(),
                d.version.unwrap_or_default(),
                d.installed.unwrap_or_default()
            );
        }
        let bl = crate::backend::grub::detect();
        println!(
            "引导加载器: {}",
            bl.map(|b| b.kind.to_string())
                .unwrap_or_else(|| "未检测到 GRUB/systemd-boot".to_string())
        );
        let mirror = crate::backend::pacman::probe_cachyos_mirror();
        println!(
            "CachyOS 镜像探测: {}",
            mirror.unwrap_or_else(|| "所有镜像不可达".to_string())
        );
        println!(
            "CJK 字体: {}",
            theme::find_cjk_font()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_else(|| "未找到".to_string())
        );
        return Ok(());
    }
    // 提权：非 root 且存在 pkexec 时，以 root 身份重启自身（KERNEL_MANAGER_ELEVATED 防止递归）
    if !crate::util::is_root()
        && !args.iter().any(|a| a == "--no-elevate")
        && std::env::var("KERNEL_MANAGER_ELEVATED").unwrap_or_default() != "1"
        && crate::util::exists("pkexec")
    {
        let Some(exe) = std::env::current_exe().ok() else {
            return Ok(());
        };
        let mut cmd = std::process::Command::new("pkexec");
        cmd.arg(&exe).env("KERNEL_MANAGER_ELEVATED", "1");
        let rest: Vec<String> = args
            .iter()
            .filter(|a| *a != "--no-elevate")
            .cloned()
            .collect();
        if !rest.is_empty() {
            cmd.args(&rest);
        }
        if cmd.spawn().is_ok() {
            return Ok(());
        }
    }

    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Kernel Manager")
            .with_inner_size([1120.0, 760.0])
            .with_min_inner_size([900.0, 620.0]),
        ..Default::default()
    };
    eframe::run_native(
        "kernel-manager",
        native_options,
        Box::new(|cc| {
            crate::theme::apply(&cc.egui_ctx);
            crate::theme::load_fonts(&cc.egui_ctx);
            Ok(Box::new(KernelManagerApp::new()))
        }),
    )
}

/// egui 应用主状态。
///
/// 所有 UI 状态均在此集中管理；后端耗时操作（检测、安装）在后台线程执行，
/// 通过通道（[`detection_poll`] / [`worker`]）与 UI 帧轮询同步。
pub struct KernelManagerApp {
    /// 全部分支的检测结果（后台线程填充）
    detected: Vec<Detected>,
    /// 检测线程是否进行中（侧栏显示 spinner）
    detection_loading: bool,
    /// 用户勾选安装的包名集合
    selected: std::collections::HashSet<String>,
    /// 用户指定的自定义版本：包名 → 版本串（空串 = 跟随源最新）
    custom_versions: std::collections::HashMap<String, String>,
    /// 已展开的分支（显示版本/来源详情）
    expanded: std::collections::HashSet<String>,
    /// 检测结果通道（后台线程 → UI）
    detection_poll: Option<std::sync::mpsc::Receiver<Vec<Detected>>>,
    /// 安装任务通道（后台线程 → UI）
    worker: Option<Worker>,
    /// 日志区内容（级别 + 文本，最多保留 1200 条）
    logs: Vec<(Level, String)>,
    /// 当前阶段（序号 / 总数 / 描述）
    stage: (usize, usize, String),
    /// 目标进度（阶段边界更新）
    progress: f32,
    /// 展示进度（向目标值平滑插值，实现动画）
    shown_progress: f32,
    /// 是否同时安装头文件
    with_headers: bool,
    /// 安装完成后是否更新 GRUB
    update_grub: bool,
    /// 安装完成后是否自动重启
    auto_reboot: bool,
    /// 是否已以 root 运行
    rooted: bool,
    /// 重启倒计时（Some = 正在倒计时，可取消）
    reboot_countdown: Option<f32>,
    /// 最近一次操作的完成结果（驱动结果弹窗）
    finished: Option<Result<String, String>>,
    /// 发行版名称（顶栏展示）
    distro: String,
    /// 当前运行内核版本（顶栏展示）
    kernel_now: String,
    /// AUR 源根地址（设置面板可改，持久化）
    aur_base: String,
}

impl Default for KernelManagerApp {
    fn default() -> Self {
        Self::new()
    }
}

impl KernelManagerApp {
    pub fn new() -> Self {
        let rooted = crate::util::is_root();
        let cfg = crate::config::load();
        let mut app = KernelManagerApp {
            detected: Vec::new(),
            detection_loading: false,
            selected: std::collections::HashSet::new(),
            custom_versions: std::collections::HashMap::new(),
            expanded: std::collections::HashSet::new(),
            detection_poll: None,
            worker: None,
            logs: vec![(
                Level::Info,
                if rooted {
                    "已获得 root 权限，可以执行系统级操作".to_string()
                } else {
                    "当前未获得 root 权限，安装类操作需要提权".to_string()
                },
            )],
            stage: (0, 0, String::new()),
            progress: 0.0,
            shown_progress: 0.0,
            with_headers: true,
            update_grub: true,
            auto_reboot: false,
            rooted,
            reboot_countdown: None,
            finished: None,
            distro: system::distro(),
            kernel_now: system::uname(),
            aur_base: cfg.aur_base,
        };
        app.trigger_detection();
        app
    }

    /// 把当前 AUR 源地址持久化到配置文件。
    fn persist_config(&self) {
        crate::config::save(&crate::config::Config {
            aur_base: self.aur_base.clone(),
        });
    }

    /// 启动全分支检测（后台线程）。检测进行中时重复调用会被忽略。
    fn trigger_detection(&mut self) {
        if self.detection_loading && self.detection_poll.is_some() {
            return;
        }
        self.detection_loading = true;
        let aur_base = self.aur_base.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(backend::detect_all_with_aur_base(&aur_base));
        });
        self.detection_poll = Some(rx);
    }

    /// 每帧轮询检测结果通道；就绪后填充 `detected` 并结束加载态。
    fn poll_detection(&mut self, ctx: &egui::Context) {
        let Some(rx) = self.detection_poll.take() else {
            return;
        };
        match rx.try_recv() {
            Ok(list) => {
                self.detected = list;
                self.detection_loading = false;
            }
            Err(_) => {
                self.detection_poll = Some(rx);
                ctx.request_repaint_after(std::time::Duration::from_millis(80));
            }
        }
    }

    /// 开始安装：清空日志、重置进度，把用户选择与选项交给后台安装管线。
    fn start_install(&mut self, ctx: &egui::Context) {
        if self.worker.is_some() || self.selected.is_empty() {
            return;
        }
        self.logs.clear();
        self.stage = (0, 5, "准备中…".to_string());
        self.progress = 0.0;
        self.shown_progress = 0.0;
        self.finished = None;
        let selected: Vec<String> = self.selected.iter().cloned().collect();
        let opts = Options {
            with_headers: self.with_headers,
            update_grub: self.update_grub,
            versions: self.custom_versions.clone(),
            aur_base: self.aur_base.clone(),
        };
        let (tx, rx) = std::sync::mpsc::channel();
        let worker = Worker { rx };
        backend::run_install(selected, opts, tx);
        self.worker = Some(worker);
        ctx.request_repaint();
    }

    /// 每帧轮询安装事件：日志入列、阶段/进度更新、完成或通道断开时收尾。
    /// 完成成功后自动重新检测（刷新“已安装”状态），并按需触发重启倒计时。
    fn poll_worker(&mut self, ctx: &egui::Context) {
        let Some(worker) = self.worker.take() else {
            return;
        };
        let mut still_running = true;
        loop {
            match worker.rx.try_recv() {
                Ok(Event::Log { level, msg }) => {
                    self.logs.push((level, msg));
                    if self.logs.len() > 1200 {
                        self.logs.drain(0..self.logs.len() - 1200);
                    }
                }
                Ok(Event::Stage {
                    current,
                    total,
                    label,
                }) => {
                    self.stage = (current, total, label);
                }
                Ok(Event::Progress { fraction }) => {
                    self.progress = fraction;
                }
                Ok(Event::Finished { ok, summary }) => {
                    self.finished = Some(if ok { Ok(summary) } else { Err(summary) });
                    self.stage = (0, 0, String::new());
                    self.progress = 1.0;
                    self.trigger_detection();
                    if ok && self.auto_reboot {
                        self.reboot_countdown = Some(10.0);
                    }
                    still_running = false;
                    break;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.finished = Some(Err("安装进程意外中断（后台线程退出）".to_string()));
                    still_running = false;
                    break;
                }
                Err(_) => break,
            }
        }
        if still_running {
            self.worker = Some(worker);
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
    }

    /// 重启倒计时：归零即执行 `systemctl reboot`，未归零则请求下一帧。
    fn countdown(&mut self, dt: f32, ctx: &egui::Context) {
        if let Some(c) = &mut self.reboot_countdown {
            *c -= dt;
            if *c <= 0.0 {
                self.reboot_countdown = None;
                let _ = system::reboot();
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(200));
            }
        }
    }

    /// 通过 pkexec 以 root 重启自身；启动失败则留在当前（只读）模式。
    fn elevate(&mut self) {
        if let Ok(exe) = std::env::current_exe() {
            let spawned = std::process::Command::new("pkexec")
                .arg(&exe)
                .env("KERNEL_MANAGER_ELEVATED", "1")
                .spawn();
            if spawned.is_ok() {
                std::process::exit(0);
            }
        }
    }

    /// 取分支检测到的可用版本（未检出时显示占位符）。
    fn version_of(&self, pkg: &str) -> String {
        self.detected
            .iter()
            .find(|d| d.branch_id == pkg)
            .and_then(|d| d.version.clone())
            .unwrap_or_else(|| "—".to_string())
    }
}

impl eframe::App for KernelManagerApp {
    /// egui 每帧回调：轮询事件 → 平滑进度 → 布局三个面板（侧栏/日志/中央）→ 弹窗。
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_detection(ctx);
        self.poll_worker(ctx);
        let dt = ctx.input(|i| i.stable_dt);
        self.countdown(dt, ctx);

        let running = self.worker.is_some();
        self.shown_progress += (self.progress - self.shown_progress) * (dt * 6.0).min(1.0);

        egui::SidePanel::left("branches")
            .resizable(true)
            .default_width(370.0)
            .max_width(480.0)
            .frame(
                egui::Frame::NONE
                    .fill(PANEL)
                    .inner_margin(egui::Margin::same(12)),
            )
            .show(ctx, |ui| {
                self.sidebar(ui, running);
            });

        egui::TopBottomPanel::bottom("log")
            .resizable(true)
            .default_height(220.0)
            .min_height(120.0)
            .max_height(420.0)
            .frame(
                egui::Frame::NONE
                    .fill(PANEL)
                    .inner_margin(egui::Margin::same(10)),
            )
            .show(ctx, |ui| {
                self.log_panel(ui);
            });

        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(theme::BG)
                    .inner_margin(egui::Margin::same(16)),
            )
            .show(ctx, |ui| {
                self.center(ui, running, ctx);
            });

        if let Some(res) = self.finished.clone() {
            self.result_window(ctx, &res);
        }
        if let Some(c) = self.reboot_countdown {
            self.reboot_window(ctx, c);
        }
    }
}

impl KernelManagerApp {
    /// 侧栏：标题 + 刷新/快捷全选按钮 + 流光线 + 按来源分组的分支列表。
    fn sidebar(&mut self, ui: &mut egui::Ui, running: bool) {
        ui.horizontal(|ui| {
            theme::heading(ui, "内核分支", 17.0, TEXT);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add_enabled(
                        !running && !self.detection_loading,
                        egui::Button::new(RichText::new("⟳ 刷新检测").size(13.0)),
                    )
                    .clicked()
                {
                    self.trigger_detection();
                }
                if self.detection_loading {
                    ui.add_space(4.0);
                    theme::spinner(ui, 8.0, ACCENT);
                }
            });
        });
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    !running,
                    egui::Button::new(RichText::new("全选官方").size(11.5)).frame(false),
                )
                .clicked()
            {
                for b in BRANCHES.iter().filter(|b| b.kind == Kind::Official) {
                    self.selected.insert(b.pkg.to_string());
                }
            }
            if ui
                .add_enabled(
                    !running,
                    egui::Button::new(RichText::new("全选 CachyOS").size(11.5)).frame(false),
                )
                .clicked()
            {
                for b in BRANCHES.iter().filter(|b| b.kind == Kind::Cachyos) {
                    self.selected.insert(b.pkg.to_string());
                }
            }
            if ui
                .add_enabled(
                    !running,
                    egui::Button::new(RichText::new("清空").size(11.5)).frame(false),
                )
                .clicked()
            {
                self.selected.clear();
            }
            ui.label(
                RichText::new(format!("已选 {}", self.selected.len()))
                    .size(11.0)
                    .color(if self.selected.is_empty() {
                        TEXT_DIM
                    } else {
                        ACCENT
                    }),
            );
        });
        theme::accent_line(ui, ui.available_width());
        ui.add_space(4.0);

        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let groups: [(Kind, &str); 3] = [
                    (Kind::Official, "官方仓库"),
                    (Kind::Cachyos, "CachyOS 仓库"),
                    (Kind::Aur, "AUR"),
                ];
                for (kind, title) in groups {
                    let members: Vec<_> = BRANCHES.iter().filter(|b| b.kind == kind).collect();
                    if members.is_empty() {
                        continue;
                    }
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(format!("{title}  · {}", members.len()))
                            .size(11.0)
                            .color(TEXT_DIM)
                            .strong(),
                    );
                    ui.add_space(2.0);
                    for b in members {
                        self.branch_row(ui, b.pkg, b.name, b.desc, b.tags, running);
                    }
                }
                ui.add_space(8.0);
            });
    }

    fn branch_row(
        &mut self,
        ui: &mut egui::Ui,
        pkg: &str,
        name: &str,
        desc: &str,
        tags: &str,
        running: bool,
    ) {
        // 单个分支行：勾选框 + 名称/状态 + 展开按钮；展开区含版本选择与来源详情
        let is_selected = self.selected.contains(pkg);
        let is_expanded = self.expanded.contains(pkg);
        let status: (String, Color32) = match self.detected.iter().find(|d| d.branch_id == pkg) {
            Some(d) => {
                let installed = d.installed.as_deref().unwrap_or("");
                if !installed.is_empty() {
                    (format!("已安装 {installed}"), GREEN)
                } else {
                    match &d.source {
                        Source::Missing => ("不可用".to_string(), RED),
                        Source::NeedsCachyos => ("需添加 CachyOS 源".to_string(), YELLOW),
                        _ => (d.source.label(), TEXT_DIM),
                    }
                }
            }
            None if self.detection_loading => ("检测中…".to_string(), TEXT_DIM),
            None => (String::new(), TEXT_DIM),
        };
        let source_label = self
            .detected
            .iter()
            .find(|d| d.branch_id == pkg)
            .map(|d| d.source.label())
            .unwrap_or_default();
        let version = self.version_of(pkg);
        let fade = theme::anim(
            ui.ctx(),
            Id::new(("bg", pkg)),
            if is_selected { 1.0 } else { 0.0 },
            0.25,
        );
        let bg = Color32::from_rgba_premultiplied(
            (theme::ACCENT_SOFT.r() as f32 * fade) as u8,
            (theme::ACCENT_SOFT.g() as f32 * fade) as u8,
            (theme::ACCENT_SOFT.b() as f32 * fade) as u8,
            (60.0 * fade + 30.0 * (1.0 - fade)) as u8,
        );

        let row = egui::Frame::NONE
            .fill(bg)
            .stroke(Stroke::new(
                1.0_f32,
                if is_selected {
                    ACCENT.gamma_multiply(0.6)
                } else {
                    BORDER
                },
            ))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(egui::Margin::symmetric(10, 7));
        let row_resp = row.show(ui, |ui| {
            ui.horizontal(|ui| {
                self.pill_checkbox(ui, Id::new(("row", pkg)), pkg, is_selected, running);
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(name).size(14.0).strong());
                        if !tags.is_empty() {
                            theme::tag(ui, tags, VIOLET);
                        }
                    });
                    let (status, color) = status.clone();
                    ui.label(RichText::new(status).size(11.0).color(color));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let arrow = theme::ease(theme::anim(
                        ui.ctx(),
                        Id::new(("arr", pkg)),
                        if is_expanded { 1.0 } else { 0.0 },
                        0.2,
                    ));
                    ui.label(
                        RichText::new(if arrow > 0.5 { "▾" } else { "▸" })
                            .size(13.0)
                            .color(TEXT_DIM),
                    );
                    if ui
                        .add_sized(
                            Vec2::new(18.0, 18.0),
                            egui::Button::new(RichText::new("…").size(12.0)).frame(false),
                        )
                        .clicked()
                    {
                        if is_expanded {
                            self.expanded.remove(pkg);
                        } else {
                            self.expanded.insert(pkg.to_string());
                        }
                    }
                });
            });
        });
        if row_resp.response.hovered() && !is_selected && !running {
            let h = theme::anim(ui.ctx(), Id::new(("hov", pkg)), 1.0, 0.15);
            ui.painter().rect_filled(
                row_resp.response.rect,
                CornerRadius::same(10),
                Color32::from_rgba_unmultiplied(255, 255, 255, (14.0 * h) as u8),
            );
        }
        if is_expanded {
            let fade = theme::ease(theme::anim(ui.ctx(), Id::new(("exp", pkg)), 1.0, 0.25));
            let alpha = (255.0 * fade) as u8;
            ui.add_space(2.0);
            let frame = egui::Frame::NONE
                .fill(PANEL_SOFT)
                .stroke(Stroke::new(1.0_f32, BORDER))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(egui::Margin::symmetric(10, 8));
            frame.show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(desc)
                        .size(12.0)
                        .color(Color32::from_rgba_unmultiplied(
                            TEXT.r(),
                            TEXT.g(),
                            TEXT.b(),
                            alpha,
                        )),
                );
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("版本").size(11.0).color(TEXT_DIM));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let custom_ver = self.custom_versions.get(pkg).cloned().unwrap_or_default();
                        let is_custom = !custom_ver.is_empty();
                        let aur_only = self
                            .detected
                            .iter()
                            .find(|d| d.branch_id == pkg)
                            .map(|d| d.source == Source::Aur)
                            .unwrap_or(false);
                        if aur_only {
                            ui.label(
                                RichText::new(format!("仅跟随源最新（{version}）"))
                                    .size(11.5)
                                    .color(TEXT_DIM),
                            );
                            ui.label(
                                RichText::new("AUR 不保留历史版本")
                                    .size(9.5)
                                    .color(TEXT_DIM),
                            );
                            return;
                        }
                        ComboBox::from_id_salt(("verm", pkg))
                            .selected_text(
                                RichText::new(if is_custom {
                                    format!("自定义: {custom_ver}")
                                } else {
                                    format!("跟随源最新 · {}", version)
                                })
                                .size(12.0),
                            )
                            .width(210.0)
                            .show_ui(ui, |ui| {
                                if ui
                                    .selectable_label(
                                        !is_custom,
                                        RichText::new(format!("跟随源最新版本（{}）", version))
                                            .size(12.0),
                                    )
                                    .clicked()
                                {
                                    self.custom_versions.remove(pkg);
                                }
                                if ui
                                    .selectable_label(
                                        is_custom,
                                        RichText::new(
                                            "自定义版本（仅当该版本仍存在于源或本地缓存中）",
                                        )
                                        .size(12.0),
                                    )
                                    .clicked()
                                {
                                    self.custom_versions.insert(pkg.to_string(), String::new());
                                }
                            });
                    });
                });
                let mut remove_custom = false;
                if let Some(ver_edit) = self.custom_versions.get_mut(pkg) {
                    ui.add(
                        egui::TextEdit::singleline(ver_edit)
                            .hint_text("例如 6.18.41-1 或 v7.1.5")
                            .desired_width(f32::INFINITY),
                    );
                    if ver_edit.trim().is_empty() && ui.input(|i| i.key_pressed(egui::Key::Escape))
                    {
                        remove_custom = true;
                    }
                }
                if remove_custom {
                    self.custom_versions.remove(pkg);
                }
                ui.add_space(2.0);
                ui.label(
                    RichText::new(format!("来源: {source_label}"))
                        .size(11.0)
                        .color(Color32::from_rgba_unmultiplied(
                            TEXT_DIM.r(),
                            TEXT_DIM.g(),
                            TEXT_DIM.b(),
                            alpha,
                        )),
                );
            });
        }
        ui.add_space(3.0);
    }

    /// 自绘勾选框：圆角描边 + 填充与对勾随时间动画（ease 插值）。
    fn pill_checkbox(
        &mut self,
        ui: &mut egui::Ui,
        _id: Id,
        pkg: &str,
        checked: bool,
        running: bool,
    ) {
        let size = Vec2::new(20.0, 20.0);
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
        let anim = theme::ease(theme::anim(
            ui.ctx(),
            Id::new(("ck", pkg)),
            if checked { 1.0 } else { 0.0 },
            0.22,
        ));
        let painter = ui.painter();
        painter.rect_stroke(
            rect.shrink(1.0),
            CornerRadius::same(6),
            Stroke::new(1.5_f32, if checked { ACCENT } else { BORDER }),
            egui::StrokeKind::Inside,
        );
        if anim > 0.02 {
            let fill = ACCENT.gamma_multiply(0.35 + 0.65 * anim);
            painter.rect_filled(rect.shrink(2.0), CornerRadius::same(4), fill);
        }
        if anim > 0.5 {
            let a = (anim - 0.5) * 2.0;
            let w = 3.0 * a.min(1.0);
            let c = rect.center();
            painter.line_segment(
                [
                    egui::pos2(c.x - 4.0, c.y - 0.5),
                    egui::pos2(c.x - 1.0, c.y + 3.0),
                ],
                Stroke::new(w, TEXT),
            );
            painter.line_segment(
                [
                    egui::pos2(c.x - 1.0, c.y + 3.0),
                    egui::pos2(c.x + 4.5, c.y - 3.5),
                ],
                Stroke::new(w, TEXT),
            );
        }
        if !running && resp.clicked() {
            if checked {
                self.selected.remove(pkg);
            } else {
                self.selected.insert(pkg.to_string());
            }
        }
    }

    /// 底部日志面板：按级别着色，自动吸底滚动，可清空。
    fn log_panel(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            theme::heading(ui, "运行日志", 13.0, TEXT_DIM);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if !self.logs.is_empty() && ui.button(RichText::new("清空").size(12.0)).clicked()
                {
                    self.logs.clear();
                }
            });
        });
        ui.add_space(2.0);
        let frame = egui::Frame::NONE
            .fill(theme::BG_SOFT)
            .stroke(Stroke::new(1.0_f32, BORDER))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(egui::Margin::symmetric(10, 8));
        frame.show(ui, |ui| {
            ScrollArea::vertical().stick_to_bottom(true).show(ui, |ui| {
                ui.set_width(ui.available_width());
                for (level, msg) in &self.logs {
                    let color = match level {
                        Level::Ok => GREEN,
                        Level::Warn => YELLOW,
                        Level::Err => RED,
                        Level::Info => TEXT,
                    };
                    ui.label(
                        RichText::new(msg.as_str())
                            .font(FontId::monospace(12.0))
                            .color(color),
                    );
                }
            });
        });
    }

    /// 中央面板：标题 + 提权提示 + 安装计划 + 执行区 + 设置 + 进度。
    fn center(&mut self, ui: &mut egui::Ui, running: bool, ctx: &egui::Context) {
        ui.horizontal(|ui| {
            let (dot, _) = ui.allocate_exact_size(Vec2::new(14.0, 14.0), Sense::hover());
            let painter = ui.painter();
            painter.circle_filled(
                dot.center(),
                7.0,
                Color32::from_rgba_unmultiplied(
                    (ACCENT.r() as f32 * 0.6 + VIOLET.r() as f32 * 0.4) as u8,
                    (ACCENT.g() as f32 * 0.6 + VIOLET.g() as f32 * 0.4) as u8,
                    (ACCENT.b() as f32 * 0.6 + VIOLET.b() as f32 * 0.4) as u8,
                    255,
                ),
            );
            ui.vertical(|ui| {
                ui.label(RichText::new("Kernel Manager").size(22.0).strong());
                ui.label(
                    RichText::new(format!("{} · 当前内核 {}", self.distro, self.kernel_now))
                        .size(11.0)
                        .color(TEXT_DIM),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (label, color) = if self.rooted {
                    ("已提权 root", GREEN)
                } else {
                    ("未提权", YELLOW)
                };
                theme::tag(ui, label, color);
            });
        });
        theme::accent_line(ui, ui.available_width());
        ui.add_space(6.0);

        if !self.rooted {
            let frame = egui::Frame::NONE
                .fill(YELLOW.gamma_multiply(0.12))
                .stroke(Stroke::new(1.0_f32, YELLOW.gamma_multiply(0.5)))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(egui::Margin::symmetric(12, 8));
            frame.show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("⚠ 当前未以 root 运行，安装 / GRUB / 重启需要管理员权限。")
                            .size(12.5)
                            .color(YELLOW),
                    );
                    if ui
                        .button(RichText::new("以管理员重新启动").size(12.5))
                        .clicked()
                    {
                        self.elevate();
                    }
                });
            });
            ui.add_space(6.0);
        }

        let summary_frame = egui::Frame::NONE
            .fill(PANEL)
            .stroke(Stroke::new(1.0_f32, BORDER))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(egui::Margin::symmetric(14, 12));
        summary_frame.show(ui, |ui| {
            ui.horizontal(|ui| {
                theme::heading(ui, "安装计划", 15.0, TEXT);
                let n = self.selected.len();
                let color = if n == 0 { TEXT_DIM } else { ACCENT };
                theme::tag(ui, &format!("已选 {n} 颗内核"), color);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if n > 0 && ui.button(RichText::new("清空选择").size(12.0)).clicked() {
                        self.selected.clear();
                    }
                });
            });
            ui.add_space(4.0);
            if self.selected.is_empty() {
                ui.label(
                    RichText::new("在左侧勾选需要安装的内核分支，可一次选择多颗，最后统一配源、下载、安装并更新 GRUB。")
                        .size(12.0)
                        .color(TEXT_DIM),
                );
            } else {
            ui.horizontal_wrapped(|ui| {
                for b in BRANCHES.iter().filter(|b| self.selected.contains(b.pkg)) {
                    theme::tag(ui, &format!("{} · {}", b.name, self.version_of(b.pkg)), ACCENT);
                }
            });
            }
        });
        ui.add_space(10.0);

        let action_frame = egui::Frame::NONE
            .fill(PANEL)
            .stroke(Stroke::new(1.0_f32, BORDER))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(egui::Margin::symmetric(14, 12));
        action_frame.show(ui, |ui| {
            theme::heading(ui, "执行", 15.0, TEXT);
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                let can = self.rooted && !running && !self.selected.is_empty();
                let install = ui.add_enabled(
                    can,
                    theme::gradient_button("▶  安装所选内核").min_size(Vec2::new(170.0, 40.0)),
                );
                if install.clicked() {
                    self.start_install(ctx);
                }
                let grub = ui.add_enabled(
                    self.rooted && !running,
                    egui::Button::new(RichText::new("更新 GRUB").size(14.0))
                        .min_size(Vec2::new(110.0, 34.0)),
                );
                if grub.clicked() {
                    self.start_grub_only(ctx);
                }
                let reboot = ui.add_enabled(
                    self.rooted && !running,
                    egui::Button::new(RichText::new("重启系统").size(14.0))
                        .min_size(Vec2::new(110.0, 34.0)),
                );
                if reboot.clicked() {
                    self.reboot_countdown = Some(8.0);
                }
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.checkbox(&mut self.with_headers, "同时安装头文件 (linux-headers)");
                ui.checkbox(&mut self.update_grub, "安装后更新 GRUB");
                ui.checkbox(&mut self.auto_reboot, "安装完成后自动重启");
            });
        });
        ui.add_space(10.0);

        let setting_frame = egui::Frame::NONE
            .fill(PANEL)
            .stroke(Stroke::new(1.0_f32, BORDER))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(egui::Margin::symmetric(14, 12));
        setting_frame.show(ui, |ui| {
            ui.horizontal(|ui| {
                theme::heading(ui, "设置", 15.0, TEXT);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    theme::tag(
                        ui,
                        if self.aur_base.contains("aur.archlinux.org") {
                            "官方 AUR"
                        } else {
                            "自定义镜像"
                        },
                        if self.aur_base.contains("aur.archlinux.org") {
                            TEXT_DIM
                        } else {
                            CYAN
                        },
                    );
                });
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("AUR 源地址（支持国内镜像）").size(12.5).color(TEXT_DIM));
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.aur_base)
                        .hint_text("https://aur.archlinux.org")
                        .desired_width(300.0),
                );
                if resp.changed() {
                    self.persist_config();
                }
            });
            ui.add_space(4.0);
            ui.label(
                RichText::new("AUR 官方无国内镜像；若你使用第三方镜像（如自建或代理加速），在此填写根地址。检测与安装均使用该地址。")
                    .size(11.0)
                    .color(TEXT_DIM),
            );
        });
        ui.add_space(10.0);

        let prog_frame = egui::Frame::NONE
            .fill(PANEL)
            .stroke(Stroke::new(1.0_f32, BORDER))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(egui::Margin::symmetric(14, 12));
        prog_frame.show(ui, |ui| {
            ui.horizontal(|ui| {
                theme::heading(ui, "进度", 15.0, TEXT);
                if running {
                    theme::spinner(ui, 7.0, ACCENT);
                }
                if !self.stage.2.is_empty() {
                    ui.label(
                        RichText::new(format!(
                            "阶段 {}/{} · {}",
                            self.stage.0, self.stage.1, self.stage.2
                        ))
                        .size(12.0)
                        .color(TEXT_DIM),
                    );
                }
            });
            ui.add_space(4.0);
            self.progress_bar(ui, running);
        });
    }

    /// 进度条：渐变填充 + 前沿光晕；进度为 0 且运行中时显示脉冲扫光。
    fn progress_bar(&self, ui: &mut egui::Ui, running: bool) {
        let w = ui.available_width();
        let h = 10.0;
        let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::same(5), PANEL_SOFT);
        let frac = if running && self.progress <= 0.001 {
            0.0
        } else {
            self.shown_progress.clamp(0.0, 1.0)
        };
        if frac > 0.01 {
            let inner = egui::Rect::from_min_max(
                rect.min,
                egui::pos2(rect.min.x + (rect.width() * frac).max(8.0), rect.max.y),
            );
            theme::gradient_fill(painter, inner, ACCENT, VIOLET);
            let glow = egui::Rect::from_center_size(
                egui::pos2(inner.max.x, inner.center().y),
                Vec2::new(10.0, h),
            );
            painter.rect_filled(glow, CornerRadius::same(5), VIOLET.gamma_multiply(0.8));
        }
        if running && self.progress <= 0.001 {
            let t = ui.input(|i| i.time as f32) * 1.2;
            let x = rect.min.x + (t % 1.0) * rect.width();
            let glow =
                egui::Rect::from_center_size(egui::pos2(x, rect.center().y), Vec2::new(60.0, h));
            painter.rect_filled(glow, CornerRadius::same(5), ACCENT.gamma_multiply(0.25));
            let bar =
                egui::Rect::from_center_size(egui::pos2(x, rect.center().y), Vec2::new(24.0, h));
            painter.rect_filled(bar, CornerRadius::same(5), ACCENT.gamma_multiply(0.9));
        }
        ui.add_space(2.0);
    }

    /// 单独更新 GRUB 的后台任务（复用事件通道）。
    fn start_grub_only(&mut self, ctx: &egui::Context) {
        if self.worker.is_some() {
            return;
        }
        self.logs.clear();
        self.finished = None;
        self.stage = (1, 1, "更新引导加载器".to_string());
        self.progress = 0.3;
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let tx_log = tx.clone();
            let log: crate::util::LogFn = Arc::new(move |l: &str| {
                let _ = tx_log.send(Event::Log {
                    level: Level::Info,
                    msg: l.to_string(),
                });
            });
            match crate::backend::grub::update(&log) {
                Ok(()) => {
                    let _ = tx.send(Event::Log {
                        level: Level::Ok,
                        msg: "GRUB 更新完成".to_string(),
                    });
                    let _ = tx.send(Event::Finished {
                        ok: true,
                        summary: "GRUB 已更新。".to_string(),
                    });
                }
                Err(e) => {
                    let _ = tx.send(Event::Log {
                        level: Level::Err,
                        msg: e.clone(),
                    });
                    let _ = tx.send(Event::Finished {
                        ok: false,
                        summary: e,
                    });
                }
            }
        });
        self.worker = Some(Worker { rx });
        ctx.request_repaint();
    }

    /// 操作完成弹窗（成功/失败 + 摘要）。
    fn result_window(&mut self, ctx: &egui::Context, res: &Result<String, String>) {
        let (ok, summary) = match res {
            Ok(s) => (true, s.clone()),
            Err(e) => (false, e.clone()),
        };
        let color = if ok { GREEN } else { RED };
        let mut close_clicked = false;
        egui::Window::new("完成")
            .id(Id::new("result"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_width(340.0);
                ui.label(
                    RichText::new(if ok {
                        "✓ 操作成功"
                    } else {
                        "✕ 操作失败"
                    })
                    .size(18.0)
                    .color(color)
                    .strong(),
                );
                ui.add_space(6.0);
                ui.label(RichText::new(summary).size(13.0));
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button(RichText::new("关闭").size(13.0)).clicked() {
                            close_clicked = true;
                        }
                    });
                });
            });
        if close_clicked {
            self.finished = None;
        }
    }

    /// 重启倒计时弹窗（可取消）。
    fn reboot_window(&mut self, ctx: &egui::Context, c: f32) {
        let mut cancel = false;
        egui::Window::new("重启系统")
            .id(Id::new("reboot"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_width(320.0);
                ui.label(RichText::new("系统将在倒计时结束后重启").size(13.0));
                ui.add_space(6.0);
                ui.label(
                    RichText::new(format!("{:>4.0} 秒", c.max(0.0)))
                        .size(34.0)
                        .color(ACCENT)
                        .strong(),
                );
                ui.add_space(8.0);
                if ui.button(RichText::new("取消重启").size(13.0)).clicked() {
                    cancel = true;
                }
            });
        if cancel {
            self.reboot_countdown = None;
        }
    }
}
