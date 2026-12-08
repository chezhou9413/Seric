// 丝线 Seric 核心计算内核

pub mod attachments;
mod validation;
pub mod clipper;
pub mod compiler;
pub mod constraints;
pub mod curve;
pub mod demo;
pub mod deform;
pub mod diagnostics;
pub mod math;
pub mod mesh_advanced;
mod mesh_autofit;
pub mod mesh_ops;
pub mod mesh_pen;
pub mod mesh_transfer;
pub mod model;
pub mod render;
pub mod picking;
pub mod runtime;
pub mod srb;
mod srb_codec;

pub use compiler::{compile_skeleton, from_json_str, remove_bone, reorder_slot, to_json_string};
pub use constraints::PhysicsState;
pub use curve::{eval_cubic_scalar, solve_unit_bezier_u_for_x};
pub use diagnostics::{
    DiagnosticFix, DiagnosticIssue, DiagnosticSeverity, DiagnosticTarget, audit_skeleton,
    repair_issue, repair_skeleton,
};
pub use math::{
    Affine2D, Color, Vec2, barycentric_2d, barycentric_2d_strict, centroid,
    decompose_affine_to_pose, shortest_angle_diff,
};
pub use mesh_advanced::{
    BrushFalloff, apply_weight_gradient, autofit_existing_mesh,
    autofit_existing_mesh_with_settings, autofit_region_to_mesh,
    autofit_region_to_mesh_with_settings, remove_mesh_vertex, sharpen_vertex_weight,
    unsubdivide_mesh,
};
pub use mesh_autofit::AutoMeshSettings;
pub use mesh_ops::{
    WeightBrushOp, auto_bind_mesh_weights_opts, auto_bind_vertices_weights,
    ensure_mesh_weights_initialized, insert_point_in_triangle, paint_vertex_weight, region_to_mesh,
    smooth_mesh_weights, split_mesh_edge, subdivide_mesh_uniform, sync_vertex_weights_after_move,
};
pub use mesh_pen::{
    ContourUvSource, LatticeCage, build_mesh_from_contour, evaluate_control_pins_deformation,
    fit_mesh_uv_affine, preview_polyline_intersections, slice_mesh_along_polyline,
};
pub use model::{
    Animation, Attachment, AudioClipTrack, BlendMode, BoneControl, BoneControlShape, BoneData,
    BoneLimits, BonePose, BoneTrack, BoneWeight,
    BoundingBoxAttachment, ClippingAttachment, Constraint, ControlPin, Curve, DeformTrack,
    DrawOrderGroup, DrawOrderKeyframe, DriverSource, EventKeyframe, HierarchyGroup, IkConstraint,
    IkTrack, InheritMode,
    KeyframeAttachment, KeyframeBool, KeyframeColor, KeyframeDeform, KeyframeF32, KeyframeIk,
    KeyframePhysics, KeyframeTransform, KeyframeVec2, LinkedMeshRef, MeshAttachment,
    PathAttachment, PathConstraint, PathSpacingMode, PathTrack, PhysicsConstraint, PhysicsTrack,
    PointAttachment, PropertyDriverTarget, PropertyTargetKind, RegionAttachment, SequenceConfig,
    SkeletonData, Skin, SkinEntry, SliderConstraint, SlotData, SlotTrack, TextureAsset,
    TransformConstraint, TransformTrack,
};
pub use render::{RenderCommand, RenderVertex, build_render_data};
pub use runtime::{
    PathOverride, PhysicsOverride, SkeletonInstance, SlotState, TrackEntry, compute_setup_worlds,
};
pub use srb::{decode_srb, encode_srb, encode_srb_meta_json};
pub mod playback;
pub mod wardrobe;
pub mod instance_controls;
