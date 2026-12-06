// Live2D 纯 Rust 导入器单元测试（合成二进制 .moc3 + .model3.json + .motion3.json 端到端验证）

use super::{import_live2d_to_package, moc3::parse_moc3, motion3::parse_motion3_str};
use seric_core::{Attachment, BlendMode, Constraint};

struct MocBuilder {
    buf: Vec<u8>,
    big_endian: bool,
}

impl MocBuilder {
    fn new(version: u8, big_endian: bool) -> Self {
        let mut buf = vec![0u8; 0x800];
        buf[0..4].copy_from_slice(b"MOC3");
        buf[4] = version;
        buf[5] = if big_endian { 1 } else { 0 };
        Self { buf, big_endian }
    }

    fn align4(&mut self) {
        while !self.buf.len().is_multiple_of(4) {
            self.buf.push(0);
        }
    }

    fn put_u32_at(&mut self, off: usize, v: u32) {
        let b = if self.big_endian { v.to_be_bytes() } else { v.to_le_bytes() };
        self.buf[off..off + 4].copy_from_slice(&b);
    }

    fn push_u32s(&mut self, vals: &[u32]) -> u32 {
        self.align4();
        let off = self.buf.len() as u32;
        for &v in vals {
            let b = if self.big_endian { v.to_be_bytes() } else { v.to_le_bytes() };
            self.buf.extend_from_slice(&b);
        }
        off
    }

    fn push_i32s(&mut self, vals: &[i32]) -> u32 {
        self.align4();
        let off = self.buf.len() as u32;
        for &v in vals {
            let b = if self.big_endian { v.to_be_bytes() } else { v.to_le_bytes() };
            self.buf.extend_from_slice(&b);
        }
        off
    }

    fn push_f32s(&mut self, vals: &[f32]) -> u32 {
        self.align4();
        let off = self.buf.len() as u32;
        for &v in vals {
            let b = if self.big_endian { v.to_be_bytes() } else { v.to_le_bytes() };
            self.buf.extend_from_slice(&b);
        }
        off
    }

    fn push_u16s(&mut self, vals: &[u16]) -> u32 {
        self.align4();
        let off = self.buf.len() as u32;
        for &v in vals {
            let b = if self.big_endian { v.to_be_bytes() } else { v.to_le_bytes() };
            self.buf.extend_from_slice(&b);
        }
        off
    }

    fn push_u8s(&mut self, vals: &[u8]) -> u32 {
        self.align4();
        let off = self.buf.len() as u32;
        self.buf.extend_from_slice(vals);
        off
    }

    fn push_ids(&mut self, names: &[&str]) -> u32 {
        self.align4();
        let off = self.buf.len() as u32;
        for &name in names {
            let mut block = [0u8; 64];
            let bytes = name.as_bytes();
            let n = bytes.len().min(63);
            block[..n].copy_from_slice(&bytes[..n]);
            self.buf.extend_from_slice(&block);
        }
        off
    }
}

// 构造含旋转变形器层级、Warp 变形、遮罩、混合模式与双参数的合法二进制 .moc3 (v3.3)
fn build_synthetic_moc3(big_endian: bool) -> Vec<u8> {
    let mut b = MocBuilder::new(2, big_endian); // V3_03_00

    // CountInfoTable (23 u32s padded to 128 bytes)
    let mut counts = vec![0u32; 32];
    counts[0] = 2; // parts: PartBody, PartEye
    counts[1] = 3; // deformers: RotRoot(0), RotHead(1), WarpEye(2)
    counts[2] = 1; // warpDeformers: WarpEye
    counts[3] = 2; // rotationDeformers: RotRoot, RotHead
    counts[4] = 2; // artMeshes: Iris(0, draw_order=200, masked by MaskEye), MaskEye(1, draw_order=100)
    counts[5] = 2; // parameters: ParamAngle, ParamSmile
    counts[6] = 2; // partKeyforms
    counts[7] = 2; // warpDeformerKeyforms (ParamSmile: 0, 1)
    counts[8] = 3; // rotationDeformerKeyforms (RotRoot:1, RotHead:2 for ParamAngle -30..30)
    counts[9] = 2; // artMeshKeyforms (1 each)
    counts[10] = 32; // keyformPositions floats: Warp kf0(8) + Warp kf1(8) + Iris(8) + MaskEye(8) = 32
    counts[11] = 2; // paramBindingIndices
    counts[12] = 2; // keyformBindings (kb0 -> pb0 ParamAngle, kb1 -> pb1 ParamSmile)
    counts[13] = 2; // paramBindings (pb0: 2 keys [-30, 30], pb1: 2 keys [0, 1])
    counts[14] = 4; // keys: [-30, 30, 0, 1]
    counts[15] = 16; // uvs floats (4 verts * 2 * 2 meshes)
    counts[16] = 12; // positionIndices (6 indices * 2 meshes)
    counts[17] = 1; // drawableMasks: [1] (MaskEye)
    let count_off = b.push_u32s(&counts);

    // CanvasInfo (64 bytes): ppu=1000, origin=(500,500), w=1000, h=1000, flags=0
    let canvas_off = b.push_f32s(&[1000.0, 500.0, 500.0, 1000.0, 1000.0]);
    b.buf.extend_from_slice(&[0u8; 44]);

    let mut sec = 0x40usize;
    let mut emit_sec = |builder: &mut MocBuilder, v: u32| {
        builder.put_u32_at(sec, v);
        sec += 4;
    };
    emit_sec(&mut b, count_off);
    emit_sec(&mut b, canvas_off);

    // Parts (8)
    let p_ids = b.push_ids(&["PartBody", "PartEye"]);
    let p_kfb = b.push_i32s(&[-1, -1]);
    let p_kfbeg = b.push_i32s(&[0, 1]);
    let p_kfcnt = b.push_i32s(&[1, 1]);
    let p_vis = b.push_u32s(&[1, 1]);
    let p_en = b.push_u32s(&[1, 1]);
    let p_par = b.push_i32s(&[-1, 0]);
    for v in [0, p_ids, p_kfb, p_kfbeg, p_kfcnt, p_vis, p_en, p_par] {
        emit_sec(&mut b, v);
    }

    // Deformers (9): 0=RotRoot(par=-1), 1=RotHead(par=0), 2=WarpEye(par=1)
    let d_ids = b.push_ids(&["RotRoot", "RotHead", "WarpEye"]);
    let d_kfb = b.push_i32s(&[-1, 0, 1]);
    let d_vis = b.push_u32s(&[1, 1, 1]);
    let d_en = b.push_u32s(&[1, 1, 1]);
    let d_pp = b.push_i32s(&[0, 0, 1]);
    let d_pd = b.push_i32s(&[-1, 0, 1]);
    let d_ty = b.push_u32s(&[1, 1, 0]);
    let d_sp = b.push_i32s(&[0, 1, 0]);
    for v in [0, d_ids, d_kfb, d_vis, d_en, d_pp, d_pd, d_ty, d_sp] {
        emit_sec(&mut b, v);
    }

    // WarpDeformers (6): 1x1 quad grid (4 verts)
    let wd_kfb = b.push_i32s(&[1]);
    let wd_kfbeg = b.push_i32s(&[0]);
    let wd_kfcnt = b.push_i32s(&[2]);
    let wd_vc = b.push_i32s(&[4]);
    let wd_rows = b.push_u32s(&[1]);
    let wd_cols = b.push_u32s(&[1]);
    for v in [wd_kfb, wd_kfbeg, wd_kfcnt, wd_vc, wd_rows, wd_cols] {
        emit_sec(&mut b, v);
    }

    // RotationDeformers (4): RotRoot(1 kf), RotHead(2 kfs bound to kb0)
    let rd_kfb = b.push_i32s(&[-1, 0]);
    let rd_kfbeg = b.push_i32s(&[0, 1]);
    let rd_kfcnt = b.push_i32s(&[1, 2]);
    let rd_base = b.push_f32s(&[0.0, 0.0]);
    for v in [rd_kfb, rd_kfbeg, rd_kfcnt, rd_base] {
        emit_sec(&mut b, v);
    }

    // ArtMeshes (20): 0=Iris(parDef=2 WarpEye, tex=0, Additive=1, mask=[1]), 1=MaskEye(parDef=1 RotHead, Normal=0)
    let am_ids = b.push_ids(&["Iris", "MaskEye"]);
    let am_kfb = b.push_i32s(&[-1, -1]);
    let am_kfbeg = b.push_i32s(&[0, 1]);
    let am_kfcnt = b.push_i32s(&[1, 1]);
    let am_vis = b.push_u32s(&[1, 1]);
    let am_en = b.push_u32s(&[1, 1]);
    let am_pp = b.push_i32s(&[1, 1]);
    let am_pd = b.push_i32s(&[2, 1]);
    let am_tex = b.push_u32s(&[0, 0]);
    let am_flags = b.push_u8s(&[1u8, 0u8]); // Iris: Additive(1), MaskEye: Normal(0)
    let am_vc = b.push_i32s(&[4, 4]);
    let am_uvb = b.push_i32s(&[0, 8]);
    let am_ib = b.push_i32s(&[0, 6]);
    let am_ic = b.push_i32s(&[6, 6]);
    let am_mb = b.push_i32s(&[0, 0]);
    let am_mc = b.push_i32s(&[1, 0]);
    for v in [
        0, 0, 0, 0, am_ids, am_kfb, am_kfbeg, am_kfcnt, am_vis, am_en, am_pp, am_pd, am_tex,
        am_flags, am_vc, am_uvb, am_ib, am_ic, am_mb, am_mc,
    ] {
        emit_sec(&mut b, v);
    }

    // Parameters (9): ParamAngle [-30..30] def=0, ParamSmile [0..1] def=0
    let pr_ids = b.push_ids(&["ParamAngle", "ParamSmile"]);
    let pr_max = b.push_f32s(&[30.0, 1.0]);
    let pr_min = b.push_f32s(&[-30.0, 0.0]);
    let pr_def = b.push_f32s(&[0.0, 0.0]);
    let pr_rep = b.push_u32s(&[0, 0]);
    let pr_dec = b.push_u32s(&[0, 0]);
    let pr_pbb = b.push_i32s(&[0, 1]);
    let pr_pbc = b.push_i32s(&[1, 1]);
    for v in [0, pr_ids, pr_max, pr_min, pr_def, pr_rep, pr_dec, pr_pbb, pr_pbc] {
        emit_sec(&mut b, v);
    }

    // PartKeyforms (1)
    let pkf_do = b.push_f32s(&[500.0, 500.0]);
    emit_sec(&mut b, pkf_do);

    // WarpDeformerKeyforms (2)
    let wkf_op = b.push_f32s(&[1.0, 1.0]);
    let wkf_pos = b.push_i32s(&[0, 8]);
    emit_sec(&mut b, wkf_op);
    emit_sec(&mut b, wkf_pos);

    // RotationDeformerKeyforms (7): kf0=RotRoot(sc=1), kf1=RotHead(-20°), kf2=RotHead(+20°)
    let rkf_op = b.push_f32s(&[1.0, 1.0, 1.0]);
    let rkf_ang = b.push_f32s(&[0.0, -20.0, 20.0]);
    let rkf_ox = b.push_f32s(&[0.0, 0.0, 0.0]);
    let rkf_oy = b.push_f32s(&[0.0, 0.1, 0.1]);
    let rkf_sc = b.push_f32s(&[1.0, 1.0, 1.0]);
    let rkf_rx = b.push_u32s(&[0, 0, 0]);
    let rkf_ry = b.push_u32s(&[0, 0, 0]);
    for v in [rkf_op, rkf_ang, rkf_ox, rkf_oy, rkf_sc, rkf_rx, rkf_ry] {
        emit_sec(&mut b, v);
    }

    // ArtMeshKeyforms (3): Iris(do=200, pos=16), MaskEye(do=100, pos=24)
    let mkf_op = b.push_f32s(&[1.0, 1.0]);
    let mkf_do = b.push_f32s(&[200.0, 100.0]);
    let mkf_pos = b.push_i32s(&[16, 24]);
    for v in [mkf_op, mkf_do, mkf_pos] {
        emit_sec(&mut b, v);
    }

    // KeyformPositions (32 floats)
    let kf_pos = b.push_f32s(&[
        // WarpEye kf0 (ParamSmile = 0): [-0.1..0.1] x [-0.1..0.1]
        -0.1, -0.1, 0.1, -0.1, -0.1, 0.1, 0.1, 0.1,
        // WarpEye kf1 (ParamSmile = 1): 上移并拉宽，产生真实 FFD 变形
        -0.15, 0.0, 0.15, 0.0, -0.15, 0.25, 0.15, 0.25,
        // Iris local inside WarpEye [0..1]:
        0.2, 0.2, 0.8, 0.2, 0.2, 0.8, 0.8, 0.8,
        // MaskEye local inside RotHead:
        -0.2, -0.2, 0.2, -0.2, -0.2, 0.2, 0.2, 0.2,
    ]);
    emit_sec(&mut b, kf_pos);

    let pbi = b.push_i32s(&[0, 1]);
    let kb_b = b.push_i32s(&[0, 1]);
    let kb_c = b.push_i32s(&[1, 1]);
    let pb_b = b.push_i32s(&[0, 2]);
    let pb_c = b.push_i32s(&[2, 2]);
    let keys = b.push_f32s(&[-30.0, 30.0, 0.0, 1.0]);
    let uvs = b.push_f32s(&[
        0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 1.0,
        0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 1.0,
    ]);
    let pos_idx = b.push_u16s(&[0, 1, 2, 1, 3, 2, 0, 1, 2, 1, 3, 2]);
    let masks = b.push_i32s(&[1]);
    for v in [pbi, kb_b, kb_c, pb_b, pb_c, keys, uvs, pos_idx, masks] {
        emit_sec(&mut b, v);
    }

    // 跳过 DrawOrderGroups(5)+Objects(3)+Glue(9)+GlueInfo(2)+GlueKf(1) = 20 u32
    for _ in 0..20 {
        emit_sec(&mut b, 0);
    }
    // V3.3 isQuadSource
    let is_quad = b.push_u32s(&[1]);
    emit_sec(&mut b, is_quad);

    b.buf
}

#[test]
fn parses_little_and_big_endian_moc3_and_rejects_corrupt() {
    let le = parse_moc3(&build_synthetic_moc3(false)).expect("小端 moc3 应解析成功");
    let be = parse_moc3(&build_synthetic_moc3(true)).expect("大端 moc3 应解析成功");
    assert_eq!(le.version, 2);
    assert_eq!(le.art_meshes.len(), 2);
    assert_eq!(be.art_meshes.len(), 2);
    assert_eq!(le.art_meshes[0].id, "Iris");
    assert_eq!(be.art_meshes[0].id, "Iris");
    assert_eq!(le.art_meshes[0].blend_mode, 1);

    assert!(parse_moc3(b"NOT_MOC3").is_err());
    assert!(parse_moc3(&build_synthetic_moc3(false)[..64]).is_err());
}

#[test]
fn evaluates_motion3_linear_bezier_stepped() {
    let json = r#"{
        "Version": 3,
        "Meta": { "Duration": 2.0, "Fps": 30.0 },
        "Curves": [
            { "Target": "Parameter", "Id": "ParamAngle", "Segments": [0, -30, 0, 1.0, 30, 2, 2.0, 0] },
            { "Target": "Parameter", "Id": "ParamSmile", "Segments": [0, 0, 1, 0.3, 0, 0.7, 1, 1.0, 1] },
            { "Target": "PartOpacity", "Id": "PartEye", "Segments": [0, 1.0, 0, 1.0, 0.25] }
        ]
    }"#;
    let clip = parse_motion3_str(json).expect("motion3 应解析成功");
    assert_eq!(clip.curves.len(), 3);
    assert!((clip.curves[0].evaluate(0.5) - 0.0).abs() < 1e-3);
    assert!((clip.curves[0].evaluate(1.5) - 30.0).abs() < 1e-3);
    assert!((clip.curves[1].evaluate(0.5) - 0.5).abs() < 0.05);
    assert!((clip.curves[2].evaluate(1.0) - 0.25).abs() < 1e-3);
}

#[test]
fn converts_full_live2d_bundle_to_seric_package() {
    let dir = std::env::temp_dir().join(format!("seric_l2d_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    // 写入合成 .moc3、贴图、.motion3.json 与 .model3.json
    std::fs::write(dir.join("hero.moc3"), build_synthetic_moc3(false)).unwrap();
    let img = image::RgbaImage::from_pixel(16, 16, image::Rgba([255, 255, 255, 255]));
    img.save(dir.join("tex0.png")).unwrap();
    std::fs::write(
        dir.join("wave.motion3.json"),
        r#"{
            "Version": 3,
            "Meta": { "Duration": 1.0, "Fps": 30.0 },
            "Curves": [
                { "Target": "Parameter", "Id": "ParamAngle", "Segments": [0, -30, 0, 1.0, 30] },
                { "Target": "Parameter", "Id": "ParamSmile", "Segments": [0, 0, 1, 0.3, 0, 0.7, 1, 1.0, 1] },
                { "Target": "PartOpacity", "Id": "PartEye", "Segments": [0, 1.0, 0, 1.0, 0.5] }
            ]
        }"#,
    )
    .unwrap();
    let model3_path = dir.join("hero.model3.json");
    std::fs::write(
        &model3_path,
        r#"{
            "Version": 3,
            "FileReferences": {
                "Moc": "hero.moc3",
                "Textures": ["tex0.png"],
                "Motions": { "Wave": [{ "File": "wave.motion3.json" }] }
            }
        }"#,
    )
    .unwrap();

    let out_pkg = dir.join("hero.sericproj");
    let rep = import_live2d_to_package(&model3_path, &out_pkg, None).expect("Live2D 导入应成功");
    let skel = &rep.skeleton;

    // 骨骼层级: root(0) -> RotRoot(1) -> RotHead(2)
    assert_eq!(skel.bones.len(), 3);
    assert_eq!(skel.bones[1].name, "RotRoot");
    assert_eq!(skel.bones[1].parent, Some(0));
    assert_eq!(skel.bones[2].name, "RotHead");
    assert_eq!(skel.bones[2].parent, Some(1));

    // 绘制顺序 + 裁剪遮罩 + 混合模式: MaskEye(do=100), Clip_MaskEye, Iris(do=200, Additive)
    assert_eq!(skel.slots.len(), 3);
    assert_eq!(skel.slots[0].name, "MaskEye");
    assert!(matches!(skel.slots[1].attachment, Some(Attachment::Clipping(ref c)) if c.end_slot == Some(2) && c.polygon.len() == 4));
    assert_eq!(skel.slots[2].name, "Iris");
    assert_eq!(skel.slots[2].blend_mode, BlendMode::Additive);

    // UV 坐标直通检查（Live2D .moc3 与 Seric 同为顶部向下 V=0..1）
    if let Some(Attachment::Mesh(m)) = &skel.slots[2].attachment {
        assert_eq!(m.vertices.len(), 4);
        assert_eq!(m.indices.len(), 6);
        assert!((m.uvs[0].y - 0.0).abs() < 1e-5);
        assert!((m.uvs[2].y - 1.0).abs() < 1e-5);
    } else {
        panic!("Iris 应为网格附件");
    }

    // 滑块约束：ParamAngle（纯骨骼属性直驱）与 ParamSmile（FFD 动画滑块）
    assert_eq!(rep.slider_count, 2);
    let sliders: Vec<_> = skel
        .constraints
        .iter()
        .filter_map(|c| match c {
            Constraint::Slider(s) => Some(s),
            _ => None,
        })
        .collect();
    assert!(sliders.iter().any(|s| s.name == "ParamAngle" && s.drive_properties_only && !s.targets.is_empty()));
    assert!(sliders.iter().any(|s| s.name == "ParamSmile" && !s.drive_properties_only));

    // Wave .motion3.json 动画排在首位，含骨骼旋转轨道、Iris FFD 变形轨道与透明轨道
    assert_eq!(skel.animations[0].name, "Wave");
    assert!(!skel.animations[0].bone_tracks.is_empty());
    assert!(!skel.animations[0].deform_tracks.is_empty());
    assert!(!skel.animations[0].slot_tracks.is_empty());

    // 工程包产物完整
    assert!(out_pkg.join("project.seric").is_file());
    assert!(out_pkg.join("runtime").join("skeleton.srb").is_file());
    assert!(out_pkg.join("assets").join("texture_00.png").is_file());

    let _ = std::fs::remove_dir_all(&dir);
}
