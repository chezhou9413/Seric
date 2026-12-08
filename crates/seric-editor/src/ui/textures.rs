// 本地 PNG 贴图解码与 sRGB 预乘像素缓存（供 OpenGL 视口着色器直接上传，消除半透明白边）

use seric_core::TextureAsset;
use std::collections::HashMap;
use std::sync::Arc;

// 供 OpenGL 视口着色器直接上传的 sRGB 预乘 RGBA8 像素数据
pub type PmaTextureData = Arc<(u32, u32, Vec<u8>)>;

#[derive(Clone, Default)]
pub struct TextureRegistry {
    pma_pixels: Arc<HashMap<u32, PmaTextureData>>,
    opaque_uv_bounds: HashMap<u32, [f32; 4]>,
    generation: u64,
    paths: HashMap<u32, String>,
}

impl TextureRegistry {
    // 从磁盘读取 PNG 并按标准 sRGB 预乘缓存 RGBA8 像素，同时统计非透明有效 UV 范围，返回图片尺寸
    pub fn load_png(
        &mut self,
        id: u32,
        path: &str,
    ) -> Result<(u32, u32), String> {
        let img = image::open(path).map_err(|e| format!("读取贴图 '{path}' 失败: {e}"))?;
        let rgba = img.into_rgba8();
        let (w, h) = rgba.dimensions();
        let mut pma_bytes = rgba.into_raw();
        let mut min_x = w;
        let mut min_y = h;
        let mut max_x = 0u32;
        let mut max_y = 0u32;
        for (idx, pixel) in pma_bytes.chunks_exact_mut(4).enumerate() {
            let a = pixel[3];
            if a >= 12 {
                let x = (idx as u32) % w.max(1);
                let y = (idx as u32) / w.max(1);
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
            let alpha = u16::from(a);
            for channel in &mut pixel[..3] { *channel = ((u16::from(*channel) * alpha + 127) / 255) as u8; }
        }
        let uv_bounds = if min_x <= max_x && min_y <= max_y && w > 0 && h > 0 {
            [
                min_x as f32 / w as f32,
                min_y as f32 / h as f32,
                (max_x + 1) as f32 / w as f32,
                (max_y + 1) as f32 / h as f32,
            ]
        } else {
            [0.0, 0.0, 1.0, 1.0]
        };
        self.paths.insert(id, path.to_owned());
        self.opaque_uv_bounds.insert(id, uv_bounds);
        Arc::make_mut(&mut self.pma_pixels).insert(id, Arc::new((w, h, pma_bytes)));
        self.generation = next_generation();
        Ok((w, h))
    }

    // 同步骨架里登记的全部外部贴图（工程重载时自动补加载）
    pub fn sync_from_skeleton(&mut self, assets: &[TextureAsset]) -> Vec<String> {
        let mut errors = Vec::new();
        let previous = self.paths.len();
        let paths: HashMap<_, _> = assets.iter().map(|asset| (asset.id, asset.path.as_str())).collect();
        self.paths.retain(|id, path| paths.get(id) == Some(&path.as_str()));
        if previous != self.paths.len() {
            self.opaque_uv_bounds.retain(|id, _| self.paths.contains_key(id));
            Arc::make_mut(&mut self.pma_pixels).retain(|id, _| self.paths.contains_key(id));
            self.generation = next_generation();
        }
        for asset in assets {
            if self.pma_pixels.contains_key(&asset.id) {
                continue;
            }
            if let Err(err) = self.load_png(asset.id, &asset.path) {
                errors.push(err);
            }
        }
        errors
    }

    // 获取当前纹理代次，供 OpenGL 视口渲染器判断何时重新上传纹理
    pub fn generation(&self) -> u64 {
        self.generation
    }

    // 克隆当前全部预乘贴图的轻量引用列表
    pub fn snapshot_pma(&self) -> Arc<HashMap<u32, PmaTextureData>> {
        Arc::clone(&self.pma_pixels)
    }

    // 按贴图 ID 读取缓存的预乘 RGBA8 像素（供网格自动适应贴图 Alpha 轮廓使用）
    pub fn get_pixels(&self, id: u32) -> Option<&PmaTextureData> {
        self.pma_pixels.get(&id)
    }

    // 采样贴图指定 UV 坐标处的 Alpha 通道值（用于跳过透明区域的精准像素级点选与悬停）
    pub fn sample_alpha(&self, id: u32, u: f32, v: f32) -> Option<u8> {
        let data = self.pma_pixels.get(&id)?;
        let (w, h, bytes) = data.as_ref();
        if *w == 0 || *h == 0 || bytes.len() < (*w as usize) * (*h as usize) * 4 {
            return None;
        }
        if !(0.0..=1.0).contains(&u) || !(0.0..=1.0).contains(&v) {
            return Some(0);
        }
        let px = ((u * *w as f32).floor() as i64).clamp(0, *w as i64 - 1) as usize;
        let py = ((v * *h as f32).floor() as i64).clamp(0, *h as i64 - 1) as usize;
        Some(bytes[(py * (*w as usize) + px) * 4 + 3])
    }

    // 获取贴图非透明像素紧致 UV 包围盒 [u_min, v_min, u_max, v_max]
    pub fn opaque_uv_bounds(&self, id: u32) -> Option<[f32; 4]> {
        self.opaque_uv_bounds.get(&id).copied()
    }

    // 清空缓存（切换工程时释放旧纹理）
    pub fn clear(&mut self) {
        self.paths.clear();
        self.opaque_uv_bounds.clear();
        self.pma_pixels = Arc::default();
        self.generation = next_generation();
    }
}

//跨文档标记纹理变化，恢复教程前的缓存时也能识别。
fn next_generation() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}
