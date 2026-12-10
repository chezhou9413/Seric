#![windows_subsystem = "windows"]
// 丝线 Seric 可视化编辑器入口（六层模块化架构：config / app / plugins / tutorial / ui / pages）

mod app;
mod config;
mod pages;
mod platform;
mod plugins;
mod tutorial;
mod ui;

use app::SericApp;
use eframe::egui;
use ui::theme;

fn main() -> eframe::Result<()> {
    let startup_path = std::env::args().nth(1).map(std::path::PathBuf::from);
    // 不在隐藏建窗阶段叠加 with_maximized(true)：Windows 下 egui-winit 会在建窗后立即按 inner_size 调
    // request_inner_size，导致窗口保留 WS_MAXIMIZE 标志却被缩到 1280x760；改为首帧显示后由壳层触发最大化。
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1280.0, 760.0])
        .with_min_inner_size([840.0, 520.0])
        .with_maximized(false)
        .with_active(true)
        .with_title("丝线 · Seric 2D 动效编辑器");
    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        centered: true,
        persist_window: false,
        ..Default::default()
    };

    eframe::run_native(
        "Seric Editor",
        options,
        Box::new(move |cc| {
            setup_international_fonts(&cc.egui_ctx);
            theme::apply_default_theme(&cc.egui_ctx);
            Ok(Box::new(SericApp::new_with_startup(
                &cc.egui_ctx,
                startup_path,
            )))
        }),
    )
}

// 加载系统多语种字体回退链（覆盖简中 / 繁中 / 日文 / 韩文 / 拉丁与西里尔字符，适配全球语言包）
fn setup_international_fonts(ctx: &egui::Context) {
    #[cfg(windows)]
    let candidates = [
        ("seric_cjk_sc", &[r"C:\Windows\Fonts\msyh.ttc", r"C:\Windows\Fonts\msyh.ttf", r"C:\Windows\Fonts\simhei.ttf"][..]),
        ("seric_cjk_tc", &[r"C:\Windows\Fonts\msjh.ttc", r"C:\Windows\Fonts\msjh.ttf"][..]),
        ("seric_jp", &[r"C:\Windows\Fonts\YuGothR.ttc", r"C:\Windows\Fonts\meiryo.ttc"][..]),
        ("seric_kr", &[r"C:\Windows\Fonts\malgun.ttf"][..]),
    ];
    #[cfg(target_os = "macos")]
    let candidates = [
        ("seric_cjk", &["/System/Library/Fonts/PingFang.ttc", "/System/Library/Fonts/Supplemental/Songti.ttc", "/System/Library/Fonts/STHeiti Medium.ttc"][..]),
        ("seric_jp", &["/System/Library/Fonts/ヒラギノ角ゴシック W3.ttc"][..]),
        ("seric_kr", &["/System/Library/Fonts/AppleSDGothicNeo.ttc"][..]),
    ];
    #[cfg(not(any(windows, target_os = "macos")))]
    let candidates = [
        ("seric_cjk", &["/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc", "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc", "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc", "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc"][..]),
    ];

    let mut fonts = egui::FontDefinitions::default();
    let mut loaded_names: Vec<String> = Vec::new();
    for (name, paths) in candidates {
        if let Some(bytes) = paths.iter().find_map(|p| std::fs::read(p).ok()) {
            fonts
                .font_data
                .insert(name.to_owned(), egui::FontData::from_owned(bytes).into());
            loaded_names.push(name.to_owned());
        }
    }
    if loaded_names.is_empty() {
        return;
    }

    if let Some(list) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
        for (i, name) in loaded_names.iter().enumerate() {
            list.insert(i, name.clone());
        }
    }
    if let Some(list) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
        for name in &loaded_names {
            list.push(name.clone());
        }
    }
    ctx.set_fonts(fonts);
}

//主窗口和独立偏好窗口共用一次解码的图标。
pub fn load_app_icon() -> Option<std::sync::Arc<egui::IconData>> {
    use std::sync::{Arc, OnceLock};
    static ICON: OnceLock<Option<Arc<egui::IconData>>> = OnceLock::new();
    ICON.get_or_init(|| {
        let image = image::load_from_memory(include_bytes!("../../../assets/seric_icon.png")).ok()?.to_rgba8();
        let (width, height) = image.dimensions();
        Some(Arc::new(egui::IconData { rgba: image.into_raw(), width, height }))
    }).clone()
}
