//按最终绘制顺序查找角色局部坐标下的可见插槽。
use crate::{RenderVertex, SkeletonData, SkeletonInstance, TextureAsset};

//共享渲染缓冲，不为游戏中的点选重新求解骨架或重建网格。
pub fn pick_slots(data: &SkeletonData, pose: &SkeletonInstance, x: f32, y: f32, out: &mut [u32]) -> usize {
    if !x.is_finite() || !y.is_finite() { return 0; }
    let mut found = 0;
    for &slot in pose.draw_order.iter().rev() {
        let Some(&[first, count]) = pose.render_slot_ranges.get(slot) else { continue };
        if count == 0 { continue; }
        let cmd = pose.commands.partition_point(|c| c.index_offset <= first);
        let texture_id = pose.commands[cmd - 1].texture_id;
        let page = pose.wardrobe.pages.get(&texture_id).or_else(|| data.textures.iter().find(|t| t.id == texture_id));
        let hit = pose.indices[first as usize..(first + count) as usize].chunks_exact(3).any(|tri| {
            let at = |i: usize| pose.vertices[tri[i] as usize];
            triangle_hit(at(0), at(1), at(2), x, y, page)
        });
        if hit {
            if let Some(i) = out.get_mut(found) { *i = slot as u32; }
            found += 1;
        }
    }
    found
}

//重心坐标同时适用于镜像、网格变形和裁剪所生成的新三角形。
fn triangle_hit(a: RenderVertex, b: RenderVertex, c: RenderVertex, x: f32, y: f32, page: Option<&TextureAsset>) -> bool {
    if x < a.x.min(b.x).min(c.x) || x > a.x.max(b.x).max(c.x)
        || y < a.y.min(b.y).min(c.y) || y > a.y.max(b.y).max(c.y) { return false; }
    let Some([w0, w1, w2]) = crate::math::barycentric_2d_strict(
        crate::Vec2::new(x, y),
        crate::Vec2::new(a.x, a.y),
        crate::Vec2::new(b.x, b.y),
        crate::Vec2::new(c.x, c.y),
        f32::MIN_POSITIVE,
        1e-5,
    ) else {
        return false;
    };
    let Some(page) = page else { return true };
    let Some(edges) = &page.pick_alpha_edges else { return true };
    let texel = |uv: f32, size: u32| ((uv.clamp(0.0, 1.0)*size as f32) as u32).min(size-1);
    let col = texel(w0*a.u+w1*b.u+w2*c.u, page.width);
    let row = texel(w0*a.v+w1*b.v+w2*c.v, page.height);
    edges.partition_point(|&start| start <= row*page.width+col) % 2 == 1
}
