//角色原画按图集保存，编译时分离为独立附件，编辑和导出时使用原始透明通道。
use std::path::Path;

//四个坐标依次是左、上、右、下，右边和下边不包含在内。表情帧使用相同的取景框。
pub fn pack(output: &Path) {
    println!("cargo:rerun-if-changed=assets/characters/parts.rs");
    sheet(output, "frost", &[
        ("demo_head", 5, 90, 436, 442),
        ("demo_torso", 466, 33, 748, 492),
        ("demo_pelvis", 781, 126, 1170, 448),
        ("demo_cape", 1257, 4, 1471, 514),
        ("demo_thigh", 851, 532, 1058, 984),
    ]);
    sheet(output, "frost_detail", &[
        ("demo_blink", 5, 90, 436, 442),
        ("demo_plume", 506, 12, 682, 503),
        ("demo_tassel", 894, 21, 1016, 504),
        ("demo_cape_crimson", 1229, 4, 1468, 514),
        ("demo_hand", 120, 635, 315, 903),
        ("demo_boot", 805, 640, 1116, 904),
        ("demo_shin", 1257, 522, 1428, 1002),
    ]);
    sheet(output, "courier", &[
        ("ik_head", 5, 40, 433, 418),
        ("ik_torso", 439, 37, 754, 452),
        ("ik_scarf_tail", 1261, 4, 1429, 509),
    ]);
    sheet(output, "courier_detail", &[
        ("ik_blink", 5, 40, 433, 418),
        ("ik_bag", 444, 117, 757, 414),
        ("ik_plane", 810, 163, 1136, 326),
        ("ik_feather", 1282, 31, 1396, 471),
        ("ik_hand", 99, 626, 327, 880),
        ("ik_shoe", 775, 615, 1135, 898),
    ]);
    sheet(output, "garnet", &[
        ("pro_crown_hat", 44, 151, 357, 359),
        ("pro_orrery", 25, 499, 379, 861),
    ]);
    sheet(output, "festival", &[
        ("soft_ribbon", 2, 74, 1534, 421),
        ("blank_mascot", 2, 512, 418, 906),
        ("blank_body", 2, 1032, 418, 1293),
        ("blank_head", 430, 1032, 762, 1292),
        ("portrait_koi", 419, 527, 1185, 915),
        ("pro_star", 1191, 478, 1534, 931),
    ]);
    sheet(output, "joints", &[
        ("demo_arm_up", 70, 25, 325, 470),
        ("demo_arm_lo", 509, 21, 649, 476),
        ("demo_far_arm", 890, 36, 1033, 466),
        ("demo_far_thigh", 1258, 20, 1425, 472),
    ]);
    sheet(output, "flight", &[
        ("ik_leg_l", 83, 30, 265, 985),
        ("ik_leg_r", 375, 30, 557, 985),
        ("ik_sleeve_l", 662, 30, 844, 985),
        ("ik_sleeve_r", 950, 30, 1132, 985),
        ("ik_pelvis", 1167, 390, 1527, 660),
    ]);
    sheet(output, "dancer", &[
        ("portrait_art", 0, 0, 1024, 1536),
        ("portrait_head", 291, 0, 690, 226),
    ]);
    sheet(output, "dancer_blink", &[
        ("portrait_blink", 438, 96, 571, 165),
    ]);
    sheet(output, "mage", &[
        ("pro_art", 0, 0, 1024, 1536),
        ("pro_head", 228, 0, 523, 234),
    ]);
    sheet(output, "mage_blink", &[
        ("pro_blink", 316, 112, 434, 175),
    ]);
    sheet(output, "mage_crimson", &[
        ("pro_crimson", 0, 0, 1024, 1536),
    ]);
    //保留原有的刀光、光环和拖尾特效。
    for name in ["demo_halo", "demo_sword", "demo_sword_crimson", "demo_slash_arc", "trail_slash_tex"] {
        let path = format!("assets/templates/{name}.png");
        println!("cargo:rerun-if-changed={path}");
        std::fs::copy(&path, output.join(format!("{name}.png")))
            .unwrap_or_else(|err| panic!("无法打包 {path}：{err}"));
    }
}

//按原画像素坐标提取透明分件，整幅立绘直接保留源文件。
fn sheet(dir: &Path, id: &str, parts: &[(&str, u32, u32, u32, u32)]) {
    let path = format!("assets/characters/{id}.png");
    println!("cargo:rerun-if-changed={path}");
    let atlas = image::open(&path).unwrap_or_else(|err| panic!("无法读取 {path}：{err}")).into_rgba8();
    for &(name, x0, y0, x1, y1) in parts {
        let dst = dir.join(format!("{name}.png"));
        if (x0, y0, x1, y1) == (0, 0, atlas.width(), atlas.height()) {
            std::fs::copy(&path, dst).unwrap_or_else(|err| panic!("无法打包 {path}：{err}"));
            //立绘每格 16 像素。编译时剔除空白区域，避免透明网格挡住选取。
            let mut coverage = vec![0u8; (x1 / 16 * (y1 / 16)) as usize];
            for (x, y, px) in atlas.enumerate_pixels() {
                if px[3] != 0 {
                    coverage[((y / 16) * (x1 / 16) + x / 16) as usize] = 1;
                }
            }
            std::fs::write(dir.join(format!("{name}.mask")), coverage)
                .unwrap_or_else(|err| panic!("无法生成 {name} 的网格范围：{err}"));
        } else {
            image::imageops::crop_imm(&atlas, x0, y0, x1 - x0, y1 - y0).to_image().save(dst)
                .unwrap_or_else(|err| panic!("无法写入角色分件 {name}：{err}"));
        }
    }
}
