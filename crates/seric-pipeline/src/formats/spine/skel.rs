// 净室实现 Spine 3.8 二进制骨架 (.skel) 解码器，解码为标准 Spine 3.8 JSON Value 供统一管线导入

use serde_json::{Map, Value, json};

// 大端二进制顺序读取器
struct BinReader<'a> {
    data: &'a [u8],
    pos: usize,
    strings: Vec<String>,
}

impl<'a> BinReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            pos: 0,
            strings: Vec::new(),
        }
    }

    fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.pos)
    }

    //先按剩余字节验证元素个数，再按需分配解码缓冲区。
    fn checked_count(&self, count: usize, bytes: usize) -> Result<usize, String> {
        if count > self.remaining() / bytes { return Err(format!("Spine 数组超出文件边界（偏移 {}，数量 {count}）", self.pos)); }
        Ok(count)
    }

    fn read_u8(&mut self) -> Result<u8, String> {
        let b = *self
            .data
            .get(self.pos)
            .ok_or_else(|| format!("Spine .skel 数据意外截断（偏移 {}）", self.pos))?;
        self.pos += 1;
        Ok(b)
    }

    fn read_i8(&mut self) -> Result<i8, String> {
        Ok(self.read_u8()? as i8)
    }

    fn read_bool(&mut self) -> Result<bool, String> {
        Ok(self.read_u8()? != 0)
    }

    fn read_u16(&mut self) -> Result<u16, String> {
        let b0 = self.read_u8()?;
        let b1 = self.read_u8()?;
        Ok(u16::from_be_bytes([b0, b1]))
    }

    fn read_u32(&mut self) -> Result<u32, String> {
        let bytes = [
            self.read_u8()?,
            self.read_u8()?,
            self.read_u8()?,
            self.read_u8()?,
        ];
        Ok(u32::from_be_bytes(bytes))
    }

    fn read_f32(&mut self) -> Result<f32, String> {
        let value = f32::from_bits(self.read_u32()?);
        if !value.is_finite() { return Err(format!("Spine 数值无效（偏移 {}）", self.pos - 4)); }
        Ok(value)
    }

    fn read_varint(&mut self, optimize_positive: bool) -> Result<i32, String> {
        let mut b = self.read_u8()?;
        let mut res = (b & 0x7F) as i32;
        if (b & 0x80) != 0 {
            b = self.read_u8()?;
            res |= ((b & 0x7F) as i32) << 7;
            if (b & 0x80) != 0 {
                b = self.read_u8()?;
                res |= ((b & 0x7F) as i32) << 14;
                if (b & 0x80) != 0 {
                    b = self.read_u8()?;
                    res |= ((b & 0x7F) as i32) << 21;
                    if (b & 0x80) != 0 {
                        b = self.read_u8()?;
                        res |= ((b & 0x7F) as i32) << 28;
                    }
                }
            }
        }
        if optimize_positive {
            Ok(res)
        } else {
            Ok(((res as u32) >> 1) as i32 ^ -(res & 1))
        }
    }

    fn read_string(&mut self) -> Result<Option<String>, String> {
        let count = self.read_varint(true)?;
        if count <= 0 {
            return Ok(None);
        }
        if count == 1 {
            return Ok(Some(String::new()));
        }
        let len = (count - 1) as usize;
        if self.pos + len > self.data.len() {
            return Err(format!(
                "Spine .skel 字符串越界（偏移 {}，长度 {}）",
                self.pos, len
            ));
        }
        let s = String::from_utf8_lossy(&self.data[self.pos..self.pos + len]).into_owned();
        self.pos += len;
        Ok(Some(s))
    }

    fn read_string_ref(&mut self) -> Result<Option<String>, String> {
        let idx = self.read_varint(true)?;
        if idx <= 0 {
            return Ok(None);
        }
        let i = (idx - 1) as usize;
        self.strings
            .get(i)
            .cloned()
            .ok_or_else(|| format!("Spine .skel 字符串表索引越界: {i}"))
            .map(Some)
    }

    fn read_float_array(&mut self, n: usize) -> Result<Vec<f32>, String> {
        let mut out = Vec::with_capacity(self.checked_count(n, 4)?);
        for _ in 0..n {
            out.push(self.read_f32()?);
        }
        Ok(out)
    }

    fn read_short_array(&mut self) -> Result<Vec<u32>, String> {
        let n = self.read_varint(true)?.max(0) as usize;
        let mut out = Vec::with_capacity(self.checked_count(n, 2)?);
        for _ in 0..n {
            out.push(self.read_u16()? as u32);
        }
        Ok(out)
    }

    fn read_vertices(&mut self, vertex_count: usize) -> Result<Vec<f32>, String> {
        let has_weights = self.read_bool()?;
        if !has_weights {
            return self.read_float_array(vertex_count * 2);
        }
        let mut out = Vec::with_capacity(self.checked_count(vertex_count, 1)?);
        for _ in 0..vertex_count {
            let bone_count = self.read_varint(true)?.max(0) as usize;
            out.push(bone_count as f32);
            for _ in 0..bone_count {
                out.push(self.read_varint(true)? as f32);
                out.push(self.read_f32()?);
                out.push(self.read_f32()?);
                out.push(self.read_f32()?);
            }
        }
        Ok(out)
    }

    fn read_curve(&mut self, obj: &mut Map<String, Value>) -> Result<(), String> {
        match self.read_u8()? {
            0 => {}
            1 => {
                obj.insert("curve".to_string(), json!("stepped"));
            }
            2 => {
                let cx1 = self.read_f32()?;
                let cy1 = self.read_f32()?;
                let cx2 = self.read_f32()?;
                let cy2 = self.read_f32()?;
                obj.insert("curve".to_string(), json!([cx1, cy1, cx2, cy2]));
            }
            other => return Err(format!("未知 Spine 3.8 曲线类型编号: {other}")),
        }
        Ok(())
    }
}

struct EventMeta {
    name: String,
    string_val: String,
    has_audio: bool,
}

// 自动探测并解码 Spine 3.8 或 4.0~4.3 二进制 .skel 字节流为标准 JSON Value
pub fn decode_skel_to_json(bytes: &[u8]) -> Result<Value, String> {
    if super::skel_v4::is_skel_4x(bytes) {
        super::skel_v4::decode_skel_4x_to_json(bytes)
    } else {
        decode_skel_38_to_json(bytes)
    }
}

// 解码 Spine 3.8 二进制 .skel 字节流为标准 Spine 3.8 JSON Value
pub fn decode_skel_38_to_json(bytes: &[u8]) -> Result<Value, String> {
    let mut r = BinReader::new(bytes);

    let hash = r.read_string()?.unwrap_or_default();
    let version = r.read_string()?.unwrap_or_default();
    if !version.starts_with("3.8") {
        return Err(format!(
            "当前二进制 .skel 解码器支持 Spine 3.8.x，检测到版本: '{version}'"
        ));
    }

    let x = r.read_f32()?;
    let y = r.read_f32()?;
    let width = r.read_f32()?;
    let height = r.read_f32()?;
    let nonessential = r.read_bool()?;
    let mut fps = 30.0_f32;
    let mut images_path = String::new();
    if nonessential {
        fps = r.read_f32()?;
        images_path = r.read_string()?.unwrap_or_default();
        let _audio_path = r.read_string()?;
    }

    // 共享字符串池
    let str_count = r.read_varint(true)?.max(0) as usize;
    let mut table = Vec::with_capacity(r.checked_count(str_count, 1)?);
    for _ in 0..str_count {
        table.push(r.read_string()?.unwrap_or_default());
    }
    r.strings = table;

    // 骨骼列表
    let bone_count = r.read_varint(true)?.max(0) as usize;
    let mut bone_names: Vec<String> = Vec::with_capacity(r.checked_count(bone_count, 1)?);
    let mut bones_json: Vec<Value> = Vec::with_capacity(r.checked_count(bone_count, 1)?);
    for i in 0..bone_count {
        let name = r.read_string()?.unwrap_or_else(|| format!("bone_{i}"));
        let parent = if i == 0 {
            None
        } else {
            Some(r.read_varint(true)?.max(0) as usize)
        };
        let rotation = r.read_f32()?;
        let bx = r.read_f32()?;
        let by = r.read_f32()?;
        let scale_x = r.read_f32()?;
        let scale_y = r.read_f32()?;
        let shear_x = r.read_f32()?;
        let shear_y = r.read_f32()?;
        let length = r.read_f32()?;
        let tmode = r.read_varint(true)?;
        let _skin_req = r.read_bool()?;
        if nonessential {
            let _color = r.read_u32()?;
        }

        let mut m = Map::new();
        m.insert("name".to_string(), json!(name));
        if let Some(p) = parent
            && let Some(pn) = bone_names.get(p)
        {
            m.insert("parent".to_string(), json!(pn));
        }
        m.insert("length".to_string(), json!(length));
        m.insert("x".to_string(), json!(bx));
        m.insert("y".to_string(), json!(by));
        m.insert("rotation".to_string(), json!(rotation));
        m.insert("scaleX".to_string(), json!(scale_x));
        m.insert("scaleY".to_string(), json!(scale_y));
        m.insert("shearX".to_string(), json!(shear_x));
        m.insert("shearY".to_string(), json!(shear_y));
        let tmode_str = match tmode {
            1 => "onlyTranslation",
            2 => "noRotationOrReflection",
            3 => "noScale",
            4 => "noScaleOrReflection",
            _ => "normal",
        };
        m.insert("transform".to_string(), json!(tmode_str));
        bone_names.push(name);
        bones_json.push(Value::Object(m));
    }

    // 插槽列表
    let slot_count = r.read_varint(true)?.max(0) as usize;
    let mut slot_names: Vec<String> = Vec::with_capacity(r.checked_count(slot_count, 1)?);
    let mut slots_json: Vec<Value> = Vec::with_capacity(r.checked_count(slot_count, 1)?);
    for i in 0..slot_count {
        let name = r.read_string()?.unwrap_or_else(|| format!("slot_{i}"));
        let bone_idx = r.read_varint(true)?.max(0) as usize;
        let color = r.read_u32()?;
        let dark = r.read_u32()?;
        let att_name = r.read_string_ref()?;
        let blend = r.read_varint(true)?;

        let mut m = Map::new();
        m.insert("name".to_string(), json!(name));
        m.insert(
            "bone".to_string(),
            json!(bone_names.get(bone_idx).map(String::as_str).unwrap_or("root")),
        );
        m.insert("color".to_string(), json!(format!("{color:08x}")));
        if dark != u32::MAX {
            m.insert("dark".to_string(), json!(format!("{:06x}", dark & 0x00FF_FFFF)));
        }
        if let Some(a) = att_name {
            m.insert("attachment".to_string(), json!(a));
        }
        let blend_str = match blend {
            1 => "additive",
            2 => "multiply",
            3 => "screen",
            _ => "normal",
        };
        m.insert("blend".to_string(), json!(blend_str));
        slot_names.push(name);
        slots_json.push(Value::Object(m));
    }

    // IK 约束
    let ik_count = r.read_varint(true)?.max(0) as usize;
    let mut ik_names = Vec::with_capacity(r.checked_count(ik_count, 1)?);
    let mut ik_json = Vec::with_capacity(r.checked_count(ik_count, 1)?);
    for _ in 0..ik_count {
        let name = r.read_string()?.unwrap_or_default();
        let order = r.read_varint(true)?;
        let _skin_req = r.read_bool()?;
        let nb = r.read_varint(true)?.max(0) as usize;
        let mut bnames = Vec::with_capacity(r.checked_count(nb, 1)?);
        for _ in 0..nb {
            let bi = r.read_varint(true)?.max(0) as usize;
            if let Some(bn) = bone_names.get(bi) {
                bnames.push(bn.clone());
            }
        }
        let target_i = r.read_varint(true)?.max(0) as usize;
        let mix = r.read_f32()?;
        let softness = r.read_f32()?;
        let bend = r.read_i8()?;
        let compress = r.read_bool()?;
        let stretch = r.read_bool()?;
        let uniform = r.read_bool()?;
        ik_names.push(name.clone());
        ik_json.push(json!({
            "name": name,
            "order": order,
            "bones": bnames,
            "target": bone_names.get(target_i).map(String::as_str).unwrap_or("root"),
            "mix": mix,
            "softness": softness,
            "bendPositive": bend >= 0,
            "compress": compress,
            "stretch": stretch,
            "uniform": uniform,
        }));
    }

    // Transform 约束
    let tc_count = r.read_varint(true)?.max(0) as usize;
    let mut tc_names = Vec::with_capacity(r.checked_count(tc_count, 1)?);
    let mut tc_json = Vec::with_capacity(r.checked_count(tc_count, 1)?);
    for _ in 0..tc_count {
        let name = r.read_string()?.unwrap_or_default();
        let order = r.read_varint(true)?;
        let _skin_req = r.read_bool()?;
        let nb = r.read_varint(true)?.max(0) as usize;
        let mut bnames = Vec::with_capacity(r.checked_count(nb, 1)?);
        for _ in 0..nb {
            let bi = r.read_varint(true)?.max(0) as usize;
            if let Some(bn) = bone_names.get(bi) {
                bnames.push(bn.clone());
            }
        }
        let target_i = r.read_varint(true)?.max(0) as usize;
        let local = r.read_bool()?;
        let relative = r.read_bool()?;
        let off_rot = r.read_f32()?;
        let off_x = r.read_f32()?;
        let off_y = r.read_f32()?;
        let off_sx = r.read_f32()?;
        let off_sy = r.read_f32()?;
        let off_shy = r.read_f32()?;
        let rot_mix = r.read_f32()?;
        let tr_mix = r.read_f32()?;
        let sc_mix = r.read_f32()?;
        let sh_mix = r.read_f32()?;
        tc_names.push(name.clone());
        tc_json.push(json!({
            "name": name,
            "order": order,
            "bones": bnames,
            "target": bone_names.get(target_i).map(String::as_str).unwrap_or("root"),
            "local": local,
            "relative": relative,
            "rotation": off_rot,
            "x": off_x,
            "y": off_y,
            "scaleX": off_sx,
            "scaleY": off_sy,
            "shearY": off_shy,
            "rotateMix": rot_mix,
            "translateMix": tr_mix,
            "scaleMix": sc_mix,
            "shearMix": sh_mix,
        }));
    }

    // Path 约束
    let pc_count = r.read_varint(true)?.max(0) as usize;
    let mut pc_names = Vec::with_capacity(r.checked_count(pc_count, 1)?);
    let mut pc_json = Vec::with_capacity(r.checked_count(pc_count, 1)?);
    for _ in 0..pc_count {
        let name = r.read_string()?.unwrap_or_default();
        let order = r.read_varint(true)?;
        let _skin_req = r.read_bool()?;
        let nb = r.read_varint(true)?.max(0) as usize;
        let mut bnames = Vec::with_capacity(r.checked_count(nb, 1)?);
        for _ in 0..nb {
            let bi = r.read_varint(true)?.max(0) as usize;
            if let Some(bn) = bone_names.get(bi) {
                bnames.push(bn.clone());
            }
        }
        let target_slot = r.read_varint(true)?.max(0) as usize;
        let pos_mode = r.read_varint(true)?;
        let spc_mode = r.read_varint(true)?;
        let rot_mode = r.read_varint(true)?;
        let off_rot = r.read_f32()?;
        let position = r.read_f32()?;
        let spacing = r.read_f32()?;
        let rot_mix = r.read_f32()?;
        let tr_mix = r.read_f32()?;
        let pos_mode_str = if pos_mode == 0 { "fixed" } else { "percent" };
        let spc_mode_str = match spc_mode {
            0 => "length",
            1 => "fixed",
            _ => "percent",
        };
        let rot_mode_str = match rot_mode {
            1 => "chain",
            2 => "chainScale",
            _ => "tangent",
        };
        pc_names.push(name.clone());
        pc_json.push(json!({
            "name": name,
            "order": order,
            "bones": bnames,
            "target": slot_names.get(target_slot).map(String::as_str).unwrap_or(""),
            "positionMode": pos_mode_str,
            "spacingMode": spc_mode_str,
            "rotateMode": rot_mode_str,
            "rotation": off_rot,
            "position": position,
            "spacing": spacing,
            "rotateMix": rot_mix,
            "translateMix": tr_mix,
        }));
    }

    // 皮肤与附件（默认皮肤 + 命名皮肤）
    let mut skin_names: Vec<String> = Vec::new();
    let mut skins_json: Vec<Value> = Vec::new();
    let default_skin = read_skin(&mut r, true, nonessential, &slot_names)?;
    skin_names.push("default".to_string());
    skins_json.push(default_skin);

    let extra_skins = r.read_varint(true)?.max(0) as usize;
    for _ in 0..extra_skins {
        let skin_val = read_skin(&mut r, false, nonessential, &slot_names)?;
        let sname = skin_val
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("skin")
            .to_string();
        skin_names.push(sname);
        skins_json.push(skin_val);
    }

    // 顶层事件表
    let ev_count = r.read_varint(true)?.max(0) as usize;
    let mut event_metas: Vec<EventMeta> = Vec::with_capacity(r.checked_count(ev_count, 1)?);
    let mut events_def = Map::new();
    for _ in 0..ev_count {
        let name = r.read_string_ref()?.unwrap_or_else(|| "event".to_string());
        let iv = r.read_varint(false)?;
        let fv = r.read_f32()?;
        let sv = r.read_string()?.unwrap_or_default();
        let audio = r.read_string()?.unwrap_or_default();
        let has_audio = !audio.is_empty();
        if has_audio {
            let _vol = r.read_f32()?;
            let _bal = r.read_f32()?;
        }
        events_def.insert(
            name.clone(),
            json!({ "int": iv, "float": fv, "string": sv }),
        );
        event_metas.push(EventMeta {
            name,
            string_val: sv,
            has_audio,
        });
    }

    // 动画轨道表
    let anim_count = r.read_varint(true)?.max(0) as usize;
    let mut anims_map = Map::new();
    for _ in 0..anim_count {
        let name = r.read_string()?.unwrap_or_else(|| "anim".to_string());
        let anim_val = read_animation(
            &mut r,
            &bone_names,
            &slot_names,
            &ik_names,
            &tc_names,
            &pc_names,
            &skin_names,
            &event_metas,
        )?;
        anims_map.insert(name, anim_val);
    }

    let mut root = Map::new();
    root.insert(
        "skeleton".to_string(),
        json!({
            "hash": hash,
            "spine": version,
            "x": x,
            "y": y,
            "width": width,
            "height": height,
            "fps": fps,
            "images": images_path,
            "remainingBytes": r.remaining()
        }),
    );
    root.insert("bones".to_string(), Value::Array(bones_json));
    root.insert("slots".to_string(), Value::Array(slots_json));
    if !ik_json.is_empty() {
        root.insert("ik".to_string(), Value::Array(ik_json));
    }
    if !tc_json.is_empty() {
        root.insert("transform".to_string(), Value::Array(tc_json));
    }
    if !pc_json.is_empty() {
        root.insert("path".to_string(), Value::Array(pc_json));
    }
    root.insert("skins".to_string(), Value::Array(skins_json));
    if !events_def.is_empty() {
        root.insert("events".to_string(), Value::Object(events_def));
    }
    root.insert("animations".to_string(), Value::Object(anims_map));

    Ok(Value::Object(root))
}

fn read_skin(
    r: &mut BinReader<'_>,
    is_default: bool,
    nonessential: bool,
    slot_names: &[String],
) -> Result<Value, String> {
    let name = if is_default {
        "default".to_string()
    } else {
        let n = r.read_string_ref()?.unwrap_or_else(|| "skin".to_string());
        // 跳过皮肤专属骨骼及三类约束索引表
        for _ in 0..4 {
            let cnt = r.read_varint(true)?.max(0) as usize;
            for _ in 0..cnt {
                let _ = r.read_varint(true)?;
            }
        }
        n
    };

    let slot_count = r.read_varint(true)?.max(0) as usize;
    let mut attachments_map = Map::new();
    for _ in 0..slot_count {
        let slot_idx = r.read_varint(true)?.max(0) as usize;
        let att_count = r.read_varint(true)?.max(0) as usize;
        let mut slot_atts = Map::new();
        for _ in 0..att_count {
            let key_name = r.read_string_ref()?.unwrap_or_default();
            let att_val = read_attachment(r, &key_name, nonessential, slot_names)?;
            if !att_val.is_null() {
                slot_atts.insert(key_name, att_val);
            }
        }
        if let Some(sname) = slot_names.get(slot_idx)
            && !slot_atts.is_empty()
        {
            attachments_map.insert(sname.clone(), Value::Object(slot_atts));
        }
    }

    Ok(json!({
        "name": name,
        "attachments": Value::Object(attachments_map)
    }))
}

fn read_attachment(
    r: &mut BinReader<'_>,
    key_name: &str,
    nonessential: bool,
    slot_names: &[String],
) -> Result<Value, String> {
    let name = r.read_string_ref()?.unwrap_or_else(|| key_name.to_string());
    let att_type = r.read_u8()?;
    match att_type {
        0 => {
            // Region
            let path = r.read_string_ref()?.unwrap_or_else(|| name.clone());
            let rotation = r.read_f32()?;
            let x = r.read_f32()?;
            let y = r.read_f32()?;
            let scale_x = r.read_f32()?;
            let scale_y = r.read_f32()?;
            let width = r.read_f32()?;
            let height = r.read_f32()?;
            let color = r.read_u32()?;
            Ok(json!({
                "type": "region",
                "name": name,
                "path": path,
                "rotation": rotation,
                "x": x,
                "y": y,
                "scaleX": scale_x,
                "scaleY": scale_y,
                "width": width,
                "height": height,
                "color": format!("{color:08x}"),
            }))
        }
        1 => {
            // BoundingBox
            let vc = r.read_varint(true)?.max(0) as usize;
            let _verts = r.read_vertices(vc)?;
            if nonessential {
                let _color = r.read_u32()?;
            }
            Ok(Value::Null)
        }
        2 => {
            // Mesh
            let path = r.read_string_ref()?.unwrap_or_else(|| name.clone());
            let color = r.read_u32()?;
            let vc = r.read_varint(true)?.max(0) as usize;
            let uvs = r.read_float_array(vc * 2)?;
            let triangles = r.read_short_array()?;
            let vertices = r.read_vertices(vc)?;
            let _hull = r.read_varint(true)?;
            if nonessential {
                let _edges = r.read_short_array()?;
                let _w = r.read_f32()?;
                let _h = r.read_f32()?;
            }
            Ok(json!({
                "type": "mesh",
                "name": name,
                "path": path,
                "color": format!("{color:08x}"),
                "uvs": uvs,
                "triangles": triangles,
                "vertices": vertices,
            }))
        }
        3 => {
            // LinkedMesh
            let path = r.read_string_ref()?.unwrap_or_else(|| name.clone());
            let color = r.read_u32()?;
            let skin = r.read_string_ref()?;
            let parent = r.read_string_ref()?;
            let _deform = r.read_bool()?;
            if nonessential {
                let _w = r.read_f32()?;
                let _h = r.read_f32()?;
            }
            Ok(json!({
                "type": "linkedmesh",
                "name": name,
                "path": path,
                "color": format!("{color:08x}"),
                "skin": skin,
                "parent": parent,
            }))
        }
        4 => {
            // Path
            let closed = r.read_bool()?;
            let _const_speed = r.read_bool()?;
            let vc = r.read_varint(true)?.max(0) as usize;
            let vertices = r.read_vertices(vc)?;
            let _lengths = r.read_float_array(vc / 3)?;
            if nonessential {
                let _color = r.read_u32()?;
            }
            Ok(json!({
                "type": "path",
                "name": name,
                "closed": closed,
                "vertexCount": vc,
                "vertices": vertices,
            }))
        }
        5 => {
            // Point
            let _rot = r.read_f32()?;
            let _x = r.read_f32()?;
            let _y = r.read_f32()?;
            if nonessential {
                let _color = r.read_u32()?;
            }
            Ok(Value::Null)
        }
        6 => {
            // Clipping
            let end_slot_raw = r.read_varint(true)?;
            let vc = r.read_varint(true)?.max(0) as usize;
            let vertices = r.read_vertices(vc)?;
            if nonessential {
                let _color = r.read_u32()?;
            }
            let end_name = if end_slot_raw >= 0 {
                slot_names.get(end_slot_raw as usize).cloned()
            } else {
                None
            };
            Ok(json!({
                "type": "clipping",
                "name": name,
                "end": end_name,
                "vertexCount": vc,
                "vertices": vertices,
            }))
        }
        other => Err(format!("未知 Spine 3.8 附件类型编号: {other}")),
    }
}

#[allow(clippy::too_many_arguments)]
fn read_animation(
    r: &mut BinReader<'_>,
    bone_names: &[String],
    slot_names: &[String],
    ik_names: &[String],
    tc_names: &[String],
    pc_names: &[String],
    skin_names: &[String],
    event_metas: &[EventMeta],
) -> Result<Value, String> {
    let mut anim_obj = Map::new();

    // 1. 插槽轨道
    let ns = r.read_varint(true)?.max(0) as usize;
    let mut slots_map = Map::new();
    for _ in 0..ns {
        let slot_idx = r.read_varint(true)?.max(0) as usize;
        let nt = r.read_varint(true)?.max(0) as usize;
        let mut sm = Map::new();
        for _ in 0..nt {
            let tl_type = r.read_u8()?;
            let fc = r.read_varint(true)?.max(0) as usize;
            match tl_type {
                0 => {
                    let mut arr = Vec::with_capacity(r.checked_count(fc, 1)?);
                    for _ in 0..fc {
                        let time = r.read_f32()?;
                        let name = r.read_string_ref()?;
                        arr.push(json!({ "time": time, "name": name }));
                    }
                    sm.insert("attachment".to_string(), Value::Array(arr));
                }
                1 => {
                    let mut arr = Vec::with_capacity(r.checked_count(fc, 1)?);
                    for i in 0..fc {
                        let time = r.read_f32()?;
                        let col = r.read_u32()?;
                        let mut k = Map::new();
                        k.insert("time".to_string(), json!(time));
                        k.insert("color".to_string(), json!(format!("{col:08x}")));
                        if i + 1 < fc {
                            r.read_curve(&mut k)?;
                        }
                        arr.push(Value::Object(k));
                    }
                    sm.insert("color".to_string(), Value::Array(arr));
                }
                2 => {
                    let mut arr = Vec::with_capacity(r.checked_count(fc, 1)?);
                    for i in 0..fc {
                        let time = r.read_f32()?;
                        let light = r.read_u32()?;
                        let dark = r.read_u32()?;
                        let mut k = Map::new();
                        k.insert("time".to_string(), json!(time));
                        k.insert("light".to_string(), json!(format!("{light:08x}")));
                        k.insert(
                            "dark".to_string(),
                            json!(format!("{:06x}", dark & 0x00FF_FFFF)),
                        );
                        if i + 1 < fc {
                            r.read_curve(&mut k)?;
                        }
                        arr.push(Value::Object(k));
                    }
                    sm.insert("rgba2".to_string(), Value::Array(arr));
                }
                other => return Err(format!("未知 Spine 3.8 插槽轨道类型: {other}")),
            }
        }
        if let Some(sn) = slot_names.get(slot_idx) {
            slots_map.insert(sn.clone(), Value::Object(sm));
        }
    }
    if !slots_map.is_empty() {
        anim_obj.insert("slots".to_string(), Value::Object(slots_map));
    }

    // 2. 骨骼轨道
    let nb = r.read_varint(true)?.max(0) as usize;
    let mut bones_map = Map::new();
    for _ in 0..nb {
        let bone_idx = r.read_varint(true)?.max(0) as usize;
        let nt = r.read_varint(true)?.max(0) as usize;
        let mut bm = Map::new();
        for _ in 0..nt {
            let tl_type = r.read_u8()?;
            let fc = r.read_varint(true)?.max(0) as usize;
            match tl_type {
                0 => {
                    let mut arr = Vec::with_capacity(r.checked_count(fc, 1)?);
                    for i in 0..fc {
                        let time = r.read_f32()?;
                        let angle = r.read_f32()?;
                        let mut k = Map::new();
                        k.insert("time".to_string(), json!(time));
                        k.insert("angle".to_string(), json!(angle));
                        if i + 1 < fc {
                            r.read_curve(&mut k)?;
                        }
                        arr.push(Value::Object(k));
                    }
                    bm.insert("rotate".to_string(), Value::Array(arr));
                }
                1..=3 => {
                    let key_name = match tl_type {
                        1 => "translate",
                        2 => "scale",
                        _ => "shear",
                    };
                    let mut arr = Vec::with_capacity(r.checked_count(fc, 1)?);
                    for i in 0..fc {
                        let time = r.read_f32()?;
                        let vx = r.read_f32()?;
                        let vy = r.read_f32()?;
                        let mut k = Map::new();
                        k.insert("time".to_string(), json!(time));
                        k.insert("x".to_string(), json!(vx));
                        k.insert("y".to_string(), json!(vy));
                        if i + 1 < fc {
                            r.read_curve(&mut k)?;
                        }
                        arr.push(Value::Object(k));
                    }
                    bm.insert(key_name.to_string(), Value::Array(arr));
                }
                other => return Err(format!("未知 Spine 3.8 骨骼轨道类型: {other}")),
            }
        }
        if let Some(bn) = bone_names.get(bone_idx) {
            bones_map.insert(bn.clone(), Value::Object(bm));
        }
    }
    if !bones_map.is_empty() {
        anim_obj.insert("bones".to_string(), Value::Object(bones_map));
    }

    // 3. IK 约束轨道（记录动画过程中的 IK 开关、混合权重与弯曲方向变化）
    let ni = r.read_varint(true)?.max(0) as usize;
    let mut ik_map = Map::new();
    for _ in 0..ni {
        let ik_idx = r.read_varint(true)?.max(0) as usize;
        let fc = r.read_varint(true)?.max(0) as usize;
        let mut arr = Vec::with_capacity(r.checked_count(fc, 1)?);
        for i in 0..fc {
            let time = r.read_f32()?;
            let mix = r.read_f32()?;
            let softness = r.read_f32()?;
            let bend = r.read_i8()?;
            let compress = r.read_bool()?;
            let stretch = r.read_bool()?;
            let mut k = Map::new();
            k.insert("time".to_string(), json!(time));
            k.insert("mix".to_string(), json!(mix));
            k.insert("softness".to_string(), json!(softness));
            k.insert("bendPositive".to_string(), json!(bend >= 0));
            k.insert("compress".to_string(), json!(compress));
            k.insert("stretch".to_string(), json!(stretch));
            if i + 1 < fc {
                r.read_curve(&mut k)?;
            }
            arr.push(Value::Object(k));
        }
        if let Some(ik_name) = ik_names.get(ik_idx) {
            ik_map.insert(ik_name.clone(), Value::Array(arr));
        }
    }
    if !ik_map.is_empty() {
        anim_obj.insert("ik".to_string(), Value::Object(ik_map));
    }

    // 4. Transform 约束轨道
    let ntc = r.read_varint(true)?.max(0) as usize;
    let mut tc_map = Map::new();
    for _ in 0..ntc {
        let tc_idx = r.read_varint(true)?.max(0) as usize;
        let fc = r.read_varint(true)?.max(0) as usize;
        let mut arr = Vec::with_capacity(r.checked_count(fc, 1)?);
        for i in 0..fc {
            let time = r.read_f32()?;
            let rm = r.read_f32()?;
            let tm = r.read_f32()?;
            let sm = r.read_f32()?;
            let shm = r.read_f32()?;
            let mut k = Map::new();
            k.insert("time".to_string(), json!(time));
            k.insert("rotateMix".to_string(), json!(rm));
            k.insert("translateMix".to_string(), json!(tm));
            k.insert("scaleMix".to_string(), json!(sm));
            k.insert("shearMix".to_string(), json!(shm));
            if i + 1 < fc {
                r.read_curve(&mut k)?;
            }
            arr.push(Value::Object(k));
        }
        if let Some(tc_name) = tc_names.get(tc_idx) {
            tc_map.insert(tc_name.clone(), Value::Array(arr));
        }
    }
    if !tc_map.is_empty() {
        anim_obj.insert("transform".to_string(), Value::Object(tc_map));
    }

    // 5. Path 约束轨道
    let np = r.read_varint(true)?.max(0) as usize;
    let mut pc_map = Map::new();
    for _ in 0..np {
        let pc_idx = r.read_varint(true)?.max(0) as usize;
        let nt = r.read_varint(true)?.max(0) as usize;
        let mut pm = Map::new();
        for _ in 0..nt {
            let tl_type = r.read_u8()?;
            let fc = r.read_varint(true)?.max(0) as usize;
            let mut arr = Vec::with_capacity(r.checked_count(fc, 1)?);
            for i in 0..fc {
                let time = r.read_f32()?;
                let v1 = r.read_f32()?;
                let mut k = Map::new();
                k.insert("time".to_string(), json!(time));
                match tl_type {
                    0 => {
                        k.insert("position".to_string(), json!(v1));
                    }
                    1 => {
                        k.insert("spacing".to_string(), json!(v1));
                    }
                    2 => {
                        let v2 = r.read_f32()?;
                        k.insert("rotateMix".to_string(), json!(v1));
                        k.insert("translateMix".to_string(), json!(v2));
                    }
                    _ => {}
                }
                if i + 1 < fc {
                    r.read_curve(&mut k)?;
                }
                arr.push(Value::Object(k));
            }
            let tl_key = match tl_type {
                0 => "position",
                1 => "spacing",
                2 => "mix",
                _ => continue,
            };
            pm.insert(tl_key.to_string(), Value::Array(arr));
        }
        if let Some(pc_name) = pc_names.get(pc_idx)
            && !pm.is_empty()
        {
            pc_map.insert(pc_name.clone(), Value::Object(pm));
        }
    }
    if !pc_map.is_empty() {
        anim_obj.insert("path".to_string(), Value::Object(pc_map));
    }

    // 6. Deform (FFD) 网格变形轨道
    let nd = r.read_varint(true)?.max(0) as usize;
    let mut deform_skins = Map::new();
    for _ in 0..nd {
        let skin_idx = r.read_varint(true)?.max(0) as usize;
        let sname = skin_names
            .get(skin_idx)
            .cloned()
            .unwrap_or_else(|| "default".to_string());
        let ns_def = r.read_varint(true)?.max(0) as usize;
        let mut slots_def = Map::new();
        for _ in 0..ns_def {
            let slot_idx = r.read_varint(true)?.max(0) as usize;
            let na = r.read_varint(true)?.max(0) as usize;
            let mut atts_def = Map::new();
            for _ in 0..na {
                let att_name = r.read_string_ref()?.unwrap_or_default();
                let fc = r.read_varint(true)?.max(0) as usize;
                let mut frames = Vec::with_capacity(r.checked_count(fc, 1)?);
                for i in 0..fc {
                    let time = r.read_f32()?;
                    let end = r.read_varint(true)?.max(0) as usize;
                    let mut k = Map::new();
                    k.insert("time".to_string(), json!(time));
                    if end > 0 {
                        let start = r.read_varint(true)?.max(0) as usize;
                        let verts = r.read_float_array(end)?;
                        k.insert("offset".to_string(), json!(start));
                        k.insert("vertices".to_string(), json!(verts));
                    }
                    if i + 1 < fc {
                        r.read_curve(&mut k)?;
                    }
                    frames.push(Value::Object(k));
                }
                atts_def.insert(att_name, Value::Array(frames));
            }
            if let Some(sn) = slot_names.get(slot_idx) {
                slots_def.insert(sn.clone(), Value::Object(atts_def));
            }
        }
        deform_skins.insert(sname, Value::Object(slots_def));
    }
    if !deform_skins.is_empty() {
        anim_obj.insert("deform".to_string(), Value::Object(deform_skins));
    }

    // 7. 绘制顺序轨道
    let ndo = r.read_varint(true)?.max(0) as usize;
    if ndo > 0 {
        let mut draw_arr = Vec::with_capacity(r.checked_count(ndo, 1)?);
        for _ in 0..ndo {
            let time = r.read_f32()?;
            let oc = r.read_varint(true)?.max(0) as usize;
            let mut offsets = Vec::with_capacity(r.checked_count(oc, 1)?);
            for _ in 0..oc {
                let slot_idx = r.read_varint(true)?.max(0) as usize;
                let offset = r.read_varint(true)?;
                if let Some(sn) = slot_names.get(slot_idx) {
                    offsets.push(json!({ "slot": sn, "offset": offset }));
                }
            }
            draw_arr.push(json!({ "time": time, "offsets": offsets }));
        }
        anim_obj.insert("drawOrder".to_string(), Value::Array(draw_arr));
    }

    // 8. 事件轨道
    let nev = r.read_varint(true)?.max(0) as usize;
    if nev > 0 {
        let mut ev_arr = Vec::with_capacity(r.checked_count(nev, 1)?);
        for _ in 0..nev {
            let time = r.read_f32()?;
            let ev_idx = r.read_varint(true)?.max(0) as usize;
            let iv = r.read_varint(false)?;
            let fv = r.read_f32()?;
            let has_str = r.read_bool()?;
            let meta = event_metas.get(ev_idx);
            let sv = if has_str {
                r.read_string()?.unwrap_or_default()
            } else {
                meta.map(|m| m.string_val.clone()).unwrap_or_default()
            };
            if meta.is_some_and(|m| m.has_audio) {
                let _vol = r.read_f32()?;
                let _bal = r.read_f32()?;
            }
            ev_arr.push(json!({
                "time": time,
                "name": meta.map(|m| m.name.as_str()).unwrap_or("event"),
                "int": iv,
                "float": fv,
                "string": sv,
            }));
        }
        anim_obj.insert("events".to_string(), Value::Array(ev_arr));
    }

    Ok(Value::Object(anim_obj))
}
