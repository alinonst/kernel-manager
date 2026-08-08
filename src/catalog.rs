//! 内核分支目录。
//!
//! 所有分支的包名均经过实时校验（2026-08 实测）：
//! - 官方仓库：`pacman -Si` 动态探测，此处仅声明候选包名
//! - CachyOS 仓库：以 CachyOS 官方 repo db 为准
//! - AUR：经 AUR RPC v5 确认存在（`linux-tkg`、`linux-clear` 等已从 AUR 移除，故不收录）

/// 单个内核分支的定义。
pub struct KernelBranch {
    /// 唯一标识（用于 UI 状态与配置关联）
    pub id: &'static str,
    /// 展示名称（即软件包名）
    pub name: &'static str,
    /// 分支简介（展示在展开面板中）
    pub desc: &'static str,
    /// pacman/AUR 软件包名
    pub pkg: &'static str,
    /// 来源类别（官方源 / CachyOS 源 / AUR）
    pub kind: Kind,
    /// 特性标签（如 "LTS"、"低延迟"），用于 UI 徽章
    pub tags: &'static str,
}

/// 内核分支的来源类别。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// Arch 官方仓库（core / extra 等）
    Official,
    /// CachyOS 专属仓库
    Cachyos,
    /// Arch 用户仓库（AUR）
    Aur,
}

impl Kind {
    /// 来源类别的中文标签。
    pub fn label(self) -> &'static str {
        match self {
            Kind::Official => "官方源",
            Kind::Cachyos => "CachyOS 源",
            Kind::Aur => "AUR",
        }
    }
}

/// 全部受支持的内核分支。
///
/// 说明：
/// - 官方源 4 个：`linux`、`linux-lts`、`linux-zen`、`linux-hardened`
/// - CachyOS 源 11 个：以 CachyOS 仓库 db 实测为准（无 `-zen`/`-rt` 包名，实为 `-rt-bore` 等）
/// - AUR 7 个：经 AUR RPC 确认存在（无 tag，不支持指定历史版本）
pub const BRANCHES: &[KernelBranch] = &[
    KernelBranch {
        id: "mainline",
        name: "linux",
        desc: "主线内核，跟随上游最新稳定版",
        pkg: "linux",
        kind: Kind::Official,
        tags: "默认",
    },
    KernelBranch {
        id: "lts",
        name: "linux-lts",
        desc: "长期支持版，适合追求稳定",
        pkg: "linux-lts",
        kind: Kind::Official,
        tags: "LTS",
    },
    KernelBranch {
        id: "zen",
        name: "linux-zen",
        desc: "Zen 补丁集，桌面响应优化",
        pkg: "linux-zen",
        kind: Kind::Official,
        tags: "桌面",
    },
    KernelBranch {
        id: "hardened",
        name: "linux-hardened",
        desc: "安全加固补丁集",
        pkg: "linux-hardened",
        kind: Kind::Official,
        tags: "安全",
    },
    KernelBranch {
        id: "cachyos",
        name: "linux-cachyos",
        desc: "CachyOS 优化内核（EEVDF + BORE 调度，LTO）",
        pkg: "linux-cachyos",
        kind: Kind::Cachyos,
        tags: "性能",
    },
    KernelBranch {
        id: "cachyos-lts",
        name: "linux-cachyos-lts",
        desc: "CachyOS 长期支持版",
        pkg: "linux-cachyos-lts",
        kind: Kind::Cachyos,
        tags: "LTS",
    },
    KernelBranch {
        id: "cachyos-hardened",
        name: "linux-cachyos-hardened",
        desc: "CachyOS 安全加固版",
        pkg: "linux-cachyos-hardened",
        kind: Kind::Cachyos,
        tags: "安全",
    },
    KernelBranch {
        id: "cachyos-bore",
        name: "linux-cachyos-bore",
        desc: "CachyOS BORE 调度版",
        pkg: "linux-cachyos-bore",
        kind: Kind::Cachyos,
        tags: "调度",
    },
    KernelBranch {
        id: "cachyos-eevdf",
        name: "linux-cachyos-eevdf",
        desc: "CachyOS EEVDF 调度版",
        pkg: "linux-cachyos-eevdf",
        kind: Kind::Cachyos,
        tags: "调度",
    },
    KernelBranch {
        id: "cachyos-server",
        name: "linux-cachyos-server",
        desc: "CachyOS 服务器优化版",
        pkg: "linux-cachyos-server",
        kind: Kind::Cachyos,
        tags: "服务器",
    },
    KernelBranch {
        id: "cachyos-rt-bore",
        name: "linux-cachyos-rt-bore",
        desc: "CachyOS 实时内核（RT + BORE）",
        pkg: "linux-cachyos-rt-bore",
        kind: Kind::Cachyos,
        tags: "实时",
    },
    KernelBranch {
        id: "cachyos-bmq",
        name: "linux-cachyos-bmq",
        desc: "CachyOS BMQ 调度版",
        pkg: "linux-cachyos-bmq",
        kind: Kind::Cachyos,
        tags: "调度",
    },
    KernelBranch {
        id: "cachyos-cacule",
        name: "linux-cachyos-cacule",
        desc: "CachyOS CacULE 调度版",
        pkg: "linux-cachyos-cacule",
        kind: Kind::Cachyos,
        tags: "调度",
    },
    KernelBranch {
        id: "cachyos-rc",
        name: "linux-cachyos-rc",
        desc: "CachyOS RC 候选版",
        pkg: "linux-cachyos-rc",
        kind: Kind::Cachyos,
        tags: "RC",
    },
    KernelBranch {
        id: "cachyos-deckify",
        name: "linux-cachyos-deckify",
        desc: "CachyOS 掌机（Steam Deck 风格）版",
        pkg: "linux-cachyos-deckify",
        kind: Kind::Cachyos,
        tags: "掌机",
    },
    KernelBranch {
        id: "xanmod",
        name: "linux-xanmod",
        desc: "XanMod 补丁集，低延迟桌面优化",
        pkg: "linux-xanmod",
        kind: Kind::Aur,
        tags: "低延迟",
    },
    KernelBranch {
        id: "xanmod-lts",
        name: "linux-xanmod-lts",
        desc: "XanMod 长期支持版",
        pkg: "linux-xanmod-lts",
        kind: Kind::Aur,
        tags: "LTS",
    },
    KernelBranch {
        id: "xanmod-edge",
        name: "linux-xanmod-edge",
        desc: "XanMod 尝鲜版",
        pkg: "linux-xanmod-edge",
        kind: Kind::Aur,
        tags: "尝鲜",
    },
    KernelBranch {
        id: "xanmod-rt",
        name: "linux-xanmod-rt",
        desc: "XanMod 实时版",
        pkg: "linux-xanmod-rt",
        kind: Kind::Aur,
        tags: "实时",
    },
    KernelBranch {
        id: "mainline-pro",
        name: "linux-mainline",
        desc: "Linux 主线预发布（rc）版本",
        pkg: "linux-mainline",
        kind: Kind::Aur,
        tags: "rc",
    },
    KernelBranch {
        id: "lqx",
        name: "linux-lqx",
        desc: "Liquorix 调度优化内核",
        pkg: "linux-lqx",
        kind: Kind::Aur,
        tags: "桌面",
    },
    KernelBranch {
        id: "rt-lts61",
        name: "linux-rt-lts61",
        desc: "6.1 LTS 实时内核（PREEMPT_RT）",
        pkg: "linux-rt-lts61",
        kind: Kind::Aur,
        tags: "实时",
    },
];

/// 按分支 `id` 查找分支定义。
pub fn branch(id: &str) -> Option<&'static KernelBranch> {
    BRANCHES.iter().find(|b| b.id == id)
}
