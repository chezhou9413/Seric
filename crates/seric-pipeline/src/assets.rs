use seric_core::{SkeletonData, TextureAsset};
use std::collections::HashSet;
use std::fs;
use std::path::Path;

//将工程中的相对媒体路径转换为当前工程或解包缓存下的路径。
pub fn resolve_relative_assets(data: &mut SkeletonData, base: &Path) {
    for path in data.textures.iter_mut().map(|texture| &mut texture.path)
        .chain(data.audio_tracks.iter_mut().map(|clip| &mut clip.path))
    {
        if !path.is_empty() && Path::new(path).is_relative() {
            *path = base.join(&*path).to_string_lossy().into_owned();
        }
    }
}

//工程另存和格式导出都先确认全部源贴图，再复制并改写交付目录内的相对路径。
pub fn copy_project_textures(
    assets: &mut [TextureAsset],
    output: &Path,
    prefix: &str,
) -> Result<usize, String> {
    let mut ids = HashSet::new();
    let mut copies = Vec::with_capacity(assets.len());
    for tex in assets.iter() {
        if !ids.insert(tex.id) {
            return Err(format!("纹理 ID 重复：{}", tex.id));
        }
        let source = Path::new(&tex.path);
        let source = fs::canonicalize(source)
            .map_err(|e| format!("无法读取贴图 {}（{}）：{e}", tex.name, source.display()))?;
        if !source.is_file() {
            return Err(format!("贴图路径不是文件：{}", source.display()));
        }
        let basename = source
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or_else(|| format!("纹理文件名无效：{}", source.display()))?;
        let id = format!("{}_", tex.id);
        let name = format!("{id}{}", basename.strip_prefix(&id).unwrap_or(basename));
        copies.push((source, output.join(&name), name));
    }
    let sources: HashSet<_> = copies.iter().map(|(src, _, _)| src).collect();
    for (source, destination, _) in &copies {
        if let Ok(existing) = fs::canonicalize(destination)
            && &existing != source
            && sources.contains(&existing)
        {
            return Err(format!("输出会覆盖另一张源贴图：{}", destination.display()));
        }
    }
    for (tex, (source, destination, name)) in assets.iter_mut().zip(copies) {
        copy_distinct(&source, &destination)?;
        tex.path = if prefix.is_empty() {
            name
        } else {
            format!("{prefix}/{name}")
        };
    }
    Ok(assets.len())
}

//另存回原目录时保留已存在的同一文件。
pub(crate) fn copy_distinct(source: &Path, dest: &Path) -> Result<(), String> {
    let origin =
        fs::canonicalize(source).map_err(|e| format!("读取 {} 失败：{e}", source.display()))?;
    if fs::canonicalize(dest).is_ok_and(|current| current == origin) {
        return Ok(());
    }
    crate::atomic_file::replace_file(dest, |output| {
        std::io::copy(&mut fs::File::open(&origin)?, output).map(|_| ())
    })
    .map_err(|e| {
        format!(
            "从 {} 复制到 {} 失败：{e}",
            source.display(),
            dest.display()
        )
    })
}

//将骨架引用的贴图和音频一同复制到工程包，重开后能在新位置找到资源。
pub fn copy_project_assets(skeleton: &mut seric_core::SkeletonData, output: &Path, prefix: &str) -> Result<usize, String> {
    fs::create_dir_all(output).map_err(|e| format!("创建资源目录 {} 失败：{e}", output.display()))?;
    let count = copy_project_textures(&mut skeleton.textures, output, prefix)?;
    for (index, clip) in skeleton.audio_tracks.iter_mut().enumerate() {
        let path = Path::new(&clip.path);
        let base = path.file_name().and_then(|s| s.to_str()).ok_or_else(|| format!("音轨「{}」缺少有效文件名", clip.name))?;
        let id = format!("audio_{index}_");
        let name = format!("{id}{}", base.strip_prefix(&id).unwrap_or(base));
        copy_distinct(path, &output.join(&name))?;
        clip.path = if prefix.is_empty() { name } else { format!("{prefix}/{name}") };
    }
    Ok(count)
}
