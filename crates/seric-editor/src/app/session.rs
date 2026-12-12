//可随工程一起切换的文档、选区、工具和面板状态。

use super::*;

//保存工程与当前播放、关键帧和撤销状态。
#[derive(Clone)]
pub struct DocumentState {
    pub id: u64,
    pub skeleton: SkeletonData,
    pub instance: SkeletonInstance,
    pub history: History,
    pub textures: TextureRegistry,
    pub playing: bool,
    pub auto_key: bool,
    pub auto_key_bake_ik: bool,
    pub auto_key_feedback: Option<(String, f32)>,
    pub dirty_bones: HashMap<usize, KeyChannels>,
    pub pending_manual_poses: HashMap<usize, BonePose>,
    pub timeline_scope: TimelineScope,
    pub mix_duration: f32,
    pub active_curve: Curve,
    pub curve_editor: CurveEditorState,
    pub dopesheet: crate::ui::timeline_ops::DopesheetState,
    pub copied_pose: Option<BonePose>,
    pub bone_clipboard: super::bone_edit_ops::BoneClipboard,
    pub slot_clipboard: super::slot_edit_ops::SlotClipboard,
    pub new_event_name: String,
    pub event_toast: Option<(String, f32)>,
}

impl DocumentState {
    //场景交换与撤销使用会话身份，不依赖易变的角色序号。
    pub(super) fn next_id() -> u64 {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    }

    //返回本帧实际绘制的附件。
    pub fn attachment(&self, slot: usize) -> Option<&seric_core::Attachment> {
        self.instance.resolve_attachment(&self.skeleton, slot)
    }

    //定位可写的工程资源；运行时临时覆盖只参与显示。
    pub fn attachment_location(
        &self,
        slot: usize,
    ) -> Option<seric_core::attachments::AttachmentLocation> {
        if self.instance.skin_overrides.iter().any(|(s, _)| *s == slot) {
            return None;
        }
        let target = self
            .instance
            .slot_states
            .get(slot)
            .and_then(|s| s.attachment_override.as_ref());
        self.skeleton
            .attachment_location_for_skins(slot, self.instance.effective_skins(), target)
    }

    //重新绑定骨骼时按骨骼身份转移独立 FFD，普通网格无需复制。
    pub fn edit_mesh_weights<R>(&mut self, slot: usize, edit: impl FnOnce(&mut seric_core::MeshAttachment) -> R) -> Option<R> {
        let location = self.attachment_location(slot)?;
        let seric_core::Attachment::Mesh(mesh) = location.get(&self.skeleton) else { return None };
        let skin = location.skin_name(&self.skeleton);
        let tracks: Vec<_> = self.skeleton.animations.iter().enumerate().flat_map(|(ai, anim)| {
            anim.deform_tracks.iter().enumerate().filter_map(move |(ti, track)| {
                (track.slot_index == slot && track.skin_name.as_deref().is_none_or(|s| s == skin)
                    && track.attachment_name.as_ref().is_none_or(|n| n == &mesh.name)
                    && track.keys.iter().any(|k| k.offsets.len() > mesh.vertices.len())).then_some((ai, ti))
            })
        }).collect();
        let old = (!tracks.is_empty()).then(|| mesh.clone());
        let seric_core::Attachment::Mesh(mesh) = location.get_mut(&mut self.skeleton) else { return None };
        let result = edit(mesh);
        if let Some(old) = old {
            let transfer = seric_core::mesh_transfer::MeshTransfer::new(&old, mesh);
            let influences = transfer.influence_map(&old, mesh);
            for (ai, ti) in tracks {
                for key in &mut self.skeleton.animations[ai].deform_tracks[ti].keys {
                    if key.offsets.len() > old.vertices.len() {
                        key.offsets = transfer.deform_offsets(&key.offsets, old.vertices.len(), &influences);
                    }
                }
            }
        }
        Some(result)
    }

    //编辑当前皮肤或帧选中的同一个附件。
    pub fn attachment_mut(&mut self, slot: usize) -> Option<&mut seric_core::Attachment> {
        let location = self.attachment_location(slot)?;
        Some(location.get_mut(&mut self.skeleton))
    }

    //初始化文档运行状态。
    pub fn new(skeleton: SkeletonData, config: &EditorConfig) -> Self {
        let mut instance = SkeletonInstance::new(&skeleton);
        instance.evaluate_at(&skeleton, 0.0);
        build_render_data(&skeleton, &mut instance);
        let mut textures = TextureRegistry::default();
        let _ = textures.sync_from_skeleton(&skeleton.textures);
        Self {
            skeleton,
            instance,
            id: Self::next_id(),
            history: History::new(),
            textures,
            playing: config.pages[config.active_page].mode == EditorMode::Animate,
            auto_key: config.default_auto_key,
            auto_key_bake_ik: false,
            auto_key_feedback: None,
            dirty_bones: HashMap::new(),
            pending_manual_poses: HashMap::new(),
            timeline_scope: TimelineScope::SelectedAndRelated,
            mix_duration: config.default_mix_duration,
            active_curve: Curve::EASE_IN_OUT,
            curve_editor: CurveEditorState::default(),
            dopesheet: crate::ui::timeline_ops::DopesheetState::default(),
            copied_pose: None,
            bone_clipboard: super::bone_edit_ops::BoneClipboard::default(),
            slot_clipboard: super::slot_edit_ops::SlotClipboard::default(),
            new_event_name: "hit".to_string(),
            event_toast: None,
        }
    }
}

// 大纲层级树内正在拖放重排的条目
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutlinerDragItem {
    Bone(usize),
    Slot(usize),
    Group(usize),
}

//记录大纲、选区与编辑器显隐。
#[derive(Clone)]
pub struct EditorSelection {
    pub outliner_tab: OutlinerTab,
    pub outliner_search: String,
    pub collapsed_bones: HashSet<usize>,
    pub outliner_scroll_to_selection: bool,
    pub hidden_bones: HashSet<usize>,
    pub hidden_slots: HashSet<usize>,
    pub select_mode: SelectMode,
    pub selected_bone: usize,
    pub selected_bones: Vec<usize>,
    pub selected_slot: Option<usize>,
    pub selected_slots: Vec<usize>,
    // 当前正在大纲内联重命名的层级树分组索引
    pub renaming_hierarchy_group: Option<usize>,
    // 大纲层级树拖拽重排状态（骨骼重挂父级、插槽重绑骨骼、拖入分组、分组排序）
    pub outliner_drag: Option<OutlinerDragItem>,
    // 绘制顺序面板内正在拖拽调整图层顺序的插槽索引
    pub draw_order_drag_slot: Option<usize>,
}

impl EditorSelection {
    //初始化根骨选区。
    pub fn new() -> Self {
        Self {
            outliner_tab: OutlinerTab::Hierarchy,
            outliner_search: String::new(),
            collapsed_bones: HashSet::new(),
            outliner_scroll_to_selection: false,
            hidden_bones: HashSet::new(),
            hidden_slots: HashSet::new(),
            select_mode: SelectMode::Both,
            selected_bone: 0,
            selected_bones: vec![0],
            selected_slot: None,
            selected_slots: Vec::new(),
            renaming_hierarchy_group: None,
            outliner_drag: None,
            draw_order_drag_slot: None,
        }
    }
}

// 模态变换轴向约束（自由 / 水平 X / 垂直 Y）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AxisConstraint {
    None,
    X,
    Y,
}

// 模态变换作用目标（骨骼、物体模式单张图像或编辑模式网格顶点）
#[derive(Clone)]
pub enum ModalTarget {
    Bones {
        targets: Vec<usize>,
        initial_poses: Vec<(usize, BonePose)>,
        parent_worlds: Vec<Option<seric_core::Affine2D>>,
        ik_redirect_from: Option<usize>,
    },
    ObjectImage {
        slot_idx: usize,
        bone_world: seric_core::Affine2D,
        pivot_local: seric_core::Vec2,
    },
    MeshVertices {
        slot_idx: usize,
        verts: Vec<usize>,
        // 每个受影响顶点的软选权重（选中点为 1.0，软选衰减点为 0..1）
        weights: Vec<f32>,
        // 变换前每个受影响顶点的世界坐标、静态局部坐标与当前帧变形偏移基线
        initial_world: Vec<seric_core::Vec2>,
        initial_local: Vec<seric_core::Vec2>,
        initial_deform: Vec<seric_core::Vec2>,
    },
    LatticePoints {
        slot_idx: usize,
        indices: Vec<usize>,
        initial_cage_points: Vec<seric_core::Vec2>,
        initial_local: Vec<seric_core::Vec2>,
        initial_deform: Vec<seric_core::Vec2>,
    },
    ControlPins {
        slot_idx: usize,
        all_pin_indices: Vec<usize>,
        selected_pins: Vec<usize>,
        initial_pin_world: Vec<seric_core::Vec2>,
        initial_pin_rest: Vec<seric_core::Vec2>,
        initial_mesh_world: Vec<seric_core::Vec2>,
        initial_local: Vec<seric_core::Vec2>,
        initial_deform: Vec<seric_core::Vec2>,
    },
}

// Blender 风格按一次 G/R/S 即跟随鼠标的实时模态变换状态（支持键盘直输数值与滚轮精准步进）
#[derive(Clone)]
pub struct ModalTransformState {
    pub kind: TransformTool,
    pub axis: AxisConstraint,
    pub start_pointer: Option<egui::Pos2>,
    pub prev_pointer: Option<egui::Pos2>,
    pub accum_screen_delta: egui::Vec2,
    pub prev_rot_angle: Option<f32>,
    pub accum_rot_deg: f32,
    pub pivot_world: seric_core::Vec2,
    pub initial_skeleton: SkeletonData,
    //上次预览实际写帧的动作，用于撤销临时写入后重新求值。
    pub preview_key_animation: Option<usize>,
    //当前实际应用的变换量，零位移或单位缩放没有预览改动。
    pub preview_values: Option<[f32; 2]>,
    pub initial_pending_manual: HashMap<usize, BonePose>,
    pub initial_dirty_bones: HashMap<usize, KeyChannels>,
    pub target: ModalTarget,
    pub readout: String,
    // 键盘直输或滚轮微调产生的精确数值覆盖（主输入 + 自由移动 Tab 切换第二轴）
    pub numeric_a: String,
    pub numeric_b: String,
    pub editing_second: bool,
    pub scroll_accum: f32,
}

// 画布交互式点画三次贝塞尔路径的单个锚点草稿（世界坐标）
#[derive(Debug, Clone, Copy)]
pub struct PathDrawKnot {
    pub anchor: seric_core::Vec2,
    pub handle_out: seric_core::Vec2,
    pub has_custom_handle: bool,
}

// 画布交互式新建路径草稿（支持直接建路径，或画完后一步绑定路径约束）
#[derive(Debug, Clone)]
pub struct PathDrawDraft {
    pub owner_bone: usize,
    pub bind_constraint_bones: Vec<usize>,
    pub knots: Vec<PathDrawKnot>,
    pub closed: bool,
    pub dragging_handle: bool,
}

// 画布交互式挤出骨骼草稿状态（从骨尾拖向光标，支持 X/Y 锁轴、滚轮/直输骨长，左键连续挤出）
#[derive(Debug, Clone)]
pub struct BoneExtrudeDraft {
    pub parent_bone: usize,
    pub origin_world: seric_core::Vec2,
    pub axis: AxisConstraint,
    pub locked_length: Option<f32>,
    pub length_input: String,
    pub last_world_dir: seric_core::Vec2,
    pub scroll_accum: f32,
}

// 画布交互式细分骨骼草稿状态（滚轮增减、键盘直输数字或输入框改段数，左键/Enter 确认，右键/Esc 取消）
#[derive(Debug, Clone)]
pub struct BoneSubdivideDraft {
    pub targets: Vec<usize>,
    pub segments: usize,
    pub digit_buffer: String,
    pub scroll_accum: f32,
}

// 画布交互式细分/重建图像网格草稿状态（实时预览线框网格，滚轮/直输行列密度，左键/Enter 确认）
#[derive(Debug, Clone)]
pub struct MeshSubdivideDraft {
    pub slot_idx: usize,
    pub cols: usize,
    pub rows: usize,
    pub lock_square: bool,
    pub trace_alpha: bool,
    pub digit_buffer: String,
    pub scroll_accum: f32,
}

// 交互式自动轮廓网格设置草稿（弹出参数面板并在视口实时预览真实三角网，确认后保存到工程）
#[derive(Clone)]
pub struct AutoMeshDraft {
    pub slot_idx: usize,
    pub settings: seric_core::AutoMeshSettings,
}

// 视口画布右键上下文菜单目标
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewportContextTarget {
    Bone(usize),
    Slot(usize),
}

//记录工作模式、相机与变换工具。
#[derive(Clone)]
pub struct ViewportState {
    pub mode: EditorMode,
    pub tool: TransformTool,
    pub transform_space: TransformSpace,
    pub pivot_mode: PivotMode,
    pub pose_chain_len: usize,
    pub overdraw_heatmap: bool,
    pub show_rulers: bool,
    pub guides_h: Vec<f32>,
    pub guides_v: Vec<f32>,
    // 当前正在拖拽的参考线 (is_horizontal, index)
    pub dragging_guide: Option<(bool, usize)>,
    pub pan: egui::Vec2,
    pub zoom: f32,
    pub box_select_start: Option<egui::Pos2>,
    pub rotate_drag_prev_angle: Option<f32>,
    pub active_gizmo_axis: Option<AxisConstraint>,
    pub active_ik_redirect: Option<(usize, usize, usize)>,
    pub viewport_drag_dirty: bool,
    pub mode_switch_pulse: f32,
    pub transform_delta_x: f32,
    pub transform_delta_y: f32,
    pub transform_scale_lock: bool,
    pub show_onion_popover: bool,
    pub bone_fade: bool,
    pub bone_opacity: f32,
    pub image_fade: bool,
    pub image_opacity: f32,
    pub fade_inactive: bool,
    pub inactive_opacity: f32,
    // 物体模式调骨时锁定图像原地不动（图像补偿，防止移动/旋转骨骼带跑贴图）
    pub compensate_images: bool,
    // 物体模式调骨时锁定子骨骼原地不动（骨骼补偿，防止移动/旋转父骨带跑整条子链）
    pub compensate_bones: bool,
    pub show_fade_popover: bool,
    // 动画模式内独立的变形帧子模式（可在骨骼姿态与 FFD 变形帧之间一键切换 K 帧）
    pub anim_deform_mode: bool,
    // 当前活跃的 Blender 风格键盘模态变换（G/R/S + X/Y 锁轴）
    pub modal_transform: Option<ModalTransformState>,
    // 当前活跃的画布点画新建路径草稿
    pub path_draw: Option<PathDrawDraft>,
    // 当前活跃的画布交互挤出骨骼草稿
    pub bone_extrude: Option<BoneExtrudeDraft>,
    // 当前活跃的画布交互细分骨骼草稿
    pub bone_subdivide: Option<BoneSubdivideDraft>,
    // 当前活跃的画布交互细分/转网格草稿
    pub mesh_subdivide: Option<MeshSubdivideDraft>,
    // 当前打开的自动网格详细参数设置面板与实时预览草稿
    pub auto_mesh: Option<AutoMeshDraft>,
    // 当前打开的视口右键上下文菜单目标
    pub viewport_context_menu: Option<ViewportContextTarget>,
    // 暂停态原地独立试播粒子（不推进时间轴与骨骼姿态，方便直接调粒子手感）
    pub particle_solo_preview: bool,
    // 粒子快捷爆发颗数（底部浮条与右侧面板共用）
    pub particle_quick_burst: u32,
}

impl ViewportState {
    //初始化相机与变换工具。
    pub fn new(mode: EditorMode) -> Self {
        Self {
            mode,
            tool: TransformTool::Rotate,
            transform_space: TransformSpace::Local,
            pivot_mode: PivotMode::Individual,
            pose_chain_len: 3,
            overdraw_heatmap: false,
            show_rulers: false,
            guides_h: Vec::new(),
            guides_v: Vec::new(),
            dragging_guide: None,
            pan: egui::Vec2::new(0.0, 32.0),
            zoom: 1.55,
            box_select_start: None,
            rotate_drag_prev_angle: None,
            active_gizmo_axis: None,
            active_ik_redirect: None,
            viewport_drag_dirty: false,
            mode_switch_pulse: 0.0,
            transform_delta_x: 0.0,
            transform_delta_y: 0.0,
            transform_scale_lock: true,
            show_onion_popover: false,
            bone_fade: false,
            bone_opacity: 0.28,
            image_fade: false,
            image_opacity: 0.35,
            fade_inactive: true,
            inactive_opacity: 0.24,
            compensate_images: true,
            compensate_bones: false,
            show_fade_popover: false,
            anim_deform_mode: false,
            modal_transform: None,
            path_draw: None,
            bone_extrude: None,
            bone_subdivide: None,
            mesh_subdivide: None,
            auto_mesh: None,
            viewport_context_menu: None,
            particle_solo_preview: true,
            particle_quick_burst: 24,
        }
    }
}

//保存网格编辑和权重笔刷设置。
#[derive(Clone)]
pub struct MeshTools {
    pub mesh_edit_mode: bool,
    pub show_mesh_wireframe: bool,
    pub mesh_tool: MeshEditTool,
    pub mesh_subdiv_cols: usize,
    pub mesh_subdiv_rows: usize,
    pub weight_tool: WeightPaintTool,
    pub weight_brush_falloff: BrushFalloff,
    pub weight_target_value: f32,
    pub weight_brush_radius: f32,
    pub weight_brush_strength: f32,
    pub weight_auto_max_bones: usize,
    pub weight_auto_falloff: f32,
    pub weight_paint_bone: usize,
    pub stroke_worlds: Option<std::sync::Arc<Vec<seric_core::Affine2D>>>,
    pub weight_gradient_drag: Option<(egui::Pos2, egui::Pos2)>,
    pub selected_mesh_vertex: Option<usize>,
    pub mesh_selected_vertices: Vec<usize>,
    pub mesh_box_select_start: Option<egui::Pos2>,
    // 钢笔描边自动构网草稿（插槽局部坐标轮廓点、手动内点与内部布点密度）
    pub pen_trace_slot: Option<usize>,
    pub pen_trace_contour: Vec<seric_core::Vec2>,
    pub pen_trace_interior: Vec<seric_core::Vec2>,
    pub pen_trace_density: f32,
    // 钢笔折线细分草稿（世界坐标点序列）
    pub pen_cut_points: Vec<seric_core::Vec2>,
    pub pen_cut_dragging: bool,
    // 拖拽顶点时缓存的初始平面 UV 仿射映射（图像编辑模式下同步更新 UV，保持原图不变形）
    pub drag_base_uv_affine: Option<([f32; 3], [f32; 3])>,
    // 顶点软选衰减（拖拽与 G/R/S 变换时平滑牵引邻近顶点）
    pub soft_select: bool,
    pub soft_select_radius: f32,
    // 顶点拖拽期间的基线缓存（用于无累积误差的软选与蒙皮 FFD 实时求值）
    pub vertex_drag_targets: Vec<(usize, f32, seric_core::Vec2)>,
    pub vertex_drag_base_local: std::sync::Arc<[seric_core::Vec2]>,
    pub vertex_drag_base_deform: std::sync::Arc<[seric_core::Vec2]>,
    pub vertex_drag_start_world: Option<seric_core::Vec2>,
    // 控制点晶格变形笼（支持 2×2 / 3×3 / 4×4 等控制点网格拉伸与弯曲）
    pub lattice_cols: usize,
    pub lattice_rows: usize,
    pub lattice: Option<seric_core::LatticeCage>,
    pub lattice_selected: Vec<usize>,
    pub lattice_box_start: Option<egui::Pos2>,
    pub lattice_drag_base_points: Vec<seric_core::Vec2>,
    pub lattice_drag_base_local: std::sync::Arc<[seric_core::Vec2]>,
    pub lattice_drag_base_deform: std::sync::Arc<[seric_core::Vec2]>,
    pub lattice_drag_start_world: Option<seric_core::Vec2>,
    // 自由控制点 / 操控钉选区与拖拽基线
    pub selected_control_pins: Vec<usize>,
    pub pin_box_start: Option<egui::Pos2>,
    pub pin_drag_start_world: Option<seric_core::Vec2>,
    pub pin_drag_all_indices: Vec<usize>,
    pub pin_drag_base_world: Vec<seric_core::Vec2>,
    pub pin_drag_base_rest: Vec<seric_core::Vec2>,
    pub pin_drag_mesh_world: std::sync::Arc<[seric_core::Vec2]>,
    pub pin_drag_base_local: std::sync::Arc<[seric_core::Vec2]>,
    pub pin_drag_base_deform: std::sync::Arc<[seric_core::Vec2]>,
    // 路径/裁剪/碰撞框/挂点视口直接拖拽控制点状态
    pub special_selected_point: Option<(usize, usize)>,
    pub special_dragging: bool,
    // 复制的单顶点权重剪贴板
    pub copied_vertex_weights: Vec<seric_core::BoneWeight>,
    // 权重修剪阈值、每顶点最大影响骨数与实时 X 对称镜像笔刷开关
    pub weight_prune_threshold: f32,
    pub weight_prune_max_bones: usize,
    pub weight_mirror_x: bool,
}

impl MeshTools {
    //初始化网格工具。
    pub fn new() -> Self {
        Self {
            mesh_edit_mode: false,
            show_mesh_wireframe: true,
            mesh_tool: MeshEditTool::MoveVertex,
            mesh_subdiv_cols: 4,
            mesh_subdiv_rows: 4,
            weight_tool: WeightPaintTool::Add,
            weight_brush_falloff: BrushFalloff::Smooth,
            weight_target_value: 1.0,
            weight_brush_radius: 46.0,
            weight_brush_strength: 0.45,
            weight_auto_max_bones: 3,
            weight_auto_falloff: 2.2,
            weight_paint_bone: 0,
            stroke_worlds: None,
            weight_gradient_drag: None,
            selected_mesh_vertex: None,
            mesh_selected_vertices: Vec::new(),
            mesh_box_select_start: None,
            pen_trace_slot: None,
            pen_trace_contour: Vec::new(),
            pen_trace_interior: Vec::new(),
            pen_trace_density: 1.0,
            pen_cut_points: Vec::new(),
            pen_cut_dragging: false,
            drag_base_uv_affine: None,
            soft_select: false,
            soft_select_radius: 76.0,
            vertex_drag_targets: Vec::new(),
            vertex_drag_base_local: Default::default(),
            vertex_drag_base_deform: Default::default(),
            vertex_drag_start_world: None,
            lattice_cols: 2,
            lattice_rows: 2,
            lattice: None,
            lattice_selected: Vec::new(),
            lattice_box_start: None,
            lattice_drag_base_points: Vec::new(),
            lattice_drag_base_local: Default::default(),
            lattice_drag_base_deform: Default::default(),
            lattice_drag_start_world: None,
            selected_control_pins: Vec::new(),
            pin_box_start: None,
            pin_drag_start_world: None,
            pin_drag_all_indices: Vec::new(),
            pin_drag_base_world: Vec::new(),
            pin_drag_base_rest: Vec::new(),
            pin_drag_mesh_world: Default::default(),
            pin_drag_base_local: Default::default(),
            pin_drag_base_deform: Default::default(),
            special_selected_point: None,
            special_dragging: false,
            copied_vertex_weights: Vec::new(),
            weight_prune_threshold: 0.02,
            weight_prune_max_bones: 4,
            weight_mirror_x: false,
        }
    }
}

//保存物理预览、烘焙与约束列表筛选状态。
#[derive(Clone)]
pub struct PhysicsTools {
    pub live_physics_preview: bool,
    pub physics_bake_fps: u32,
    pub physics_bake_warmup: u32,
    pub physics_bake_disable_after: bool,
    pub rig_filter_selected_only: bool,
    pub active_ik_constraint: Option<usize>,
    pub active_physics_constraint: Option<usize>,
    pub constraint_search: String,
}

impl PhysicsTools {
    //初始化物理与约束筛选工具（默认仅显示当前选中部件关联约束）。
    pub fn new() -> Self {
        Self {
            live_physics_preview: true,
            physics_bake_fps: 24,
            physics_bake_warmup: 1,
            physics_bake_disable_after: true,
            rig_filter_selected_only: true,
            active_ik_constraint: None,
            active_physics_constraint: None,
            constraint_search: String::new(),
        }
    }
}

//记录当前页面、工具窗口与导出参数。
#[derive(Clone)]
pub struct PanelState {
    pub screen: AppScreen,
    pub prop_tab: PropertyTab,
    pub show_export_window: bool,
    pub show_preferences_window: bool,
    pub show_projects_window: bool,
    pub show_texture_tool_window: bool,
    pub show_diagnostics_window: bool,
    pub show_lipsync_window: bool,
    pub show_preview_window: bool,
    pub show_metrics_window: bool,
    pub show_find_replace_window: bool,
    pub show_blend_pad_window: bool,
    pub selected_blend_pad: usize,
    pub capture_blend_draw_order: bool,
    pub show_state_machine_window: bool,
    pub show_retarget_window: bool,
    pub(crate) retarget: crate::ui::retarget_window::RetargetWindowState,
    pub state_machine_playtest: bool,
    pub show_reference_popover: bool,
    pub export_state: ExportState,
    pub texture_tool: TextureToolState,
    pub lipsync: super::lipsync_ops::LipSyncPanelState,
    pub start_page: crate::pages::start_page::StartPageState,
}

impl PanelState {
    //初始化页面与窗口。
    pub fn new(screen: AppScreen) -> Self {
        Self {
            screen,
            prop_tab: PropertyTab::Bone,
            show_export_window: false,
            show_preferences_window: false,
            show_projects_window: false,
            show_texture_tool_window: false,
            show_diagnostics_window: false,
            show_lipsync_window: false,
            show_preview_window: false,
            show_metrics_window: false,
            show_find_replace_window: false,
            show_blend_pad_window: false,
            selected_blend_pad: 0,
            capture_blend_draw_order: false,
            show_state_machine_window: false,
            show_retarget_window: false,
            retarget: Default::default(),
            state_machine_playtest: false,
            show_reference_popover: false,
            export_state: ExportState::default(),
            texture_tool: TextureToolState::default(),
            lipsync: super::lipsync_ops::LipSyncPanelState::default(),
            start_page: crate::pages::start_page::StartPageState::default(),
        }
    }
}
