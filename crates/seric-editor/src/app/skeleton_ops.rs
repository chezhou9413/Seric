// 骨骼、插槽、网格、权重与 FFD 自由变形业务操作

use super::{EditorMode, KeyChannels, MeshEditTool, SericApp, WorkMode};
use seric_core::{
    Affine2D, Attachment, AutoMeshSettings, BlendMode, BoneData, BonePose, BoundingBoxAttachment,
    ClippingAttachment, Color, DeformTrack, DrawOrderGroup, DrawOrderKeyframe, InheritMode,
    LinkedMeshRef, MeshAttachment, PointAttachment, RegionAttachment, SkeletonData,
    SkeletonInstance, SlotData, Vec2, WeightBrushOp, auto_bind_mesh_weights_opts,
    auto_bind_vertices_weights, autofit_existing_mesh_with_settings, autofit_region_to_mesh,
    autofit_region_to_mesh_with_settings, compile_skeleton, paint_vertex_weight, region_to_mesh,
    remove_bone, remove_mesh_vertex, smooth_mesh_weights, subdivide_mesh_uniform, unsubdivide_mesh,
};
use std::collections::HashSet;

// 图像当前细分统计信息（编辑模式实时展示细分数量、顶点与三角面数）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageSubdivSummary {
    pub is_mesh: bool,
    pub vertices: usize,
    pub triangles: usize,
    pub edges: usize,
    pub grid_dims: Option<(usize, usize)>,
}

impl ImageSubdivSummary {
    // 格式化简洁的中文细分数量摘要
    pub fn label(self) -> String {
        if !self.is_mesh {
            return "未细分 1×1 · 4点 · 2面".to_string();
        }
        if let Some((c, r)) = self.grid_dims {
            format!("细分 {c}×{r} · {}点 · {}面", self.vertices, self.triangles)
        } else {
            format!("{}点 · {}面 · {}边", self.vertices, self.triangles, self.edges)
        }
    }
}

impl SericApp {
    pub fn apply_edited_pose(&mut self, bone_idx: usize, pose: BonePose) {
        self.apply_edited_poses(&[(bone_idx, pose)], KeyChannels::ALL, None);
    }

    pub fn apply_edited_pose_channels(&mut self, bone_idx: usize, pose: BonePose, channels: KeyChannels) {
        self.apply_edited_poses(&[(bone_idx, pose)], channels, None);
    }

    pub fn add_child_bone(&mut self) {
        let parent_idx = self.selection.selected_bone.min(self.document.skeleton.bones.len().saturating_sub(1));
        let parent_len = self.document.skeleton.bones[parent_idx].length;
        self.push_history_snapshot();
        let new_idx = self.document.skeleton.bones.len();
        self.document.skeleton.bones.push(BoneData {
            name: format!("骨骼_{new_idx}"),
            parent: Some(parent_idx),
            length: 50.0,
            inherit: InheritMode::Normal,
            setup: BonePose {
                x: parent_len,
                y: 0.0,
                rotation: 0.0,
                scale_x: 1.0,
                scale_y: 1.0,
                shear_x: 0.0,
                shear_y: 0.0,
            },
            control: None,
        });
        if let Err(err) = compile_skeleton(&mut self.document.skeleton) {
            self.status_message = format!("添加骨骼失败: {err}");
            return;
        }
        self.select_single_bone(new_idx);
        self.selection.selected_slot = None;
        self.refresh_pose();
        self.status_message = format!("已新建子骨骼 '{}'", self.document.skeleton.bones[new_idx].name);
    }

    pub fn delete_selected_bone(&mut self) {
        let idx = self.selection.selected_bone;
        if idx == 0 {
            self.status_message = "根骨骼不能删除".to_string();
            return;
        }
        let before = self.document.skeleton.clone();
        match remove_bone(&mut self.document.skeleton, idx) {
            Ok(()) => {
                self.document.history.record(before);
                let next = idx.saturating_sub(1).min(self.document.skeleton.bones.len() - 1);
                self.select_single_bone(next);
                self.clear_pending_manual_edits();
                self.document.instance.reset_physics();
                self.refresh_pose();
                self.status_message = "已删除选中骨骼并自动重排索引".to_string();
            }
            Err(err) => {
                self.document.skeleton = before;
                self.status_message = format!("删除失败: {err}");
            }
        }
    }

    pub fn add_color_slot_to_selected_bone(&mut self) {
        let bone_idx = self.selection.selected_bone.min(self.document.skeleton.bones.len().saturating_sub(1));
        self.push_history_snapshot();
        let n = self.document.skeleton.slots.len() + 1;
        self.document.skeleton.slots.push(SlotData {
            name: format!("面片_{n}"),
            bone_index: bone_idx,
            color: Color::WHITE,
            dark_color: Color::BLACK_ZERO,
            blend_mode: BlendMode::Normal,
            visible: true,
            attachment: Some(Attachment::Region(RegionAttachment {
                name: format!("面片_{n}"),
                x: 24.0,
                y: 0.0,
                rotation: 0.0,
                width: 48.0,
                height: 24.0,
                color: Color::new(0.92, 0.62, 0.25, 0.92),
                texture_id: 0,
                uv: [0.0, 0.0, 1.0, 1.0],
                sequence: None,
            })),
            extra_attachments: Vec::new(),
        });
        self.selection.selected_slot = Some(self.document.skeleton.slots.len() - 1);
        self.refresh_pose();
        self.status_message = format!("已为当前骨骼新建面片插槽 '面片_{n}'");
    }

    // 为当前骨骼新建多边形裁剪遮罩插槽（通过 reorder_slot 置入底层，保持跨表插槽索引一致）
    pub fn add_clipping_slot_to_selected_bone(&mut self) {
        let bone_idx = self.selection.selected_bone.min(self.document.skeleton.bones.len().saturating_sub(1));
        self.push_history_snapshot();
        let n = self.document.skeleton.slots.len() + 1;
        self.document.skeleton.slots.push(SlotData {
            name: format!("裁剪遮罩_{n}"),
            bone_index: bone_idx,
            color: Color::WHITE,
            dark_color: Color::BLACK_ZERO,
            blend_mode: BlendMode::Normal,
            visible: true,
            attachment: Some(Attachment::Clipping(ClippingAttachment {
                name: format!("裁剪遮罩_{n}"),
                polygon: vec![
                    Vec2::new(-80.0, -80.0),
                    Vec2::new(80.0, -80.0),
                    Vec2::new(80.0, 80.0),
                    Vec2::new(-80.0, 80.0),
                ],
                end_slot: None,
                weights: Vec::new(),
                inverted: false,
            })),
            extra_attachments: Vec::new(),
        });
        let last = self.document.skeleton.slots.len() - 1;
        if let Ok(old_to_new) = seric_core::reorder_slot(&mut self.document.skeleton, last, 0) {
            self.remap_editor_slot_selection(&old_to_new);
        }
        let cur_anim = self.document.instance.current_animation;
        let cur_time = self.document.instance.time;
        let active_skins = self.document.instance.effective_skins().to_vec();
        let mut next_inst = SkeletonInstance::new(&self.document.skeleton);
        next_inst.set_skins(&self.document.skeleton, &active_skins);
        next_inst.set_animation(&self.document.skeleton, cur_anim, true);
        next_inst.time = cur_time;
        self.document.instance = next_inst;
        self.selection.selected_slot = Some(0);
        self.selection.selected_slots = vec![0];
        self.refresh_pose();
        self.status_message = format!("已在底层新建裁剪遮罩 '裁剪遮罩_{n}'");
    }

    // 为当前骨骼新建默认路径附件插槽（仅用于单元测试快速构造路径）
    #[cfg(test)]
    pub fn add_path_slot_to_selected_bone(&mut self) {
        let bone_idx = self.selection.selected_bone.min(self.document.skeleton.bones.len().saturating_sub(1));
        self.push_history_snapshot();
        let n = self.document.skeleton.slots.len() + 1;
        self.document.skeleton.slots.push(SlotData {
            name: format!("路径_{n}"),
            bone_index: bone_idx,
            color: Color::WHITE,
            dark_color: Color::BLACK_ZERO,
            blend_mode: BlendMode::Normal,
            visible: true,
            attachment: Some(Attachment::Path(seric_core::PathAttachment {
                name: format!("路径_{n}"),
                points: super::path_ops::anchors_to_bezier_points(
                    &[
                        Vec2::new(-110.0, -10.0),
                        Vec2::new(0.0, 58.0),
                        Vec2::new(115.0, -16.0),
                    ],
                    false,
                ),
                closed: false,
                weights: Vec::new(),
                is_bezier: true,
            })),
            extra_attachments: Vec::new(),
        });
        self.selection.selected_slot = Some(self.document.skeleton.slots.len() - 1);
        self.refresh_pose();
        self.status_message = format!("已新建路径附件 '路径_{n}'");
    }

    // 为当前骨骼新建独立碰撞框附件（用于受击判定与引擎热区查询）
    pub fn add_bounding_box_slot_to_selected_bone(&mut self) {
        let bone_idx = self.selection.selected_bone.min(self.document.skeleton.bones.len().saturating_sub(1));
        self.push_history_snapshot();
        let n = self.document.skeleton.slots.len() + 1;
        let name = format!("碰撞框_{n}");
        self.document.skeleton.slots.push(SlotData {
            name: name.clone(),
            bone_index: bone_idx,
            color: Color::WHITE,
            dark_color: Color::BLACK_ZERO,
            blend_mode: BlendMode::Normal,
            visible: true,
            attachment: Some(Attachment::BoundingBox(BoundingBoxAttachment {
                name: name.clone(),
                polygon: vec![
                    Vec2::new(-36.0, -36.0),
                    Vec2::new(36.0, -36.0),
                    Vec2::new(36.0, 36.0),
                    Vec2::new(-36.0, 36.0),
                ],
                weights: Vec::new(),
                color: Color::new(0.28, 0.90, 0.45, 0.9),
            })),
            extra_attachments: Vec::new(),
        });
        let idx = self.document.skeleton.slots.len() - 1;
        self.selection.selected_slot = Some(idx);
        self.selection.selected_slots = vec![idx];
        self.refresh_pose();
        self.tutorial.push_event("add_bounding_box");
        self.status_message = format!("已为当前骨骼新建碰撞框附件 '{name}'");
    }

    // 为当前骨骼新建挂点附件（用于武器挂槽、特效发射点与音效定位点）
    pub fn add_point_slot_to_selected_bone(&mut self) {
        let bone_idx = self.selection.selected_bone.min(self.document.skeleton.bones.len().saturating_sub(1));
        self.push_history_snapshot();
        let n = self.document.skeleton.slots.len() + 1;
        let name = format!("挂点_{n}");
        self.document.skeleton.slots.push(SlotData {
            name: name.clone(),
            bone_index: bone_idx,
            color: Color::WHITE,
            dark_color: Color::BLACK_ZERO,
            blend_mode: BlendMode::Normal,
            visible: true,
            attachment: Some(Attachment::Point(PointAttachment {
                name: name.clone(),
                x: 24.0,
                y: 0.0,
                rotation: 0.0,
                color: Color::new(0.98, 0.78, 0.24, 1.0),
            })),
            extra_attachments: Vec::new(),
        });
        let idx = self.document.skeleton.slots.len() - 1;
        self.selection.selected_slot = Some(idx);
        self.selection.selected_slots = vec![idx];
        self.refresh_pose();
        self.tutorial.push_event("add_point_attachment");
        self.status_message = format!("已为当前骨骼新建挂点附件 '{name}'");
    }

    // 为当前骨骼新建内置粒子发射器附件（自动匹配推荐混合模式并即时预热预览）
    pub fn add_particle_slot_to_selected_bone(&mut self, preset: seric_core::ParticlePreset) {
        let bone_idx = self.selection.selected_bone.min(self.document.skeleton.bones.len().saturating_sub(1));
        self.push_history_snapshot();
        let n = self.document.skeleton.slots.len() + 1;
        let base_tag = match preset {
            seric_core::ParticlePreset::Sparks => "火星",
            seric_core::ParticlePreset::GlowDust => "光尘",
            seric_core::ParticlePreset::Smoke => "烟雾",
            seric_core::ParticlePreset::Petals => "飘瓣",
            seric_core::ParticlePreset::BurstRing => "爆发环",
            seric_core::ParticlePreset::MagicTrail => "魔法拖尾",
        };
        let name = format!("粒子_{base_tag}_{n}");
        let ptl = seric_core::ParticleAttachment::from_preset(name.clone(), preset);
        self.document.skeleton.slots.push(SlotData {
            name: name.clone(),
            bone_index: bone_idx,
            color: Color::WHITE,
            dark_color: Color::BLACK_ZERO,
            blend_mode: preset.recommended_blend(),
            visible: true,
            attachment: Some(Attachment::Particle(ptl)),
            extra_attachments: Vec::new(),
        });
        let idx = self.document.skeleton.slots.len() - 1;
        self.selection.selected_slot = Some(idx);
        self.selection.selected_slots = vec![idx];
        self.view.particle_solo_preview = true;
        self.document.instance.particle_preview_time_offset = 0.0;
        self.refresh_pose();
        self.tutorial.push_event("particle_created");
        if self.tutorial.active.is_some() && preset == seric_core::ParticlePreset::Sparks {
            self.tutorial.push_event(format!("sparks_created:{idx}"));
        }
        self.status_message = format!("已为当前骨骼新建粒子发射器 '{name}'（已自动开启实时试播预览）");
    }

    // 在当前动画时间点为指定粒子插槽写入发射倍率关键帧（0 暂停发射 / 1 正常发射）
    pub fn key_particle_rate_at_playhead(&mut self, slot_idx: usize, rate_scale: f32) {
        let Some(anim_idx) = self.document.instance.current_animation else {
            self.status_message = "请先选中或创建一个动画后再记录粒子关键帧".to_string();
            return;
        };
        let t = self.document.instance.time;
        let curve = self.document.active_curve;
        self.push_history_snapshot();
        if let Some(anim) = self.document.skeleton.animations.get_mut(anim_idx) {
            let track = match anim.particle_tracks.iter_mut().find(|tr| tr.slot_index == slot_idx) {
                Some(tr) => tr,
                None => {
                    anim.particle_tracks.push(seric_core::ParticleTrack {
                        slot_index: slot_idx,
                        rate_scale: Vec::new(),
                        burst: Vec::new(),
                    });
                    anim.particle_tracks.last_mut().unwrap()
                }
            };
            let val = rate_scale.clamp(0.0, 10.0);
            if let Some(existing) = track.rate_scale.iter_mut().find(|k| (k.time - t).abs() <= crate::app::KEY_EPS) {
                existing.value = val;
            } else {
                track.rate_scale.push(seric_core::KeyframeF32 { time: t, value: val, curve });
                track.rate_scale.sort_by(|a, b| a.time.total_cmp(&b.time));
            }
            if val == 0.0 {
                self.tutorial.push_event("particle_stopped");
            }
            self.tutorial.push_event("particle_key_created");
        }
        self.refresh_pose();
        self.status_message = format!("已在 {t:.2}s 写入粒子发射倍率关键帧 ({:.0}%)", rate_scale * 100.0);
    }

    // 在当前动画时间点为指定粒子插槽写入一次性爆发关键帧
    pub fn key_particle_burst_at_playhead(&mut self, slot_idx: usize, burst_count: u32) {
        let Some(anim_idx) = self.document.instance.current_animation else {
            self.status_message = "请先选中或创建一个动画后再记录粒子爆发帧".to_string();
            return;
        };
        let t = self.document.instance.time;
        let count = burst_count.clamp(1, seric_core::MAX_PARTICLES_LIMIT);
        self.push_history_snapshot();
        if let Some(anim) = self.document.skeleton.animations.get_mut(anim_idx) {
            let track = match anim.particle_tracks.iter_mut().find(|tr| tr.slot_index == slot_idx) {
                Some(tr) => tr,
                None => {
                    anim.particle_tracks.push(seric_core::ParticleTrack {
                        slot_index: slot_idx,
                        rate_scale: Vec::new(),
                        burst: Vec::new(),
                    });
                    anim.particle_tracks.last_mut().unwrap()
                }
            };
            if let Some(existing) = track.burst.iter_mut().find(|k| (k.time - t).abs() <= crate::app::KEY_EPS) {
                existing.value = count as f32;
            } else {
                track.burst.push(seric_core::KeyframeF32 {
                    time: t,
                    value: count as f32,
                    curve: seric_core::Curve::Step,
                });
                track.burst.sort_by(|a, b| a.time.total_cmp(&b.time));
            }
            self.tutorial.push_event("particle_burst_keyed");
            self.tutorial.push_event("particle_key_created");
        }
        self.refresh_pose();
        self.status_message = format!("已在 {t:.2}s 写入粒子爆发关键帧（{count} 颗）");
    }

    // 清除指定插槽世界空间粒子池缓存并重新预热预览
    pub fn reset_particle_sim(&mut self, slot_idx: usize) {
        self.document.instance.particle_preview_time_offset = 0.0;
        if let Some(sim) = self.document.instance.particle_sims.get_mut(slot_idx) {
            sim.clear();
        }
        self.refresh_pose();
    }

    // 为当前选中骨骼挂载内置动态刀光 / 丝带拖尾附件
    pub fn add_trail_slot_to_selected_bone(&mut self, preset: seric_core::TrailPreset) {
        if self.document.skeleton.bones.is_empty() {
            return;
        }
        self.push_history_snapshot();
        let bone_idx = self.selection.selected_bone.min(self.document.skeleton.bones.len() - 1);
        let n = self.document.skeleton.slots.len() + 1;
        let tag = match preset {
            seric_core::TrailPreset::SwordSlash => "刀光",
            seric_core::TrailPreset::SilkRibbon => "丝带",
            seric_core::TrailPreset::EnergyArc => "弧光",
            seric_core::TrailPreset::CometFlame => "尾焰",
        };
        let name = format!("拖尾_{tag}_{n}");
        let mut tr = seric_core::TrailAttachment::from_preset(name.clone(), preset);
        // 若所选骨骼有明确长度，双挂点刀光自动对齐到骨骼 0..length 范围
        let bone_len = self.document.skeleton.bones[bone_idx].length;
        if tr.dual_edge && bone_len > 16.0 {
            tr.tip_a = seric_core::Vec2::new(0.0, 0.0);
            tr.tip_b = seric_core::Vec2::new(bone_len, 0.0);
        }
        let blend = match preset {
            seric_core::TrailPreset::SilkRibbon => seric_core::BlendMode::Normal,
            _ => seric_core::BlendMode::Additive,
        };
        self.document.skeleton.slots.push(SlotData {
            name: name.clone(),
            bone_index: bone_idx,
            color: Color::WHITE,
            dark_color: Color::BLACK_ZERO,
            blend_mode: blend,
            visible: true,
            attachment: Some(Attachment::Trail(tr)),
            extra_attachments: Vec::new(),
        });
        let idx = self.document.skeleton.slots.len() - 1;
        self.selection.selected_slot = Some(idx);
        self.selection.selected_slots = vec![idx];
        self.refresh_pose();
        self.tutorial.push_event("trail_created");
        if self.tutorial.active.is_some() && preset == seric_core::TrailPreset::SwordSlash {
            self.tutorial.push_event(format!("sword_slash_created:{idx}"));
        }
        self.status_message = format!("已为当前骨骼新建刀光/丝带拖尾 '{name}'（播放动画或拖拽骨骼即可拉出流光）");
    }

    // 在当前播放头为拖尾插槽写入开启/断开关键帧
    pub fn key_trail_active_at_playhead(&mut self, slot_idx: usize, active: bool) {
        let Some(anim_idx) = self.document.instance.current_animation else {
            self.status_message = "请先选中或创建一个动画后再记录拖尾关键帧".to_string();
            return;
        };
        let t = self.document.instance.time;
        let val = if active { 1.0 } else { 0.0 };
        self.push_history_snapshot();
        if let Some(anim) = self.document.skeleton.animations.get_mut(anim_idx) {
            let track = match anim.trail_tracks.iter_mut().find(|tr| tr.slot_index == slot_idx) {
                Some(tr) => tr,
                None => {
                    anim.trail_tracks.push(seric_core::TrailTrack {
                        slot_index: slot_idx,
                        active: Vec::new(),
                    });
                    anim.trail_tracks.last_mut().unwrap()
                }
            };
            if let Some(existing) = track.active.iter_mut().find(|k| (k.time - t).abs() <= crate::app::KEY_EPS) {
                existing.value = val;
            } else {
                track.active.push(seric_core::KeyframeF32 {
                    time: t,
                    value: val,
                    curve: seric_core::Curve::Step,
                });
                track.active.sort_by(|a, b| a.time.total_cmp(&b.time));
            }
            self.tutorial.push_event("trail_key_created");
        }
        self.refresh_pose();
        self.status_message = if active {
            format!("已在 {t:.2}s 写入拖尾关键帧（开启拖尾）")
        } else {
            format!("已在 {t:.2}s 写入拖尾关键帧（断开截尾）")
        };
    }

    // 清空指定插槽当前拖尾历史残影
    pub fn reset_trail_sim(&mut self, slot_idx: usize) {
        if let Some(sim) = self.document.instance.trail_sims.get_mut(slot_idx) {
            sim.clear();
        }
        self.refresh_pose();
    }

    // 从当前选中的网格插槽创建共享拓扑与权重的跨插槽链接网格
    pub fn create_linked_mesh_from_selected(&mut self) {
        let Some(src_slot) = self.selection.selected_slot.filter(|&i| i < self.document.skeleton.slots.len()) else {
            self.status_message = "请先选中一个网格插槽作为链接源".to_string();
            return;
        };
        let Some(Attachment::Mesh(src_mesh)) = self.document.attachment(src_slot).cloned() else {
            self.status_message = "当前插槽不是网格，无法创建链接网格".to_string();
            return;
        };
        let source_skin = match self.document.attachment_location(src_slot) {
            Some(seric_core::attachments::AttachmentLocation::Skin(s, _)) => Some(self.document.skeleton.skins[s].name.clone()),
            _ => None,
        };
        let src_name = src_mesh.name.clone();
        let bone_idx = self.document.skeleton.slots[src_slot].bone_index;
        self.push_history_snapshot();
        let n = self.document.skeleton.slots.len() + 1;
        let mut linked = src_mesh;
        linked.name = format!("{src_name}_链接_{n}");
        linked.parent_mesh = Some(linked.parent_mesh.take().unwrap_or(LinkedMeshRef {
            skin: source_skin,
            slot_index: src_slot,
            attachment_name: src_name.clone(),
            inherit_deform: true,
        }));
        self.document.skeleton.slots.push(SlotData {
            name: linked.name.clone(),
            bone_index: bone_idx,
            color: Color::WHITE,
            dark_color: Color::BLACK_ZERO,
            blend_mode: BlendMode::Normal,
            visible: true,
            attachment: Some(Attachment::Mesh(linked)),
            extra_attachments: Vec::new(),
        });
        let new_idx = self.document.skeleton.slots.len() - 1;
        self.selection.selected_slot = Some(new_idx);
        self.selection.selected_slots = vec![new_idx];
        self.document.skeleton.sync_linked_meshes();
        self.refresh_pose();
        self.tutorial.push_event("create_linked_mesh");
        self.status_message = format!("已创建链接网格（与 '{}' 实时共享网格结构与权重）", src_name);
    }

    // 解除当前网格的链接关系，转为独立网格副本
    pub fn unlink_selected_mesh(&mut self) {
        let Some(slot_idx) = self.selection.selected_slot.filter(|&i| i < self.document.skeleton.slots.len()) else {
            return;
        };
        self.push_history_snapshot();
        if let Some(Attachment::Mesh(mesh)) = self.document.attachment_mut(slot_idx)
            && mesh.parent_mesh.take().is_some()
        {
            self.refresh_pose();
            self.status_message = "已解除网格链接，转为独立副本".to_string();
        }
    }

    // 返回当前已选中的全部网格插槽（支持大纲多选后同时自动绑定和刷权重）
    pub fn target_mesh_slots(&self) -> Vec<usize> {
        let mut out = Vec::new();
        for &si in &self.selection.selected_slots {
            if si < self.document.skeleton.slots.len()
                && matches!(self.document.attachment(si), Some(Attachment::Mesh(_)))
                && !out.contains(&si)
            {
                out.push(si);
            }
        }
        if let Some(si) = self.selection.selected_slot
            && si < self.document.skeleton.slots.len()
            && matches!(self.document.attachment(si), Some(Attachment::Mesh(_)))
            && !out.contains(&si)
        {
            out.push(si);
        }
        out
    }

    // 以当前选中的插槽集合新建一个绘制顺序文件夹
    pub fn create_draw_order_group_from_selection(&mut self) {
        let mut slots = self.selection.selected_slots.clone();
        if slots.is_empty()
            && let Some(si) = self.selection.selected_slot
        {
            slots.push(si);
        }
        slots.retain(|&i| i < self.document.skeleton.slots.len());
        if slots.is_empty() {
            self.status_message = "请先在大纲中选中至少一个插槽再创建绘制顺序分组".to_string();
            return;
        }
        self.push_history_snapshot();
        let n = self.document.skeleton.draw_order_groups.len() + 1;
        let name = format!("层次组_{n}");
        self.document.skeleton.draw_order_groups.push(DrawOrderGroup {
            name: name.clone(),
            slots,
            color: [96, 178, 236],
            collapsed: false,
        });
        self.status_message = format!("已新建绘制顺序分组 '{name}'");
    }

    // 将指定绘制顺序分组整体向前（更靠后绘/顶层）或向后移动一步
    pub fn move_draw_order_group(&mut self, group_idx: usize, move_to_front: bool) {
        let Some(group) = self.document.skeleton.draw_order_groups.get(group_idx).cloned() else {
            return;
        };
        if group.slots.is_empty() {
            return;
        }
        let mut order = self.document.instance.draw_order.clone();
        if order.len() != self.document.skeleton.slots.len() {
            order = (0..self.document.skeleton.slots.len()).collect();
        }
        let mut moved = false;
        if move_to_front {
            for i in (0..order.len().saturating_sub(1)).rev() {
                let in_g = group.slots.contains(&order[i]);
                let next_in_g = group.slots.contains(&order[i + 1]);
                if in_g && !next_in_g {
                    order.swap(i, i + 1);
                    moved = true;
                }
            }
        } else {
            for i in 1..order.len() {
                let in_g = group.slots.contains(&order[i]);
                let prev_in_g = group.slots.contains(&order[i - 1]);
                if in_g && !prev_in_g {
                    order.swap(i, i - 1);
                    moved = true;
                }
            }
        }
        if !moved {
            return;
        }
        self.document.instance.draw_order = order;
        if self.view.mode == EditorMode::Animate && self.document.auto_key {
            self.key_current_draw_order();
        } else {
            self.rebuild_render_data();
            self.status_message = format!(
                "已整体{}移动分组 '{}'（点击「记绘制顺序」可写入关键帧）",
                if move_to_front { "置前" } else { "置后" },
                group.name
            );
        }
    }

    // 将当前实例的插槽绘制顺序写入当前动画时间点的关键帧
    pub fn key_current_draw_order(&mut self) {
        let Some(anim_idx) = self.document.instance.current_animation else {
            self.status_message = "当前没有激活的动画，无法记录绘制顺序关键帧".to_string();
            return;
        };
        let time = self.document.instance.time;
        let order = if self.document.instance.draw_order.len() == self.document.skeleton.slots.len() {
            self.document.instance.draw_order.clone()
        } else {
            (0..self.document.skeleton.slots.len()).collect()
        };
        self.push_history_snapshot();
        let anim = &mut self.document.skeleton.animations[anim_idx];
        if let Some(existing) = anim.draw_order.iter_mut().find(|k| (k.time - time).abs() <= crate::app::KEY_EPS) {
            existing.order = order;
        } else {
            anim.draw_order.push(DrawOrderKeyframe { time, order });
            anim.draw_order.sort_by(|a, b| a.time.total_cmp(&b.time));
        }
        self.refresh_pose();
        self.tutorial.push_event("key_draw_order");
        self.status_message = format!("已在 {:.2}s 记录绘制顺序关键帧", time);
    }

    //同步已存在的变形帧与自动适应后的权重，再记录一次撤销。
    pub fn finish_mesh_edit(&mut self, slot: usize, before: SkeletonData) {
        if let Some(location) = self.document.attachment_location(slot)
            && let Attachment::Mesh(old) = location.get(&before)
            && let Attachment::Mesh(new) = location.get(&self.document.skeleton) {
            let name = old.name.clone();
            let weight_transfer = !old.weights.is_empty() && new.weights.is_empty();
            let skin = location.skin_name(&before);
            let matching = |track: &DeformTrack| track.slot_index == slot && track.attachment_name.as_ref().is_none_or(|n| n == &name) && track.skin_name.as_deref().is_none_or(|s| s == skin);
            if weight_transfer || self.document.skeleton.animations.iter().any(|a| a.deform_tracks.iter().any(matching)) {
                let transfer = seric_core::mesh_transfer::MeshTransfer::new(old,new);
                if weight_transfer && let Attachment::Mesh(new) = location.get_mut(&mut self.document.skeleton) {
                    transfer.weights(old,new);
                }
                let influences = if self.document.skeleton.animations.iter().flat_map(|a| &a.deform_tracks)
                    .filter(|t| matching(t)).flat_map(|t| &t.keys).any(|k| k.offsets.len() > old.vertices.len())
                    && let Attachment::Mesh(new) = location.get(&self.document.skeleton) {
                    transfer.influence_map(old, new)
                } else { Vec::new() };
                for anim in &mut self.document.skeleton.animations {
                    for track in anim.deform_tracks.iter_mut().filter(|t| matching(t)) {
                        for key in &mut track.keys {
                            key.offsets = transfer.deform_offsets(&key.offsets, old.vertices.len(), &influences);
                        }
                    }
                }
            }
        }
        self.document.skeleton.sync_linked_meshes();
        self.document.history.record(before);
    }

    // 统计指定图像插槽的当前细分密度（规则网格可自动识别列×行，如 4×4）
    pub fn image_subdiv_summary(&self, slot_idx: usize) -> Option<ImageSubdivSummary> {
        match self.document.attachment(slot_idx)? {
            Attachment::Region(_) => Some(ImageSubdivSummary {
                is_mesh: false,
                vertices: 4,
                triangles: 2,
                edges: 5,
                grid_dims: Some((1, 1)),
            }),
            Attachment::Mesh(mesh) => {
                let vlen = mesh.vertices.len();
                let triangles = mesh.indices.len() / 3;
                let mut edge_set: HashSet<(u32, u32)> = HashSet::with_capacity(triangles * 2);
                for tri in mesh.indices.chunks_exact(3) {
                    for (a, b) in [(tri[0], tri[1]), (tri[1], tri[2]), (tri[2], tri[0])] {
                        edge_set.insert(if a < b { (a, b) } else { (b, a) });
                    }
                }
                let mut u_vals: HashSet<i32> = HashSet::new();
                let mut v_vals: HashSet<i32> = HashSet::new();
                for uv in &mesh.uvs {
                    u_vals.insert((uv.x * 1000.0).round() as i32);
                    v_vals.insert((uv.y * 1000.0).round() as i32);
                }
                let (nu, nv) = (u_vals.len(), v_vals.len());
                let grid_dims = if nu >= 2
                    && nv >= 2
                    && nu * nv == vlen
                    && 2 * (nu - 1) * (nv - 1) == triangles
                {
                    Some((nu - 1, nv - 1))
                } else {
                    None
                };
                Some(ImageSubdivSummary {
                    is_mesh: true,
                    vertices: vlen,
                    triangles,
                    edges: edge_set.len(),
                    grid_dims,
                })
            }
            _ => None,
        }
    }

    // 将图像/附件插槽绑定到指定骨骼，并自动换算局部坐标以保持原世界位置与朝向不变
    // 物体模式编辑骨骼后对全部插槽附件做反向补偿，保持已挂接图像在世界空间原地不动
    pub(crate) fn compensate_attachments_after_bone_edit(
        &mut self,
        old_worlds: &[Affine2D],
        new_worlds: &[Affine2D],
    ) {
        let count = old_worlds.len().min(new_worlds.len());
        let mut rels: Vec<Option<Affine2D>> = vec![None; count];
        let mut any_changed = false;
        for bi in 0..count {
            let o = old_worlds[bi];
            let n = new_worlds[bi];
            let diff = (o.a - n.a).abs()
                + (o.b - n.b).abs()
                + (o.c - n.c).abs()
                + (o.d - n.d).abs()
                + (o.tx - n.tx).abs()
                + (o.ty - n.ty).abs();
            if diff > 1e-5
                && let Some(inv) = n.inverse()
            {
                rels[bi] = Some(inv.mul(o));
                any_changed = true;
            }
        }
        if !any_changed {
            return;
        }
        let slot_bones: Vec<usize> = self
            .document
            .skeleton
            .slots
            .iter()
            .map(|s| s.bone_index)
            .collect();
        for (si, slot) in self.document.skeleton.slots.iter_mut().enumerate() {
            let bi = slot_bones[si];
            if let Some(att) = slot.attachment.as_mut() {
                compensate_attachment_with_rels(att, bi, &rels);
            }
            for att in &mut slot.extra_attachments {
                compensate_attachment_with_rels(att, bi, &rels);
            }
        }
        for skin in &mut self.document.skeleton.skins {
            for entry in &mut skin.entries {
                if let Some(&bi) = slot_bones.get(entry.slot_index) {
                    compensate_attachment_with_rels(&mut entry.attachment, bi, &rels);
                }
            }
        }
    }

    // 原地将指定插槽重新绑定到目标骨骼（自动换算局部坐标与旋转，保持图像在世界空间位置不变）
    pub fn rebind_slot_to_bone(&mut self, slot_idx: usize, new_bone: usize) {
        if slot_idx >= self.document.skeleton.slots.len()
            || new_bone >= self.document.skeleton.bones.len()
        {
            return;
        }
        let old_bone = self.document.skeleton.slots[slot_idx].bone_index;
        if old_bone == new_bone {
            return;
        }
        self.push_history_snapshot();
        let worlds = self.compute_setup_worlds();
        let old_w = worlds[old_bone];
        let new_inv = worlds[new_bone].inverse().unwrap_or(Affine2D::IDENTITY);
        let rel = new_inv.mul(old_w);
        if let Some(att) = self.document.attachment_mut(slot_idx) {
            transform_rigid_attachment(att, rel);
        }
        self.document.skeleton.slots[slot_idx].bone_index = new_bone;
        self.refresh_pose();
        let sname = &self.document.skeleton.slots[slot_idx].name;
        let bname = &self.document.skeleton.bones[new_bone].name;
        self.status_message = format!("已将图像 '{sname}' 绑定到骨骼 '{bname}'（保持原位置）");
    }

    // 按指定行列数直接生成或重建均匀细分网格（同时支持矩形图与已有网格，自动迁移权重与变形）
    pub fn resubdivide_selected_mesh_grid(&mut self, cols: usize, rows: usize) {
        let Some(slot_idx) = self.selection.selected_slot.filter(|&i| i < self.document.skeleton.slots.len()) else {
            self.status_message = "请先选中一张图像插槽".to_string();
            return;
        };
        let cols = cols.clamp(1, 24);
        let rows = rows.clamp(1, 24);
        match self.document.attachment(slot_idx).cloned() {
            Some(Attachment::Region(_)) => {
                self.convert_selected_slot_to_mesh(cols, rows);
            }
            Some(Attachment::Mesh(old)) => {
                if old.vertices.is_empty() || old.uvs.len() != old.vertices.len() {
                    return;
                }
                let (mut min_x, mut max_x, mut min_y, mut max_y) =
                    (f32::INFINITY, f32::NEG_INFINITY, f32::INFINITY, f32::NEG_INFINITY);
                let (mut min_u, mut max_u, mut min_v, mut max_v) =
                    (f32::INFINITY, f32::NEG_INFINITY, f32::INFINITY, f32::NEG_INFINITY);
                for (p, uv) in old.vertices.iter().zip(&old.uvs) {
                    min_x = min_x.min(p.x);
                    max_x = max_x.max(p.x);
                    min_y = min_y.min(p.y);
                    max_y = max_y.max(p.y);
                    min_u = min_u.min(uv.x);
                    max_u = max_u.max(uv.x);
                    min_v = min_v.min(uv.y);
                    max_v = max_v.max(uv.y);
                }
                let reg = RegionAttachment {
                    name: old.name.clone(),
                    x: (min_x + max_x) * 0.5,
                    y: (min_y + max_y) * 0.5,
                    rotation: 0.0,
                    width: (max_x - min_x).max(1.0),
                    height: (max_y - min_y).max(1.0),
                    color: old.color,
                    texture_id: old.texture_id,
                    uv: [min_u, min_v, max_u, max_v],
                    sequence: None,
                };
                let mut next = region_to_mesh(&reg, cols, rows);
                next.parent_mesh = old.parent_mesh;
                let vc = next.vertices.len();
                let tc = next.indices.len() / 3;
                let before = self.document.skeleton.clone();
                if let Some(att) = self.document.attachment_mut(slot_idx) {
                    *att = Attachment::Mesh(next);
                }
                self.complete_mesh_topology_op(slot_idx, before, true);
                self.status_message = format!("已按 {cols}×{rows} 重建细分网格：{vc} 顶点 / {tc} 三角面");
            }
            _ => {
                self.status_message = "当前插槽不是图像或网格，无法细分".to_string();
            }
        }
    }

    // 统一完成网格拓扑改动后的历史提交、选点清理与姿态刷新
    fn complete_mesh_topology_op(&mut self, slot_idx: usize, before: SkeletonData, enable_wireframe: bool) {
        self.finish_mesh_edit(slot_idx, before);
        if enable_wireframe {
            self.mesh.show_mesh_wireframe = true;
        }
        self.mesh.selected_mesh_vertex = None;
        self.mesh.mesh_selected_vertices.clear();
        self.refresh_pose();
    }

    // 优先按贴图 Alpha 描边并扩补生成轮廓网格，无贴图像素时退回均匀网格
    pub(crate) fn build_traced_or_grid_mesh(&self, reg: &RegionAttachment, cols: usize, rows: usize) -> seric_core::MeshAttachment {
        let cols = cols.clamp(2, 24);
        let rows = rows.clamp(2, 24);
        if let Some(pix) = self.document.textures.get_pixels(reg.texture_id) {
            autofit_region_to_mesh(reg, pix.0, pix.1, pix.2.as_slice(), cols, rows, 8)
        } else {
            region_to_mesh(reg, cols, rows)
        }
    }

    // 权重模式默认将选中矩形图像按 Alpha 描边并扩补转为轮廓网格
    pub fn convert_selected_slot_to_traced_mesh(&mut self, cols: usize, rows: usize) {
        let Some(slot_idx) = self.selection.selected_slot.filter(|&i| i < self.document.skeleton.slots.len()) else {
            return;
        };
        let Some(Attachment::Region(region)) = self.document.attachment(slot_idx).cloned() else {
            return;
        };
        let has_pixels = self.document.textures.get_pixels(region.texture_id).is_some();
        let before = self.document.skeleton.clone();
        let mesh = self.build_traced_or_grid_mesh(&region, cols, rows);
        let vc = mesh.vertices.len();
        let tc = mesh.indices.len() / 3;
        if let Some(att) = self.document.attachment_mut(slot_idx) {
            *att = Attachment::Mesh(mesh);
        }
        if self.view.mode == EditorMode::Animate && self.mesh.mesh_tool != MeshEditTool::WeightPaint {
            self.mesh.mesh_edit_mode = false;
            self.view.anim_deform_mode = true;
        } else {
            if self.mesh.mesh_tool != MeshEditTool::WeightPaint {
                self.view.mode = EditorMode::Setup;
                self.view.anim_deform_mode = false;
            }
            self.mesh.mesh_edit_mode = true;
        }
        if !self.selection.selected_slots.contains(&slot_idx) {
            self.selection.selected_slots = vec![slot_idx];
        }
        self.complete_mesh_topology_op(slot_idx, before, true);
        self.status_message = if has_pixels {
            format!("已按轮廓描边扩补生成网格：{vc} 顶点 / {tc} 面")
        } else {
            format!("已转换为 {cols}×{rows} 可变形网格（{vc} 顶点），已开启细分线框")
        };
    }

    // 将当前选中插槽的矩形附件转换为可变形多边形网格
    pub fn convert_selected_slot_to_mesh(&mut self, cols: usize, rows: usize) {
        let Some(slot_idx) = self.selection.selected_slot.filter(|&i| i < self.document.skeleton.slots.len()) else {
            return;
        };
        let Some(Attachment::Region(region)) = self.document.attachment(slot_idx).cloned() else {
            return;
        };
        self.push_history_snapshot();
        let mesh = region_to_mesh(&region, cols, rows);
        let v_count = mesh.vertices.len();
        if let Some(att) = self.document.attachment_mut(slot_idx) { *att = Attachment::Mesh(mesh); }
        if self.view.mode == EditorMode::Animate && self.mesh.mesh_tool != MeshEditTool::WeightPaint {
            self.mesh.mesh_edit_mode = false;
            self.view.anim_deform_mode = true;
        } else {
            if self.mesh.mesh_tool != MeshEditTool::WeightPaint {
                self.view.mode = EditorMode::Setup;
                self.view.anim_deform_mode = false;
            }
            self.mesh.mesh_edit_mode = true;
        }
        self.mesh.show_mesh_wireframe = true;
        if !self.selection.selected_slots.contains(&slot_idx) {
            self.selection.selected_slots = vec![slot_idx];
        }
        self.refresh_pose();
        self.status_message = format!("已转换为 {cols}x{rows} 可变形网格（{v_count} 顶点），已开启细分线框");
    }

    // 计算全骨架在 Setup 装配姿态下的世界变换矩阵（供权重绑定、刷权重与顶点编辑复用）
    pub fn compute_setup_worlds(&self) -> Vec<Affine2D> {
        SkeletonInstance::new(&self.document.skeleton).world_transforms
    }

    // 对当前选中图像执行细分（矩形图直接按行列转为细分网格，已有网格执行 1 分 4 细分并保留权重）
    pub fn subdivide_selected_mesh(&mut self) {
        let Some(slot_idx) = self.selection.selected_slot.filter(|&i| i < self.document.skeleton.slots.len()) else {
            self.status_message = "请先选中一张图像插槽".to_string();
            return;
        };
        if matches!(self.document.attachment(slot_idx), Some(Attachment::Region(_))) {
            let c = self.mesh.mesh_subdiv_cols.clamp(2, 24);
            let r = self.mesh.mesh_subdiv_rows.clamp(2, 24);
            self.convert_selected_slot_to_mesh(c, r);
            return;
        }
        if !matches!(self.document.attachment(slot_idx), Some(Attachment::Mesh(_))) {
            self.status_message = "当前插槽不是图像或网格，无法细分".to_string();
            return;
        }
        let before = self.document.skeleton.clone();
        let ok = if let Some(Attachment::Mesh(mesh)) = self.document.attachment_mut(slot_idx) {
            subdivide_mesh_uniform(mesh)
        } else {
            false
        };
        if ok {
            if self.view.mode == EditorMode::Animate && self.mesh.mesh_tool != MeshEditTool::WeightPaint {
                self.mesh.mesh_edit_mode = false;
                self.view.anim_deform_mode = true;
            } else {
                if self.mesh.mesh_tool != MeshEditTool::WeightPaint {
                    self.view.mode = EditorMode::Setup;
                    self.view.anim_deform_mode = false;
                }
                self.mesh.mesh_edit_mode = true;
            }
            self.complete_mesh_topology_op(slot_idx, before, true);
            if let Some(Attachment::Mesh(mesh)) = self.document.attachment(slot_idx) {
                self.status_message = format!(
                    "网格细分完成：{} 顶点 / {} 三角面",
                    mesh.vertices.len(),
                    mesh.indices.len() / 3
                );
            }
        } else {
            self.status_message = "网格顶点数已达安全上限，未执行进一步细分".to_string();
        }
    }

    // 打开自动网格详细设置面板（载入当前工程上次保存的参数，并在视口实时预览）
    pub fn open_auto_mesh_dialog(&mut self) -> bool {
        let Some(slot_idx) = self
            .selection
            .selected_slot
            .filter(|&i| i < self.document.skeleton.slots.len())
        else {
            self.status_message = "请先选中一个图像或网格插槽".to_string();
            return false;
        };
        if !matches!(
            self.document.attachment(slot_idx),
            Some(Attachment::Region(_) | Attachment::Mesh(_))
        ) {
            self.status_message = "当前插槽不是图像或网格，无法生成自动网格".to_string();
            return false;
        }
        self.view.modal_transform = None;
        self.view.bone_extrude = None;
        self.view.bone_subdivide = None;
        self.view.mesh_subdivide = None;
        self.view.viewport_context_menu = None;
        self.view.auto_mesh = Some(super::session::AutoMeshDraft {
            slot_idx,
            settings: self.document.skeleton.auto_mesh_settings,
        });
        self.status_message = "自动网格设置：调整参数可实时预览，Enter 确认并保存到工程，Esc 取消".to_string();
        true
    }

    // 取消自动网格设置面板（不改动当前工程与网格）
    pub fn cancel_auto_mesh_dialog(&mut self) {
        if self.view.auto_mesh.take().is_some() {
            self.status_message = "已取消自动网格设置".to_string();
        }
    }

    // 确认自动网格设置面板：保存参数到当前工程并立即生成网格
    pub fn commit_auto_mesh_dialog(&mut self) -> bool {
        let Some(draft) = self.view.auto_mesh.take() else {
            return false;
        };
        self.selection.selected_slot = Some(draft.slot_idx);
        self.apply_auto_mesh_settings(draft.settings) > 0
    }

    // 无副作用计算指定插槽在给定参数下的实时预览网格（供视口叠加绘制）
    pub fn preview_auto_mesh_for_slot(
        &self,
        slot_idx: usize,
        settings: AutoMeshSettings,
    ) -> Option<MeshAttachment> {
        let att = self.document.attachment(slot_idx)?;
        let tex_id = match att {
            Attachment::Region(r) => r.texture_id,
            Attachment::Mesh(m) => m.texture_id,
            _ => return None,
        };
        let pix = self.document.textures.get_pixels(tex_id)?;
        let (img_w, img_h, rgba) = (pix.0, pix.1, pix.2.as_slice());
        match att {
            Attachment::Region(reg) => Some(autofit_region_to_mesh_with_settings(
                reg, img_w, img_h, rgba, settings,
            )),
            Attachment::Mesh(mesh) => seric_core::mesh_advanced::refit_mesh_geometry(mesh, img_w, img_h, rgba, settings),
            _ => None,
        }
    }

    // 快捷键入口：直接按当前工程上次保存的自动网格参数对选中插槽执行自动构网（不弹设置窗）
    pub fn autofit_selected_mesh(&mut self) {
        let settings = self.document.skeleton.auto_mesh_settings;
        self.apply_auto_mesh_settings(settings);
    }

    // 按指定详细参数为当前选中的一个或多个图像/网格插槽生成紧凑轮廓网格，并记住该参数到工程
    pub fn apply_auto_mesh_settings(&mut self, settings: AutoMeshSettings) -> usize {
        let mut targets = self.active_selected_slots();
        if targets.is_empty()
            && let Some(si) = self
                .selection
                .selected_slot
                .filter(|&i| i < self.document.skeleton.slots.len())
        {
            targets.push(si);
        }
        if targets.is_empty() {
            self.status_message = "请先选中一个图像或网格插槽".to_string();
            return 0;
        }

        let before = self.document.skeleton.clone();
        let mut built_count = 0usize;
        let mut total_verts = 0usize;
        let mut total_tris = 0usize;
        let mut last_slot = targets[0];

        for &slot_idx in &targets {
            let tex_id = match self.document.attachment(slot_idx) {
                Some(Attachment::Region(r)) => r.texture_id,
                Some(Attachment::Mesh(m)) => m.texture_id,
                _ => continue,
            };
            let Some(pix) = self.document.textures.get_pixels(tex_id).cloned() else {
                continue;
            };
            let (img_w, img_h, rgba) = (pix.0, pix.1, pix.2.as_slice());
            let Some(att) = self.document.attachment_mut(slot_idx) else {
                continue;
            };
            let (vertices, triangles) = match att {
                Attachment::Region(reg) => {
                    let mesh = autofit_region_to_mesh_with_settings(reg, img_w, img_h, rgba, settings);
                    let counts = (mesh.vertices.len(), mesh.indices.len() / 3);
                    *att = Attachment::Mesh(mesh);
                    counts
                }
                Attachment::Mesh(mesh) => {
                    if !autofit_existing_mesh_with_settings(mesh, img_w, img_h, rgba, settings) {
                        continue;
                    }
                    (mesh.vertices.len(), mesh.indices.len() / 3)
                }
                _ => continue,
            };
            built_count += 1;
            total_verts += vertices;
            total_tris += triangles;
            last_slot = slot_idx;
        }

        if built_count == 0 {
            self.document.skeleton = before;
            self.status_message = "无法读取贴图像素或所选插槽不支持自动构网".to_string();
            return 0;
        }
        self.document.skeleton.auto_mesh_settings = settings;
        self.complete_mesh_topology_op(last_slot, before, true);
        self.status_message = if built_count == 1 {
            format!(
                "已按自动网格参数生成：{total_verts} 顶点 / {total_tris} 面（密度 {:.1} · 外边 {:.0}px · 内边 {:.0}px）",
                settings.interior_density, settings.outer_margin_px, settings.inner_margin_px
            )
        } else {
            format!(
                "已为 {built_count} 个图像批量生成自动网格（共 {total_verts} 顶点 / {total_tris} 面）"
            )
        };
        built_count
    }

    // 对当前网格执行拓扑安全反细分（边坍缩降面，保留外轮廓、UV 与蒙皮权重）
    pub fn unsubdivide_selected_mesh(&mut self) {
        let Some(slot_idx) = self.selection.selected_slot.filter(|&i| i < self.document.skeleton.slots.len()) else {
            self.status_message = "请先选中一个网格插槽".to_string();
            return;
        };
        if !matches!(self.document.attachment(slot_idx), Some(Attachment::Mesh(_))) {
            self.status_message = "当前插槽不是网格，无法反细分".to_string();
            return;
        }
        let before = self.document.skeleton.clone();
        let removed = if let Some(Attachment::Mesh(mesh)) = self.document.attachment_mut(slot_idx) {
            unsubdivide_mesh(mesh, 0.5)
        } else {
            0
        };
        if removed > 0 {
            self.complete_mesh_topology_op(slot_idx, before, true);
            if let Some(Attachment::Mesh(mesh)) = self.document.attachment(slot_idx) {
                self.status_message = format!(
                    "反细分完成：精简 {removed} 个顶点，当前 {} 顶点 / {} 面",
                    mesh.vertices.len(),
                    mesh.indices.len() / 3
                );
            }
        } else {
            self.status_message = "网格已达最简保护轮廓，无法继续反细分".to_string();
        }
    }

    // 删除网格中当前选中的单个顶点并自动重连三角网
    pub fn remove_selected_mesh_vertex(&mut self) {
        let (Some(slot_idx), Some(vi)) = (
            self.selection.selected_slot.filter(|&i| i < self.document.skeleton.slots.len()),
            self.mesh.selected_mesh_vertex,
        ) else {
            return;
        };
        let before = self.document.skeleton.clone();
        let ok = if let Some(Attachment::Mesh(mesh)) = self.document.attachment_mut(slot_idx) {
            remove_mesh_vertex(mesh, vi)
        } else {
            false
        };
        if ok {
            self.complete_mesh_topology_op(slot_idx, before, false);
            self.status_message = "已删除选中网格顶点并重连三角面".to_string();
        } else {
            self.status_message = "该顶点属于关键外轮廓拐角或顶点数已达下限，无法删除".to_string();
        }
    }

    // 一键进入 / 退出权重绘制模式（严格隔离模式状态）
    pub fn toggle_weight_paint_mode(&mut self) {
        if self.work_mode() == WorkMode::WeightPaint {
            let back = if self.view.mode == EditorMode::Setup {
                WorkMode::Setup
            } else {
                WorkMode::Animate
            };
            self.set_work_mode(back);
        } else {
            self.set_work_mode(WorkMode::WeightPaint);
        }
    }

    // 为当前选中的全部图像/网格同时按距离绑定骨骼权重（矩形图先自动描边扩补构网）
    pub fn auto_bind_selected_mesh_weights(&mut self) {
        let mut target_slots = Vec::new();
        for &si in &self.selection.selected_slots {
            if si < self.document.skeleton.slots.len()
                && matches!(self.document.attachment(si), Some(Attachment::Mesh(_) | Attachment::Region(_)))
                && !target_slots.contains(&si)
            {
                target_slots.push(si);
            }
        }
        if let Some(si) = self.selection.selected_slot
            && si < self.document.skeleton.slots.len()
            && matches!(self.document.attachment(si), Some(Attachment::Mesh(_) | Attachment::Region(_)))
            && !target_slots.contains(&si)
        {
            target_slots.push(si);
        }
        if target_slots.is_empty() {
            return;
        }
        self.push_history_snapshot();
        let cols = self.mesh.mesh_subdiv_cols.clamp(2, 24);
        let rows = self.mesh.mesh_subdiv_rows.clamp(2, 24);
        let mut converted_any = false;
        for &slot_idx in &target_slots {
            if let Some(Attachment::Region(reg)) = self.document.attachment(slot_idx).cloned() {
                let mesh = self.build_traced_or_grid_mesh(&reg, cols, rows);
                if let Some(att) = self.document.attachment_mut(slot_idx) {
                    *att = Attachment::Mesh(mesh);
                }
                converted_any = true;
            }
        }
        if converted_any {
            self.mesh.show_mesh_wireframe = true;
            self.mesh.selected_mesh_vertex = None;
            self.mesh.mesh_selected_vertices.clear();
        }
        let setup_worlds = self.compute_setup_worlds();
        let lengths: Vec<f32> = self.document.skeleton.bones.iter().map(|b| b.length).collect();
        let candidates: Vec<usize> = if self.selection.selected_bones.len() >= 2 {
            self.selection.selected_bones.clone()
        } else {
            (0..self.document.skeleton.bones.len()).collect()
        };
        let max_b = self.mesh.weight_auto_max_bones;
        let falloff = self.mesh.weight_auto_falloff;
        let scoped = self.selection.selected_bones.len() >= 2;
        for &slot_idx in &target_slots {
            let bone_idx = self.document.skeleton.slots[slot_idx].bone_index;
            self.document.edit_mesh_weights(slot_idx, |mesh| {
                auto_bind_mesh_weights_opts(
                    mesh,
                    bone_idx,
                    &candidates,
                    &lengths,
                    &setup_worlds,
                    max_b,
                    falloff,
                );
            });
        }
        self.document.skeleton.sync_linked_meshes();
        if converted_any {
            self.rebuild_render_data();
        }
        self.refresh_pose();
        let count = target_slots.len();
        self.status_message = if scoped {
            format!(
                "已为 {count} 个网格按已选 {} 根骨骼同步绑定权重（最多 {} 骨影响）",
                candidates.len(),
                max_b
            )
        } else {
            format!("已为 {count} 个网格同步计算并绑定蒙皮权重（最多 {max_b} 骨影响）")
        };
    }

    // 平滑当前选中全部网格顶点的蒙皮权重过渡
    pub fn smooth_selected_mesh_weights(&mut self) {
        let mesh_slots = self.target_mesh_slots();
        if mesh_slots.is_empty() {
            return;
        }
        let setup_worlds = self.compute_setup_worlds();
        let any_w = mesh_slots.iter().any(|&si| {
            matches!(
                self.document.attachment(si),
                Some(Attachment::Mesh(m)) if !m.weights.is_empty()
            )
        });
        if !any_w {
            self.status_message = "当前选中网格尚无蒙皮权重，请先自动绑定或使用权重笔刷".to_string();
            return;
        }
        self.push_history_snapshot();
        for &slot_idx in &mesh_slots {
            let bone_idx = self.document.skeleton.slots[slot_idx].bone_index;
            self.document.edit_mesh_weights(slot_idx, |mesh| {
                if !mesh.weights.is_empty() { smooth_mesh_weights(mesh, bone_idx, None, 0.5, &setup_worlds); }
            });
        }
        self.document.skeleton.sync_linked_meshes();
        self.refresh_pose();
        self.status_message = format!("已对 {} 个网格执行权重拉普拉斯平滑", mesh_slots.len());
    }

    // 清除当前选中全部网格的蒙皮权重并恢复为刚性绑定
    pub fn clear_selected_mesh_weights(&mut self) {
        let mesh_slots = self.target_mesh_slots();
        if mesh_slots.is_empty() {
            return;
        }
        self.push_history_snapshot();
        for &slot_idx in &mesh_slots {
            self.document.edit_mesh_weights(slot_idx, |mesh| mesh.weights.clear());
        }
        self.document.skeleton.sync_linked_meshes();
        self.refresh_pose();
        self.status_message = format!("已清除 {} 个网格的蒙皮权重并恢复刚性绑定", mesh_slots.len());
    }

    // 返回当前网格中已选中的有效顶点列表（兼容单选与框选多点）
    pub fn selected_mesh_vertex_list(&self, slot_idx: usize) -> Vec<usize> {
        let Some(Attachment::Mesh(mesh)) = self.document.attachment(slot_idx) else {
            return Vec::new();
        };
        let vlen = mesh.vertices.len();
        let mut out: Vec<usize> = self
            .mesh
            .mesh_selected_vertices
            .iter()
            .copied()
            .filter(|&vi| vi < vlen)
            .collect();
        if let Some(vi) = self.mesh.selected_mesh_vertex
            && vi < vlen
            && !out.contains(&vi)
        {
            out.push(vi);
        }
        out
    }

    // 为指定顶点集合精确设定某骨骼的蒙皮权重（自动归一化并同步链接网格）
    pub fn set_vertices_bone_weight(
        &mut self,
        slot_idx: usize,
        verts: &[usize],
        bone_idx: usize,
        weight: f32,
        record_undo: bool,
    ) {
        if slot_idx >= self.document.skeleton.slots.len()
            || bone_idx >= self.document.skeleton.bones.len()
            || verts.is_empty()
        {
            return;
        }
        if record_undo {
            self.push_history_snapshot();
        }
        let setup_worlds = self.compute_setup_worlds();
        let slot_bone = self.document.skeleton.slots[slot_idx].bone_index;
        let clamped = weight.clamp(0.0, 1.0);
        self.document.edit_mesh_weights(slot_idx, |mesh| {
            for &vi in verts {
                if vi < mesh.vertices.len() {
                    paint_vertex_weight(
                        mesh,
                        vi,
                        slot_bone,
                        bone_idx,
                        WeightBrushOp::Replace,
                        clamped,
                        &setup_worlds,
                    );
                }
            }
        });
        self.document.skeleton.sync_linked_meshes();
        self.refresh_pose();
    }

    // 仅对当前选中的顶点集合按已选多骨（或全骨架）自动分配权重，未选中顶点保持原权重
    pub fn auto_bind_selected_vertices_weights(&mut self, slot_idx: usize) {
        let verts = self.selected_mesh_vertex_list(slot_idx);
        if verts.is_empty() || slot_idx >= self.document.skeleton.slots.len() {
            return;
        }
        self.push_history_snapshot();
        let setup_worlds = self.compute_setup_worlds();
        let lengths: Vec<f32> = self.document.skeleton.bones.iter().map(|b| b.length).collect();
        let scoped = self.selection.selected_bones.len() >= 2;
        let candidates: Vec<usize> = if scoped {
            self.selection.selected_bones.clone()
        } else {
            (0..self.document.skeleton.bones.len()).collect()
        };
        let max_b = self.mesh.weight_auto_max_bones;
        let falloff = self.mesh.weight_auto_falloff;
        let slot_bone = self.document.skeleton.slots[slot_idx].bone_index;
        self.document.edit_mesh_weights(slot_idx, |mesh| {
            auto_bind_vertices_weights(
                mesh,
                slot_bone,
                &verts,
                &candidates,
                &lengths,
                &setup_worlds,
                max_b,
                falloff,
            );
        });
        self.document.skeleton.sync_linked_meshes();
        self.refresh_pose();
        self.status_message = if scoped {
            format!(
                "已为 {} 个选中顶点按已选 {} 根骨骼分配权重（未选顶点保持不变）",
                verts.len(),
                candidates.len()
            )
        } else {
            format!("已为 {} 个选中顶点自动分配权重（未选顶点保持不变）", verts.len())
        };
    }

    // 仅对当前选中的顶点集合执行拉普拉斯权重平滑
    pub fn smooth_selected_vertices_weights(&mut self, slot_idx: usize) {
        let verts = self.selected_mesh_vertex_list(slot_idx);
        if verts.is_empty() || slot_idx >= self.document.skeleton.slots.len() {
            return;
        }
        let setup_worlds = self.compute_setup_worlds();
        let slot_bone = self.document.skeleton.slots[slot_idx].bone_index;
        let list: Vec<(usize, f32)> = verts.iter().map(|&vi| (vi, 0.55)).collect();
        self.push_history_snapshot();
        self.document.edit_mesh_weights(slot_idx, |mesh| {
            if !mesh.weights.is_empty() {
                smooth_mesh_weights(mesh, slot_bone, Some(&list), 0.0, &setup_worlds);
            }
        });
        self.document.skeleton.sync_linked_meshes();
        self.refresh_pose();
        self.status_message = format!("已平滑 {} 个选中顶点的蒙皮权重", verts.len());
    }

    // 快捷键辅助：全选所有未隐藏骨骼
    pub fn select_all_visible_bones(&mut self) {
        let eff_hidden = self.effective_hidden_bones();
        let visible: Vec<usize> = (0..self.document.skeleton.bones.len())
            .filter(|&i| !eff_hidden.get(i).copied().unwrap_or(false))
            .collect();
        if !visible.is_empty() {
            let n = visible.len();
            self.set_bone_selection(visible);
            self.status_message = format!("已全选 {n} 根可见骨骼");
        }
    }

    // 快捷键辅助：向上跳转到父骨骼
    pub fn select_parent_bone(&mut self) {
        if let Some(p) = self.document.skeleton.bones.get(self.selection.selected_bone).and_then(|b| b.parent) {
            self.select_single_bone(p);
            self.status_message = format!("已选中父骨骼 '{}'", self.document.skeleton.bones[p].name);
        }
    }

    // 快捷键辅助：向下跳转到首个可见子骨骼
    pub fn select_child_bone(&mut self) {
        let eff_hidden = self.effective_hidden_bones();
        if let Some(child) = self
            .document.skeleton
            .bones
            .iter()
            .enumerate()
            .position(|(i, b)| {
                b.parent == Some(self.selection.selected_bone) && !eff_hidden.get(i).copied().unwrap_or(false)
            })
        {
            self.select_single_bone(child);
            self.status_message = format!("已选中子骨骼 '{}'", self.document.skeleton.bones[child].name);
        }
    }

    // 快捷键 Alt+R：将当前选中骨骼姿态重置为 Setup 默认值
    pub fn reset_selected_bones_pose(&mut self) {
        self.sanitize_bone_selection();
        let edits: Vec<(usize, BonePose)> = self
            .selection.selected_bones
            .iter()
            .filter_map(|&b| self.document.skeleton.bones.get(b).map(|bd| (b, bd.setup)))
            .collect();
        if edits.is_empty() {
            return;
        }
        self.push_history_snapshot();
        self.apply_edited_poses(&edits, KeyChannels::ALL, None);
        self.status_message = format!("已将 {} 根骨骼重置回装配默认姿态", edits.len());
    }

    // 快捷键 PageUp/PageDown：切换上一段或下一段动画
    pub fn cycle_animation(&mut self, delta: isize) {
        let n = self.document.skeleton.animations.len();
        if n == 0 {
            return;
        }
        let cur = self.document.instance.current_animation.unwrap_or(0) as isize;
        let next = (cur + delta).rem_euclid(n as isize) as usize;
        self.switch_animation(next);
    }

    // 写入当前时间下网格顶点的 FFD 自由变形关键帧
    pub fn upsert_mesh_deform_vertex(&mut self, slot_idx: usize, vert_idx: usize, new_offset: Vec2) {
        if self.document.instance.current_animation.is_none() {
            return;
        }
        let vert_count = match self.document.attachment(slot_idx) {
            Some(Attachment::Mesh(m)) => m.vertices.len(),
            _ => return,
        };
        let mut offsets = self
            .document.instance
            .slot_deforms
            .get(slot_idx)
            .cloned()
            .unwrap_or_default();
        if offsets.len() < vert_count {
            offsets.resize(vert_count, Vec2::ZERO);
        }
        if vert_idx < offsets.len() {
            offsets[vert_idx] = new_offset;
        }
        self.upsert_mesh_deform_batch(slot_idx, offsets);
    }
}

// 按局部变换矩阵换算刚性附件坐标（保持世界视觉位置、旋转与尺寸不变）
pub(crate) fn transform_rigid_attachment(att: &mut Attachment, rel: Affine2D) {
    match att {
        Attachment::Region(r) => {
            let local = Affine2D::from_trs(r.x, r.y, r.rotation, 1.0, 1.0);
            let next = rel.mul(local);
            r.x = next.tx;
            r.y = next.ty;
            r.rotation = next.world_rotation_deg();
            let sx = next.a.hypot(next.c);
            let sy = next.b.hypot(next.d);
            if (sx - 1.0).abs() > 1e-4 {
                r.width = (r.width * sx).max(1.0);
            }
            if (sy - 1.0).abs() > 1e-4 {
                r.height = (r.height * sy).max(1.0);
            }
        }
        Attachment::Mesh(m) if m.weights.is_empty() => {
            for v in &mut m.vertices {
                *v = rel.transform_point(*v);
            }
        }
        Attachment::Point(p) => {
            let local = Affine2D::from_trs(p.x, p.y, p.rotation, 1.0, 1.0);
            let next = rel.mul(local);
            p.x = next.tx;
            p.y = next.ty;
            p.rotation = next.world_rotation_deg();
        }
        Attachment::Particle(ptl) => {
            let local = Affine2D::from_trs(ptl.x, ptl.y, ptl.rotation, 1.0, 1.0);
            let next = rel.mul(local);
            ptl.x = next.tx;
            ptl.y = next.ty;
            ptl.rotation = next.world_rotation_deg();
        }
        Attachment::Trail(tr) => {
            tr.tip_a = rel.transform_point(tr.tip_a);
            tr.tip_b = rel.transform_point(tr.tip_b);
        }
        Attachment::BoundingBox(b) if b.weights.is_empty() => {
            for p in &mut b.polygon {
                *p = rel.transform_point(*p);
            }
        }
        Attachment::Clipping(c) if c.weights.is_empty() => {
            for p in &mut c.polygon {
                *p = rel.transform_point(*p);
            }
        }
        Attachment::Path(p) if p.weights.is_empty() => {
            for pt in &mut p.points {
                *pt = rel.transform_point(*pt);
            }
        }
        _ => {}
    }
}

// 按各骨骼的相对逆变换补偿单个附件（同时支持刚性附件与多骨权重网格/多边形）
fn compensate_attachment_with_rels(att: &mut Attachment, slot_bone: usize, rels: &[Option<Affine2D>]) {
    let slot_rel = rels.get(slot_bone).copied().flatten();
    match att {
        Attachment::Region(_) | Attachment::Point(_) | Attachment::Particle(_) | Attachment::Trail(_) => {
            if let Some(rel) = slot_rel {
                transform_rigid_attachment(att, rel);
            }
        }
        Attachment::Mesh(m) => {
            if let Some(rel) = slot_rel {
                for v in &mut m.vertices {
                    *v = rel.transform_point(*v);
                }
            }
            for list in &mut m.weights {
                for bw in list {
                    if let Some(rel) = rels.get(bw.bone_index).copied().flatten() {
                        bw.local_pos = rel.transform_point(bw.local_pos);
                    }
                }
            }
        }
        Attachment::BoundingBox(b) => {
            if b.weights.is_empty() {
                if let Some(rel) = slot_rel {
                    for p in &mut b.polygon {
                        *p = rel.transform_point(*p);
                    }
                }
            } else {
                for list in &mut b.weights {
                    for bw in list {
                        if let Some(rel) = rels.get(bw.bone_index).copied().flatten() {
                            bw.local_pos = rel.transform_point(bw.local_pos);
                        }
                    }
                }
            }
        }
        Attachment::Clipping(c) => {
            if c.weights.is_empty() {
                if let Some(rel) = slot_rel {
                    for p in &mut c.polygon {
                        *p = rel.transform_point(*p);
                    }
                }
            } else {
                for list in &mut c.weights {
                    for bw in list {
                        if let Some(rel) = rels.get(bw.bone_index).copied().flatten() {
                            bw.local_pos = rel.transform_point(bw.local_pos);
                        }
                    }
                }
            }
        }
        Attachment::Path(p) => {
            if p.weights.is_empty() {
                if let Some(rel) = slot_rel {
                    for pt in &mut p.points {
                        *pt = rel.transform_point(*pt);
                    }
                }
            } else {
                for list in &mut p.weights {
                    for bw in list {
                        if let Some(rel) = rels.get(bw.bone_index).copied().flatten() {
                            bw.local_pos = rel.transform_point(bw.local_pos);
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::templates::build_template_skeleton;
    use crate::config::i18n::Language;
    use seric_plugin_api::SandboxPreset;

    #[test]
    fn multi_mesh_auto_bind_and_draw_order_keying_work() {
        let mut app = SericApp::new();
        let pro = build_template_skeleton(SandboxPreset::ProStudio, Language::ZhCn);
        app.document.instance = SkeletonInstance::new(&pro);
        app.document.skeleton = pro;
        app.refresh_pose();

        // 选中全部两个网格插槽（源网格 + 链接网格）并执行同步自动绑定
        app.selection.selected_slot = Some(0);
        app.selection.selected_slots = vec![0, 1];
        assert_eq!(app.target_mesh_slots(), vec![0, 1]);

        app.auto_bind_selected_mesh_weights();
        let Some(Attachment::Mesh(src)) = app.document.attachment(0) else {
            panic!("预期插槽 0 为源网格");
        };
        let Some(Attachment::Mesh(lnk)) = app.document.attachment(1) else {
            panic!("预期插槽 1 为链接网格");
        };
        assert!(!src.weights.is_empty());
        assert_eq!(lnk.weights.len(), src.weights.len());

        // 添加碰撞框、挂点并记录绘制顺序关键帧
        let before_slots = app.document.skeleton.slots.len();
        app.add_bounding_box_slot_to_selected_bone();
        app.add_point_slot_to_selected_bone();
        assert_eq!(app.document.skeleton.slots.len(), before_slots + 2);

        app.move_draw_order_group(0, true);
        app.key_current_draw_order();
        let anim_idx = app.document.instance.current_animation.unwrap();
        assert!(!app.document.skeleton.animations[anim_idx].draw_order.is_empty());
    }

    #[test]
    fn skinning_entry_auto_wireframe_vertex_weights_and_subdiv_work() {
        let mut app = SericApp::new();
        let pro = build_template_skeleton(SandboxPreset::ProStudio, Language::ZhCn);
        app.document.instance = SkeletonInstance::new(&pro);
        app.document.skeleton = pro;
        app.refresh_pose();

        // 关闭线框并清空插槽选区后，选中骨骼进入蒙皮模式应自动锁定关联网格并开启线框
        app.mesh.show_mesh_wireframe = false;
        app.selection.selected_slot = None;
        app.selection.selected_slots.clear();
        let bone_a = app.document.skeleton.slots[0].bone_index;
        app.select_single_bone(bone_a);
        app.set_work_mode(WorkMode::WeightPaint);
        assert_eq!(app.work_mode(), WorkMode::WeightPaint);
        assert!(app.mesh.show_mesh_wireframe);
        assert_eq!(app.mesh.weight_paint_bone, bone_a);
        assert!(app.selection.selected_slot.is_some());
        let active_slot = app.selection.selected_slot.unwrap();

        // 蒙皮模式下切骨不得清空当前网格选区
        let other_bone = (bone_a + 1).min(app.document.skeleton.bones.len() - 1);
        app.select_single_bone(other_bone);
        assert_eq!(app.mesh.weight_paint_bone, other_bone);
        assert_eq!(app.selection.selected_slot, Some(active_slot));

        // 批量点选顶点写入精确权重
        app.mesh.mesh_selected_vertices = vec![0, 1];
        app.mesh.selected_mesh_vertex = Some(1);
        app.set_vertices_bone_weight(active_slot, &[0, 1], other_bone, 0.75, true);
        let Some(Attachment::Mesh(m)) = app.document.attachment(active_slot) else {
            panic!("预期当前插槽为网格");
        };
        let v_before = m.vertices.len();
        for vi in [0usize, 1] {
            let w = m.weights[vi]
                .iter()
                .find(|bw| bw.bone_index == other_bone)
                .map(|bw| bw.weight)
                .unwrap_or(0.0);
            assert!((w - 0.75).abs() < 0.02, "顶点 {vi} 权重应约为 0.75，实际 {w}");
        }

        // 点绑硬权重：将顶点直接设为 100% 单骨硬权重，自动清除其余骨骼影响
        app.set_vertices_bone_weight(active_slot, &[0], other_bone, 1.0, true);
        let Some(Attachment::Mesh(m_hard)) = app.document.attachment(active_slot) else {
            panic!("预期硬绑定后仍为网格");
        };
        assert_eq!(m_hard.weights[0].len(), 1);
        assert_eq!(m_hard.weights[0][0].bone_index, other_bone);
        assert!((m_hard.weights[0][0].weight - 1.0).abs() < 1e-4);

        // 权重模式多选骨骼与局部顶点按多骨分配：仅重算选中顶点且不改动未选顶点
        let v0_before = m_hard.weights[0].clone();
        app.select_weight_bone(bone_a);
        app.toggle_bone_selection(other_bone);
        assert_eq!(app.selection.selected_bones, vec![bone_a, other_bone]);
        assert_eq!(app.selection.selected_slot, Some(active_slot));
        app.focus_weight_bone_in_group(bone_a);
        assert_eq!(app.mesh.weight_paint_bone, bone_a);
        assert_eq!(app.selection.selected_bones.len(), 2);
        app.mesh.mesh_selected_vertices = vec![1, 2];
        app.mesh.selected_mesh_vertex = Some(2);
        app.auto_bind_selected_vertices_weights(active_slot);
        let Some(Attachment::Mesh(m_partial)) = app.document.attachment(active_slot) else {
            panic!("预期局部多骨分配后仍为网格");
        };
        assert_eq!(m_partial.weights[0].len(), v0_before.len());
        assert_eq!(m_partial.weights[0][0].bone_index, v0_before[0].bone_index);
        for vi in [1usize, 2] {
            assert!(!m_partial.weights[vi].is_empty());
            for bw in &m_partial.weights[vi] {
                assert!(
                    bw.bone_index == bone_a || bw.bone_index == other_bone,
                    "局部多骨分配不应写入未选骨骼 {}",
                    bw.bone_index
                );
            }
        }

        // 蒙皮模式下直接细分与反细分应保持蒙皮模式与线框开启
        app.subdivide_selected_mesh();
        assert_eq!(app.work_mode(), WorkMode::WeightPaint);
        assert!(app.mesh.show_mesh_wireframe);
        let Some(Attachment::Mesh(m_sub)) = app.document.attachment(active_slot) else {
            panic!("预期细分后仍为网格");
        };
        assert!(m_sub.vertices.len() > v_before);
        let v_after_sub = m_sub.vertices.len();

        app.unsubdivide_selected_mesh();
        assert_eq!(app.work_mode(), WorkMode::WeightPaint);
        assert!(app.mesh.show_mesh_wireframe);
        let Some(Attachment::Mesh(m_unsub)) = app.document.attachment(active_slot) else {
            panic!("预期反细分后仍为网格");
        };
        assert!(m_unsub.vertices.len() < v_after_sub);

        // 回到物体模式选骨骼时清空图像选区，未选图像不能进入编辑模式
        app.set_work_mode(WorkMode::Setup);
        app.select_single_bone(bone_a);
        assert!(!app.can_enter_edit_mode());
        app.set_work_mode(WorkMode::MeshEdit);
        assert_eq!(app.work_mode(), WorkMode::Setup);

        // 选中图像后允许进入编辑模式，可读取准确细分行列数并按行列重细分
        app.select_single_slot(active_slot, false);
        assert!(app.can_enter_edit_mode());
        app.set_work_mode(WorkMode::MeshEdit);
        assert_eq!(app.work_mode(), WorkMode::MeshEdit);
        app.resubdivide_selected_mesh_grid(3, 5);
        let summary = app.image_subdiv_summary(active_slot).unwrap();
        assert_eq!(summary.grid_dims, Some((3, 5)));
        assert_eq!(summary.vertices, 24);
        assert_eq!(summary.triangles, 30);

        // 原地绑定图像到另一根骨骼应保持图像在世界空间的位置不变
        app.set_work_mode(WorkMode::Setup);
        app.add_color_slot_to_selected_bone();
        let reg_slot = app.selection.selected_slot.unwrap();
        let old_b = app.document.skeleton.slots[reg_slot].bone_index;
        let worlds = app.compute_setup_worlds();
        let before_world = match app.document.attachment(reg_slot) {
            Some(Attachment::Region(r)) => worlds[old_b].transform_point(Vec2::new(r.x, r.y)),
            _ => panic!("预期新建面片为矩形图"),
        };
        let target_b = (old_b + 1).min(app.document.skeleton.bones.len() - 1);
        app.rebind_slot_to_bone(reg_slot, target_b);
        assert_eq!(app.document.skeleton.slots[reg_slot].bone_index, target_b);
        let after_worlds = app.compute_setup_worlds();
        let after_world = match app.document.attachment(reg_slot) {
            Some(Attachment::Region(r)) => after_worlds[target_b].transform_point(Vec2::new(r.x, r.y)),
            _ => panic!("预期绑定后仍为矩形图"),
        };
        assert!((before_world.x - after_world.x).abs() < 1e-2 && (before_world.y - after_world.y).abs() < 1e-2);

        // 物体模式开启“调骨不带图（图像补偿）”时，移动/旋转骨骼应保持刚性图与权重网格原地不动
        app.set_work_mode(WorkMode::Setup);
        app.view.compensate_images = true;
        let reg_bone = app.document.skeleton.slots[reg_slot].bone_index;
        let worlds_pre = app.compute_setup_worlds();
        let reg_world_pre = match app.document.attachment(reg_slot) {
            Some(Attachment::Region(r)) => worlds_pre[reg_bone].transform_point(Vec2::new(r.x, r.y)),
            _ => panic!("预期矩形图"),
        };
        let mut moved_pose = app.document.skeleton.bones[reg_bone].setup;
        moved_pose.x += 25.0;
        moved_pose.y -= 15.0;
        moved_pose.rotation -= 45.0;
        app.apply_edited_pose(reg_bone, moved_pose);
        let worlds_post = app.compute_setup_worlds();
        let reg_world_post = match app.document.attachment(reg_slot) {
            Some(Attachment::Region(r)) => worlds_post[reg_bone].transform_point(Vec2::new(r.x, r.y)),
            _ => panic!("预期补偿后仍为矩形图"),
        };
        assert!(
            (reg_world_pre.x - reg_world_post.x).abs() < 1e-2
                && (reg_world_pre.y - reg_world_post.y).abs() < 1e-2,
            "开启图像补偿后调骨不应带跑图像: pre={reg_world_pre:?} post={reg_world_post:?}"
        );

        // 导入 PNG 自动裁透明边距：紧致包围非透明像素并保留相对原图中心的偏移
        let mut rgba = vec![0u8; 100 * 100 * 4];
        for y in 60..80 {
            for x in 40..60 {
                let idx = (y * 100 + x) * 4;
                rgba[idx..idx + 4].copy_from_slice(&[255, 255, 255, 255]);
            }
        }
        let (tx, ty, tw, th, tuv, trimmed) = crate::app::io_ops::compute_trimmed_region(100, 100, &rgba, 1.0).unwrap();
        assert_eq!(trimmed, Some((22, 22)));
        assert!((tw - 22.0).abs() < 1e-3 && (th - 22.0).abs() < 1e-3);
        assert!(tx.abs() < 1e-3 && (ty + 20.0).abs() < 1e-3, "中心应保持在下方 -20，实际 ({tx}, {ty})");
        assert!((tuv[0] - 0.39).abs() < 1e-3 && (tuv[1] - 0.59).abs() < 1e-3);

        // 图像虚化与编辑态非活动虚化仅缩放编辑器渲染透明度，不得破坏插槽真实 alpha 数据
        let orig_alpha = app.document.instance.slot_states[active_slot].color.a;
        app.view.image_fade = true;
        app.view.image_opacity = 0.35;
        assert!((app.slot_editor_alpha_scale(active_slot) - 0.35).abs() < 1e-4);
        app.rebuild_render_data();
        assert!((app.document.instance.slot_states[active_slot].color.a - orig_alpha).abs() < 1e-6);

        app.view.image_fade = false;
        app.view.fade_inactive = true;
        app.view.inactive_opacity = 0.24;
        app.select_single_slot(active_slot, false);
        app.set_work_mode(WorkMode::MeshEdit);
        assert!((app.slot_editor_alpha_scale(active_slot) - 1.0).abs() < 1e-4);
        assert!((app.slot_editor_alpha_scale(reg_slot) - 0.24).abs() < 1e-4);
        app.rebuild_render_data();
        assert!((app.document.instance.slot_states[reg_slot].color.a - 1.0).abs() < 1e-6);
    }

    #[test]
    fn auto_mesh_panel_remembers_project_settings_and_shortcut_reuses_them() {
        let mut app = SericApp::new();
        let png_path = std::env::temp_dir().join(format!(
            "seric_auto_mesh_panel_test_{}.png",
            std::process::id()
        ));
        let mut img = image::RgbaImage::new(96, 96);
        for y in 16..80 {
            for x in 16..80 {
                img.put_pixel(x, y, image::Rgba([180, 210, 240, 255]));
            }
        }
        img.save(&png_path).expect("应能写出测试 PNG");
        assert!(app.import_png_path(&png_path));
        let slot_idx = app.selection.selected_slot.unwrap();

        // 打开面板修改详细参数并确认生成
        assert!(app.open_auto_mesh_dialog());
        let custom = AutoMeshSettings {
            interior_density: 1.45,
            outer_margin_px: 7.5,
            inner_margin_px: 12.0,
            contour_spacing_px: 16.0,
            alpha_threshold: 24,
        };
        app.view.auto_mesh.as_mut().unwrap().settings = custom;
        assert!(app.commit_auto_mesh_dialog());
        assert!(app.view.auto_mesh.is_none());
        assert_eq!(app.document.skeleton.auto_mesh_settings, custom);
        assert!(matches!(app.document.attachment(slot_idx), Some(Attachment::Mesh(_))));

        // 工程 JSON 序列化应完整保留上次参数
        let json = seric_core::to_json_string(&app.document.skeleton).unwrap();
        let reloaded = seric_core::from_json_str(&json).unwrap();
        assert_eq!(reloaded.auto_mesh_settings, custom);

        // 再次打开面板应自动回显上次参数；快捷键入口应直接使用该参数生成
        assert!(app.open_auto_mesh_dialog());
        assert_eq!(app.view.auto_mesh.as_ref().unwrap().settings, custom);
        app.cancel_auto_mesh_dialog();
        app.autofit_selected_mesh();
        assert_eq!(app.document.skeleton.auto_mesh_settings, custom);

        let _ = std::fs::remove_file(&png_path);
    }
}
