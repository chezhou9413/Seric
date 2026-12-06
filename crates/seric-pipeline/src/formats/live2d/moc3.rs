// Live2D Cubism 3/4/5/6 (.moc3) 纯 Rust 二进制解析器（零外部 SDK，全边界校验）

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeformerKind {
    Warp,
    Rotation,
}

#[derive(Debug, Clone, Copy)]
pub struct CanvasInfo {
    pub pixels_per_unit: f32,
    pub origin_x: f32,
    pub origin_y: f32,
    pub width: f32,
    pub height: f32,
    pub reverse_y: bool,
}

#[derive(Debug, Clone)]
pub struct MocPart {
    pub id: String,
    pub kf_binding_idx: i32,
    pub kf_begin: i32,
    pub kf_count: i32,
    pub is_visible: bool,
    pub parent_part_idx: i32,
}

#[derive(Debug, Clone)]
pub struct MocDeformer {
    pub id: String,
    pub kf_binding_idx: i32,
    pub is_visible: bool,
    pub parent_part_idx: i32,
    pub parent_deformer_idx: i32,
    pub kind: DeformerKind,
    pub specific_idx: i32,
}

#[derive(Debug, Clone)]
pub struct MocWarpDeformer {
    pub kf_binding_idx: i32,
    pub kf_begin: i32,
    pub kf_count: i32,
    pub vertex_count: i32,
    pub rows: u32,
    pub columns: u32,
    pub is_quad_source: bool,
    pub color_kf_begin: i32,
}

#[derive(Debug, Clone)]
pub struct MocRotationDeformer {
    pub kf_binding_idx: i32,
    pub kf_begin: i32,
    pub kf_count: i32,
    pub color_kf_begin: i32,
}

#[derive(Debug, Clone)]
pub struct MocArtMesh {
    pub id: String,
    pub kf_binding_idx: i32,
    pub kf_begin: i32,
    pub kf_count: i32,
    pub is_visible: bool,
    pub parent_part_idx: i32,
    pub parent_deformer_idx: i32,
    pub texture_no: u32,
    pub blend_mode: u8,
    pub is_inverted_mask: bool,
    pub vertex_count: i32,
    pub uv_begin: i32,
    pub index_begin: i32,
    pub index_count: i32,
    pub mask_begin: i32,
    pub mask_count: i32,
    pub color_kf_begin: i32,
}

#[derive(Debug, Clone)]
pub struct MocParameter {
    pub id: String,
    pub min: f32,
    pub max: f32,
    pub default: f32,
    pub is_repeat: bool,
    pub pb_begin: i32,
    pub pb_count: i32,
    pub is_blend_shape: bool,
    pub bs_pb_begin: i32,
    pub bs_pb_count: i32,
}

#[derive(Debug, Clone, Copy)]
pub struct MocWarpKeyform {
    pub opacity: f32,
    pub pos_begin: i32,
    pub mul_color_idx: i32,
}

#[derive(Debug, Clone, Copy)]
pub struct MocRotationKeyform {
    pub opacity: f32,
    pub angle: f32,
    pub origin_x: f32,
    pub origin_y: f32,
    pub scale: f32,
    pub reflect_x: bool,
    pub reflect_y: bool,
    pub mul_color_idx: i32,
}

#[derive(Debug, Clone, Copy)]
pub struct MocArtMeshKeyform {
    pub opacity: f32,
    pub draw_order: f32,
    pub pos_begin: i32,
    pub mul_color_idx: i32,
}

#[derive(Debug, Clone, Copy)]
pub struct MocBlendShapeParamBinding {
    pub keys_begin: i32,
    pub keys_count: i32,
    pub base_key_idx: i32,
}

#[derive(Debug, Clone, Copy)]
pub struct MocBlendShapeKeyformBinding {
    pub param_binding_idx: i32,
    pub kf_begin: i32,
    pub kf_count: i32,
    pub constraint_idx_begin: i32,
    pub constraint_idx_count: i32,
}

#[derive(Debug, Clone, Copy)]
pub struct MocBlendShapeTarget {
    pub target_idx: i32,
    pub binding_begin: i32,
    pub binding_count: i32,
}

#[derive(Debug, Clone, Copy)]
pub struct MocBlendShapeConstraint {
    pub param_idx: i32,
    pub value_begin: i32,
    pub value_count: i32,
}

#[derive(Debug, Clone, Copy)]
pub struct MocDrawOrderGroup {
    pub obj_begin: i32,
    pub obj_count: i32,
}

#[derive(Debug, Clone, Copy)]
pub struct MocDrawOrderGroupObject {
    pub is_part: bool,
    pub index: i32,
    pub self_index: i32,
}

// 解析完成的 .moc3 模型数据结构
#[derive(Debug, Clone)]
pub struct Moc3Model {
    pub version: u8,
    pub canvas: CanvasInfo,
    pub parts: Vec<MocPart>,
    pub deformers: Vec<MocDeformer>,
    pub warp_deformers: Vec<MocWarpDeformer>,
    pub rotation_deformers: Vec<MocRotationDeformer>,
    pub art_meshes: Vec<MocArtMesh>,
    pub parameters: Vec<MocParameter>,
    pub warp_keyforms: Vec<MocWarpKeyform>,
    pub rot_keyforms: Vec<MocRotationKeyform>,
    pub art_mesh_keyforms: Vec<MocArtMeshKeyform>,
    pub keyform_positions: Vec<f32>,
    pub param_binding_indices: Vec<i32>,
    pub keyform_bindings: Vec<(i32, i32)>,
    pub param_bindings: Vec<(i32, i32)>,
    pub keys: Vec<f32>,
    pub uvs: Vec<f32>,
    pub position_indices: Vec<u16>,
    pub drawable_masks: Vec<i32>,
    pub draw_order_groups: Vec<MocDrawOrderGroup>,
    pub draw_order_group_objects: Vec<MocDrawOrderGroupObject>,
    pub mul_colors: Vec<[f32; 3]>,
    pub bs_param_bindings: Vec<MocBlendShapeParamBinding>,
    pub bs_keyform_bindings: Vec<MocBlendShapeKeyformBinding>,
    pub bs_warp_deformers: Vec<MocBlendShapeTarget>,
    pub bs_art_meshes: Vec<MocBlendShapeTarget>,
    pub bs_rot_deformers: Vec<MocBlendShapeTarget>,
    pub bs_constraint_indices: Vec<i32>,
    pub bs_constraints: Vec<MocBlendShapeConstraint>,
    pub bs_constraint_values: Vec<(f32, f32)>,
    // 反向索引：ParameterBinding -> 所属 Parameter 索引
    pub pb_to_param: Vec<Option<usize>>,
    // 反向索引：BlendShapeParameterBinding -> 所属 Parameter 索引
    pub bs_pb_to_param: Vec<Option<usize>>,
}

struct Reader<'a> {
    data: &'a [u8],
    big_endian: bool,
}

impl<'a> Reader<'a> {
    fn slice(&self, offset: usize, len: usize) -> Result<&'a [u8], String> {
        let end = offset
            .checked_add(len)
            .ok_or_else(|| format!("moc3 偏移溢出: {offset} + {len}"))?;
        if end > self.data.len() {
            return Err(format!(
                "moc3 数据越界: 偏移 0x{offset:X} 长度 {len} 超出文件大小 {}",
                self.data.len()
            ));
        }
        Ok(&self.data[offset..end])
    }

    fn u8_at(&self, offset: usize) -> Result<u8, String> {
        Ok(self.slice(offset, 1)?[0])
    }

    fn u16_at(&self, offset: usize) -> Result<u16, String> {
        let b: [u8; 2] = self.slice(offset, 2)?.try_into().unwrap();
        Ok(if self.big_endian { u16::from_be_bytes(b) } else { u16::from_le_bytes(b) })
    }

    fn u32_at(&self, offset: usize) -> Result<u32, String> {
        let b: [u8; 4] = self.slice(offset, 4)?.try_into().unwrap();
        Ok(if self.big_endian { u32::from_be_bytes(b) } else { u32::from_le_bytes(b) })
    }

    fn i32_at(&self, offset: usize) -> Result<i32, String> {
        let b: [u8; 4] = self.slice(offset, 4)?.try_into().unwrap();
        Ok(if self.big_endian { i32::from_be_bytes(b) } else { i32::from_le_bytes(b) })
    }

    fn f32_at(&self, offset: usize) -> Result<f32, String> {
        Ok(f32::from_bits(self.u32_at(offset)?))
    }

    fn vec_u8(&self, offset: u32, count: usize) -> Result<Vec<u8>, String> {
        if count == 0 {
            return Ok(Vec::new());
        }
        Ok(self.slice(offset as usize, count)?.to_vec())
    }

    fn vec_u16(&self, offset: u32, count: usize) -> Result<Vec<u16>, String> {
        if count == 0 {
            return Ok(Vec::new());
        }
        let base = offset as usize;
        let _ = self.slice(base, count.checked_mul(2).ok_or("u16 数量溢出")?)?;
        let mut out = Vec::with_capacity(count);
        for i in 0..count {
            out.push(self.u16_at(base + i * 2)?);
        }
        Ok(out)
    }

    fn vec_u32(&self, offset: u32, count: usize) -> Result<Vec<u32>, String> {
        if count == 0 {
            return Ok(Vec::new());
        }
        let base = offset as usize;
        let _ = self.slice(base, count.checked_mul(4).ok_or("u32 数量溢出")?)?;
        let mut out = Vec::with_capacity(count);
        for i in 0..count {
            out.push(self.u32_at(base + i * 4)?);
        }
        Ok(out)
    }

    fn vec_i32(&self, offset: u32, count: usize) -> Result<Vec<i32>, String> {
        if count == 0 {
            return Ok(Vec::new());
        }
        let base = offset as usize;
        let _ = self.slice(base, count.checked_mul(4).ok_or("i32 数量溢出")?)?;
        let mut out = Vec::with_capacity(count);
        for i in 0..count {
            out.push(self.i32_at(base + i * 4)?);
        }
        Ok(out)
    }

    fn vec_f32(&self, offset: u32, count: usize) -> Result<Vec<f32>, String> {
        if count == 0 {
            return Ok(Vec::new());
        }
        let base = offset as usize;
        let _ = self.slice(base, count.checked_mul(4).ok_or("f32 数量溢出")?)?;
        let mut out = Vec::with_capacity(count);
        for i in 0..count {
            let v = self.f32_at(base + i * 4)?;
            out.push(if v.is_finite() { v } else { 0.0 });
        }
        Ok(out)
    }

    fn vec_ids(&self, offset: u32, count: usize) -> Result<Vec<String>, String> {
        if count == 0 {
            return Ok(Vec::new());
        }
        let base = offset as usize;
        let bytes = self.slice(base, count.checked_mul(64).ok_or("ID 数量溢出")?)?;
        let mut out = Vec::with_capacity(count);
        for chunk in bytes.chunks_exact(64) {
            let end = chunk.iter().position(|&b| b == 0).unwrap_or(64);
            out.push(String::from_utf8_lossy(&chunk[..end]).into_owned());
        }
        Ok(out)
    }
}

struct SecCursor<'a> {
    r: &'a Reader<'a>,
    pos: usize,
}

impl<'a> SecCursor<'a> {
    fn next_u32(&mut self) -> Result<u32, String> {
        let v = self.r.u32_at(self.pos)?;
        self.pos += 4;
        Ok(v)
    }

    fn skip(&mut self, n_u32: usize) -> Result<(), String> {
        self.pos = self.pos.checked_add(n_u32 * 4).ok_or("段表偏移溢出")?;
        Ok(())
    }
}

// 解析二进制 .moc3 数据（兼容 Cubism 3.0 / 3.3 / 4.0 / 4.2 / 5.0 / 5.3+）
pub fn parse_moc3(data: &[u8]) -> Result<Moc3Model, String> {
    if data.len() < 0x1D4 {
        return Err(format!("moc3 文件过小 ({} 字节)，不是有效的 Live2D 模型", data.len()));
    }
    if &data[0..4] != b"MOC3" {
        return Err("文件头魔数不是 MOC3，无法按 Live2D Cubism 3/4/5 解析".to_string());
    }
    let version = data[4];
    if version == 0 {
        return Err("moc3 版本号无效 (0)".to_string());
    }
    let big_endian = data[5] != 0;
    let r = Reader { data, big_endian };
    let mut sec = SecCursor { r: &r, pos: 0x40 };

    let count_off = sec.next_u32()? as usize;
    let canvas_off = sec.next_u32()? as usize;

    // 读取 CountInfoTable
    let c_u32 = |idx: usize| -> Result<usize, String> {
        Ok(r.u32_at(count_off + idx * 4)? as usize)
    };
    let n_parts = c_u32(0)?;
    let n_deformers = c_u32(1)?;
    let n_warps = c_u32(2)?;
    let n_rots = c_u32(3)?;
    let n_meshes = c_u32(4)?;
    let n_params = c_u32(5)?;
    let n_warp_kfs = c_u32(7)?;
    let n_rot_kfs = c_u32(8)?;
    let n_mesh_kfs = c_u32(9)?;
    let n_kf_pos = c_u32(10)?;
    let n_pbi = c_u32(11)?;
    let n_kb = c_u32(12)?;
    let n_pb = c_u32(13)?;
    let n_keys = c_u32(14)?;
    let n_uvs = c_u32(15)?;
    let n_pos_idx = c_u32(16)?;
    let n_masks = c_u32(17)?;
    let n_do_groups = c_u32(18)?;
    let n_do_group_objs = c_u32(19)?;
    let (n_mul_colors, n_bs_pb, n_bs_kb, n_bs_warps, n_bs_meshes, n_bs_ci, n_bs_c, n_bs_cv) =
        if version >= 4 {
            (
                c_u32(23)?,
                c_u32(25)?,
                c_u32(26)?,
                c_u32(27)?,
                c_u32(28)?,
                c_u32(29)?,
                c_u32(30)?,
                c_u32(31)?,
            )
        } else {
            (0, 0, 0, 0, 0, 0, 0, 0)
        };
    let n_bs_rots = if version >= 5 { c_u32(33)? } else { 0 };

    // 读取 CanvasInfo
    let ppu_raw = r.f32_at(canvas_off)?;
    let canvas = CanvasInfo {
        pixels_per_unit: if ppu_raw.is_finite() && ppu_raw > 1e-3 { ppu_raw } else { 1000.0 },
        origin_x: r.f32_at(canvas_off + 4)?,
        origin_y: r.f32_at(canvas_off + 8)?,
        width: r.f32_at(canvas_off + 12)?,
        height: r.f32_at(canvas_off + 16)?,
        reverse_y: (r.u8_at(canvas_off + 20)? & 1) != 0,
    };

    // Parts (8 u32)
    sec.skip(1)?;
    let part_ids = r.vec_ids(sec.next_u32()?, n_parts)?;
    let part_kfb = r.vec_i32(sec.next_u32()?, n_parts)?;
    let part_kf_beg = r.vec_i32(sec.next_u32()?, n_parts)?;
    let part_kf_cnt = r.vec_i32(sec.next_u32()?, n_parts)?;
    let part_vis = r.vec_u32(sec.next_u32()?, n_parts)?;
    sec.skip(1)?;
    let part_parent = r.vec_i32(sec.next_u32()?, n_parts)?;
    let parts: Vec<MocPart> = (0..n_parts)
        .map(|i| MocPart {
            id: part_ids[i].clone(),
            kf_binding_idx: part_kfb[i],
            kf_begin: part_kf_beg[i],
            kf_count: part_kf_cnt[i],
            is_visible: part_vis[i] != 0,
            parent_part_idx: part_parent[i],
        })
        .collect();

    // Deformers (9 u32)
    sec.skip(1)?;
    let def_ids = r.vec_ids(sec.next_u32()?, n_deformers)?;
    let def_kfb = r.vec_i32(sec.next_u32()?, n_deformers)?;
    let def_vis = r.vec_u32(sec.next_u32()?, n_deformers)?;
    sec.skip(1)?;
    let def_par_part = r.vec_i32(sec.next_u32()?, n_deformers)?;
    let def_par_def = r.vec_i32(sec.next_u32()?, n_deformers)?;
    let def_types = r.vec_u32(sec.next_u32()?, n_deformers)?;
    let def_spec = r.vec_i32(sec.next_u32()?, n_deformers)?;
    let deformers: Vec<MocDeformer> = (0..n_deformers)
        .map(|i| MocDeformer {
            id: def_ids[i].clone(),
            kf_binding_idx: def_kfb[i],
            is_visible: def_vis[i] != 0,
            parent_part_idx: def_par_part[i],
            parent_deformer_idx: def_par_def[i],
            kind: if def_types[i] == 1 { DeformerKind::Rotation } else { DeformerKind::Warp },
            specific_idx: def_spec[i],
        })
        .collect();

    // WarpDeformers (6 u32)
    let wd_kfb = r.vec_i32(sec.next_u32()?, n_warps)?;
    let wd_kf_beg = r.vec_i32(sec.next_u32()?, n_warps)?;
    let wd_kf_cnt = r.vec_i32(sec.next_u32()?, n_warps)?;
    let wd_vcnt = r.vec_i32(sec.next_u32()?, n_warps)?;
    let wd_rows = r.vec_u32(sec.next_u32()?, n_warps)?;
    let wd_cols = r.vec_u32(sec.next_u32()?, n_warps)?;
    let mut warp_deformers: Vec<MocWarpDeformer> = (0..n_warps)
        .map(|i| MocWarpDeformer {
            kf_binding_idx: wd_kfb[i],
            kf_begin: wd_kf_beg[i],
            kf_count: wd_kf_cnt[i],
            vertex_count: wd_vcnt[i],
            rows: wd_rows[i],
            columns: wd_cols[i],
            is_quad_source: false,
            color_kf_begin: -1,
        })
        .collect();

    // RotationDeformers (4 u32)
    let rd_kfb = r.vec_i32(sec.next_u32()?, n_rots)?;
    let rd_kf_beg = r.vec_i32(sec.next_u32()?, n_rots)?;
    let rd_kf_cnt = r.vec_i32(sec.next_u32()?, n_rots)?;
    sec.skip(1)?;
    let mut rotation_deformers: Vec<MocRotationDeformer> = (0..n_rots)
        .map(|i| MocRotationDeformer {
            kf_binding_idx: rd_kfb[i],
            kf_begin: rd_kf_beg[i],
            kf_count: rd_kf_cnt[i],
            color_kf_begin: -1,
        })
        .collect();

    // ArtMeshes (20 u32: 4 runtime + 16 data)
    sec.skip(4)?;
    let am_ids = r.vec_ids(sec.next_u32()?, n_meshes)?;
    let am_kfb = r.vec_i32(sec.next_u32()?, n_meshes)?;
    let am_kf_beg = r.vec_i32(sec.next_u32()?, n_meshes)?;
    let am_kf_cnt = r.vec_i32(sec.next_u32()?, n_meshes)?;
    let am_vis = r.vec_u32(sec.next_u32()?, n_meshes)?;
    sec.skip(1)?;
    let am_par_part = r.vec_i32(sec.next_u32()?, n_meshes)?;
    let am_par_def = r.vec_i32(sec.next_u32()?, n_meshes)?;
    let am_tex = r.vec_u32(sec.next_u32()?, n_meshes)?;
    let am_flags = r.vec_u8(sec.next_u32()?, n_meshes)?;
    let am_vcnt = r.vec_i32(sec.next_u32()?, n_meshes)?;
    let am_uv_beg = r.vec_i32(sec.next_u32()?, n_meshes)?;
    let am_idx_beg = r.vec_i32(sec.next_u32()?, n_meshes)?;
    let am_idx_cnt = r.vec_i32(sec.next_u32()?, n_meshes)?;
    let am_mask_beg = r.vec_i32(sec.next_u32()?, n_meshes)?;
    let am_mask_cnt = r.vec_i32(sec.next_u32()?, n_meshes)?;
    let mut art_meshes: Vec<MocArtMesh> = (0..n_meshes)
        .map(|i| {
            let fl = am_flags[i];
            MocArtMesh {
                id: am_ids[i].clone(),
                kf_binding_idx: am_kfb[i],
                kf_begin: am_kf_beg[i],
                kf_count: am_kf_cnt[i],
                is_visible: am_vis[i] != 0,
                parent_part_idx: am_par_part[i],
                parent_deformer_idx: am_par_def[i],
                texture_no: am_tex[i],
                blend_mode: fl & 0x03,
                is_inverted_mask: (fl & 0x08) != 0,
                vertex_count: am_vcnt[i],
                uv_begin: am_uv_beg[i],
                index_begin: am_idx_beg[i],
                index_count: am_idx_cnt[i],
                mask_begin: am_mask_beg[i],
                mask_count: am_mask_cnt[i],
                color_kf_begin: -1,
            }
        })
        .collect();

    // Parameters (9 u32: 1 runtime + 8 data)
    sec.skip(1)?;
    let p_ids = r.vec_ids(sec.next_u32()?, n_params)?;
    let p_max = r.vec_f32(sec.next_u32()?, n_params)?;
    let p_min = r.vec_f32(sec.next_u32()?, n_params)?;
    let p_def = r.vec_f32(sec.next_u32()?, n_params)?;
    let p_rep = r.vec_u32(sec.next_u32()?, n_params)?;
    sec.skip(1)?; // decimalPlaces
    let p_pb_beg = r.vec_i32(sec.next_u32()?, n_params)?;
    let p_pb_cnt = r.vec_i32(sec.next_u32()?, n_params)?;
    let mut parameters: Vec<MocParameter> = (0..n_params)
        .map(|i| MocParameter {
            id: p_ids[i].clone(),
            min: p_min[i],
            max: p_max[i],
            default: p_def[i],
            is_repeat: p_rep[i] != 0,
            pb_begin: p_pb_beg[i],
            pb_count: p_pb_cnt[i],
            is_blend_shape: false,
            bs_pb_begin: 0,
            bs_pb_count: 0,
        })
        .collect();

    // Keyforms & 几何表
    sec.skip(1)?; // partKeyforms

    let wkf_op = r.vec_f32(sec.next_u32()?, n_warp_kfs)?;
    let wkf_pos = r.vec_i32(sec.next_u32()?, n_warp_kfs)?;
    let mut warp_keyforms: Vec<MocWarpKeyform> = (0..n_warp_kfs)
        .map(|i| MocWarpKeyform { opacity: wkf_op[i], pos_begin: wkf_pos[i], mul_color_idx: -1 })
        .collect();

    let rkf_op = r.vec_f32(sec.next_u32()?, n_rot_kfs)?;
    let rkf_ang = r.vec_f32(sec.next_u32()?, n_rot_kfs)?;
    let rkf_ox = r.vec_f32(sec.next_u32()?, n_rot_kfs)?;
    let rkf_oy = r.vec_f32(sec.next_u32()?, n_rot_kfs)?;
    let rkf_sc = r.vec_f32(sec.next_u32()?, n_rot_kfs)?;
    let rkf_rx = r.vec_u32(sec.next_u32()?, n_rot_kfs)?;
    let rkf_ry = r.vec_u32(sec.next_u32()?, n_rot_kfs)?;
    let mut rot_keyforms: Vec<MocRotationKeyform> = (0..n_rot_kfs)
        .map(|i| MocRotationKeyform {
            opacity: rkf_op[i],
            angle: rkf_ang[i],
            origin_x: rkf_ox[i],
            origin_y: rkf_oy[i],
            scale: rkf_sc[i],
            reflect_x: rkf_rx[i] != 0,
            reflect_y: rkf_ry[i] != 0,
            mul_color_idx: -1,
        })
        .collect();

    let mkf_op = r.vec_f32(sec.next_u32()?, n_mesh_kfs)?;
    let mkf_do = r.vec_f32(sec.next_u32()?, n_mesh_kfs)?;
    let mkf_pos = r.vec_i32(sec.next_u32()?, n_mesh_kfs)?;
    let mut art_mesh_keyforms: Vec<MocArtMeshKeyform> = (0..n_mesh_kfs)
        .map(|i| MocArtMeshKeyform {
            opacity: mkf_op[i],
            draw_order: mkf_do[i],
            pos_begin: mkf_pos[i],
            mul_color_idx: -1,
        })
        .collect();

    let keyform_positions = r.vec_f32(sec.next_u32()?, n_kf_pos)?;
    let param_binding_indices = r.vec_i32(sec.next_u32()?, n_pbi)?;
    let kb_beg = r.vec_i32(sec.next_u32()?, n_kb)?;
    let kb_cnt = r.vec_i32(sec.next_u32()?, n_kb)?;
    let keyform_bindings: Vec<(i32, i32)> = (0..n_kb).map(|i| (kb_beg[i], kb_cnt[i])).collect();
    let pb_beg = r.vec_i32(sec.next_u32()?, n_pb)?;
    let pb_cnt = r.vec_i32(sec.next_u32()?, n_pb)?;
    let param_bindings: Vec<(i32, i32)> = (0..n_pb).map(|i| (pb_beg[i], pb_cnt[i])).collect();
    let keys = r.vec_f32(sec.next_u32()?, n_keys)?;
    let uvs = r.vec_f32(sec.next_u32()?, n_uvs)?;
    let position_indices = r.vec_u16(sec.next_u32()?, n_pos_idx)?;
    let drawable_masks = r.vec_i32(sec.next_u32()?, n_masks)?;

    // DrawOrderGroups(5) + DrawOrderGroupObjects(3)
    let dg_beg = r.vec_i32(sec.next_u32()?, n_do_groups)?;
    let dg_cnt = r.vec_i32(sec.next_u32()?, n_do_groups)?;
    sec.skip(3)?; // objectSourcesTotalCounts, maximumDrawOrders, minimumDrawOrders
    let draw_order_groups: Vec<MocDrawOrderGroup> = (0..n_do_groups)
        .map(|i| MocDrawOrderGroup { obj_begin: dg_beg[i], obj_count: dg_cnt[i] })
        .collect();

    let dgo_ty = r.vec_u32(sec.next_u32()?, n_do_group_objs)?;
    let dgo_idx = r.vec_i32(sec.next_u32()?, n_do_group_objs)?;
    let dgo_self = r.vec_i32(sec.next_u32()?, n_do_group_objs)?;
    let draw_order_group_objects: Vec<MocDrawOrderGroupObject> = (0..n_do_group_objs)
        .map(|i| MocDrawOrderGroupObject {
            is_part: dgo_ty[i] == 1,
            index: dgo_idx[i],
            self_index: dgo_self[i],
        })
        .collect();

    // 跳过 Glue(9) + GlueInfo(2) + GlueKeyforms(1) = 12 u32
    sec.skip(12)?;

    // V3.3+: WarpDeformer isQuadSource
    if version >= 2 {
        let is_quad = r.vec_u32(sec.next_u32()?, n_warps)?;
        for (wd, q) in warp_deformers.iter_mut().zip(is_quad) {
            wd.is_quad_source = q != 0;
        }
    }

    // V4.2+: MultiplyColor 与 BlendShape
    let mut mul_colors = Vec::new();
    let mut bs_param_bindings = Vec::new();
    let mut bs_keyform_bindings = Vec::new();
    let mut bs_warp_deformers = Vec::new();
    let mut bs_art_meshes = Vec::new();
    let mut bs_rot_deformers = Vec::new();
    let mut bs_constraint_indices = Vec::new();
    let mut bs_constraints = Vec::new();
    let mut bs_constraint_values = Vec::new();

    if version >= 4 {
        sec.skip(3)?; // ParameterExtensionOffsets
        let wd_col_beg = r.vec_i32(sec.next_u32()?, n_warps)?;
        let rd_col_beg = r.vec_i32(sec.next_u32()?, n_rots)?;
        let am_col_beg = r.vec_i32(sec.next_u32()?, n_meshes)?;
        for (wd, cb) in warp_deformers.iter_mut().zip(wd_col_beg) {
            wd.color_kf_begin = cb;
        }
        for (rd, cb) in rotation_deformers.iter_mut().zip(rd_col_beg) {
            rd.color_kf_begin = cb;
        }
        for (am, cb) in art_meshes.iter_mut().zip(am_col_beg) {
            am.color_kf_begin = cb;
        }

        let mul_r = r.vec_f32(sec.next_u32()?, n_mul_colors)?;
        let mul_g = r.vec_f32(sec.next_u32()?, n_mul_colors)?;
        let mul_b = r.vec_f32(sec.next_u32()?, n_mul_colors)?;
        mul_colors = (0..n_mul_colors).map(|i| [mul_r[i], mul_g[i], mul_b[i]]).collect();
        sec.skip(3)?; // ScreenColors

        let p_types = r.vec_u32(sec.next_u32()?, n_params)?;
        let p_bs_beg = r.vec_i32(sec.next_u32()?, n_params)?;
        let p_bs_cnt = r.vec_i32(sec.next_u32()?, n_params)?;
        for i in 0..n_params {
            parameters[i].is_blend_shape = p_types[i] == 1;
            parameters[i].bs_pb_begin = p_bs_beg[i];
            parameters[i].bs_pb_count = p_bs_cnt[i];
        }

        let bspb_kb = r.vec_i32(sec.next_u32()?, n_bs_pb)?;
        let bspb_kc = r.vec_i32(sec.next_u32()?, n_bs_pb)?;
        let bspb_base = r.vec_i32(sec.next_u32()?, n_bs_pb)?;
        bs_param_bindings = (0..n_bs_pb)
            .map(|i| MocBlendShapeParamBinding {
                keys_begin: bspb_kb[i],
                keys_count: bspb_kc[i],
                base_key_idx: bspb_base[i],
            })
            .collect();

        let bskb_pb = r.vec_i32(sec.next_u32()?, n_bs_kb)?;
        let bskb_kfb = r.vec_i32(sec.next_u32()?, n_bs_kb)?;
        let bskb_kfc = r.vec_i32(sec.next_u32()?, n_bs_kb)?;
        let bskb_cib = r.vec_i32(sec.next_u32()?, n_bs_kb)?;
        let bskb_cic = r.vec_i32(sec.next_u32()?, n_bs_kb)?;
        bs_keyform_bindings = (0..n_bs_kb)
            .map(|i| MocBlendShapeKeyformBinding {
                param_binding_idx: bskb_pb[i],
                kf_begin: bskb_kfb[i],
                kf_count: bskb_kfc[i],
                constraint_idx_begin: bskb_cib[i],
                constraint_idx_count: bskb_cic[i],
            })
            .collect();

        bs_warp_deformers = read_bs_targets(&r, &mut sec, n_bs_warps)?;
        bs_art_meshes = read_bs_targets(&r, &mut sec, n_bs_meshes)?;
        bs_constraint_indices = r.vec_i32(sec.next_u32()?, n_bs_ci)?;

        let bsc_p = r.vec_i32(sec.next_u32()?, n_bs_c)?;
        let bsc_vb = r.vec_i32(sec.next_u32()?, n_bs_c)?;
        let bsc_vc = r.vec_i32(sec.next_u32()?, n_bs_c)?;
        bs_constraints = (0..n_bs_c)
            .map(|i| MocBlendShapeConstraint {
                param_idx: bsc_p[i],
                value_begin: bsc_vb[i],
                value_count: bsc_vc[i],
            })
            .collect();

        let bscv_k = r.vec_f32(sec.next_u32()?, n_bs_cv)?;
        let bscv_w = r.vec_f32(sec.next_u32()?, n_bs_cv)?;
        bs_constraint_values = (0..n_bs_cv).map(|i| (bscv_k[i], bscv_w[i])).collect();

        // V5.0+: 按 Keyform 粒度的颜色索引及旋转变形器 BlendShape
        if version >= 5 {
            let w5_mul = r.vec_i32(sec.next_u32()?, n_warp_kfs)?;
            sec.skip(1)?; // screen
            for (kf, ci) in warp_keyforms.iter_mut().zip(w5_mul) {
                kf.mul_color_idx = ci;
            }
            let r5_mul = r.vec_i32(sec.next_u32()?, n_rot_kfs)?;
            sec.skip(1)?;
            for (kf, ci) in rot_keyforms.iter_mut().zip(r5_mul) {
                kf.mul_color_idx = ci;
            }
            let m5_mul = r.vec_i32(sec.next_u32()?, n_mesh_kfs)?;
            sec.skip(1)?;
            for (kf, ci) in art_mesh_keyforms.iter_mut().zip(m5_mul) {
                kf.mul_color_idx = ci;
            }
            sec.skip(3)?; // blendShapesParts
            bs_rot_deformers = read_bs_targets(&r, &mut sec, n_bs_rots)?;
        }
    }

    // 构建 ParameterBinding -> Parameter 反向索引
    let mut pb_to_param = vec![None; n_pb];
    let mut bs_pb_to_param = vec![None; n_bs_pb];
    for (p_idx, p) in parameters.iter().enumerate() {
        if p.pb_begin >= 0 && p.pb_count > 0 {
            let beg = p.pb_begin as usize;
            let end = beg.saturating_add(p.pb_count as usize).min(n_pb);
            for slot in &mut pb_to_param[beg..end] {
                *slot = Some(p_idx);
            }
        }
        if p.bs_pb_begin >= 0 && p.bs_pb_count > 0 {
            let beg = p.bs_pb_begin as usize;
            let end = beg.saturating_add(p.bs_pb_count as usize).min(n_bs_pb);
            for slot in &mut bs_pb_to_param[beg..end] {
                *slot = Some(p_idx);
            }
        }
    }

    Ok(Moc3Model {
        version,
        canvas,
        parts,
        deformers,
        warp_deformers,
        rotation_deformers,
        art_meshes,
        parameters,
        warp_keyforms,
        rot_keyforms,
        art_mesh_keyforms,
        keyform_positions,
        param_binding_indices,
        keyform_bindings,
        param_bindings,
        keys,
        uvs,
        position_indices,
        drawable_masks,
        draw_order_groups,
        draw_order_group_objects,
        mul_colors,
        bs_param_bindings,
        bs_keyform_bindings,
        bs_warp_deformers,
        bs_art_meshes,
        bs_rot_deformers,
        bs_constraint_indices,
        bs_constraints,
        bs_constraint_values,
        pb_to_param,
        bs_pb_to_param,
    })
}

fn read_bs_targets(
    r: &Reader<'_>,
    sec: &mut SecCursor<'_>,
    count: usize,
) -> Result<Vec<MocBlendShapeTarget>, String> {
    let target = r.vec_i32(sec.next_u32()?, count)?;
    let beg = r.vec_i32(sec.next_u32()?, count)?;
    let cnt = r.vec_i32(sec.next_u32()?, count)?;
    Ok((0..count)
        .map(|i| MocBlendShapeTarget {
            target_idx: target[i],
            binding_begin: beg[i],
            binding_count: cnt[i],
        })
        .collect())
}
