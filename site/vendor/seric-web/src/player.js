//浏览器与游戏宿主共享 Rust 的骨架求解和绘制批次。
function readUtf8(bytes) {
  if (typeof TextDecoder !== 'undefined') return new TextDecoder().decode(bytes);
  //游戏脚本引擎可能没有浏览器的文本解码器。这里的字节已经过 Rust 的 UTF-8 校验。
  let text = '';
  for (let i = 0; i < bytes.length;) {
    const first = bytes[i++];
    if (first < 128) { text += String.fromCharCode(first); continue; }
    const remaining = first < 224 ? 1 : first < 240 ? 2 : 3;
    let point = first & (0x7f >> (remaining + 1));
    for (let n = 0; n < remaining; n++) point = (point << 6) | (bytes[i++] & 63);
    text += String.fromCodePoint(point);
  }
  return text;
}

//角色实例持有自己的骨架、事件与几何缓冲。
export class SericPose {
  //游戏宿主可以传入从同一份 WebAssembly 生成的运行时接口。
  constructor(source, api) {
    this.api = api;
    this.activeSkins = [];
    this.looping = true;
    this.time = 0;
    this.frameDirty = true;
    this.highlightedSlot = null;
    this.pickBuffer = 0;
    this.pickBytes = 0;
    const binary = source instanceof ArrayBuffer || ArrayBuffer.isView(source);
    let data;
    if (ArrayBuffer.isView(source)) data = new Uint8Array(source.buffer, source.byteOffset, source.byteLength);
    else if (binary) data = new Uint8Array(source);
    else data = new TextEncoder().encode(JSON.stringify(source));
    const pointer = api.seric_web_alloc(data.length);
    try {
      new Uint8Array(api.memory.buffer, pointer, data.length).set(data);
      this.handle = binary ? api.seric_skeleton_load_srb(pointer, data.length) : api.seric_skeleton_load_json(pointer, data.length);
    } finally { api.seric_web_free(pointer, data.length); }
    if (!this.handle) {
      const start = api.seric_last_error();
      const mem = new Uint8Array(api.memory.buffer);
      const end = mem.indexOf(0, start);
      throw new Error(readUtf8(mem.subarray(start, end)));
    }
    this.instance = api.seric_instance_create(this.handle);
    this.scratch = api.seric_web_alloc(24);
    this.outline = 0;
    this.outlineCapacity = 0;
    this.eventBuffer = this.eventCapacity = 0;
    try {
      //SRB 经原生入口解码后，直接读取运行时导出的轻量索引元数据。
      if (binary) {
        const metaLen = api.seric_skeleton_meta_json(this.handle, 0, 0);
        if (!metaLen) throw new Error('读取 Seric 骨架元数据失败');
        const metaPtr = api.seric_web_alloc(metaLen + 1);
        try {
          api.seric_skeleton_meta_json(this.handle, metaPtr, metaLen + 1);
          this.skeleton = JSON.parse(readUtf8(new Uint8Array(api.memory.buffer, metaPtr, metaLen)));
        } finally { api.seric_web_free(metaPtr, metaLen + 1); }
      } else {
        this.skeleton = source;
      }
      this.setAnimation(this.skeleton.animations.length ? 0 : -1);
      this.setSkins(this.skeleton.skins?.length ? [0] : []);
    } catch (err) { this.dispose(); throw err; }
  }

  //切换动作并从起点求值。
  setAnimation(index, looping = this.looping) {
    this.animIndex = index;
    this.looping = looping;
    this.playedIndex = index;
    this.playedLoop = looping;
    this.api.seric_instance_set_animation(this.instance, this.handle, index, looping);
    this.evaluate(0);
  }

  //按轨道设置过渡时间和权重，保留其他轨道的播放进度。
  setTrack(track, index, looping = true, alpha = 1, mixDuration = 0) {
    if (!Number.isInteger(track) || track < 0 || track > 0xffffffff) throw new RangeError('动画轨道编号无效');
    if (!Number.isInteger(index) || index < -1 || index >= this.skeleton.animations.length) throw new RangeError('动画编号无效');
    if (!Number.isFinite(alpha) || !Number.isFinite(mixDuration) || mixDuration < 0) throw new RangeError('混合参数无效');
    this.api.seric_instance_set_track(this.instance, this.handle, track, index, looping, alpha, mixDuration);
    if (track === 0) {
      this.animIndex = this.playedIndex = index;
      this.looping = this.playedLoop = looping;
      this.time = 0;
    }
    this.frameDirty = true;
  }

  //按导出名称操作，名称不存在时保留当前动作和装扮。
  playAnimation(name, looping = true, mixDuration = 0.2, track = 0, alpha = 1) {
    const i = this.skeleton.animations.findIndex(a => a.name === name);
    if (i < 0) return false;
    this.setTrack(track, i, looping, alpha, mixDuration);
    return true;
  }

  //先查齐整套皮肤，再一次应用。
  setSkinNames(names) {
    const skins = this.skeleton.skins ?? [];
    const indices = names.map(name => skins.findIndex(skin => skin.name === name));
    if (indices.includes(-1)) return false;
    this.setSkins(indices);
    return true;
  }

  //返回角色局部空间的完整仿射矩阵，可把游戏物件挂在指定骨骼上。
  getBoneTransform(bone) {
    const index = typeof bone === 'string' ? this.skeleton.bones.findIndex(b => b.name === bone) : bone;
    const p = this.scratch;
    if (!Number.isInteger(index) || index < 0 || !this.api.seric_instance_bone_world(this.instance, index, p)) return null;
    const [a, b, c, d, x, y] = new Float32Array(this.api.memory.buffer, p, 6);
    return { a, b, c, d, x, y };
  }

  //按插槽原名查询挂点和碰撞框的索引。
  findSlot(name) { return this.skeleton.slots.findIndex(s => s.name === name); }

  //插槽挂接到所属骨骼，Point 附件的单独偏移从 getPointWorld 读取。
  getSlotTransform(name) {
    const slot = this.skeleton.slots[this.findSlot(name)];
    return slot ? this.getBoneTransform(slot.bone_index) : null;
  }

  //按实际绘制顺序取得鼠标下所有可见插槽，第一项在最上层。
  pickSlots(x, y) {
    const count = this.skeleton.slots.length;
    if (!count) return [];
    this.frame();
    if (!this.pickBuffer) {
      this.pickBytes = count * 4;
      this.pickBuffer = this.api.seric_web_alloc(this.pickBytes);
    }
    const n = this.api.seric_instance_pick_slots(this.instance, this.handle, x, y, this.pickBuffer, count);
    const ids = new Uint32Array(this.api.memory.buffer, this.pickBuffer, n);
    return Array.from(ids, i => this.skeleton.slots[i].name);
  }

  //选中图块保留原图，传 null 清除。未知名称保留旧选择。
  highlightSlot(name) {
    const i = name === null ? -1 : this.findSlot(name);
    if (name !== null && i < 0) return false;
    if (!this.api.seric_instance_highlight_slot(this.instance, i)) return false;
    this.highlightedSlot = name;
    this.frameDirty = true;
    return true;
  }

  //移除指定轨道，保留其他轨道的播放时钟。
  clearTrack(track) { this.setTrack(track, -1, false, 1, 0); }

  //调整物理约束的风力偏移和重力倍数。
  setPhysics(enabled, wind = 0, gravity = 1) {
    this.api.seric_instance_set_physics_params(this.instance, enabled, wind, gravity);
  }

  //角色瞬移后清除积分状态。
  resetPhysics() { this.api.seric_instance_reset_physics(this.instance); }

  //将多套皮肤按叠放顺序交给运行时。
  setSkins(indices) {
    const count = this.skeleton.skins?.length ?? 0;
    this.activeSkins = Array.from(new Set(indices.filter(i => Number.isInteger(i) && i >= 0 && i < count)));
    const bytes = this.activeSkins.length * 4;
    const ptr = this.api.seric_web_alloc(bytes);
    try {
      new Int32Array(this.api.memory.buffer, ptr, this.activeSkins.length).set(this.activeSkins);
      this.api.seric_instance_set_skins(this.instance, this.handle, ptr, this.activeSkins.length);
    } finally { this.api.seric_web_free(ptr, bytes); }
    this.api.seric_instance_update(this.instance, this.handle, 0);
    this.frameDirty = true;
  }

  //按动画时钟推进约束、物理和变形。
  update(dt) {
    if (this.animIndex !== this.playedIndex || this.looping !== this.playedLoop) this.setAnimation(this.animIndex);
    if (!Number.isFinite(dt) || dt < 0) throw new RangeError('时间步长无效');
    const duration = this.skeleton.animations[this.animIndex]?.duration || 0;
    this.time = duration > 0 ? (this.looping ? (this.time + dt) % duration : Math.min(this.time + dt, duration)) : 0;
    this.api.seric_instance_update(this.instance, this.handle, dt);
    this.frameDirty = true;
  }

  //跳转到绝对时间，不积累上一次拖动的物理状态。
  evaluate(time) {
    if (!Number.isFinite(time)) throw new RangeError('播放时间无效');
    this.time = Math.max(0, time);
    this.api.seric_instance_reset_physics(this.instance);
    this.api.seric_instance_evaluate(this.instance, this.handle, this.time);
    this.frameDirty = true;
  }

  //按运行时批次下标读取双色染色的暗部，返回值在下次查询前有效。
  commandDarkColor(index) {
    const p = this.scratch, a = this.api;
    if (!a.seric_instance_command_dark_color(this.instance, index, p, p+4, p+8)) throw new RangeError('绘制批次编号无效');
    return new Float32Array(a.memory.buffer, p, 3);
  }

  //复制本次推进触发的动画事件，保留完整的 UTF-8 名称。
  events() {
    const a = this.api, names = [];
    const count = a.seric_instance_event_count(this.instance);
    for (let i = 0; i < count; i++) {
      for (;;) {
        if (!this.eventBuffer) {
          this.eventCapacity = Math.max(64, this.eventCapacity * 2);
          this.eventBuffer = a.seric_web_alloc(this.eventCapacity);
        }
        const n = a.seric_instance_event_name(this.instance, i, this.eventBuffer, this.eventCapacity);
        if (n < this.eventCapacity - 4) {
          names.push(readUtf8(new Uint8Array(a.memory.buffer, this.eventBuffer, n)));
          break;
        }
        a.seric_web_free(this.eventBuffer, this.eventCapacity);
        this.eventBuffer = 0;
      }
    }
    return names;
  }

  //返回本帧直接映射的只读数组，下次求值或内存增长后应重新获取。
  frame() {
    const a = this.api, i = this.instance, p = this.scratch;
    if (this.frameDirty) { a.seric_instance_build_render(i, this.handle); this.frameDirty = false; }
    const v = a.seric_instance_vertices(i, p), ix = a.seric_instance_indices(i, p + 4);
    const c = a.seric_instance_commands(i, p + 8), mem = a.memory.buffer;
    const counts = new Uint32Array(mem, p, 3);
    return { vertices: new Float32Array(mem, v, counts[0] * 8), indices: new Uint32Array(mem, ix, counts[1]),
      commands: new Uint32Array(mem, c, counts[2] * 4) };
  }

  getPointWorld(slot) {
    const p = this.scratch, a = this.api;
    if (!a.seric_instance_point_world(this.instance, this.handle, slot, p, p + 4, p + 8)) return null;
    const [x, y, rotationDeg] = new Float32Array(a.memory.buffer, p, 3);
    return { x, y, rotationDeg };
  }

  hitTestBoundingBox(slot, x, y) { return !!this.api.seric_instance_bounding_box_hit_test(this.instance, this.handle, slot, x, y); }

  //提供包含蒙皮和变形的实际碰撞轮廓。
  getBoundingBoxWorld(slot) {
    const a = this.api;
    const count = a.seric_instance_bounding_box_vertices(this.instance, this.handle, slot, 0, 0);
    if (!count) return null;
    if (count > this.outlineCapacity) {
      a.seric_web_free(this.outline, this.outlineCapacity * 8);
      this.outline = a.seric_web_alloc(count * 8);
      this.outlineCapacity = count;
    }
    a.seric_instance_bounding_box_vertices(this.instance, this.handle, slot, this.outline, this.outlineCapacity);
    return new Float32Array(a.memory.buffer, this.outline, count * 2);
  }

  //释放当前骨架的求解实例和交换缓冲。
  dispose() {
    if (!this.handle) return;
    this.api.seric_web_free(this.scratch, 24);
    this.api.seric_web_free(this.outline, this.outlineCapacity * 8);
    this.api.seric_web_free(this.pickBuffer, this.pickBytes);
    this.api.seric_web_free(this.eventBuffer, this.eventCapacity);
    this.api.seric_instance_free(this.instance);
    this.api.seric_skeleton_free(this.handle);
    this.handle = this.instance = this.scratch = this.outline = 0;
    this.api = null;
  }
}

//浏览器播放器在骨架实例上管理画布和图集。
export class SericWebPlayer extends SericPose {
  images = new Map();
  views = new WeakMap();
  pickListeners = new Set();

  //骨架可以是原生 JSON 对象，也可以是导出的 SRB 字节。
  static async create(skeleton, moduleOrBytes) {
    if (moduleOrBytes === undefined || typeof moduleOrBytes === 'string' || moduleOrBytes instanceof URL) {
      const response = await fetch(moduleOrBytes ?? new URL('../seric_ffi.wasm', import.meta.url));
      if (!response.ok) throw new Error('读取 Seric WebAssembly 失败：' + response.status);
      moduleOrBytes = await response.arrayBuffer();
    }
    const loaded = await WebAssembly.instantiate(moduleOrBytes, {});
    return new SericWebPlayer(skeleton, (loaded.instance ?? loaded).exports);
  }

  //将图集绑定到骨架中的纹理 ID。
  setTextureImage(id, image) { this.images.set(id, image); }

  //把共享的原生批次绘制到独立画布。
  render(canvas, x, y, scale = 1) {
    if (this.renderer?.canvas !== canvas) {
      this.renderer?.dispose();
      this.renderer = new SericWebRenderer(canvas);
    }
    this.renderer.draw(this, x, y, scale);
    this.views.set(canvas, { x, y, scale });
  }

  //保留 Canvas2D 集成入口，合成时使用完整的网格和纹理。
  renderCanvas2D(ctx, x, y, scale = 1) {
    this.surface ??= document.createElement('canvas');
    if (this.surface.width !== ctx.canvas.width) this.surface.width = ctx.canvas.width;
    if (this.surface.height !== ctx.canvas.height) this.surface.height = ctx.canvas.height;
    this.render(this.surface, x, y, scale);
    ctx.drawImage(this.surface, 0, 0);
    this.views.set(ctx.canvas, { x, y, scale });
  }

  //使用 CSS 鼠标坐标与最近一次绘制的视图，自动换算设备像素和 Y 轴。
  pickAtClient(canvas, clientX, clientY) {
    const view = this.views.get(canvas), rect = canvas.getBoundingClientRect();
    if (!view?.scale || !rect.width || !rect.height) return [];
    const x = (clientX - rect.left) * canvas.width / rect.width;
    const y = (clientY - rect.top) * canvas.height / rect.height;
    return this.pickSlots((x - view.x) / view.scale, (view.y - y) / view.scale);
  }

  //单击选择，Alt 点选下一层，拖动交给宿主的平移工具。返回解绑函数。
  bindSlotPicking(canvas, onSelect) {
    let press = null;
    const down = e => { if (e.isPrimary && e.button === 0) press = { id: e.pointerId, x: e.clientX, y: e.clientY }; };
    const move = e => { if (press?.id === e.pointerId && Math.hypot(e.clientX-press.x, e.clientY-press.y) > 4) press = null; };
    const cancel = () => { press = null; };
    const up = e => {
      move(e);
      if (press?.id !== e.pointerId || e.button !== 0) return;
      press = null;
      const hits = this.pickAtClient(canvas, e.clientX, e.clientY);
      const next = e.altKey && hits.length ? (hits.indexOf(this.highlightedSlot) + 1) % hits.length : 0;
      this.highlightSlot(hits[next] ?? null);
      onSelect?.(this.highlightedSlot, hits);
    };
    const handlers = { pointerdown: down, pointermove: move, pointerup: up, pointercancel: cancel, pointerleave: cancel };
    for (const [type, fn] of Object.entries(handlers)) canvas.addEventListener(type, fn);
    const detach = () => {
      for (const [type, fn] of Object.entries(handlers)) canvas.removeEventListener(type, fn);
      this.pickListeners.delete(detach);
    };
    this.pickListeners.add(detach);
    return detach;
  }

  //释放 GPU 资源并归还骨架实例。
  dispose() {
    for (const detach of this.pickListeners ?? []) detach();
    this.renderer?.dispose();
    this.images?.clear();
    this.renderer = this.surface = null;
    super.dispose();
  }
}

//每个预览画布拥有自己的纹理和缓冲，绘制顺序由原生运行时给出。
class SericWebRenderer {
  constructor(canvas) {
    const gl = canvas.getContext('webgl2', { alpha: true, premultipliedAlpha: true, depth: false });
    if (!gl) throw new Error('浏览器未提供 WebGL 2');
    this.canvas = canvas;
    this.gl = gl;
    this.textures = new Map();
    const vert = `#version 300 es
      layout(location=0) in vec2 position; layout(location=1) in vec2 uv; layout(location=2) in vec4 color;
      uniform vec2 size; uniform vec3 camera; out vec2 texUV; out vec4 light;
      void main(){ vec2 p=camera.xy+position*vec2(camera.z,-camera.z); gl_Position=vec4(p/size*vec2(2,-2)+vec2(-1,1),0,1); texUV=uv; light=color; }`;
    const frag = `#version 300 es
      precision highp float; in vec2 texUV; in vec4 light; out vec4 rgba;
      uniform sampler2D tex; uniform vec3 dark;
      void main(){ vec4 t=texture(tex,texUV); rgba=vec4((t.rgb*light.rgb+(t.a-t.rgb)*dark)*light.a,t.a*light.a); }`;
    this.program = gl.createProgram();
    for (const [type, src] of [[gl.VERTEX_SHADER, vert], [gl.FRAGMENT_SHADER, frag]]) {
      const shader = gl.createShader(type); gl.shaderSource(shader, src); gl.compileShader(shader);
      if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(shader));
      gl.attachShader(this.program, shader); gl.deleteShader(shader);
    }
    gl.linkProgram(this.program);
    if (!gl.getProgramParameter(this.program, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(this.program));
    this.uniforms = Object.fromEntries(['size','camera','dark','tex'].map(k => [k, gl.getUniformLocation(this.program,k)]));
    //纯色的附件也使用完整的纹理单元，与有贴图的批次共用采样器。
    this.white = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, this.white);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 1, 1, 0, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array([255,255,255,255]));
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
    this.vao = gl.createVertexArray();
    this.vbo = gl.createBuffer();
    this.ebo = gl.createBuffer();
    gl.bindVertexArray(this.vao); gl.bindBuffer(gl.ARRAY_BUFFER, this.vbo); gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, this.ebo);
    for (const [id, n, offset] of [[0,2,0],[1,2,8],[2,4,16]]) {
      gl.enableVertexAttribArray(id); gl.vertexAttribPointer(id, n, gl.FLOAT, false, 32, offset);
    }
    gl.bindVertexArray(null);
  }

  draw(player, x, y, zoom) {
    const gl = this.gl, canvas = this.canvas, u = this.uniforms;
    const frame = player.frame();
    gl.viewport(0, 0, canvas.width, canvas.height);
    gl.clearColor(0, 0, 0, 0); gl.clear(gl.COLOR_BUFFER_BIT);
    gl.useProgram(this.program); gl.bindVertexArray(this.vao);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.vbo); gl.bufferData(gl.ARRAY_BUFFER, frame.vertices, gl.DYNAMIC_DRAW);
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, frame.indices, gl.DYNAMIC_DRAW);
    gl.enable(gl.BLEND); gl.activeTexture(gl.TEXTURE0);
    gl.uniform1i(u.tex, 0); gl.uniform2f(u.size, canvas.width, canvas.height); gl.uniform3f(u.camera, x, y, zoom);
    for (let at=0; at<frame.commands.length; at+=4) {
      const [id, blend, offset, count] = frame.commands.subarray(at,at+4);
      const image = player.images.get(id);
      let entry = this.textures.get(id);
      if (image && entry?.image !== image) {
        const texture = entry?.texture || gl.createTexture();
        gl.bindTexture(gl.TEXTURE_2D, texture);
        gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, true);
        gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, image);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
        entry = {image,texture}; this.textures.set(id,entry);
      }
      gl.bindTexture(gl.TEXTURE_2D, entry?.texture ?? this.white);
      gl.uniform3fv(u.dark, player.commandDarkColor(at/4));
      gl.blendFuncSeparate(blend === 2 ? gl.DST_COLOR : gl.ONE,
        blend === 1 ? gl.ONE : blend === 3 ? gl.ONE_MINUS_SRC_COLOR : gl.ONE_MINUS_SRC_ALPHA,
        blend ? gl.ZERO : gl.ONE_MINUS_DST_ALPHA, gl.ONE);
      gl.drawElements(gl.TRIANGLES, count, gl.UNSIGNED_INT, offset*4);
    }
    gl.bindVertexArray(null);
  }

  dispose() {
    const gl=this.gl;
    for (const {texture} of this.textures.values()) gl.deleteTexture(texture);
    gl.deleteTexture(this.white);
    gl.deleteBuffer(this.vbo); gl.deleteBuffer(this.ebo); gl.deleteVertexArray(this.vao); gl.deleteProgram(this.program);
  }
}
