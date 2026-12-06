// 视口骨骼外观参数控件（视口弹窗与偏好设置共用）

use crate::config::settings::EditorConfig;
use eframe::egui;

//绘制骨骼粗细、关节大小、不透明度、填充度与暗边控件，任一参数变动时返回 true
pub fn bone_style_controls(ui: &mut egui::Ui, cfg: &mut EditorConfig) -> bool {
    let lang = cfg.language;
    let mut changed = false;
    changed |= percent_slider(ui, &mut cfg.bone_width_scale, 0.5..=2.0, lang.text("骨骼粗细", "Bone Width"));
    changed |= percent_slider(ui, &mut cfg.bone_joint_scale, 0.5..=2.0, lang.text("关节大小", "Joint Size"));
    changed |= percent_slider(ui, &mut cfg.bone_alpha, 0.15..=1.0, lang.text("骨骼不透明度", "Bone Opacity"));
    changed |= percent_slider(ui, &mut cfg.bone_fill_alpha, 0.0..=0.85, lang.text("骨身填充度", "Body Fill"));
    changed |= ui
        .checkbox(
            &mut cfg.bone_contrast_outline,
            lang.text("高对比暗色外边（浅色图像上防融合）", "High-Contrast Dark Rim"),
        )
        .changed();
    changed
}

//以百分比显示并编辑 0~1 区间系数
fn percent_slider(ui: &mut egui::Ui, value: &mut f32, range: std::ops::RangeInclusive<f32>, label: &str) -> bool {
    let (lo, hi) = (*range.start(), *range.end());
    let mut pct = (*value * 100.0).round();
    let resp = ui.add(egui::Slider::new(&mut pct, lo * 100.0..=hi * 100.0).suffix("%").text(label));
    if resp.changed() {
        *value = (pct / 100.0).clamp(lo, hi);
    }
    resp.changed()
}
