//! 深色主题与动画辅助。
//!
//! 配色采用 GitHub Dark 风格深色调：背景 `#0d1117`，主色蓝 `#4f8cff`、紫 `#a371f7`。
//! 动画基于 egui 的 `animate_value_with_time` 时间插值实现。

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, RichText,
    Stroke, Vec2,
};

// ---------- 全局配色常量 ----------

/// 窗口/中央面板背景
pub const BG: Color32 = Color32::from_rgb(0x0d, 0x11, 0x17);
/// 更深的背景（日志区、输入框）
pub const BG_SOFT: Color32 = Color32::from_rgb(0x11, 0x17, 0x1f);
/// 卡片面板背景
pub const PANEL: Color32 = Color32::from_rgb(0x15, 0x1b, 0x23);
/// 次级面板背景（展开区）
pub const PANEL_SOFT: Color32 = Color32::from_rgb(0x1a, 0x22, 0x2c);
/// 边框色
pub const BORDER: Color32 = Color32::from_rgb(0x2a, 0x33, 0x40);
/// 主文字色
pub const TEXT: Color32 = Color32::from_rgb(0xe6, 0xed, 0xf3);
/// 弱化文字色
pub const TEXT_DIM: Color32 = Color32::from_rgb(0x8b, 0x94, 0xa0);
/// 主题蓝（选中、链接、主按钮）
pub const ACCENT: Color32 = Color32::from_rgb(0x4f, 0x8c, 0xff);
/// 主题蓝的柔和填充
pub const ACCENT_SOFT: Color32 = Color32::from_rgb(0x2a, 0x41, 0x6b);
/// 主题紫（渐变终点、标签）
pub const VIOLET: Color32 = Color32::from_rgb(0xa3, 0x71, 0xf7);
/// 成功绿（已安装、完成）
pub const GREEN: Color32 = Color32::from_rgb(0x3f, 0xb9, 0x50);
/// 警告黄（未提权、需添加源）
pub const YELLOW: Color32 = Color32::from_rgb(0xd2, 0x99, 0x22);
/// 错误红
pub const RED: Color32 = Color32::from_rgb(0xf8, 0x51, 0x49);
/// 信息青
pub const CYAN: Color32 = Color32::from_rgb(0x39, 0xc5, 0xcf);

/// 应用全局深色样式（面板、控件、字号）。
pub fn apply(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    style.visuals.dark_mode = true;
    style.visuals.panel_fill = BG;
    style.visuals.window_fill = PANEL;
    style.visuals.window_stroke = Stroke::new(1.0_f32, BORDER);
    style.visuals.window_corner_radius = CornerRadius::same(12);
    style.visuals.extreme_bg_color = BG_SOFT;
    style.visuals.faint_bg_color = BG_SOFT;
    style.visuals.code_bg_color = BG_SOFT;
    style.visuals.selection.bg_fill = ACCENT_SOFT;
    style.visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT);
    style.visuals.widgets.noninteractive.bg_fill = PANEL_SOFT;
    style.visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    style.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    style.visuals.widgets.inactive.bg_fill = PANEL_SOFT;
    style.visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    style.visuals.widgets.hovered.bg_fill = PANEL;
    style.visuals.widgets.hovered.fg_stroke = Stroke::new(1.5_f32, TEXT);
    style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ACCENT_SOFT);
    style.visuals.widgets.active.bg_fill = ACCENT_SOFT;
    style.visuals.widgets.active.fg_stroke = Stroke::new(1.5_f32, ACCENT);
    style.visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT);
    style.visuals.widgets.open.bg_fill = PANEL;
    style.visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, TEXT);
    style.visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, BORDER);
    style.visuals.slider_trailing_fill = true;
    style.visuals.hyperlink_color = ACCENT;
    style.visuals.override_text_color = Some(TEXT);
    style.spacing.item_spacing = Vec2::new(8.0, 8.0);
    style.spacing.button_padding = Vec2::new(14.0, 8.0);
    style.spacing.window_margin = Margin::same(12);
    style.spacing.interact_size.y = 26.0;
    style.text_styles = {
        let mut ts: std::collections::BTreeMap<egui::TextStyle, FontId> =
            std::collections::BTreeMap::new();
        ts.insert(
            egui::TextStyle::Heading,
            FontId::new(20.0, FontFamily::Proportional),
        );
        ts.insert(
            egui::TextStyle::Body,
            FontId::new(14.0, FontFamily::Proportional),
        );
        ts.insert(
            egui::TextStyle::Button,
            FontId::new(14.0, FontFamily::Proportional),
        );
        ts.insert(
            egui::TextStyle::Small,
            FontId::new(12.0, FontFamily::Proportional),
        );
        ts.insert(
            egui::TextStyle::Monospace,
            FontId::new(13.0, FontFamily::Monospace),
        );
        ts
    };
    ctx.set_style(style);
}

/// 系统中文字体的候选路径（按优先级排列）。
pub const CJK_CANDIDATES: &[&str] = &[
    "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/opentype/source-han-sans/SourceHanSansSC-Regular.otf",
    "/usr/share/fonts/opentype/source-han-sans/SourceHanSansSC-Medium.otf",
    "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
    "/usr/share/fonts/wenquanyi/wqy-microhei/wqy-microhei.ttc",
    "/usr/share/fonts/wenquanyi/wqy-zenhei/wqy-zenhei.ttc",
    "/usr/share/fonts/adobe-source-han-sans-cn/SourceHanSansCN-Regular.otf",
    "/usr/share/fonts/liberation/LiberationSans-Regular.ttf",
];

/// 查找系统中第一个存在的中文字体文件。
pub fn find_cjk_font() -> Option<&'static std::path::Path> {
    CJK_CANDIDATES
        .iter()
        .map(std::path::Path::new)
        .find(|p| p.exists())
}

/// 将系统中文字体挂载到 egui 的 Proportional 与 Monospace 家族，
/// 保证中文界面正常渲染。
pub fn load_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    if let Some(path) = find_cjk_font().and_then(|p| std::fs::read(p).ok()) {
        fonts
            .font_data
            .insert("cjk".to_string(), FontData::from_owned(path).into());
        for family in [FontFamily::Proportional, FontFamily::Monospace] {
            fonts
                .families
                .entry(family)
                .or_default()
                .push("cjk".to_string());
        }
    }
    ctx.set_fonts(fonts);
}

/// 以动画时长向目标值缓动（egui 内部插值），用于勾选框/展开/高亮等过渡。
pub fn anim(ctx: &egui::Context, id: egui::Id, target: f32, dur: f32) -> f32 {
    ctx.animate_value_with_time(id, target, dur)
}

/// 平滑缓动函数（smoothstep），配合动画值获得丝滑收尾。
pub fn ease(t: f32) -> f32 {
    if t <= 0.0 {
        0.0
    } else if t >= 1.0 {
        1.0
    } else {
        t * t * (3.0 - 2.0 * t)
    }
}

/// 旋转圆弧加载动画（时间驱动相位，环形轨道 + 高亮弧段）。
pub fn spinner(ui: &mut egui::Ui, radius: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(radius * 2.0 + 4.0), egui::Sense::hover());
    let center = rect.center();
    let painter = ui.painter();
    let t = ui.input(|i| i.time as f32) * 3.0;
    painter.circle_stroke(center, radius, Stroke::new(2.0_f32, BORDER));
    let start = t * std::f32::consts::TAU;
    let len = 2.2;
    let n = 24;
    let points: Vec<egui::Pos2> = (0..=n)
        .map(|i| {
            let a = start + len * i as f32 / n as f32;
            center + Vec2::angled(a) * radius
        })
        .collect();
    painter.add(egui::Shape::line(points, Stroke::new(2.5_f32, color)));
}

/// 圆角小标签徽章（半透明底色 + 圆角文字）。
pub fn tag(ui: &mut egui::Ui, text: &str, color: Color32) {
    let painter = ui.painter();
    let font = FontId::proportional(11.0);
    let galley = painter.layout_no_wrap(text.to_string(), font, color);
    let pad = Vec2::new(7.0, 3.0);
    let rect = egui::Rect::from_min_size(ui.cursor().min, galley.size() + pad * 2.0);
    painter.rect_filled(rect, CornerRadius::same(6), color.gamma_multiply(0.22));
    painter.galley(rect.min + pad, galley, color);
    ui.advance_cursor_after_rect(rect);
}

/// 在矩形内绘制水平渐变（从 `from` 到 `to`，按 32 段插值）。
///
/// 用于进度条与主按钮的渐变填充。
pub fn gradient_fill(painter: &egui::Painter, rect: egui::Rect, from: Color32, to: Color32) {
    const SEGS: usize = 32;
    for i in 0..SEGS {
        let t0 = i as f32 / SEGS as f32;
        let t1 = (i + 1) as f32 / SEGS as f32;
        let x0 = rect.min.x + rect.width() * t0;
        let x1 = rect.min.x + rect.width() * t1;
        let color = Color32::from_rgba_unmultiplied(
            (from.r() as f32 * (1.0 - t0) + to.r() as f32 * t0) as u8,
            (from.g() as f32 * (1.0 - t0) + to.g() as f32 * t0) as u8,
            (from.b() as f32 * (1.0 - t0) + to.b() as f32 * t0) as u8,
            255,
        );
        painter.rect_filled(
            egui::Rect::from_min_max(egui::pos2(x0, rect.min.y), egui::pos2(x1, rect.max.y)),
            CornerRadius::same(1),
            color,
        );
    }
}

/// 主操作按钮（渐变底 + 亮色文字 + 圆角描边），用于"安装所选内核"。
pub fn gradient_button(text: &str) -> egui::Button<'static> {
    egui::Button::new(
        RichText::new(text)
            .size(15.0)
            .color(Color32::from_rgb(0xf6, 0xf8, 0xfc))
            .strong(),
    )
    .min_size(Vec2::new(170.0, 40.0))
    .corner_radius(CornerRadius::same(10))
    .fill(ACCENT_SOFT)
    .stroke(Stroke::new(1.0_f32, ACCENT.gamma_multiply(0.7)))
}

/// 面板小节标题。
pub fn heading(ui: &mut egui::Ui, text: &str, size: f32, color: Color32) {
    ui.label(RichText::new(text).size(size).color(color).strong());
}

/// 标题下方的流光装饰线（蓝紫渐变来回扫动）。
pub fn accent_line(ui: &mut egui::Ui, width: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 2.0), egui::Sense::hover());
    let painter = ui.painter();
    let t = ui.input(|i| i.time as f32) * 0.9;
    let phase = t % 1.0;
    let g = 1.0 - (phase - 0.5).abs() * 2.0;
    let g = g.clamp(0.0, 1.0);
    let color = egui::Color32::from_rgba_unmultiplied(
        (ACCENT.r() as f32 * (1.0 - g) + VIOLET.r() as f32 * g) as u8,
        (ACCENT.g() as f32 * (1.0 - g) + VIOLET.g() as f32 * g) as u8,
        (ACCENT.b() as f32 * (1.0 - g) + VIOLET.b() as f32 * g) as u8,
        255,
    );
    painter.rect_filled(rect, CornerRadius::same(2), color);
}
