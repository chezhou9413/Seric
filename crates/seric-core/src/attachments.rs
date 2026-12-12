//定位动画、皮肤与插槽当前使用的附件，共用同一套读写规则，并负责链接网格几何同步。

use crate::math::Vec2;
use crate::model::{Attachment, LinkedMeshRef, MeshAttachment, SkeletonData};

//记录工程中附件的实际位置，用于将视口编辑写回对应资源。
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AttachmentLocation {
    Slot(usize),
    Extra(usize, usize),
    Skin(usize, usize),
}

impl AttachmentLocation {
    //返回附件所属的皮肤，插槽自带附件归入默认皮肤。
    pub fn skin_name(self, data: &SkeletonData) -> &str {
        match self { Self::Skin(s, _) => &data.skins[s].name, _ => "default" }
    }

    //读取当前定位的附件。
    pub fn get(self, data: &SkeletonData) -> &Attachment {
        match self {
            Self::Slot(s) => data.slots[s].attachment.as_ref().unwrap(),
            Self::Extra(s, i) => &data.slots[s].extra_attachments[i],
            Self::Skin(s, i) => &data.skins[s].entries[i].attachment,
        }
    }

    //编辑当前定位的附件。
    pub fn get_mut(self, data: &mut SkeletonData) -> &mut Attachment {
        match self {
            Self::Slot(s) => data.slots[s].attachment.as_mut().unwrap(),
            Self::Extra(s, i) => &mut data.slots[s].extra_attachments[i],
            Self::Skin(s, i) => &mut data.skins[s].entries[i].attachment,
        }
    }
}

//按皮肤和插槽保留原条目顺序，同一插槽的命名附件仍按动画即时选择。
#[derive(Debug, Clone, Default)]
pub(crate) struct AttachmentIndex {
    skins: Vec<std::collections::HashMap<usize, Vec<usize>>>,
    pub slots: usize,
    pub skin_count: usize,
    pub particles: bool,
    pub trails: bool,
}

impl AttachmentIndex {
    //拓扑变更时重建，动态换装覆盖由实例另外处理。
    pub fn build(data: &SkeletonData) -> Self {
        let mut index = Self { slots: data.slots.len(), skin_count: data.skins.len(), ..Self::default() };
        for skin in &data.skins {
            let mut entries = std::collections::HashMap::<usize, Vec<usize>>::new();
            for (i, entry) in skin.entries.iter().enumerate() {
                entries.entry(entry.slot_index).or_default().push(i);
            }
            index.skins.push(entries);
        }
        for att in data.attachments() {
            match att {
                Attachment::Particle(_) => index.particles = true,
                Attachment::Trail(_) => index.trails = true,
                _ => {}
            }
        }
        index
    }

    //后加入的皮肤优先，皮肤未命中时使用插槽自带附件。
    pub fn resolve<'a>(&self, data: &'a SkeletonData, slot: usize, skins: &[usize],
        target: Option<&Option<String>>) -> Option<&'a Attachment> {
        let name = match target {
            Some(target) => Some(target.as_deref()?),
            None => None,
        };
        for &s in skins.iter().rev() {
            let Some(skin) = data.skins.get(s) else { continue };
            if let Some(candidates) = self.skins.get(s).and_then(|map| map.get(&slot)) {
                for &i in candidates {
                    if let Some(entry) = skin.entries.get(i)
                        && entry.slot_index == slot && name.is_none_or(|n| entry.attachment.name() == n)
                    {
                        return Some(&entry.attachment);
                    }
                }
            }
        }
        data.attachment_location_for_skins(slot, &[], target).map(|location| location.get(data))
    }
}

impl SkeletonData {
    //按单皮肤和附件轨道解析工程中的实际附件，隐藏帧返回空。
    pub fn attachment_location(
        &self,
        slot: usize,
        skin: Option<usize>,
        target: Option<&Option<String>>,
    ) -> Option<AttachmentLocation> {
        let slice = skin.as_slice();
        self.attachment_location_for_skins(slot, slice, target)
    }

    //按多皮肤叠加顺序（后加入的皮肤优先）与附件轨道解析工程中的实际附件。
    pub fn attachment_location_for_skins(
        &self,
        slot: usize,
        active_skins: &[usize],
        target: Option<&Option<String>>,
    ) -> Option<AttachmentLocation> {
        let item = self.slots.get(slot)?;
        let name = match target {
            Some(value) => Some(value.as_deref()?),
            None => None,
        };
        for &s in active_skins.iter().rev() {
            if let Some(skin) = self.skins.get(s)
                && let Some(i) = skin
                    .entries
                    .iter()
                    .position(|e| e.slot_index == slot && name.is_none_or(|n| e.attachment.name() == n))
            {
                return Some(AttachmentLocation::Skin(s, i));
            }
        }
        if item
            .attachment
            .as_ref()
            .is_some_and(|a| name.is_none_or(|n| a.name() == n))
        {
            return Some(AttachmentLocation::Slot(slot));
        }
        let name = name?;
        item.extra_attachments
            .iter()
            .position(|a| a.name() == name)
            .map(|i| AttachmentLocation::Extra(slot, i))
    }

    //按链接引用查找源网格附件（先查插槽默认/备选附件，再查皮肤条目）。
    pub fn find_mesh_by_ref(&self, link: &LinkedMeshRef) -> Option<&MeshAttachment> {
        let matches = |a: &Attachment| matches!(a, Attachment::Mesh(m) if m.name == link.attachment_name);
        let att = match &link.skin {
            Some(name) => self.skins.iter().find(|s| &s.name == name)?.entries.iter()
                .find(|e| e.slot_index == link.slot_index && matches(&e.attachment)).map(|e| &e.attachment)?,
            None => {
                let slot = self.slots.get(link.slot_index)?;
                slot.attachment.iter().chain(&slot.extra_attachments).find(|a| matches(a))?
            }
        };
        if let Attachment::Mesh(mesh) = att { Some(mesh) } else { None }
    }

    //只复制实际被链接的源，常规工程编译和拖动网格时无需复制整批几何。
    pub fn sync_linked_meshes(&mut self) -> usize {
        use std::collections::HashMap;
        let mut sources = HashMap::new();
        for link in self.attachments().filter_map(|a| match a { Attachment::Mesh(m) => m.parent_mesh.as_ref(), _ => None }) {
            let key = (link.slot_index, link.skin.clone(), link.attachment_name.clone());
            if let std::collections::hash_map::Entry::Vacant(entry) = sources.entry(key)
                && let Some(parent) = self.find_mesh_by_ref(link).filter(|m| m.parent_mesh.is_none()) {
                entry.insert(parent.clone());
            }
        }
        if sources.is_empty() { return 0; }
        let mut synced = 0;
        for att in self.attachments_mut() {
            let Attachment::Mesh(mesh) = att else { continue };
            let Some(link) = &mesh.parent_mesh else { continue };
            let key = (link.slot_index, link.skin.clone(), link.attachment_name.clone());
            let Some(parent) = sources.get(&key) else { continue };
            if mesh.uvs.len() != parent.uvs.len() { mesh.uvs = remap_uvs_preserving_bounds(&parent.uvs, &mesh.uvs); }
            mesh.vertices.clone_from(&parent.vertices);
            mesh.indices.clone_from(&parent.indices);
            mesh.weights.clone_from(&parent.weights);
            synced += 1;
        }
        synced
    }

    //访问默认、备选及所有皮肤附件。
    pub fn attachments_mut(&mut self) -> impl Iterator<Item = &mut Attachment> {
        self.slots
            .iter_mut()
            .flat_map(|s| s.attachment.iter_mut().chain(&mut s.extra_attachments))
            .chain(
                self.skins
                    .iter_mut()
                    .flat_map(|s| s.entries.iter_mut().map(|e| &mut e.attachment)),
            )
    }

    //访问所有可导出或渲染的附件。
    pub fn attachments(&self) -> impl Iterator<Item = &Attachment> {
        self.slots
            .iter()
            .flat_map(|s| s.attachment.iter().chain(&s.extra_attachments))
            .chain(
                self.skins
                    .iter()
                    .flat_map(|s| s.entries.iter().map(|e| &e.attachment)),
            )
    }
}

// 当源网格细分或降面导致顶点数变化时，按原有 UV 包围盒仿射映射新顶点 UV 到目标图集区域
fn remap_uvs_preserving_bounds(parent_uvs: &[Vec2], old_target_uvs: &[Vec2]) -> Vec<Vec2> {
    if parent_uvs.is_empty() || old_target_uvs.is_empty() {
        return parent_uvs.to_vec();
    }
    let bounds = |uvs: &[Vec2]| -> (f32, f32, f32, f32) {
        let mut min_u = f32::INFINITY;
        let mut min_v = f32::INFINITY;
        let mut max_u = f32::NEG_INFINITY;
        let mut max_v = f32::NEG_INFINITY;
        for uv in uvs {
            min_u = min_u.min(uv.x);
            min_v = min_v.min(uv.y);
            max_u = max_u.max(uv.x);
            max_v = max_v.max(uv.y);
        }
        (min_u, min_v, max_u, max_v)
    };
    let (pu0, pv0, pu1, pv1) = bounds(parent_uvs);
    let (tu0, tv0, tu1, tv1) = bounds(old_target_uvs);
    let pw = (pu1 - pu0).max(1e-5);
    let ph = (pv1 - pv0).max(1e-5);
    let tw = tu1 - tu0;
    let th = tv1 - tv0;
    parent_uvs
        .iter()
        .map(|uv| {
            let nu = (uv.x - pu0) / pw;
            let nv = (uv.y - pv0) / ph;
            Vec2::new(tu0 + nu * tw, tv0 + nv * th)
        })
        .collect()
}
