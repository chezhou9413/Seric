// SRB 紧凑二进制主体编解码（字符串池去重、变长整数、SoA 轨道、稀疏变形与差分索引）

use crate::math::{Color, Vec2};
use crate::model::{
    Animation, Attachment, AudioClipTrack, BlendMode, BoneData, BonePose, BoneTrack, BoneWeight,
    BoundingBoxAttachment, ClippingAttachment, Constraint, Curve, DeformTrack, DrawOrderGroup,
    DrawOrderKeyframe, DriverSource, EventKeyframe, IkConstraint, IkTrack, InheritMode,
    KeyframeAttachment, KeyframeBool, KeyframeColor, KeyframeDeform, KeyframeF32, KeyframeIk,
    KeyframePhysics, KeyframeTransform, KeyframeVec2, LinkedMeshRef, MeshAttachment,
    PathAttachment, PathConstraint, PathRotateMode, PathSpacingMode, PathTrack, ParticleTrack,
    PhysicsConstraint,
    PhysicsTrack, PointAttachment, PropertyDriverTarget, PropertyTargetKind, RegionAttachment,
    SequenceConfig, SkeletonData, Skin, SkinEntry, SliderConstraint, SlotData, SlotTrack,
    TextureAsset, TransformConstraint, TransformTrack,
};
use crate::particles::{ParticleAttachment, ParticleEmitterShape, ParticleSoftShape};
use std::collections::HashMap;

const MAX_ITEMS: usize = 4_000_000;

// 将骨架完整数据编码为未压缩的 SRB 二进制流（由外层负责 Zlib 压缩与校验）
pub(crate) fn encode_body(data: &SkeletonData) -> Vec<u8> {
    let mut w = BinWriter::default();
    w.write_str(&data.name);

    // 骨骼列表
    w.write_len(data.bones.len());
    for b in &data.bones {
        w.write_str(&b.name);
        w.write_opt_usize(b.parent);
        w.write_f32(b.length);
        w.write_u8(b.inherit as u8);
        w.write_pose(&b.setup);
    }

    // 纹理列表（透明拾取边表采用差分变长整数）
    w.write_len(data.textures.len());
    for t in &data.textures {
        w.write_varu32(t.id);
        w.write_str(&t.name);
        w.write_str(&t.path);
        w.write_varu32(t.width);
        w.write_varu32(t.height);
        match &t.pick_alpha_edges {
            None => w.write_u8(0),
            Some(edges) => {
                w.write_u8(1);
                w.write_len(edges.len());
                let mut prev = 0u32;
                for &e in edges {
                    w.write_vari64(e as i64 - prev as i64);
                    prev = e;
                }
            }
        }
    }

    // 插槽列表
    w.write_len(data.slots.len());
    for s in &data.slots {
        w.write_str(&s.name);
        w.write_varusize(s.bone_index);
        w.write_color(&s.color);
        w.write_color(&s.dark_color);
        let flags = (s.blend_mode as u8 & 0x03)
            | (if s.visible { 0x04 } else { 0 })
            | (if s.attachment.is_some() { 0x08 } else { 0 });
        w.write_u8(flags);
        if let Some(att) = &s.attachment {
            w.write_attachment(att);
        }
        w.write_len(s.extra_attachments.len());
        for extra in &s.extra_attachments {
            w.write_attachment(extra);
        }
    }

    // 皮肤列表
    w.write_len(data.skins.len());
    for sk in &data.skins {
        w.write_str(&sk.name);
        w.write_len(sk.entries.len());
        for entry in &sk.entries {
            w.write_varusize(entry.slot_index);
            w.write_attachment(&entry.attachment);
        }
        w.write_usize_slice(&sk.bones);
        w.write_usize_slice(&sk.constraints);
    }

    // 约束列表
    w.write_len(data.constraints.len());
    for c in &data.constraints {
        w.write_constraint(c);
    }

    // 动画列表
    w.write_len(data.animations.len());
    for anim in &data.animations {
        w.write_animation(anim);
    }

    // 绘制顺序分组
    w.write_len(data.draw_order_groups.len());
    for g in &data.draw_order_groups {
        w.write_str(&g.name);
        w.write_usize_slice(&g.slots);
        w.write_bytes(&g.color);
        w.write_u8(u8::from(g.collapsed));
    }

    // 参考音频轨道
    w.write_len(data.audio_tracks.len());
    for a in &data.audio_tracks {
        w.write_str(&a.name);
        w.write_str(&a.path);
        w.write_f32(a.start_time);
        w.write_f32(a.volume);
        w.write_u8(u8::from(a.muted));
        w.write_f32(a.bpm);
    }

    // 预编译骨骼更新顺序
    w.write_usize_slice(&data.update_order);

    // 可选尾段扩展：粒子动画轨道（无粒子轨道时不写入任何字节，保持旧版 SRB 100% 兼容）
    let has_particle_tracks = data.animations.iter().any(|a| !a.particle_tracks.is_empty());
    if has_particle_tracks {
        w.write_u8(0x50);
        w.write_len(data.animations.len());
        for a in &data.animations {
            w.write_len(a.particle_tracks.len());
            for pt in &a.particle_tracks {
                w.write_varusize(pt.slot_index);
                w.write_kf_f32_soa(&pt.rate_scale);
                w.write_kf_f32_soa(&pt.burst);
            }
        }
    }

    // 可选尾段扩展 0x51：动态刀光与丝带拖尾轨道
    let has_trail_tracks = data.animations.iter().any(|a| !a.trail_tracks.is_empty());
    if has_trail_tracks {
        w.write_u8(0x51);
        w.write_len(data.animations.len());
        for a in &data.animations {
            w.write_len(a.trail_tracks.len());
            for tt in &a.trail_tracks {
                w.write_varusize(tt.slot_index);
                w.write_kf_f32_soa(&tt.active);
            }
        }
    }

    // 可选尾段扩展 0x52：2.5D 二维姿态混合盘与时间轴轨道
    let has_blend_pads = !data.blend_pads.is_empty()
        || data.animations.iter().any(|a| !a.blend_pad_tracks.is_empty());
    if has_blend_pads {
        w.write_u8(0x52);
        let pads_json = serde_json::to_string(&data.blend_pads).unwrap_or_else(|_| "[]".to_string());
        w.write_str(&pads_json);
        w.write_len(data.animations.len());
        for a in &data.animations {
            w.write_len(a.blend_pad_tracks.len());
            for bt in &a.blend_pad_tracks {
                w.write_varusize(bt.pad_index);
                w.write_kf_vec2_soa(&bt.xy);
            }
        }
    }

    // 可选尾段扩展 0x53：内置动画状态机与试玩按键规则
    if let Some(ref sm) = data.state_machine {
        w.write_u8(0x53);
        let sm_json = serde_json::to_string(sm).unwrap_or_else(|_| "{}".to_string());
        w.write_str(&sm_json);
    }

    w.finish()
}

// 从解压后的 SRB 二进制流恢复完整骨架数据
pub(crate) fn decode_body(bytes: &[u8]) -> Result<SkeletonData, String> {
    let mut r = BinReader::new(bytes)?;
    let name = r.read_str()?;

    let bone_count = r.read_len()?;
    let mut bones = Vec::with_capacity(bone_count);
    for _ in 0..bone_count {
        let name = r.read_str()?;
        let parent = r.read_opt_usize()?;
        let length = r.read_f32()?;
        let inherit = InheritMode::from_u8(r.read_u8()?)?;
        let setup = r.read_pose()?;
        bones.push(BoneData { name, parent, length, inherit, setup, control: None });
    }

    let tex_count = r.read_len()?;
    let mut textures = Vec::with_capacity(tex_count);
    for _ in 0..tex_count {
        let id = r.read_varu32()?;
        let name = r.read_str()?;
        let path = r.read_str()?;
        let width = r.read_varu32()?;
        let height = r.read_varu32()?;
        let has_edges = r.read_u8()? != 0;
        let pick_alpha_edges = if has_edges {
            let n = r.read_len()?;
            let mut edges = Vec::with_capacity(n);
            let mut cur = 0i64;
            for _ in 0..n {
                cur = cur
                    .checked_add(r.read_vari64()?)
                    .ok_or_else(|| "SRB 透明边表数据溢出".to_string())?;
                edges.push(u32::try_from(cur).map_err(|_| "SRB 透明边表数值越界".to_string())?);
            }
            Some(edges)
        } else {
            None
        };
        textures.push(TextureAsset { pick_alpha_edges, id, name, path, width, height });
    }

    let slot_count = r.read_len()?;
    let mut slots = Vec::with_capacity(slot_count);
    for _ in 0..slot_count {
        let name = r.read_str()?;
        let bone_index = r.read_varusize()?;
        let color = r.read_color()?;
        let dark_color = r.read_color()?;
        let flags = r.read_u8()?;
        let blend_mode = BlendMode::from_u32((flags & 0x03) as u32)?;
        let visible = (flags & 0x04) != 0;
        let attachment = if (flags & 0x08) != 0 {
            Some(r.read_attachment()?)
        } else {
            None
        };
        let extra_len = r.read_len()?;
        let mut extra_attachments = Vec::with_capacity(extra_len);
        for _ in 0..extra_len {
            extra_attachments.push(r.read_attachment()?);
        }
        slots.push(SlotData {
            name,
            bone_index,
            color,
            dark_color,
            blend_mode,
            visible,
            attachment,
            extra_attachments,
        });
    }

    let skin_count = r.read_len()?;
    let mut skins = Vec::with_capacity(skin_count);
    for _ in 0..skin_count {
        let name = r.read_str()?;
        let entry_len = r.read_len()?;
        let mut entries = Vec::with_capacity(entry_len);
        for _ in 0..entry_len {
            let slot_index = r.read_varusize()?;
            let attachment = r.read_attachment()?;
            entries.push(SkinEntry { slot_index, attachment });
        }
        let bones = r.read_usize_vec()?;
        let constraints = r.read_usize_vec()?;
        skins.push(Skin { name, entries, bones, constraints });
    }

    let con_count = r.read_len()?;
    let mut constraints = Vec::with_capacity(con_count);
    for _ in 0..con_count {
        constraints.push(r.read_constraint()?);
    }

    let anim_count = r.read_len()?;
    let mut animations = Vec::with_capacity(anim_count);
    for _ in 0..anim_count {
        animations.push(r.read_animation()?);
    }

    let group_count = r.read_len()?;
    let mut draw_order_groups = Vec::with_capacity(group_count);
    for _ in 0..group_count {
        let name = r.read_str()?;
        let slots = r.read_usize_vec()?;
        let color = [r.read_u8()?, r.read_u8()?, r.read_u8()?];
        let collapsed = r.read_u8()? != 0;
        draw_order_groups.push(DrawOrderGroup { name, slots, color, collapsed });
    }

    let audio_count = r.read_len()?;
    let mut audio_tracks = Vec::with_capacity(audio_count);
    for _ in 0..audio_count {
        let name = r.read_str()?;
        let path = r.read_str()?;
        let start_time = r.read_f32()?;
        let volume = r.read_f32()?;
        let muted = r.read_u8()? != 0;
        let bpm = r.read_f32()?;
        audio_tracks.push(AudioClipTrack { name, path, start_time, volume, muted, bpm });
    }

    let update_order = r.read_usize_vec()?;
    let mut seen_particle_tracks = false;
    let mut seen_trail_tracks = false;
    let mut seen_blend_pads = false;
    let mut seen_state_machine = false;
    let mut blend_pads = Vec::new();
    let mut state_machine = None;
    while r.pos < r.buf.len() {
        match r.read_u8()? {
            0x50 => {
                if seen_particle_tracks {
                    return Err("SRB 尾部存在重复的粒子轨道扩展块".to_string());
                }
                seen_particle_tracks = true;
                let n_anim = r.read_len()?;
                if n_anim > animations.len() {
                    return Err("SRB 粒子轨道扩展块动画数超出骨架动画总数".to_string());
                }
                for anim in animations.iter_mut().take(n_anim) {
                    let n_pt = r.read_len()?;
                    let mut list = Vec::with_capacity(n_pt);
                    for _ in 0..n_pt {
                        let slot_index = r.read_varusize()?;
                        let rate_scale = r.read_kf_f32_soa()?;
                        let burst = r.read_kf_f32_soa()?;
                        list.push(ParticleTrack { slot_index, rate_scale, burst });
                    }
                    anim.particle_tracks = list;
                }
            }
            0x51 => {
                if seen_trail_tracks {
                    return Err("SRB 尾部存在重复的拖尾轨道扩展块".to_string());
                }
                seen_trail_tracks = true;
                let n_anim = r.read_len()?;
                if n_anim > animations.len() {
                    return Err("SRB 拖尾轨道扩展块动画数超出骨架动画总数".to_string());
                }
                for anim in animations.iter_mut().take(n_anim) {
                    let n_tt = r.read_len()?;
                    let mut list = Vec::with_capacity(n_tt);
                    for _ in 0..n_tt {
                        let slot_index = r.read_varusize()?;
                        let active = r.read_kf_f32_soa()?;
                        list.push(crate::trails::TrailTrack { slot_index, active });
                    }
                    anim.trail_tracks = list;
                }
            }
            0x52 => {
                if seen_blend_pads {
                    return Err("SRB 尾部存在重复的 2.5D 混合盘扩展块".to_string());
                }
                seen_blend_pads = true;
                let pads_json = r.read_str()?;
                blend_pads = serde_json::from_str(&pads_json)
                    .map_err(|e| format!("SRB 2.5D 混合盘数据损坏: {e}"))?;
                let n_anim = r.read_len()?;
                if n_anim > animations.len() {
                    return Err("SRB 混合盘轨道动画数超出骨架动画总数".to_string());
                }
                for anim in animations.iter_mut().take(n_anim) {
                    let n_bt = r.read_len()?;
                    let mut list = Vec::with_capacity(n_bt);
                    for _ in 0..n_bt {
                        let pad_index = r.read_varusize()?;
                        let xy = r.read_kf_vec2_soa()?;
                        list.push(crate::blend_pad::BlendPadTrack { pad_index, xy });
                    }
                    anim.blend_pad_tracks = list;
                }
            }
            0x53 => {
                if seen_state_machine {
                    return Err("SRB 尾部存在重复的状态机扩展块".to_string());
                }
                seen_state_machine = true;
                let sm_json = r.read_str()?;
                let sm = serde_json::from_str(&sm_json)
                    .map_err(|e| format!("SRB 状态机数据损坏: {e}"))?;
                state_machine = Some(sm);
            }
            tag => return Err(format!("SRB 尾部存在未知扩展块标记: 0x{tag:02X}")),
        }
    }

    Ok(SkeletonData {
        name,
        bones,
        slots,
        animations,
        skins,
        constraints,
        textures,
        draw_order_groups,
        hierarchy_groups: Vec::new(),
        control_pins: Vec::new(),
        audio_tracks,
        blend_pads,
        state_machine,
        auto_mesh_settings: Default::default(),
        update_order,
        topology_revision: 0,
    })
}

#[derive(Default)]
struct BinWriter {
    strings: Vec<String>,
    string_map: HashMap<String, u32>,
    body: Vec<u8>,
}

impl BinWriter {
    fn finish(self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.body.len() + self.strings.len() * 12 + 16);
        write_varu64_to(&mut out, self.strings.len() as u64);
        for s in &self.strings {
            write_varu64_to(&mut out, s.len() as u64);
            out.extend_from_slice(s.as_bytes());
        }
        out.extend_from_slice(&self.body);
        out
    }

    fn intern(&mut self, s: &str) -> u32 {
        if let Some(&id) = self.string_map.get(s) {
            return id;
        }
        let id = self.strings.len() as u32;
        self.strings.push(s.to_string());
        self.string_map.insert(s.to_string(), id);
        id
    }

    fn write_u8(&mut self, v: u8) {
        self.body.push(v);
    }

    fn write_bytes(&mut self, b: &[u8]) {
        self.body.extend_from_slice(b);
    }

    fn write_f32(&mut self, v: f32) {
        self.body.extend_from_slice(&v.to_le_bytes());
    }

    fn write_varu64(&mut self, v: u64) {
        write_varu64_to(&mut self.body, v);
    }

    fn write_varu32(&mut self, v: u32) {
        self.write_varu64(v as u64);
    }

    fn write_varusize(&mut self, v: usize) {
        self.write_varu64(v as u64);
    }

    fn write_len(&mut self, v: usize) {
        self.write_varu64(v as u64);
    }

    fn write_vari64(&mut self, v: i64) {
        let zig = ((v << 1) ^ (v >> 63)) as u64;
        self.write_varu64(zig);
    }

    fn write_str(&mut self, s: &str) {
        let id = self.intern(s);
        self.write_varu32(id);
    }

    fn write_opt_str(&mut self, s: Option<&str>) {
        match s {
            None => self.write_varu32(0),
            Some(v) => {
                let id = self.intern(v);
                self.write_varu32(id + 1);
            }
        }
    }

    fn write_opt_usize(&mut self, v: Option<usize>) {
        match v {
            None => self.write_varusize(0),
            Some(i) => self.write_varusize(i + 1),
        }
    }

    fn write_usize_slice(&mut self, list: &[usize]) {
        self.write_len(list.len());
        for &v in list {
            self.write_varusize(v);
        }
    }

    fn write_vec2_slice(&mut self, pts: &[Vec2]) {
        self.write_len(pts.len());
        for p in pts {
            self.write_f32(p.x);
        }
        for p in pts {
            self.write_f32(p.y);
        }
    }

    fn write_pose(&mut self, p: &BonePose) {
        let mut mask = 0u8;
        if p.x.to_bits() != 0 { mask |= 1 << 0; }
        if p.y.to_bits() != 0 { mask |= 1 << 1; }
        if p.rotation.to_bits() != 0 { mask |= 1 << 2; }
        if p.scale_x.to_bits() != 1.0_f32.to_bits() { mask |= 1 << 3; }
        if p.scale_y.to_bits() != 1.0_f32.to_bits() { mask |= 1 << 4; }
        if p.shear_x.to_bits() != 0 { mask |= 1 << 5; }
        if p.shear_y.to_bits() != 0 { mask |= 1 << 6; }
        self.write_u8(mask);
        if (mask & (1 << 0)) != 0 { self.write_f32(p.x); }
        if (mask & (1 << 1)) != 0 { self.write_f32(p.y); }
        if (mask & (1 << 2)) != 0 { self.write_f32(p.rotation); }
        if (mask & (1 << 3)) != 0 { self.write_f32(p.scale_x); }
        if (mask & (1 << 4)) != 0 { self.write_f32(p.scale_y); }
        if (mask & (1 << 5)) != 0 { self.write_f32(p.shear_x); }
        if (mask & (1 << 6)) != 0 { self.write_f32(p.shear_y); }
    }

    fn write_color(&mut self, c: &Color) {
        if c.r.to_bits() == 1.0_f32.to_bits()
            && c.g.to_bits() == 1.0_f32.to_bits()
            && c.b.to_bits() == 1.0_f32.to_bits()
            && c.a.to_bits() == 1.0_f32.to_bits()
        {
            self.write_u8(0);
        } else if c.r.to_bits() == 0 && c.g.to_bits() == 0 && c.b.to_bits() == 0 && c.a.to_bits() == 0 {
            self.write_u8(1);
        } else if let Some(rgba8) = exact_rgba8(c) {
            self.write_u8(2);
            self.write_bytes(&rgba8);
        } else {
            self.write_u8(3);
            self.write_f32(c.r);
            self.write_f32(c.g);
            self.write_f32(c.b);
            self.write_f32(c.a);
        }
    }

    fn write_curve(&mut self, c: Curve) {
        match c {
            Curve::Linear => self.write_u8(0),
            Curve::Step => self.write_u8(1),
            Curve::Bezier { cx1, cy1, cx2, cy2 } => {
                if curve_bits_eq(c, Curve::EASE_IN_OUT) {
                    self.write_u8(2);
                } else if curve_bits_eq(c, Curve::EASE_OUT) {
                    self.write_u8(3);
                } else {
                    self.write_u8(4);
                    self.write_f32(cx1);
                    self.write_f32(cy1);
                    self.write_f32(cx2);
                    self.write_f32(cy2);
                }
            }
        }
    }

    fn write_weights(&mut self, weights: &[Vec<BoneWeight>]) {
        self.write_len(weights.len());
        for vw in weights {
            self.write_len(vw.len());
            for bw in vw {
                self.write_varusize(bw.bone_index);
                self.write_f32(bw.weight);
                self.write_f32(bw.local_pos.x);
                self.write_f32(bw.local_pos.y);
            }
        }
    }

    fn write_attachment(&mut self, att: &Attachment) {
        match att {
            Attachment::Region(r) => {
                self.write_u8(0);
                self.write_str(&r.name);
                self.write_f32(r.x);
                self.write_f32(r.y);
                self.write_f32(r.rotation);
                self.write_f32(r.width);
                self.write_f32(r.height);
                self.write_color(&r.color);
                self.write_varu32(r.texture_id);
                for &u in &r.uv {
                    self.write_f32(u);
                }
                match &r.sequence {
                    None => self.write_u8(0),
                    Some(seq) => {
                        self.write_u8(1);
                        self.write_varu32(seq.cols);
                        self.write_varu32(seq.rows);
                        self.write_varu32(seq.frame_count);
                        self.write_f32(seq.fps);
                    }
                }
            }
            Attachment::Mesh(m) => {
                self.write_u8(1);
                self.write_str(&m.name);
                self.write_vec2_slice(&m.vertices);
                self.write_vec2_slice(&m.uvs);
                self.write_len(m.indices.len());
                let mut prev = 0i64;
                for &idx in &m.indices {
                    self.write_vari64(idx as i64 - prev);
                    prev = idx as i64;
                }
                self.write_weights(&m.weights);
                self.write_color(&m.color);
                self.write_varu32(m.texture_id);
                match &m.parent_mesh {
                    None => self.write_u8(0),
                    Some(lm) => {
                        self.write_u8(1);
                        self.write_varusize(lm.slot_index);
                        self.write_opt_str(lm.skin.as_deref());
                        self.write_str(&lm.attachment_name);
                        self.write_u8(u8::from(lm.inherit_deform));
                    }
                }
            }
            Attachment::Clipping(c) => {
                self.write_u8(2);
                self.write_str(&c.name);
                self.write_vec2_slice(&c.polygon);
                self.write_opt_usize(c.end_slot);
                self.write_weights(&c.weights);
                self.write_u8(u8::from(c.inverted));
            }
            Attachment::Path(p) => {
                self.write_u8(3);
                self.write_str(&p.name);
                self.write_vec2_slice(&p.points);
                let flags = u8::from(p.closed) | (u8::from(p.is_bezier) << 1);
                self.write_u8(flags);
                self.write_weights(&p.weights);
            }
            Attachment::BoundingBox(b) => {
                self.write_u8(4);
                self.write_str(&b.name);
                self.write_vec2_slice(&b.polygon);
                self.write_weights(&b.weights);
                self.write_color(&b.color);
            }
            Attachment::Point(pt) => {
                self.write_u8(5);
                self.write_str(&pt.name);
                self.write_f32(pt.x);
                self.write_f32(pt.y);
                self.write_f32(pt.rotation);
                self.write_color(&pt.color);
            }
            Attachment::Particle(ptl) => {
                self.write_u8(6);
                self.write_str(&ptl.name);
                self.write_f32(ptl.x);
                self.write_f32(ptl.y);
                self.write_f32(ptl.rotation);
                match ptl.shape {
                    ParticleEmitterShape::Point => self.write_u8(0),
                    ParticleEmitterShape::Circle { radius } => {
                        self.write_u8(1);
                        self.write_f32(radius);
                    }
                    ParticleEmitterShape::Ring { radius } => {
                        self.write_u8(2);
                        self.write_f32(radius);
                    }
                    ParticleEmitterShape::Line { half_length } => {
                        self.write_u8(3);
                        self.write_f32(half_length);
                    }
                    ParticleEmitterShape::Box { half_width, half_height } => {
                        self.write_u8(4);
                        self.write_f32(half_width);
                        self.write_f32(half_height);
                    }
                }
                self.write_u8(ptl.soft_shape as u8);
                self.write_varu32(ptl.texture_id);
                for u in ptl.uv {
                    self.write_f32(u);
                }
                let has_ext = ptl.emit_over_distance > 0.0
                    || ptl.noise_strength > 0.0
                    || (ptl.noise_frequency - 1.8).abs() > 1e-4;
                let flags = u8::from(ptl.world_space)
                    | (u8::from(ptl.prewarm) << 1)
                    | (u8::from(ptl.align_to_velocity) << 2)
                    | (u8::from(ptl.sequence.is_some()) << 3)
                    | (u8::from(has_ext) << 4);
                self.write_u8(flags);
                if let Some(seq) = ptl.sequence {
                    self.write_varu32(seq.cols);
                    self.write_varu32(seq.rows);
                    self.write_varu32(seq.frame_count);
                    self.write_f32(seq.fps);
                }
                self.write_varu32(ptl.seed);
                self.write_varu32(ptl.max_particles);
                self.write_varu32(ptl.burst_count);
                for v in [
                    ptl.emit_rate, ptl.lifetime, ptl.lifetime_var, ptl.speed, ptl.speed_var,
                    ptl.angle_deg, ptl.spread_deg, ptl.gravity_x, ptl.gravity_y, ptl.drag,
                    ptl.size_start, ptl.size_end, ptl.size_var, ptl.spin_deg, ptl.spin_var,
                    ptl.fade_in, ptl.fade_out,
                ] {
                    self.write_f32(v);
                }
                self.write_color(&ptl.color_start);
                self.write_color(&ptl.color_mid);
                self.write_color(&ptl.color_end);
                if (flags & 16) != 0 {
                    self.write_f32(ptl.emit_over_distance);
                    self.write_f32(ptl.noise_strength);
                    self.write_f32(ptl.noise_frequency);
                }
            }
            Attachment::Trail(tr) => {
                self.write_u8(7);
                self.write_str(&tr.name);
                let flags = u8::from(tr.dual_edge)
                    | (u8::from(tr.prewarm) << 1)
                    | (u8::from(tr.enabled) << 2);
                self.write_u8(flags);
                self.write_f32(tr.tip_a.x);
                self.write_f32(tr.tip_a.y);
                self.write_f32(tr.tip_b.x);
                self.write_f32(tr.tip_b.y);
                self.write_f32(tr.width_start);
                self.write_f32(tr.width_end);
                self.write_f32(tr.lifetime);
                self.write_f32(tr.min_step);
                self.write_varu32(tr.subdivisions);
                self.write_color(&tr.color_start);
                self.write_color(&tr.color_mid);
                self.write_color(&tr.color_end);
                self.write_f32(tr.fade_in);
                self.write_f32(tr.fade_out);
                self.write_varu32(tr.texture_id);
                self.write_f32(tr.uv_tile);
            }
        }
    }

    fn write_constraint(&mut self, c: &Constraint) {
        match c {
            Constraint::Ik(ik) => {
                self.write_u8(0);
                self.write_str(&ik.name);
                self.write_usize_slice(&ik.bones);
                self.write_varusize(ik.target_bone);
                self.write_f32(ik.mix);
                self.write_f32(ik.softness);
                let flags = u8::from(ik.bend_positive)
                    | (u8::from(ik.compress) << 1)
                    | (u8::from(ik.stretch) << 2)
                    | (u8::from(ik.uniform) << 3)
                    | (u8::from(ik.enabled) << 4);
                self.write_u8(flags);
            }
            Constraint::Transform(tc) => {
                self.write_u8(1);
                self.write_str(&tc.name);
                self.write_varusize(tc.source_bone);
                self.write_usize_slice(&tc.target_bones);
                for v in [
                    tc.translate_mix, tc.rotate_mix, tc.scale_mix, tc.shear_mix,
                    tc.translate_x_to_rotate, tc.offset_rotation, tc.offset_x, tc.offset_y,
                    tc.offset_scale_x, tc.offset_scale_y, tc.offset_shear_y,
                ] {
                    self.write_f32(v);
                }
                self.write_u8(u8::from(tc.local) | (u8::from(tc.relative) << 1));
            }
            Constraint::Path(pc) => {
                self.write_u8(2);
                self.write_str(&pc.name);
                self.write_varusize(pc.path_slot);
                self.write_usize_slice(&pc.bones);
                for v in [pc.position, pc.spacing, pc.mix_position, pc.mix_rotate, pc.offset_rotation] {
                    self.write_f32(v);
                }
                let sm = match pc.spacing_mode {
                    PathSpacingMode::Fixed => 0u8,
                    PathSpacingMode::Percent => 1,
                    PathSpacingMode::Length => 2,
                    PathSpacingMode::Proportional => 3,
                };
                let rm = match pc.rotate_mode {
                    PathRotateMode::Tangent => 0u8,
                    PathRotateMode::Chain => 1,
                    PathRotateMode::ChainScale => 2,
                };
                self.write_u8((rm << 3) | (sm << 1) | u8::from(pc.position_percent));
            }
            Constraint::Physics(p) => {
                self.write_u8(3);
                self.write_str(&p.name);
                self.write_varusize(p.bone_index);
                for v in [
                    p.inertia, p.strength, p.damping, p.gravity, p.wind, p.wind_angle,
                    p.wind_turbulence, p.gravity_angle, p.rotate_mix, p.translate_mix,
                    p.scale_x_mix, p.shear_x_mix, p.mass, p.limit, p.max_angle, p.mix, p.step,
                ] {
                    self.write_f32(v);
                }
                let flags = u8::from(p.enabled) | (u8::from(p.translate_y_mix.is_some()) << 1);
                self.write_u8(flags);
                if let Some(ty) = p.translate_y_mix {
                    self.write_f32(ty);
                }
            }
            Constraint::Slider(s) => {
                self.write_u8(4);
                self.write_str(&s.name);
                self.write_varusize(s.animation_index);
                self.write_f32(s.value);
                self.write_f32(s.mix);
                self.write_opt_usize(s.driver_bone);
                self.write_f32(s.driver_min_x);
                self.write_f32(s.driver_max_x);
                let src = match s.driver_source {
                    DriverSource::Manual => 0u8,
                    DriverSource::BoneX => 1,
                    DriverSource::BoneY => 2,
                    DriverSource::BoneRotation => 3,
                    DriverSource::BoneScaleX => 4,
                    DriverSource::BoneScaleY => 5,
                };
                self.write_u8((src << 1) | u8::from(s.drive_properties_only));
                self.write_len(s.targets.len());
                for t in &s.targets {
                    self.write_u8(property_kind_to_u8(t.kind));
                    self.write_varusize(t.target_index);
                    self.write_f32(t.min_value);
                    self.write_f32(t.max_value);
                    self.write_u8(u8::from(t.additive));
                    self.write_curve(t.curve);
                }
            }
        }
    }

    fn write_kf_f32_soa(&mut self, keys: &[KeyframeF32]) {
        self.write_len(keys.len());
        for k in keys { self.write_f32(k.time); }
        for k in keys { self.write_f32(k.value); }
        for k in keys { self.write_curve(k.curve); }
    }

    fn write_kf_vec2_soa(&mut self, keys: &[KeyframeVec2]) {
        self.write_len(keys.len());
        for k in keys { self.write_f32(k.time); }
        for k in keys { self.write_f32(k.x); }
        for k in keys { self.write_f32(k.y); }
        for k in keys { self.write_curve(k.curve); }
    }

    fn write_kf_color_slice(&mut self, keys: &[KeyframeColor]) {
        self.write_len(keys.len());
        for k in keys { self.write_f32(k.time); }
        for k in keys { self.write_color(&k.color); }
        for k in keys { self.write_curve(k.curve); }
    }

    fn write_animation(&mut self, a: &Animation) {
        self.write_str(&a.name);
        self.write_f32(a.duration);

        self.write_len(a.bone_tracks.len());
        for bt in &a.bone_tracks {
            self.write_varusize(bt.bone_index);
            let sep_mask = u8::from(!bt.translate_x.is_empty())
                | (u8::from(!bt.translate_y.is_empty()) << 1)
                | (u8::from(!bt.scale_x.is_empty()) << 2)
                | (u8::from(!bt.scale_y.is_empty()) << 3)
                | (u8::from(!bt.shear_x.is_empty()) << 4)
                | (u8::from(!bt.shear_y.is_empty()) << 5);
            let mask = u8::from(!bt.translate.is_empty())
                | (u8::from(!bt.rotate.is_empty()) << 1)
                | (u8::from(!bt.scale.is_empty()) << 2)
                | (u8::from(!bt.shear.is_empty()) << 3)
                | (u8::from(sep_mask != 0) << 4);
            self.write_u8(mask);
            if !bt.translate.is_empty() { self.write_kf_vec2_soa(&bt.translate); }
            if !bt.rotate.is_empty() { self.write_kf_f32_soa(&bt.rotate); }
            if !bt.scale.is_empty() { self.write_kf_vec2_soa(&bt.scale); }
            if !bt.shear.is_empty() { self.write_kf_vec2_soa(&bt.shear); }
            if sep_mask != 0 {
                self.write_u8(sep_mask);
                if (sep_mask & 1) != 0 { self.write_kf_f32_soa(&bt.translate_x); }
                if (sep_mask & 2) != 0 { self.write_kf_f32_soa(&bt.translate_y); }
                if (sep_mask & 4) != 0 { self.write_kf_f32_soa(&bt.scale_x); }
                if (sep_mask & 8) != 0 { self.write_kf_f32_soa(&bt.scale_y); }
                if (sep_mask & 16) != 0 { self.write_kf_f32_soa(&bt.shear_x); }
                if (sep_mask & 32) != 0 { self.write_kf_f32_soa(&bt.shear_y); }
            }
        }

        self.write_len(a.slot_tracks.len());
        for st in &a.slot_tracks {
            self.write_varusize(st.slot_index);
            let mask = u8::from(!st.color.is_empty())
                | (u8::from(!st.dark_color.is_empty()) << 1)
                | (u8::from(!st.visible.is_empty()) << 2)
                | (u8::from(!st.attachment.is_empty()) << 3);
            self.write_u8(mask);
            if !st.color.is_empty() { self.write_kf_color_slice(&st.color); }
            if !st.dark_color.is_empty() { self.write_kf_color_slice(&st.dark_color); }
            if !st.visible.is_empty() {
                self.write_len(st.visible.len());
                for k in &st.visible {
                    self.write_f32(k.time);
                    self.write_u8(u8::from(k.visible));
                }
            }
            if !st.attachment.is_empty() {
                self.write_len(st.attachment.len());
                for k in &st.attachment {
                    self.write_f32(k.time);
                    self.write_opt_str(k.name.as_deref());
                }
            }
        }

        self.write_len(a.deform_tracks.len());
        for dt in &a.deform_tracks {
            self.write_varusize(dt.slot_index);
            self.write_opt_str(dt.attachment_name.as_deref());
            self.write_opt_str(dt.skin_name.as_deref());
            self.write_len(dt.keys.len());
            for k in &dt.keys {
                self.write_f32(k.time);
                self.write_curve(k.curve);
                let total = k.offsets.len();
                let nz = k
                    .offsets
                    .iter()
                    .filter(|v| v.x.to_bits() != 0 || v.y.to_bits() != 0)
                    .count();
                if nz * 2 < total {
                    // 稀疏编码：仅存非零顶点偏移与增量下标
                    self.write_u8(1);
                    self.write_len(total);
                    self.write_len(nz);
                    let mut prev = 0usize;
                    for (vi, v) in k.offsets.iter().enumerate() {
                        if v.x.to_bits() != 0 || v.y.to_bits() != 0 {
                            self.write_varusize(vi - prev);
                            self.write_f32(v.x);
                            self.write_f32(v.y);
                            prev = vi;
                        }
                    }
                } else {
                    self.write_u8(0);
                    self.write_vec2_slice(&k.offsets);
                }
            }
        }

        self.write_len(a.ik_tracks.len());
        for it in &a.ik_tracks {
            self.write_varusize(it.constraint_index);
            self.write_len(it.keys.len());
            for k in &it.keys {
                self.write_f32(k.time);
                self.write_f32(k.mix);
                self.write_f32(k.softness);
                let flags = u8::from(k.bend_positive)
                    | (u8::from(k.compress) << 1)
                    | (u8::from(k.stretch) << 2);
                self.write_u8(flags);
                self.write_curve(k.curve);
            }
        }

        self.write_len(a.transform_tracks.len());
        for tt in &a.transform_tracks {
            self.write_varusize(tt.constraint_index);
            self.write_len(tt.keys.len());
            for k in &tt.keys {
                self.write_f32(k.time);
                self.write_f32(k.rotate_mix);
                self.write_f32(k.translate_mix);
                self.write_f32(k.scale_mix);
                self.write_f32(k.shear_mix);
                self.write_curve(k.curve);
            }
        }

        self.write_len(a.path_tracks.len());
        for pt in &a.path_tracks {
            self.write_varusize(pt.constraint_index);
            self.write_kf_f32_soa(&pt.position);
            self.write_kf_f32_soa(&pt.spacing);
            self.write_kf_vec2_soa(&pt.mix);
        }

        self.write_len(a.physics_tracks.len());
        for pt in &a.physics_tracks {
            self.write_varusize(pt.constraint_index);
            self.write_len(pt.keys.len());
            for k in &pt.keys {
                self.write_f32(k.time);
                self.write_f32(k.mix);
                self.write_f32(k.wind);
                self.write_f32(k.gravity);
                let mask = u8::from(k.inertia.is_some())
                    | (u8::from(k.strength.is_some()) << 1)
                    | (u8::from(k.damping.is_some()) << 2)
                    | (u8::from(k.mass.is_some()) << 3)
                    | (u8::from(k.wind_angle.is_some()) << 4);
                self.write_u8(mask);
                if let Some(v) = k.inertia { self.write_f32(v); }
                if let Some(v) = k.strength { self.write_f32(v); }
                if let Some(v) = k.damping { self.write_f32(v); }
                if let Some(v) = k.mass { self.write_f32(v); }
                if let Some(v) = k.wind_angle { self.write_f32(v); }
                self.write_curve(k.curve);
            }
        }

        self.write_len(a.draw_order.len());
        for dk in &a.draw_order {
            self.write_f32(dk.time);
            self.write_usize_slice(&dk.order);
        }

        self.write_len(a.events.len());
        for ev in &a.events {
            self.write_f32(ev.time);
            self.write_str(&ev.name);
            let mask = u8::from(ev.int_value != 0)
                | (u8::from(ev.float_value.to_bits() != 0) << 1)
                | (u8::from(!ev.string_value.is_empty()) << 2);
            self.write_u8(mask);
            if ev.int_value != 0 { self.write_vari64(ev.int_value as i64); }
            if ev.float_value.to_bits() != 0 { self.write_f32(ev.float_value); }
            if !ev.string_value.is_empty() { self.write_str(&ev.string_value); }
        }
    }
}

struct BinReader<'a> {
    buf: &'a [u8],
    pos: usize,
    strings: Vec<String>,
}

impl<'a> BinReader<'a> {
    fn new(buf: &'a [u8]) -> Result<Self, String> {
        let mut r = Self { buf, pos: 0, strings: Vec::new() };
        let count = r.read_len()?;
        let mut strings = Vec::with_capacity(count);
        for _ in 0..count {
            let slen = r.read_len()?;
            let slice = r.read_bytes(slen)?;
            let text = std::str::from_utf8(slice)
                .map_err(|_| "SRB 字符串表包含非法 UTF-8".to_string())?;
            strings.push(text.to_string());
        }
        r.strings = strings;
        Ok(r)
    }

    fn read_u8(&mut self) -> Result<u8, String> {
        let b = *self.buf.get(self.pos).ok_or_else(|| "SRB 二进制流意外结束".to_string())?;
        self.pos += 1;
        Ok(b)
    }

    fn read_bytes(&mut self, len: usize) -> Result<&'a [u8], String> {
        let end = self.pos.checked_add(len).ok_or_else(|| "SRB 偏移溢出".to_string())?;
        if end > self.buf.len() {
            return Err("SRB 二进制流截断".to_string());
        }
        let s = &self.buf[self.pos..end];
        self.pos = end;
        Ok(s)
    }

    fn read_f32(&mut self) -> Result<f32, String> {
        let b = self.read_bytes(4)?;
        Ok(f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn read_varu64(&mut self) -> Result<u64, String> {
        let mut out = 0u64;
        let mut shift = 0u32;
        for _ in 0..10 {
            let b = self.read_u8()?;
            out |= ((b & 0x7f) as u64) << shift;
            if (b & 0x80) == 0 {
                return Ok(out);
            }
            shift += 7;
        }
        Err("SRB 变长整数超长".to_string())
    }

    fn read_varu32(&mut self) -> Result<u32, String> {
        u32::try_from(self.read_varu64()?).map_err(|_| "SRB u32 越界".to_string())
    }

    fn read_varusize(&mut self) -> Result<usize, String> {
        usize::try_from(self.read_varu64()?).map_err(|_| "SRB 索引越界".to_string())
    }

    fn read_len(&mut self) -> Result<usize, String> {
        let n = self.read_varusize()?;
        if n > MAX_ITEMS {
            return Err(format!("SRB 集合长度异常: {n}"));
        }
        Ok(n)
    }

    fn read_vari64(&mut self) -> Result<i64, String> {
        let zig = self.read_varu64()?;
        Ok(((zig >> 1) as i64) ^ -((zig & 1) as i64))
    }

    fn read_str(&mut self) -> Result<String, String> {
        let id = self.read_varu32()? as usize;
        self.strings
            .get(id)
            .cloned()
            .ok_or_else(|| format!("SRB 字符串索引越界: {id}"))
    }

    fn read_opt_str(&mut self) -> Result<Option<String>, String> {
        let raw = self.read_varu32()?;
        if raw == 0 {
            Ok(None)
        } else {
            let id = (raw - 1) as usize;
            self.strings
                .get(id)
                .cloned()
                .map(Some)
                .ok_or_else(|| format!("SRB 可选字符串索引越界: {id}"))
        }
    }

    fn read_opt_usize(&mut self) -> Result<Option<usize>, String> {
        let raw = self.read_varusize()?;
        Ok(raw.checked_sub(1))
    }

    fn read_usize_vec(&mut self) -> Result<Vec<usize>, String> {
        let n = self.read_len()?;
        let mut out = Vec::with_capacity(n);
        for _ in 0..n {
            out.push(self.read_varusize()?);
        }
        Ok(out)
    }

    fn read_vec2_vec(&mut self) -> Result<Vec<Vec2>, String> {
        let n = self.read_len()?;
        let mut xs = Vec::with_capacity(n);
        for _ in 0..n { xs.push(self.read_f32()?); }
        let mut out = Vec::with_capacity(n);
        for x in xs {
            out.push(Vec2::new(x, self.read_f32()?));
        }
        Ok(out)
    }

    fn read_pose(&mut self) -> Result<BonePose, String> {
        let mask = self.read_u8()?;
        let mut p = BonePose::default();
        if (mask & (1 << 0)) != 0 { p.x = self.read_f32()?; }
        if (mask & (1 << 1)) != 0 { p.y = self.read_f32()?; }
        if (mask & (1 << 2)) != 0 { p.rotation = self.read_f32()?; }
        if (mask & (1 << 3)) != 0 { p.scale_x = self.read_f32()?; }
        if (mask & (1 << 4)) != 0 { p.scale_y = self.read_f32()?; }
        if (mask & (1 << 5)) != 0 { p.shear_x = self.read_f32()?; }
        if (mask & (1 << 6)) != 0 { p.shear_y = self.read_f32()?; }
        Ok(p)
    }

    fn read_color(&mut self) -> Result<Color, String> {
        match self.read_u8()? {
            0 => Ok(Color::WHITE),
            1 => Ok(Color::BLACK_ZERO),
            2 => {
                let b = self.read_bytes(4)?;
                Ok(Color::new(
                    b[0] as f32 / 255.0,
                    b[1] as f32 / 255.0,
                    b[2] as f32 / 255.0,
                    b[3] as f32 / 255.0,
                ))
            }
            3 => Ok(Color::new(self.read_f32()?, self.read_f32()?, self.read_f32()?, self.read_f32()?)),
            tag => Err(format!("SRB 无效颜色编码标记: {tag}")),
        }
    }

    fn read_curve(&mut self) -> Result<Curve, String> {
        match self.read_u8()? {
            0 => Ok(Curve::Linear),
            1 => Ok(Curve::Step),
            2 => Ok(Curve::EASE_IN_OUT),
            3 => Ok(Curve::EASE_OUT),
            4 => Ok(Curve::Bezier {
                cx1: self.read_f32()?,
                cy1: self.read_f32()?,
                cx2: self.read_f32()?,
                cy2: self.read_f32()?,
            }),
            tag => Err(format!("SRB 无效曲线标记: {tag}")),
        }
    }

    fn read_weights(&mut self) -> Result<Vec<Vec<BoneWeight>>, String> {
        let vlen = self.read_len()?;
        let mut weights = Vec::with_capacity(vlen);
        for _ in 0..vlen {
            let n = self.read_len()?;
            let mut list = Vec::with_capacity(n);
            for _ in 0..n {
                let bone_index = self.read_varusize()?;
                let weight = self.read_f32()?;
                let lx = self.read_f32()?;
                let ly = self.read_f32()?;
                list.push(BoneWeight { bone_index, weight, local_pos: Vec2::new(lx, ly) });
            }
            weights.push(list);
        }
        Ok(weights)
    }

    fn read_attachment(&mut self) -> Result<Attachment, String> {
        match self.read_u8()? {
            0 => {
                let name = self.read_str()?;
                let x = self.read_f32()?;
                let y = self.read_f32()?;
                let rotation = self.read_f32()?;
                let width = self.read_f32()?;
                let height = self.read_f32()?;
                let color = self.read_color()?;
                let texture_id = self.read_varu32()?;
                let uv = [self.read_f32()?, self.read_f32()?, self.read_f32()?, self.read_f32()?];
                let sequence = if self.read_u8()? != 0 {
                    Some(SequenceConfig {
                        cols: self.read_varu32()?,
                        rows: self.read_varu32()?,
                        frame_count: self.read_varu32()?,
                        fps: self.read_f32()?,
                    })
                } else {
                    None
                };
                Ok(Attachment::Region(RegionAttachment {
                    name, x, y, rotation, width, height, color, texture_id, uv, sequence,
                }))
            }
            1 => {
                let name = self.read_str()?;
                let vertices = self.read_vec2_vec()?;
                let uvs = self.read_vec2_vec()?;
                let idx_len = self.read_len()?;
                let mut indices = Vec::with_capacity(idx_len);
                let mut cur = 0i64;
                for _ in 0..idx_len {
                    cur = cur
                        .checked_add(self.read_vari64()?)
                        .ok_or_else(|| "SRB 三角形索引溢出".to_string())?;
                    indices.push(u32::try_from(cur).map_err(|_| "SRB 三角形索引越界".to_string())?);
                }
                let weights = self.read_weights()?;
                let color = self.read_color()?;
                let texture_id = self.read_varu32()?;
                let parent_mesh = if self.read_u8()? != 0 {
                    Some(LinkedMeshRef {
                        slot_index: self.read_varusize()?,
                        skin: self.read_opt_str()?,
                        attachment_name: self.read_str()?,
                        inherit_deform: self.read_u8()? != 0,
                    })
                } else {
                    None
                };
                Ok(Attachment::Mesh(MeshAttachment {
                    name, vertices, uvs, indices, weights, color, texture_id, parent_mesh,
                }))
            }
            2 => {
                let name = self.read_str()?;
                let polygon = self.read_vec2_vec()?;
                let end_slot = self.read_opt_usize()?;
                let weights = self.read_weights()?;
                let inverted = self.read_u8()? != 0;
                Ok(Attachment::Clipping(ClippingAttachment { name, polygon, end_slot, weights, inverted }))
            }
            3 => {
                let name = self.read_str()?;
                let points = self.read_vec2_vec()?;
                let flags = self.read_u8()?;
                let weights = self.read_weights()?;
                Ok(Attachment::Path(PathAttachment {
                    name,
                    points,
                    closed: (flags & 1) != 0,
                    weights,
                    is_bezier: (flags & 2) != 0,
                }))
            }
            4 => {
                let name = self.read_str()?;
                let polygon = self.read_vec2_vec()?;
                let weights = self.read_weights()?;
                let color = self.read_color()?;
                Ok(Attachment::BoundingBox(BoundingBoxAttachment { name, polygon, weights, color }))
            }
            5 => {
                let name = self.read_str()?;
                let x = self.read_f32()?;
                let y = self.read_f32()?;
                let rotation = self.read_f32()?;
                let color = self.read_color()?;
                Ok(Attachment::Point(PointAttachment { name, x, y, rotation, color }))
            }
            6 => {
                let name = self.read_str()?;
                let x = self.read_f32()?;
                let y = self.read_f32()?;
                let rotation = self.read_f32()?;
                let shape = match self.read_u8()? {
                    0 => ParticleEmitterShape::Point,
                    1 => ParticleEmitterShape::Circle { radius: self.read_f32()? },
                    2 => ParticleEmitterShape::Ring { radius: self.read_f32()? },
                    3 => ParticleEmitterShape::Line { half_length: self.read_f32()? },
                    4 => ParticleEmitterShape::Box {
                        half_width: self.read_f32()?,
                        half_height: self.read_f32()?,
                    },
                    tag => return Err(format!("SRB 无效粒子发射器形状标记: {tag}")),
                };
                let soft_shape = ParticleSoftShape::from_u8(self.read_u8()?);
                let texture_id = self.read_varu32()?;
                let uv = [self.read_f32()?, self.read_f32()?, self.read_f32()?, self.read_f32()?];
                let flags = self.read_u8()?;
                let sequence = if (flags & 8) != 0 {
                    Some(SequenceConfig {
                        cols: self.read_varu32()?,
                        rows: self.read_varu32()?,
                        frame_count: self.read_varu32()?,
                        fps: self.read_f32()?,
                    })
                } else {
                    None
                };
                let seed = self.read_varu32()?;
                let max_particles = self.read_varu32()?;
                let burst_count = self.read_varu32()?;
                let emit_rate = self.read_f32()?;
                let lifetime = self.read_f32()?;
                let lifetime_var = self.read_f32()?;
                let speed = self.read_f32()?;
                let speed_var = self.read_f32()?;
                let angle_deg = self.read_f32()?;
                let spread_deg = self.read_f32()?;
                let gravity_x = self.read_f32()?;
                let gravity_y = self.read_f32()?;
                let drag = self.read_f32()?;
                let size_start = self.read_f32()?;
                let size_end = self.read_f32()?;
                let size_var = self.read_f32()?;
                let spin_deg = self.read_f32()?;
                let spin_var = self.read_f32()?;
                let fade_in = self.read_f32()?;
                let fade_out = self.read_f32()?;
                let color_start = self.read_color()?;
                let color_mid = self.read_color()?;
                let color_end = self.read_color()?;
                let (emit_over_distance, noise_strength, noise_frequency) = if (flags & 16) != 0 {
                    (self.read_f32()?, self.read_f32()?, self.read_f32()?)
                } else {
                    (0.0, 0.0, 1.8)
                };
                Ok(Attachment::Particle(ParticleAttachment {
                    name,
                    x,
                    y,
                    rotation,
                    shape,
                    soft_shape,
                    texture_id,
                    uv,
                    sequence,
                    world_space: (flags & 1) != 0,
                    prewarm: (flags & 2) != 0,
                    align_to_velocity: (flags & 4) != 0,
                    seed,
                    max_particles,
                    emit_rate,
                    emit_over_distance,
                    burst_count,
                    lifetime,
                    lifetime_var,
                    speed,
                    speed_var,
                    angle_deg,
                    spread_deg,
                    gravity_x,
                    gravity_y,
                    drag,
                    noise_strength,
                    noise_frequency,
                    size_start,
                    size_end,
                    size_var,
                    spin_deg,
                    spin_var,
                    color_start,
                    color_mid,
                    color_end,
                    fade_in,
                    fade_out,
                }))
            }
            7 => {
                let name = self.read_str()?;
                let flags = self.read_u8()?;
                let tip_a = Vec2::new(self.read_f32()?, self.read_f32()?);
                let tip_b = Vec2::new(self.read_f32()?, self.read_f32()?);
                let width_start = self.read_f32()?;
                let width_end = self.read_f32()?;
                let lifetime = self.read_f32()?;
                let min_step = self.read_f32()?;
                let subdivisions = self.read_varu32()?;
                let color_start = self.read_color()?;
                let color_mid = self.read_color()?;
                let color_end = self.read_color()?;
                let fade_in = self.read_f32()?;
                let fade_out = self.read_f32()?;
                let texture_id = self.read_varu32()?;
                let uv_tile = self.read_f32()?;
                Ok(Attachment::Trail(crate::trails::TrailAttachment {
                    name,
                    dual_edge: (flags & 1) != 0,
                    tip_a,
                    tip_b,
                    width_start,
                    width_end,
                    lifetime,
                    min_step,
                    subdivisions,
                    color_start,
                    color_mid,
                    color_end,
                    fade_in,
                    fade_out,
                    texture_id,
                    uv_tile,
                    prewarm: (flags & 2) != 0,
                    enabled: (flags & 4) != 0,
                }))
            }
            tag => Err(format!("SRB 无效附件类型标记: {tag}")),
        }
    }

    fn read_constraint(&mut self) -> Result<Constraint, String> {
        match self.read_u8()? {
            0 => {
                let name = self.read_str()?;
                let bones = self.read_usize_vec()?;
                let target_bone = self.read_varusize()?;
                let mix = self.read_f32()?;
                let softness = self.read_f32()?;
                let flags = self.read_u8()?;
                Ok(Constraint::Ik(IkConstraint {
                    name,
                    bones,
                    target_bone,
                    mix,
                    bend_positive: (flags & 1) != 0,
                    softness,
                    compress: (flags & 2) != 0,
                    stretch: (flags & 4) != 0,
                    uniform: (flags & 8) != 0,
                    enabled: (flags & 16) != 0,
                }))
            }
            1 => {
                let name = self.read_str()?;
                let source_bone = self.read_varusize()?;
                let target_bones = self.read_usize_vec()?;
                let translate_mix = self.read_f32()?;
                let rotate_mix = self.read_f32()?;
                let scale_mix = self.read_f32()?;
                let shear_mix = self.read_f32()?;
                let translate_x_to_rotate = self.read_f32()?;
                let offset_rotation = self.read_f32()?;
                let offset_x = self.read_f32()?;
                let offset_y = self.read_f32()?;
                let offset_scale_x = self.read_f32()?;
                let offset_scale_y = self.read_f32()?;
                let offset_shear_y = self.read_f32()?;
                let flags = self.read_u8()?;
                Ok(Constraint::Transform(TransformConstraint {
                    name,
                    source_bone,
                    target_bones,
                    translate_mix,
                    rotate_mix,
                    scale_mix,
                    shear_mix,
                    translate_x_to_rotate,
                    offset_rotation,
                    offset_x,
                    offset_y,
                    offset_scale_x,
                    offset_scale_y,
                    offset_shear_y,
                    local: (flags & 1) != 0,
                    relative: (flags & 2) != 0,
                }))
            }
            2 => {
                let name = self.read_str()?;
                let path_slot = self.read_varusize()?;
                let bones = self.read_usize_vec()?;
                let position = self.read_f32()?;
                let spacing = self.read_f32()?;
                let mix_position = self.read_f32()?;
                let mix_rotate = self.read_f32()?;
                let offset_rotation = self.read_f32()?;
                let flags = self.read_u8()?;
                let spacing_mode = match (flags >> 1) & 0x03 {
                    0 => PathSpacingMode::Fixed,
                    1 => PathSpacingMode::Percent,
                    2 => PathSpacingMode::Length,
                    3 => PathSpacingMode::Proportional,
                    v => return Err(format!("SRB 无效路径间距模式: {v}")),
                };
                let rotate_mode = match (flags >> 3) & 0x03 {
                    0 => PathRotateMode::Tangent,
                    1 => PathRotateMode::Chain,
                    2 => PathRotateMode::ChainScale,
                    v => return Err(format!("SRB 无效路径朝向模式: {v}")),
                };
                Ok(Constraint::Path(PathConstraint {
                    name,
                    path_slot,
                    bones,
                    position,
                    spacing,
                    mix_position,
                    mix_rotate,
                    position_percent: (flags & 1) != 0,
                    spacing_mode,
                    rotate_mode,
                    offset_rotation,
                }))
            }
            3 => {
                let name = self.read_str()?;
                let bone_index = self.read_varusize()?;
                let inertia = self.read_f32()?;
                let strength = self.read_f32()?;
                let damping = self.read_f32()?;
                let gravity = self.read_f32()?;
                let wind = self.read_f32()?;
                let wind_angle = self.read_f32()?;
                let wind_turbulence = self.read_f32()?;
                let gravity_angle = self.read_f32()?;
                let rotate_mix = self.read_f32()?;
                let translate_mix = self.read_f32()?;
                let scale_x_mix = self.read_f32()?;
                let shear_x_mix = self.read_f32()?;
                let mass = self.read_f32()?;
                let limit = self.read_f32()?;
                let max_angle = self.read_f32()?;
                let mix = self.read_f32()?;
                let step = self.read_f32()?;
                let flags = self.read_u8()?;
                let translate_y_mix = if (flags & 2) != 0 { Some(self.read_f32()?) } else { None };
                Ok(Constraint::Physics(PhysicsConstraint {
                    name,
                    bone_index,
                    inertia,
                    strength,
                    damping,
                    gravity,
                    wind,
                    wind_angle,
                    wind_turbulence,
                    gravity_angle,
                    rotate_mix,
                    translate_mix,
                    translate_y_mix,
                    scale_x_mix,
                    shear_x_mix,
                    mass,
                    limit,
                    max_angle,
                    mix,
                    step,
                    enabled: (flags & 1) != 0,
                }))
            }
            4 => {
                let name = self.read_str()?;
                let animation_index = self.read_varusize()?;
                let value = self.read_f32()?;
                let mix = self.read_f32()?;
                let driver_bone = self.read_opt_usize()?;
                let driver_min_x = self.read_f32()?;
                let driver_max_x = self.read_f32()?;
                let flags = self.read_u8()?;
                let driver_source = match flags >> 1 {
                    0 => DriverSource::Manual,
                    1 => DriverSource::BoneX,
                    2 => DriverSource::BoneY,
                    3 => DriverSource::BoneRotation,
                    4 => DriverSource::BoneScaleX,
                    5 => DriverSource::BoneScaleY,
                    v => return Err(format!("SRB 无效驱动源类型: {v}")),
                };
                let tlen = self.read_len()?;
                let mut targets = Vec::with_capacity(tlen);
                for _ in 0..tlen {
                    let kind = property_kind_from_u8(self.read_u8()?)?;
                    let target_index = self.read_varusize()?;
                    let min_value = self.read_f32()?;
                    let max_value = self.read_f32()?;
                    let additive = self.read_u8()? != 0;
                    let curve = self.read_curve()?;
                    targets.push(PropertyDriverTarget {
                        kind, target_index, min_value, max_value, additive, curve,
                    });
                }
                Ok(Constraint::Slider(SliderConstraint {
                    name,
                    animation_index,
                    value,
                    mix,
                    driver_bone,
                    driver_min_x,
                    driver_max_x,
                    driver_source,
                    drive_properties_only: (flags & 1) != 0,
                    targets,
                }))
            }
            tag => Err(format!("SRB 无效约束类型标记: {tag}")),
        }
    }

    fn read_kf_f32_soa(&mut self) -> Result<Vec<KeyframeF32>, String> {
        let n = self.read_len()?;
        let mut times = Vec::with_capacity(n);
        let mut values = Vec::with_capacity(n);
        for _ in 0..n { times.push(self.read_f32()?); }
        for _ in 0..n { values.push(self.read_f32()?); }
        let mut out = Vec::with_capacity(n);
        for i in 0..n {
            out.push(KeyframeF32 { time: times[i], value: values[i], curve: self.read_curve()? });
        }
        Ok(out)
    }

    fn read_kf_vec2_soa(&mut self) -> Result<Vec<KeyframeVec2>, String> {
        let n = self.read_len()?;
        let mut times = Vec::with_capacity(n);
        let mut xs = Vec::with_capacity(n);
        let mut ys = Vec::with_capacity(n);
        for _ in 0..n { times.push(self.read_f32()?); }
        for _ in 0..n { xs.push(self.read_f32()?); }
        for _ in 0..n { ys.push(self.read_f32()?); }
        let mut out = Vec::with_capacity(n);
        for i in 0..n {
            out.push(KeyframeVec2 { time: times[i], x: xs[i], y: ys[i], curve: self.read_curve()? });
        }
        Ok(out)
    }

    fn read_kf_color_vec(&mut self) -> Result<Vec<KeyframeColor>, String> {
        let n = self.read_len()?;
        let mut times = Vec::with_capacity(n);
        let mut cols = Vec::with_capacity(n);
        for _ in 0..n { times.push(self.read_f32()?); }
        for _ in 0..n { cols.push(self.read_color()?); }
        let mut out = Vec::with_capacity(n);
        for i in 0..n {
            out.push(KeyframeColor { time: times[i], color: cols[i], curve: self.read_curve()? });
        }
        Ok(out)
    }

    fn read_animation(&mut self) -> Result<Animation, String> {
        let name = self.read_str()?;
        let duration = self.read_f32()?;

        let bt_len = self.read_len()?;
        let mut bone_tracks = Vec::with_capacity(bt_len);
        for _ in 0..bt_len {
            let bone_index = self.read_varusize()?;
            let mask = self.read_u8()?;
            let translate = if (mask & 1) != 0 { self.read_kf_vec2_soa()? } else { Vec::new() };
            let rotate = if (mask & 2) != 0 { self.read_kf_f32_soa()? } else { Vec::new() };
            let scale = if (mask & 4) != 0 { self.read_kf_vec2_soa()? } else { Vec::new() };
            let shear = if (mask & 8) != 0 { self.read_kf_vec2_soa()? } else { Vec::new() };
            let (translate_x, translate_y, scale_x, scale_y, shear_x, shear_y) = if (mask & 16) != 0 {
                let sm = self.read_u8()?;
                (
                    if (sm & 1) != 0 { self.read_kf_f32_soa()? } else { Vec::new() },
                    if (sm & 2) != 0 { self.read_kf_f32_soa()? } else { Vec::new() },
                    if (sm & 4) != 0 { self.read_kf_f32_soa()? } else { Vec::new() },
                    if (sm & 8) != 0 { self.read_kf_f32_soa()? } else { Vec::new() },
                    if (sm & 16) != 0 { self.read_kf_f32_soa()? } else { Vec::new() },
                    if (sm & 32) != 0 { self.read_kf_f32_soa()? } else { Vec::new() },
                )
            } else {
                (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new())
            };
            bone_tracks.push(BoneTrack {
                bone_index,
                translate,
                translate_x,
                translate_y,
                rotate,
                scale,
                scale_x,
                scale_y,
                shear,
                shear_x,
                shear_y,
            });
        }

        let st_len = self.read_len()?;
        let mut slot_tracks = Vec::with_capacity(st_len);
        for _ in 0..st_len {
            let slot_index = self.read_varusize()?;
            let mask = self.read_u8()?;
            let color = if (mask & 1) != 0 { self.read_kf_color_vec()? } else { Vec::new() };
            let dark_color = if (mask & 2) != 0 { self.read_kf_color_vec()? } else { Vec::new() };
            let visible = if (mask & 4) != 0 {
                let n = self.read_len()?;
                let mut v = Vec::with_capacity(n);
                for _ in 0..n {
                    v.push(KeyframeBool { time: self.read_f32()?, visible: self.read_u8()? != 0 });
                }
                v
            } else {
                Vec::new()
            };
            let attachment = if (mask & 8) != 0 {
                let n = self.read_len()?;
                let mut v = Vec::with_capacity(n);
                for _ in 0..n {
                    v.push(KeyframeAttachment { time: self.read_f32()?, name: self.read_opt_str()? });
                }
                v
            } else {
                Vec::new()
            };
            slot_tracks.push(SlotTrack { slot_index, color, dark_color, visible, attachment });
        }

        let dt_len = self.read_len()?;
        let mut deform_tracks = Vec::with_capacity(dt_len);
        for _ in 0..dt_len {
            let slot_index = self.read_varusize()?;
            let attachment_name = self.read_opt_str()?;
            let skin_name = self.read_opt_str()?;
            let klen = self.read_len()?;
            let mut keys = Vec::with_capacity(klen);
            for _ in 0..klen {
                let time = self.read_f32()?;
                let curve = self.read_curve()?;
                let sparse = self.read_u8()? != 0;
                let offsets = if sparse {
                    let total = self.read_len()?;
                    let nz = self.read_len()?;
                    let mut arr = vec![Vec2::ZERO; total];
                    let mut idx = 0usize;
                    for _ in 0..nz {
                        idx = idx
                            .checked_add(self.read_varusize()?)
                            .ok_or_else(|| "SRB 稀疏变形下标溢出".to_string())?;
                        let x = self.read_f32()?;
                        let y = self.read_f32()?;
                        if idx >= total {
                            return Err("SRB 稀疏变形下标越界".to_string());
                        }
                        arr[idx] = Vec2::new(x, y);
                    }
                    arr
                } else {
                    self.read_vec2_vec()?
                };
                keys.push(KeyframeDeform { time, offsets, curve });
            }
            deform_tracks.push(DeformTrack { slot_index, attachment_name, skin_name, keys });
        }

        let ik_len = self.read_len()?;
        let mut ik_tracks = Vec::with_capacity(ik_len);
        for _ in 0..ik_len {
            let constraint_index = self.read_varusize()?;
            let klen = self.read_len()?;
            let mut keys = Vec::with_capacity(klen);
            for _ in 0..klen {
                let time = self.read_f32()?;
                let mix = self.read_f32()?;
                let softness = self.read_f32()?;
                let flags = self.read_u8()?;
                let curve = self.read_curve()?;
                keys.push(KeyframeIk {
                    time,
                    mix,
                    softness,
                    bend_positive: (flags & 1) != 0,
                    compress: (flags & 2) != 0,
                    stretch: (flags & 4) != 0,
                    curve,
                });
            }
            ik_tracks.push(IkTrack { constraint_index, keys });
        }

        let tt_len = self.read_len()?;
        let mut transform_tracks = Vec::with_capacity(tt_len);
        for _ in 0..tt_len {
            let constraint_index = self.read_varusize()?;
            let klen = self.read_len()?;
            let mut keys = Vec::with_capacity(klen);
            for _ in 0..klen {
                keys.push(KeyframeTransform {
                    time: self.read_f32()?,
                    rotate_mix: self.read_f32()?,
                    translate_mix: self.read_f32()?,
                    scale_mix: self.read_f32()?,
                    shear_mix: self.read_f32()?,
                    curve: self.read_curve()?,
                });
            }
            transform_tracks.push(TransformTrack { constraint_index, keys });
        }

        let pt_len = self.read_len()?;
        let mut path_tracks = Vec::with_capacity(pt_len);
        for _ in 0..pt_len {
            let constraint_index = self.read_varusize()?;
            let position = self.read_kf_f32_soa()?;
            let spacing = self.read_kf_f32_soa()?;
            let mix = self.read_kf_vec2_soa()?;
            path_tracks.push(PathTrack { constraint_index, position, spacing, mix });
        }

        let phy_len = self.read_len()?;
        let mut physics_tracks = Vec::with_capacity(phy_len);
        for _ in 0..phy_len {
            let constraint_index = self.read_varusize()?;
            let klen = self.read_len()?;
            let mut keys = Vec::with_capacity(klen);
            for _ in 0..klen {
                let time = self.read_f32()?;
                let mix = self.read_f32()?;
                let wind = self.read_f32()?;
                let gravity = self.read_f32()?;
                let mask = self.read_u8()?;
                let inertia = if (mask & 1) != 0 { Some(self.read_f32()?) } else { None };
                let strength = if (mask & 2) != 0 { Some(self.read_f32()?) } else { None };
                let damping = if (mask & 4) != 0 { Some(self.read_f32()?) } else { None };
                let mass = if (mask & 8) != 0 { Some(self.read_f32()?) } else { None };
                let wind_angle = if (mask & 16) != 0 { Some(self.read_f32()?) } else { None };
                let curve = self.read_curve()?;
                keys.push(KeyframePhysics {
                    time, mix, wind, gravity, inertia, strength, damping, mass, wind_angle, curve,
                });
            }
            physics_tracks.push(PhysicsTrack { constraint_index, keys });
        }

        let do_len = self.read_len()?;
        let mut draw_order = Vec::with_capacity(do_len);
        for _ in 0..do_len {
            let time = self.read_f32()?;
            let order = self.read_usize_vec()?;
            draw_order.push(DrawOrderKeyframe { time, order });
        }

        let ev_len = self.read_len()?;
        let mut events = Vec::with_capacity(ev_len);
        for _ in 0..ev_len {
            let time = self.read_f32()?;
            let name = self.read_str()?;
            let mask = self.read_u8()?;
            let int_value = if (mask & 1) != 0 {
                i32::try_from(self.read_vari64()?).map_err(|_| "SRB 事件整数越界".to_string())?
            } else {
                0
            };
            let float_value = if (mask & 2) != 0 { self.read_f32()? } else { 0.0 };
            let string_value = if (mask & 4) != 0 { self.read_str()? } else { String::new() };
            events.push(EventKeyframe { time, name, int_value, float_value, string_value });
        }

        Ok(Animation {
            name,
            duration,
            bone_tracks,
            slot_tracks,
            deform_tracks,
            ik_tracks,
            transform_tracks,
            path_tracks,
            physics_tracks,
            particle_tracks: Vec::new(),
            trail_tracks: Vec::new(),
            blend_pad_tracks: Vec::new(),
            draw_order,
            events,
        })
    }
}

fn write_varu64_to(out: &mut Vec<u8>, mut v: u64) {
    loop {
        let mut byte = (v & 0x7f) as u8;
        v >>= 7;
        if v != 0 {
            byte |= 0x80;
        }
        out.push(byte);
        if v == 0 {
            break;
        }
    }
}

fn exact_rgba8(c: &Color) -> Option<[u8; 4]> {
    let conv = |f: f32| -> Option<u8> {
        let q = (f * 255.0).round();
        if !(0.0..=255.0).contains(&q) {
            return None;
        }
        let u = q as u8;
        ((u as f32 / 255.0).to_bits() == f.to_bits()).then_some(u)
    };
    Some([conv(c.r)?, conv(c.g)?, conv(c.b)?, conv(c.a)?])
}

fn curve_bits_eq(a: Curve, b: Curve) -> bool {
    match (a, b) {
        (
            Curve::Bezier { cx1: a1, cy1: a2, cx2: a3, cy2: a4 },
            Curve::Bezier { cx1: b1, cy1: b2, cx2: b3, cy2: b4 },
        ) => {
            a1.to_bits() == b1.to_bits()
                && a2.to_bits() == b2.to_bits()
                && a3.to_bits() == b3.to_bits()
                && a4.to_bits() == b4.to_bits()
        }
        _ => false,
    }
}

fn property_kind_to_u8(k: PropertyTargetKind) -> u8 {
    match k {
        PropertyTargetKind::BoneTranslateX => 0,
        PropertyTargetKind::BoneTranslateY => 1,
        PropertyTargetKind::BoneRotation => 2,
        PropertyTargetKind::BoneScaleX => 3,
        PropertyTargetKind::BoneScaleY => 4,
        PropertyTargetKind::BoneShearX => 5,
        PropertyTargetKind::SlotAlpha => 6,
        PropertyTargetKind::IkMix => 7,
        PropertyTargetKind::PhysicsWind => 8,
        PropertyTargetKind::PhysicsStrength => 9,
        PropertyTargetKind::PhysicsMix => 10,
        PropertyTargetKind::PathPosition => 11,
        PropertyTargetKind::TransformMix => 12,
    }
}

fn property_kind_from_u8(v: u8) -> Result<PropertyTargetKind, String> {
    match v {
        0 => Ok(PropertyTargetKind::BoneTranslateX),
        1 => Ok(PropertyTargetKind::BoneTranslateY),
        2 => Ok(PropertyTargetKind::BoneRotation),
        3 => Ok(PropertyTargetKind::BoneScaleX),
        4 => Ok(PropertyTargetKind::BoneScaleY),
        5 => Ok(PropertyTargetKind::BoneShearX),
        6 => Ok(PropertyTargetKind::SlotAlpha),
        7 => Ok(PropertyTargetKind::IkMix),
        8 => Ok(PropertyTargetKind::PhysicsWind),
        9 => Ok(PropertyTargetKind::PhysicsStrength),
        10 => Ok(PropertyTargetKind::PhysicsMix),
        11 => Ok(PropertyTargetKind::PathPosition),
        12 => Ok(PropertyTargetKind::TransformMix),
        _ => Err(format!("SRB 无效属性驱动目标标记: {v}")),
    }
}
