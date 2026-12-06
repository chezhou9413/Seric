// RGBA 图像像素反预乘与非透明包围盒计算辅助函数

// 将预乘 Alpha 像素还原为直通 Alpha 像素
#[inline]
pub(crate) fn unpremultiply_rgba(r: u8, g: u8, b: u8, a: u8) -> [u8; 4] {
    if a == 0 || a == 255 {
        return [r, g, b, a];
    }
    let a32 = a as u32;
    [
        ((r as u32 * 255 + a32 / 2) / a32).min(255) as u8,
        ((g as u32 * 255 + a32 / 2) / a32).min(255) as u8,
        ((b as u32 * 255 + a32 / 2) / a32).min(255) as u8,
        a,
    ]
}

// 查找 RGBA8 图像中 Alpha >= alpha_min 的最小像素包围盒 (min_x, min_y, max_x, max_y)
pub(crate) fn find_rgba_opaque_bounds(
    w: u32,
    h: u32,
    rgba: &[u8],
    alpha_min: u8,
) -> Option<(u32, u32, u32, u32)> {
    if w == 0 || h == 0 || rgba.len() < (w as usize) * (h as usize) * 4 {
        return None;
    }
    let mut min_x = w;
    let mut min_y = h;
    let mut max_x = 0u32;
    let mut max_y = 0u32;
    let mut found = false;

    for y in 0..h {
        let row = (y as usize) * (w as usize) * 4;
        for x in 0..w {
            if rgba[row + (x as usize) * 4 + 3] >= alpha_min {
                found = true;
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
        }
    }
    found.then_some((min_x, min_y, max_x, max_y))
}
