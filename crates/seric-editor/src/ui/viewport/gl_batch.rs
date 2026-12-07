// 视口 OpenGL 2D 骨架硬件批次渲染器（支持双色染色、sRGB 预乘无白边与四类混合模式）

use crate::ui::textures::PmaTextureData;
use eframe::egui::{self, Rect, Vec2};
use eframe::egui_glow;
use eframe::glow::{self, HasContext};
use seric_core::{BlendMode, Color, RenderCommand, RenderVertex};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

const VERT_SRC: &str = r#"#version 330 core
layout(location = 0) in vec2 a_pos;
layout(location = 1) in vec2 a_uv;
layout(location = 2) in vec4 a_light;
uniform vec4 u_viewport;
uniform vec3 u_cam;
out vec2 v_uv;
out vec4 v_light;
void main() {
    vec2 screen = vec2(u_cam.x + a_pos.x * u_cam.z, u_cam.y - a_pos.y * u_cam.z);
    vec2 ndc = vec2(
        ((screen.x - u_viewport.x) / u_viewport.z) * 2.0 - 1.0,
        1.0 - ((screen.y - u_viewport.y) / u_viewport.w) * 2.0
    );
    gl_Position = vec4(ndc, 0.0, 1.0);
    v_uv = a_uv;
    v_light = a_light;
}
"#;

const FRAG_SRC: &str = r#"#version 330 core
in vec2 v_uv;
in vec4 v_light;
uniform sampler2D u_tex;
uniform int u_has_tex;
uniform vec3 u_dark;
out vec4 frag_color;
void main() {
    vec4 tex = vec4(1.0);
    if (u_has_tex != 0) {
        if (v_uv.x < 0.0 || v_uv.x > 1.0 || v_uv.y < 0.0 || v_uv.y > 1.0) {
            tex = vec4(0.0);
        } else {
            tex = texture(u_tex, v_uv);
        }
    }
    float alpha = tex.a * v_light.a;
    vec3 rgb = tex.rgb * v_light.rgb * v_light.a + (tex.a - tex.rgb) * u_dark * v_light.a;
    frag_color = vec4(clamp(rgb, 0.0, 1.0), clamp(alpha, 0.0, 1.0));
}
"#;

// Spine 风格非透明轮廓描边与图像高亮片元着色器（自动屏蔽透明区域与图集邻图串色）
const OVERLAY_FRAG_SRC: &str = r#"#version 330 core
in vec2 v_uv;
in vec4 v_light;
uniform sampler2D u_tex;
uniform int u_has_tex;
uniform vec4 u_uv_bounds;
uniform vec4 u_fill_color;
uniform vec4 u_outline_color;
uniform float u_outline_px;
out vec4 frag_color;

float sample_mask(vec2 uv) {
    if (uv.x < u_uv_bounds.x - 1e-6 || uv.x > u_uv_bounds.z + 1e-6 ||
        uv.y < u_uv_bounds.y - 1e-6 || uv.y > u_uv_bounds.w + 1e-6) {
        return 0.0;
    }
    if (u_has_tex == 0) {
        return 1.0;
    }
    return texture(u_tex, uv).a;
}

void main() {
    if (v_light.a <= 0.005) {
        discard;
    }
    float a = sample_mask(v_uv);
    vec2 dx = dFdx(v_uv);
    vec2 dy = dFdy(v_uv);
    float dlen = length(dx) + length(dy);

    float outline = 0.0;
    if (u_outline_px > 0.1 && dlen > 1e-7) {
        const vec2 dirs[8] = vec2[8](
            vec2( 1.0,  0.0), vec2(-1.0,  0.0),
            vec2( 0.0,  1.0), vec2( 0.0, -1.0),
            vec2( 0.7071,  0.7071), vec2(-0.7071,  0.7071),
            vec2( 0.7071, -0.7071), vec2(-0.7071, -0.7071)
        );
        float min_n = 1.0;
        float max_n = 0.0;
        for (int i = 0; i < 8; ++i) {
            vec2 step_uv = (dx * dirs[i].x + dy * dirs[i].y) * u_outline_px;
            float na = sample_mask(v_uv + step_uv);
            min_n = min(min_n, na);
            max_n = max(max_n, na);
        }
        float inner_edge = smoothstep(0.06, 0.18, a) * (1.0 - smoothstep(0.05, 0.22, min_n));
        float outer_edge = (1.0 - smoothstep(0.06, 0.22, a)) * smoothstep(0.14, 0.42, max_n);
        outline = max(inner_edge, outer_edge) * u_outline_color.a;
    }

    float fill_a = u_fill_color.a * smoothstep(0.05, 0.22, a);
    float out_a = clamp(outline + fill_a * (1.0 - outline), 0.0, 1.0);
    if (out_a <= 0.002) {
        discard;
    }
    vec3 out_rgb = u_outline_color.rgb * outline + u_fill_color.rgb * fill_a * (1.0 - outline);
    frag_color = vec4(clamp(out_rgb, 0.0, 1.0), out_a);
}
"#;

// 单个选中或悬停插槽的 GPU 轮廓描边与高亮绘制项
#[derive(Clone)]
pub struct GlSlotOverlayItem {
    pub index_offset: u32,
    pub index_count: u32,
    pub texture_id: u32,
    pub uv_bounds: [f32; 4],
    pub fill_color: [f32; 4],
    pub outline_color: [f32; 4],
    pub outline_px: f32,
}

// 视口图像轮廓描边与选中高亮叠加层快照（直接复用已上传 VBO/EBO，零几何重传）
#[derive(Clone)]
pub struct GlOverlayFrameData {
    pub revision: Option<u64>,
    pub vertices: Arc<Vec<RenderVertex>>,
    pub indices: Arc<Vec<u32>>,
    pub items: Vec<GlSlotOverlayItem>,
    pub tex_gen: u64,
    pub pma_textures: Arc<HashMap<u32, PmaTextureData>>,
    pub rect: Rect,
    pub pan: Vec2,
    pub zoom: f32,
}

// 单帧提交给 OpenGL 回调的渲染快照
#[derive(Clone)]
pub struct GlFrameData {
    pub revision: Option<u64>,
    pub vertices: Arc<Vec<RenderVertex>>,
    pub indices: Arc<Vec<u32>>,
    pub commands: Arc<Vec<RenderCommand>>,
    pub dark_colors: Arc<Vec<Color>>,
    pub tex_gen: u64,
    pub pma_textures: Arc<HashMap<u32, PmaTextureData>>,
    pub rect: Rect,
    pub pan: Vec2,
    pub zoom: f32,
}

// 持久化于编辑器的 OpenGL 管线与纹理资源
#[derive(Default)]
pub struct GlBatchRenderer {
    program: Option<glow::Program>,
    overlay_program: Option<glow::Program>,
    vao: Option<glow::VertexArray>,
    vbo: Option<glow::Buffer>,
    ebo: Option<glow::Buffer>,
    u_viewport: Option<glow::UniformLocation>,
    u_cam: Option<glow::UniformLocation>,
    u_tex: Option<glow::UniformLocation>,
    u_has_tex: Option<glow::UniformLocation>,
    u_dark: Option<glow::UniformLocation>,
    ou_viewport: Option<glow::UniformLocation>,
    ou_cam: Option<glow::UniformLocation>,
    ou_tex: Option<glow::UniformLocation>,
    ou_has_tex: Option<glow::UniformLocation>,
    ou_uv_bounds: Option<glow::UniformLocation>,
    ou_fill_color: Option<glow::UniformLocation>,
    ou_outline_color: Option<glow::UniformLocation>,
    ou_outline_px: Option<glow::UniformLocation>,
    gl_textures: HashMap<usize, (glow::Texture, std::sync::Weak<(u32, u32, Vec<u8>)>)>,
    uploaded: Option<u64>,
    synced_sets: HashMap<u64, std::sync::Weak<HashMap<u32, PmaTextureData>>>,
    vbo_cap: usize,
    ebo_cap: usize,
    pub error: Option<String>,
}

impl GlBatchRenderer {
    // 构造挂入 egui Painter 的 OpenGL 自定义绘制回调
    pub fn make_paint_callback(
        renderer: Arc<Mutex<Self>>,
        frame: GlFrameData,
    ) -> egui::PaintCallback {
        let rect = frame.rect;
        egui::PaintCallback {
            rect,
            callback: Arc::new(egui_glow::CallbackFn::new(move |_info, painter| {
                if let Ok(mut guard) = renderer.lock() {
                    guard.paint(painter.gl(), &frame);
                }
            })),
        }
    }

    // 构造选中高亮与悬停非透明轮廓描边的 OpenGL 叠加层回调
    pub fn make_overlay_callback(
        renderer: Arc<Mutex<Self>>,
        frame: GlOverlayFrameData,
    ) -> egui::PaintCallback {
        let rect = frame.rect;
        egui::PaintCallback {
            rect,
            callback: Arc::new(egui_glow::CallbackFn::new(move |_info, painter| {
                if let Ok(mut guard) = renderer.lock() {
                    guard.paint_overlays(painter.gl(), &frame);
                }
            })),
        }
    }

    // 释放 OpenGL 纹理与着色器资源
    pub fn destroy(&mut self, gl: &glow::Context) {
        unsafe {
            for (_, (tex, _)) in self.gl_textures.drain() {
                gl.delete_texture(tex);
            }
            if let Some(p) = self.program.take() {
                gl.delete_program(p);
            }
            if let Some(p) = self.overlay_program.take() {
                gl.delete_program(p);
            }
            if let Some(v) = self.vao.take() {
                gl.delete_vertex_array(v);
            }
            if let Some(b) = self.vbo.take() {
                gl.delete_buffer(b);
            }
            if let Some(b) = self.ebo.take() {
                gl.delete_buffer(b);
            }
        }
    }

    fn ensure_initialized(&mut self, gl: &glow::Context) -> bool {
        if self.program.is_some() {
            return true;
        }
        if self.error.is_some() {
            return false;
        }
        unsafe {
            let program = match compile_program(gl, VERT_SRC, FRAG_SRC) {
                Ok(program) => program,
                Err(e) => { self.error = Some(e); return false; }
            };
            let overlay_program = match compile_program(gl, VERT_SRC, OVERLAY_FRAG_SRC) {
                Ok(p) => p,
                Err(e) => {
                    gl.delete_program(program);
                    self.error = Some(e);
                    return false;
                }
            };
            let objects = (
                gl.create_vertex_array(),
                gl.create_buffer(),
                gl.create_buffer(),
            );
            let (vao, vbo, ebo) = match objects {
                (Ok(vao), Ok(vbo), Ok(ebo)) => (vao, vbo, ebo),
                (vao, vbo, ebo) => {
                    if let Ok(id) = vao { gl.delete_vertex_array(id); }
                    for id in [vbo, ebo].into_iter().flatten() { gl.delete_buffer(id); }
                    gl.delete_program(program);
                    gl.delete_program(overlay_program);
                    self.error = Some("无法创建 OpenGL 顶点或索引缓冲区".into());
                    return false;
                }
            };

            gl.bind_vertex_array(Some(vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
            let stride = std::mem::size_of::<RenderVertex>() as i32;
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, stride, 0);
            gl.enable_vertex_attrib_array(1);
            gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, stride, 8);
            gl.enable_vertex_attrib_array(2);
            gl.vertex_attrib_pointer_f32(2, 4, glow::FLOAT, false, stride, 16);
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(ebo));
            gl.bind_vertex_array(None);

            self.u_viewport = gl.get_uniform_location(program, "u_viewport");
            self.u_cam = gl.get_uniform_location(program, "u_cam");
            self.u_tex = gl.get_uniform_location(program, "u_tex");
            self.u_has_tex = gl.get_uniform_location(program, "u_has_tex");
            self.u_dark = gl.get_uniform_location(program, "u_dark");
            self.ou_viewport = gl.get_uniform_location(overlay_program, "u_viewport");
            self.ou_cam = gl.get_uniform_location(overlay_program, "u_cam");
            self.ou_tex = gl.get_uniform_location(overlay_program, "u_tex");
            self.ou_has_tex = gl.get_uniform_location(overlay_program, "u_has_tex");
            self.ou_uv_bounds = gl.get_uniform_location(overlay_program, "u_uv_bounds");
            self.ou_fill_color = gl.get_uniform_location(overlay_program, "u_fill_color");
            self.ou_outline_color = gl.get_uniform_location(overlay_program, "u_outline_color");
            self.ou_outline_px = gl.get_uniform_location(overlay_program, "u_outline_px");
            self.program = Some(program);
            self.overlay_program = Some(overlay_program);
            self.vao = Some(vao);
            self.vbo = Some(vbo);
            self.ebo = Some(ebo);
            true
        }
    }

    fn sync_textures(&mut self, gl: &glow::Context, tex_gen: u64, list: &Arc<HashMap<u32, PmaTextureData>>) {
        if self.synced_sets.get(&tex_gen).is_some_and(|weak| weak.as_ptr() == Arc::as_ptr(list)) {
            return;
        }
        unsafe {
            self.synced_sets.retain(|_, weak| weak.strong_count() != 0);
            self.gl_textures.retain(|_, (tex, old)| {
                let keep = old.strong_count() != 0;
                if !keep { gl.delete_texture(*tex); }
                keep
            });
            let alignment = gl.get_parameter_i32(glow::UNPACK_ALIGNMENT);
            gl.active_texture(glow::TEXTURE0);
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 4);
            for (id, data) in list.iter() {
                let key = Arc::as_ptr(data) as usize;
                if self.gl_textures.contains_key(&key) { continue; }
                let (w, h, pixels) = data.as_ref();
                if let Ok(tex) = gl.create_texture() {
                    gl.bind_texture(glow::TEXTURE_2D, Some(tex));
                    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
                    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
                    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
                    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
                    gl.tex_image_2d(
                        glow::TEXTURE_2D,
                        0,
                        glow::RGBA8 as i32,
                        *w as i32,
                        *h as i32,
                        0,
                        glow::RGBA,
                        glow::UNSIGNED_BYTE,
                        glow::PixelUnpackData::Slice(Some(pixels.as_slice())),
                    );
                    self.gl_textures.insert(key, (tex, Arc::downgrade(data)));
                } else { self.error = Some(format!("无法创建 OpenGL 纹理 {id}")); break; }
            }
            gl.bind_texture(glow::TEXTURE_2D, None);
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, alignment);
        }
        self.synced_sets.insert(tex_gen, Arc::downgrade(list));
    }

    // 保存并归还零号纹理单元与顶点缓冲绑定
    fn with_saved_gl_bindings(&mut self, gl: &glow::Context, f: impl FnOnce(&mut Self, &glow::Context)) {
        let (previous_buffer, previous_texture) = unsafe {
            (
                gl.get_parameter_buffer(glow::ARRAY_BUFFER_BINDING),
                gl.get_parameter_texture(glow::TEXTURE_BINDING_2D),
            )
        };
        f(self, gl);
        unsafe {
            gl.bind_buffer(glow::ARRAY_BUFFER, previous_buffer);
            gl.bind_texture(glow::TEXTURE_2D, previous_texture);
        }
    }

    fn paint(&mut self, gl: &glow::Context, frame: &GlFrameData) {
        if frame.vertices.is_empty() || frame.indices.is_empty() || frame.commands.is_empty() {
            return;
        }
        self.with_saved_gl_bindings(gl, |this, gl| this.paint_batches(gl, frame));
    }

    // 渲染选中图像非透明高亮与悬停轮廓描边
    fn paint_overlays(&mut self, gl: &glow::Context, frame: &GlOverlayFrameData) {
        if frame.vertices.is_empty() || frame.indices.is_empty() || frame.items.is_empty() {
            return;
        }
        self.with_saved_gl_bindings(gl, |this, gl| this.paint_overlay_items(gl, frame));
    }

    fn upload_geometry_if_needed(
        &mut self,
        gl: &glow::Context,
        revision: Option<u64>,
        vertices: &[RenderVertex],
        indices: &[u32],
    ) {
        let (Some(vbo), Some(ebo)) = (self.vbo, self.ebo) else {
            return;
        };
        if revision.is_some() && self.uploaded == revision {
            return;
        }
        unsafe {
            let v_bytes = std::slice::from_raw_parts(
                vertices.as_ptr().cast::<u8>(),
                std::mem::size_of_val(vertices),
            );
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
            if v_bytes.len() <= self.vbo_cap {
                gl.buffer_sub_data_u8_slice(glow::ARRAY_BUFFER, 0, v_bytes);
            } else {
                let new_cap = v_bytes.len().next_power_of_two().max(64 * 1024);
                gl.buffer_data_size(glow::ARRAY_BUFFER, new_cap as i32, glow::DYNAMIC_DRAW);
                gl.buffer_sub_data_u8_slice(glow::ARRAY_BUFFER, 0, v_bytes);
                self.vbo_cap = new_cap;
            }

            let i_bytes = std::slice::from_raw_parts(
                indices.as_ptr().cast::<u8>(),
                std::mem::size_of_val(indices),
            );
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(ebo));
            if i_bytes.len() <= self.ebo_cap {
                gl.buffer_sub_data_u8_slice(glow::ELEMENT_ARRAY_BUFFER, 0, i_bytes);
            } else {
                let new_cap = i_bytes.len().next_power_of_two().max(64 * 1024);
                gl.buffer_data_size(glow::ELEMENT_ARRAY_BUFFER, new_cap as i32, glow::DYNAMIC_DRAW);
                gl.buffer_sub_data_u8_slice(glow::ELEMENT_ARRAY_BUFFER, 0, i_bytes);
                self.ebo_cap = new_cap;
            }
        }
        self.uploaded = revision;
    }

    fn paint_overlay_items(&mut self, gl: &glow::Context, frame: &GlOverlayFrameData) {
        if !self.ensure_initialized(gl) {
            return;
        }
        self.sync_textures(gl, frame.tex_gen, &frame.pma_textures);
        let (Some(program), Some(vao)) = (self.overlay_program, self.vao) else {
            return;
        };

        unsafe {
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::CULL_FACE);
            gl.enable(glow::BLEND);
            gl.blend_equation_separate(glow::FUNC_ADD, glow::FUNC_ADD);
            gl.blend_func_separate(
                glow::ONE,
                glow::ONE_MINUS_SRC_ALPHA,
                glow::ONE_MINUS_DST_ALPHA,
                glow::ONE,
            );

            gl.use_program(Some(program));
            gl.bind_vertex_array(Some(vao));
            self.upload_geometry_if_needed(gl, frame.revision, &frame.vertices, &frame.indices);

            let rect = frame.rect;
            let center = rect.center() + frame.pan;
            gl.uniform_4_f32(
                self.ou_viewport.as_ref(),
                rect.min.x,
                rect.min.y,
                rect.width().max(1.0),
                rect.height().max(1.0),
            );
            gl.uniform_3_f32(self.ou_cam.as_ref(), center.x, center.y, frame.zoom);
            gl.uniform_1_i32(self.ou_tex.as_ref(), 0);
            gl.active_texture(glow::TEXTURE0);

            for item in &frame.items {
                if item.index_count == 0 {
                    continue;
                }
                let bound_tex = if item.texture_id > 0 {
                    frame
                        .pma_textures
                        .get(&item.texture_id)
                        .and_then(|t| self.gl_textures.get(&(Arc::as_ptr(t) as usize)))
                        .map(|(id, _)| *id)
                } else {
                    None
                };
                gl.bind_texture(glow::TEXTURE_2D, bound_tex);
                gl.uniform_1_i32(self.ou_has_tex.as_ref(), i32::from(bound_tex.is_some()));
                gl.uniform_4_f32(
                    self.ou_uv_bounds.as_ref(),
                    item.uv_bounds[0],
                    item.uv_bounds[1],
                    item.uv_bounds[2],
                    item.uv_bounds[3],
                );
                gl.uniform_4_f32(
                    self.ou_fill_color.as_ref(),
                    item.fill_color[0],
                    item.fill_color[1],
                    item.fill_color[2],
                    item.fill_color[3],
                );
                gl.uniform_4_f32(
                    self.ou_outline_color.as_ref(),
                    item.outline_color[0],
                    item.outline_color[1],
                    item.outline_color[2],
                    item.outline_color[3],
                );
                gl.uniform_1_f32(self.ou_outline_px.as_ref(), item.outline_px);
                gl.draw_elements(
                    glow::TRIANGLES,
                    item.index_count as i32,
                    glow::UNSIGNED_INT,
                    (item.index_offset as i32) * 4,
                );
            }

            gl.bind_vertex_array(None);
            gl.use_program(None);
        }
    }

    //向视口提交当前几何与图集批次。
    fn paint_batches(&mut self, gl: &glow::Context, frame: &GlFrameData) {
        if !self.ensure_initialized(gl) {
            return;
        }
        self.sync_textures(gl, frame.tex_gen, &frame.pma_textures);

        let (Some(program), Some(vao)) = (self.program, self.vao) else {
            return;
        };

        unsafe {
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::CULL_FACE);
            gl.enable(glow::BLEND);
            gl.blend_equation_separate(glow::FUNC_ADD, glow::FUNC_ADD);

            gl.use_program(Some(program));
            gl.bind_vertex_array(Some(vao));
            self.upload_geometry_if_needed(gl, frame.revision, &frame.vertices, &frame.indices);

            let rect = frame.rect;
            let center = rect.center() + frame.pan;
            gl.uniform_4_f32(
                self.u_viewport.as_ref(),
                rect.min.x,
                rect.min.y,
                rect.width().max(1.0),
                rect.height().max(1.0),
            );
            gl.uniform_3_f32(self.u_cam.as_ref(), center.x, center.y, frame.zoom);
            gl.uniform_1_i32(self.u_tex.as_ref(), 0);
            gl.active_texture(glow::TEXTURE0);

            for (cmd_idx, cmd) in frame.commands.iter().enumerate() {
                if cmd.index_count == 0 {
                    continue;
                }
                match cmd.blend_mode {
                    m if m == BlendMode::Additive as u32 => {
                        gl.blend_func_separate(glow::ONE, glow::ONE, glow::ZERO, glow::ONE);
                    }
                    m if m == BlendMode::Multiply as u32 => {
                        gl.blend_func_separate(
                            glow::DST_COLOR,
                            glow::ONE_MINUS_SRC_ALPHA,
                            glow::ZERO,
                            glow::ONE,
                        );
                    }
                    m if m == BlendMode::Screen as u32 => {
                        gl.blend_func_separate(
                            glow::ONE,
                            glow::ONE_MINUS_SRC_COLOR,
                            glow::ZERO,
                            glow::ONE,
                        );
                    }
                    _ => {
                        gl.blend_func_separate(
                            glow::ONE,
                            glow::ONE_MINUS_SRC_ALPHA,
                            glow::ONE_MINUS_DST_ALPHA,
                            glow::ONE,
                        );
                    }
                }

                let bound_tex = if cmd.texture_id > 0 {
                    frame.pma_textures.get(&cmd.texture_id).and_then(|t| self.gl_textures.get(&(Arc::as_ptr(t) as usize))).map(|(id, _)| *id)
                } else {
                    None
                };
                gl.bind_texture(glow::TEXTURE_2D, bound_tex);
                gl.uniform_1_i32(self.u_has_tex.as_ref(), i32::from(bound_tex.is_some()));

                let dark = frame
                    .dark_colors
                    .get(cmd_idx)
                    .copied()
                    .unwrap_or(Color::BLACK_ZERO);
                gl.uniform_3_f32(self.u_dark.as_ref(), dark.r, dark.g, dark.b);

                gl.draw_elements(
                    glow::TRIANGLES,
                    cmd.index_count as i32,
                    glow::UNSIGNED_INT,
                    (cmd.index_offset as i32) * 4,
                );
            }

            gl.bind_vertex_array(None);
            gl.use_program(None);
        }
    }
}

unsafe fn compile_program(
    gl: &glow::Context,
    vert_src: &str,
    frag_src: &str,
) -> Result<glow::Program, String> {
    unsafe {
        let vs = gl.create_shader(glow::VERTEX_SHADER)?;
        gl.shader_source(vs, vert_src);
        gl.compile_shader(vs);
        if !gl.get_shader_compile_status(vs) {
            let log = gl.get_shader_info_log(vs);
            gl.delete_shader(vs);
            return Err(format!("顶点着色器编译失败: {log}"));
        }

        let fs = gl.create_shader(glow::FRAGMENT_SHADER).inspect_err(|_| gl.delete_shader(vs))?;
        gl.shader_source(fs, frag_src);
        gl.compile_shader(fs);
        if !gl.get_shader_compile_status(fs) {
            let log = gl.get_shader_info_log(fs);
            gl.delete_shader(vs);
            gl.delete_shader(fs);
            return Err(format!("片元着色器编译失败: {log}"));
        }

        let prog = gl.create_program().inspect_err(|_| { gl.delete_shader(vs); gl.delete_shader(fs); })?;
        gl.attach_shader(prog, vs);
        gl.attach_shader(prog, fs);
        gl.link_program(prog);
        gl.delete_shader(vs);
        gl.delete_shader(fs);
        if !gl.get_program_link_status(prog) {
            let log = gl.get_program_info_log(prog);
            gl.delete_program(prog);
            return Err(format!("着色器程序链接失败: {log}"));
        }
        Ok(prog)
    }
}
