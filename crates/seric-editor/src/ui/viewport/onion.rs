//缓存洋葱皮的采样几何；相机变化只更新屏幕变换。
use super::gl_batch::{GlBatchRenderer, GlFrameData};
use crate::app::SericApp;
use eframe::egui::{self, Rect, Shape};
use seric_core::{
    BlendMode, Color, RenderCommand, RenderVertex, SkeletonInstance, build_render_data,
};
use std::sync::Arc;

#[derive(Clone, PartialEq)]
struct OnionSettings {
    topology: u64,
    anim: Option<usize>,
    pose: u64,
    time: u32,
    frames: [u32; 2],
    offset: u32,
    opacity: u32,
    tint: bool,
    colors: [[u8; 3]; 2],
    selected_only: bool,
    selected_bones: Vec<usize>,
    selected_slots: Vec<usize>,
}

// 按真实贴图 Alpha 通道通过 OpenGL 批次渲染洋葱皮残影（仅显示非透明图像本体，支持多层衰减、染色/原图与前后层级拆分）
pub(super) fn draw_onion_skin_pass(
    painter: &egui::Painter,
    rect: Rect,
    app: &SericApp,
    draw_prev: bool,
    draw_next: bool,
) {
    let config = &app.config;
    let settings = OnionSettings {
        topology: app.document.skeleton.topology_revision,
        anim: app.document.instance.current_animation,
        pose: app.document.instance.render_revision,
        time: app.document.instance.time.to_bits(),
        frames: [config.onion_prev_frames, config.onion_next_frames],
        offset: config.onion_offset_sec.to_bits(),
        opacity: config.onion_opacity.to_bits(),
        tint: config.onion_tint_enabled,
        colors: [config.onion_prev_color, config.onion_next_color],
        selected_only: config.onion_selected_only,
        selected_bones: if config.onion_selected_only {
            app.selection.selected_bones.clone()
        } else {
            Vec::new()
        },
        selected_slots: if config.onion_selected_only {
            app.selection.selected_slots.clone()
        } else {
            Vec::new()
        },
    };
    let cache_id = egui::Id::new(("seric_onion_samples", draw_prev, draw_next));
    let cached = painter
        .ctx()
        .data(|d| d.get_temp::<(OnionSettings, GlFrameData)>(cache_id));
    if let Some((previous, mut frame)) = cached
        && settings == previous
    {
        frame.rect = rect;
        frame.pan = app.view.pan;
        frame.zoom = app.view.zoom;
        frame.pma_textures = app.document.textures.snapshot_pma();
        frame.tex_gen = app.document.textures.generation();
        painter
            .ctx()
            .data_mut(|d| d.insert_temp(cache_id, (settings, frame.clone())));
        let cb = GlBatchRenderer::make_paint_callback(Arc::clone(&app.gl_renderer), frame);
        painter.add(Shape::Callback(cb));
        return;
    }
    let duration = app.current_duration().max(0.05);
    let offset = app.config.onion_offset_sec;
    let base_opacity = app.config.onion_opacity;
    let tint_enabled = app.config.onion_tint_enabled;
    let prev_rgb = [
        app.config.onion_prev_color[0] as f32 / 255.0,
        app.config.onion_prev_color[1] as f32 / 255.0,
        app.config.onion_prev_color[2] as f32 / 255.0,
    ];
    let next_rgb = [
        app.config.onion_next_color[0] as f32 / 255.0,
        app.config.onion_next_color[1] as f32 / 255.0,
        app.config.onion_next_color[2] as f32 / 255.0,
    ];

    // 从远到近收集采样帧，确保离当前帧越近的残影叠在越上层且更清晰
    let mut samples: Vec<(f32, [f32; 3], f32)> = Vec::new();
    if draw_prev {
        let count = app.config.onion_prev_frames;
        for step in (1..=count).rev() {
            let t = (app.document.instance.time - offset * step as f32).rem_euclid(duration);
            let falloff = 1.0 / (1.0 + (step - 1) as f32 * 0.55);
            samples.push((t, prev_rgb, (base_opacity * falloff).clamp(0.02, 1.0)));
        }
    }
    if draw_next {
        let count = app.config.onion_next_frames;
        for step in (1..=count).rev() {
            let t = (app.document.instance.time + offset * step as f32).rem_euclid(duration);
            let falloff = 1.0 / (1.0 + (step - 1) as f32 * 0.55);
            samples.push((t, next_rgb, (base_opacity * falloff).clamp(0.02, 1.0)));
        }
    }
    if samples.is_empty() {
        return;
    }

    let mut ghost = SkeletonInstance::new(&app.document.skeleton);
    ghost.set_animation(&app.document.skeleton, app.document.instance.current_animation, true);
    ghost.set_skins(&app.document.skeleton, app.document.instance.effective_skins());
    ghost.skin_overrides = app.document.instance.skin_overrides.clone();
    ghost.physics_enabled = false;

    let eff_hidden_bones = app.effective_hidden_bones();
    let has_hidden = app.has_any_hidden();
    let selected_only = app.config.onion_selected_only;

    let mut merged_verts: Vec<RenderVertex> = Vec::new();
    let mut merged_indices: Vec<u32> = Vec::new();
    let mut merged_cmds: Vec<RenderCommand> = Vec::new();
    let mut merged_dark: Vec<Color> = Vec::new();

    for (sample_t, rgb, layer_alpha) in samples {
        ghost.evaluate_at(&app.document.skeleton, sample_t);
        if has_hidden || selected_only {
            for si in 0..app.document.skeleton.slots.len() {
                let hide_by_editor = has_hidden && app.is_slot_editor_hidden(si, &eff_hidden_bones);
                let hide_by_filter = selected_only && {
                    let slot = &app.document.skeleton.slots[si];
                    let slot_picked = app.selection.selected_slots.contains(&si)
                        || app.selection.selected_slot == Some(si);
                    let bone_picked = app.selection.selected_bones.contains(&slot.bone_index)
                        || app.selection.selected_bone == slot.bone_index;
                    !(slot_picked || bone_picked)
                };
                if (hide_by_editor || hide_by_filter)
                    && let Some(st) = ghost.slot_states.get_mut(si)
                {
                    st.visible = false;
                }
            }
        }
        build_render_data(&app.document.skeleton, &mut ghost);
        if ghost.vertices.is_empty() || ghost.indices.is_empty() || ghost.commands.is_empty() {
            continue;
        }

        let base_v = merged_verts.len() as u32;
        let base_i = merged_indices.len() as u32;

        merged_verts.reserve(ghost.vertices.len());
        for &v in ghost.vertices.iter() {
            let mut nv = v;
            if tint_enabled {
                nv.r *= rgb[0];
                nv.g *= rgb[1];
                nv.b *= rgb[2];
            }
            nv.a *= layer_alpha;
            merged_verts.push(nv);
        }

        merged_indices.reserve(ghost.indices.len());
        for &idx in ghost.indices.iter() {
            merged_indices.push(base_v + idx);
        }

        let tint_dark = Color::new(rgb[0] * 0.32, rgb[1] * 0.32, rgb[2] * 0.32, 0.0);
        for (ci, cmd) in ghost.commands.iter().enumerate() {
            merged_cmds.push(RenderCommand {
                texture_id: cmd.texture_id,
                // 洋葱皮统一使用标准透明混合，避免特效层的叠加混合造成残影发白或泛框
                blend_mode: BlendMode::Normal as u32,
                index_offset: base_i + cmd.index_offset,
                index_count: cmd.index_count,
            });
            let dark = if tint_enabled {
                tint_dark
            } else {
                ghost
                    .command_dark_colors
                    .get(ci)
                    .copied()
                    .unwrap_or(Color::BLACK_ZERO)
            };
            merged_dark.push(dark);
        }
    }

    if merged_cmds.is_empty() || merged_verts.is_empty() {
        return;
    }

    let frame = GlFrameData {
        revision: None,
        vertices: Arc::new(merged_verts),
        indices: Arc::new(merged_indices),
        commands: Arc::new(merged_cmds),
        dark_colors: Arc::new(merged_dark),
        tex_gen: app.document.textures.generation(),
        pma_textures: app.document.textures.snapshot_pma(),
        rect,
        pan: app.view.pan,
        zoom: app.view.zoom,
    };
    painter
        .ctx()
        .data_mut(|d| d.insert_temp(cache_id, (settings, frame.clone())));
    let cb = GlBatchRenderer::make_paint_callback(Arc::clone(&app.gl_renderer), frame);
    painter.add(Shape::Callback(cb));
}
