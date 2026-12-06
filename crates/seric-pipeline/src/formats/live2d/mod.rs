// Live2D Cubism (.model3.json + .moc3 + .motion3.json) 纯 Rust 导入器入口

pub mod convert;
pub mod eval;
pub mod moc3;
pub mod model3;
pub mod motion3;

#[cfg(test)]
mod tests;

pub use convert::Live2DImportReport;

use std::path::{Path, PathBuf};

// 将 .model3.json 或 .moc3 解析为 Seric 骨架与待复制贴图清单
pub fn import_live2d_to_skeleton(
    input_path: &Path,
) -> Result<(Live2DImportReport, Vec<(String, PathBuf)>), String> {
    let bundle = model3::load_model3_bundle(input_path)?;
    let moc_bytes = std::fs::read(&bundle.moc_path)
        .map_err(|e| format!("读取 moc3 文件 {} 失败: {e}", bundle.moc_path.display()))?;
    let model = moc3::parse_moc3(&moc_bytes)?;
    convert::convert_moc3_to_skeleton(&model, &bundle)
}

// 将 Live2D 模型打包为可迁移的 Seric 工程包（.sericproj）并预编译 runtime/skeleton.srb
pub fn import_live2d_to_package(
    input_path: &Path,
    out_pkg_dir: &Path,
    display_title: Option<&str>,
) -> Result<Live2DImportReport, String> {
    let (mut report, copy_files) = import_live2d_to_skeleton(input_path)?;
    if let Some(title) = display_title.filter(|t| !t.trim().is_empty()) {
        report.skeleton.name = title.trim().to_string();
    }

    crate::project_package::publish(out_pkg_dir, |dir| {
        let assets = dir.join("assets");
        std::fs::create_dir(&assets).map_err(|e| format!("创建贴图目录失败：{e}"))?;
        for (name, source) in &copy_files {
            std::fs::copy(source, assets.join(name))
                .map_err(|e| format!("复制贴图 {} 失败：{e}", source.display()))?;
        }
        crate::project_package::write_import(
            dir,
            &report.skeleton,
            &format!("Live2D Cubism moc3 v{}", report.moc_version),
        )
    })?;

    Ok(report)
}
