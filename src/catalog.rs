pub struct KernelBranch {
    pub id: &'static str,
    pub name: &'static str,
    pub desc: &'static str,
    pub pkg: &'static str,
    pub kind: Kind,
    pub tags: &'static str,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Official,
    Cachyos,
    Aur,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::Official => "官方源",
            Kind::Cachyos => "CachyOS 源",
            Kind::Aur => "AUR",
        }
    }
}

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

pub fn branch(id: &str) -> Option<&'static KernelBranch> {
    BRANCHES.iter().find(|b| b.id == id)
}
