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
    else data = utf8(JSON.stringify(source));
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
    this.time = 0;
    this.api.seric_instance_reset_physics(this.instance);
    this.api.seric_instance_refresh(this.instance, this.handle);
    this.frameDirty = true;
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

  //提交额外的骨架像素位移，供下一次 update 推进物理惯性。
  translatePhysics(dx, dy) { return !!this.api.seric_instance_translate_physics(this.instance, dx, dy); }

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
    this.api.seric_instance_refresh(this.instance, this.handle);
    this.frameDirty = true;
  }

  //按动画时钟推进约束、物理和变形。
  update(dt) {
    if (this.animIndex !== this.playedIndex || this.looping !== this.playedLoop) this.setAnimation(this.animIndex);
    if (!Number.isFinite(dt) || dt < 0) throw new RangeError('时间步长无效');
    this.api.seric_instance_update(this.instance, this.handle, dt);
    this.syncClock();
    this.frameDirty = true;
    if (this.onPlaybackEvent) for (const event of this.playbackEvents()) this.onPlaybackEvent?.(event);
  }

  //排队切换、局部循环和调速都从实际主轨读取。
  syncClock() {
    const a=this.api, p=this.scratch;
    const index=a.seric_track_clock(this.instance,0,p,p+4);
    this.animIndex=this.playedIndex=index;
    this.time=index<0?0:new Float32Array(a.memory.buffer,p,1)[0];
    this.looping=this.playedLoop=index>=0 && !!new Uint32Array(a.memory.buffer,p+4,1)[0];
  }

  //发送一个实例控制请求。
  control(req, rgba) { const result=command(this,req,readUtf8,rgba); this.frameDirty=true; return result; }
  //延迟相对于当前片段结束，负值表示提前过渡。
  queueAnimation(animation, track=0, looping=false, delay=0, mix=.2, alpha=1) {
    this.control({op:'queue',animation,track,looping,delay,mix,alpha}); this.syncClock();
  }
  //按实际接播次序取得后续动作。
  getQueue(track = 0) { return command(this, {op: 'getQueue', track}, readUtf8); }
  //保留正在播放的条目，只撤销后续接播。
  clearQueue(track = 0) { this.control({op: 'clearQueue', track}); }
  //对单条轨进行外部时间采样，传 -1 释放该轨。
  sampleTrack(track, animation, seconds, alpha = 1) {
    if (!this.api.seric_instance_sample_track(this.instance, this.handle, track, animation, seconds, alpha))
      throw new Error(stringAt(this.api, this.api.seric_last_error(), readUtf8));
    this.frameDirty = true;
    if (track === 0) this.syncClock();
  }
  //查询当前轨道和队列长度。
  getTrack(track=0) { return command(this,{op:'getTrack',track},readUtf8); }
  //只修改传入的单轨参数。
  setTrackOptions(track,options) { this.control({op:'setTrackOptions',track,options}); this.syncClock(); }
  //一次复制本帧事件，回调里切换动作也不会破坏迭代。
  playbackEvents() { return this.api.seric_playback_event_count(this.instance)?command(this,{op:'events'},readUtf8):[]; }
  //按局部像素和角度手动驱动骨骼目标。
  setBoneTarget(bone,position,rotation) { this.control({op:'boneTarget',bone,position,rotation}); }
  //覆盖一根骨骼的局部缩放或斜切。
  setBoneChannels(bone,scale,shear) { this.control({op:'boneChannels',bone,scale,shear}); }
  //设置单条约束的混合量。
  setConstraintMix(constraint,mix) { this.control({op:'constraintMix',constraint,mix}); }
  //调整插槽 RGBA 乘色。
  setSlotTint(slot,color) { this.control({op:'slotTint',slot,color}); }
  //切换或隐藏现有附件。
  setSlotAttachment(slot,attachment) { this.control({op:'slotAttachment',slot,attachment}); }
  //把现有附件的 UV 对应到新纹理。
  remapAttachment(slot,attachment,page,uv,sourceUv) { this.control({op:'remap',slot,attachment,page,uv,sourceUv}); }
  //重打包所选装扮并返回像素，宿主将输出绑定到相同的页 ID。
  packAtlas(page,parts,rgba,maxSize=2048,padding=1) { return this.control({op:'packAtlas',page,parts,maxSize,padding},rgba); }
  //设置实例整体缩放（保留镜像方向），传 null 恢复默认。
  setRigScale(scale) { this.control({op:'rigScale',scale:scale??null}); }
  //微调单根骨骼的局部偏移、旋转、缩放、有效骨长与动画位移幅度；不传配置则清除该骨覆盖。
  setBoneProportion(bone,prop=null) {
    this.control({
      op:'boneProportion',bone,
      offset:prop?.offset??null,rotation:prop?.rotation??null,scale:prop?.scale??null,
      lengthScale:prop?.lengthScale??null,motionScale:prop?.motionScale??null,
    });
  }
  //设置单个插槽的局部附件偏移、旋转和缩放（不影响骨骼层级）；不传配置则清除。
  setSlotTransform(slot,tf=null) {
    this.control({
      op:'slotTransform',slot,
      offset:tf?.offset??null,rotation:tf?.rotation??null,scale:tf?.scale??null,
    });
  }
  //原子化批量应用整体缩放、骨骼比例与插槽局部变换。
  setProportions(proportions) { this.control({op:'setProportions',...(proportions??{})}); }
  //清除实例上全部整体缩放、骨骼比例和插槽局部变换。
  clearProportions() { this.control({op:'clearProportions'}); }
  //设置轨道骨骼遮罩与混合模式（'override' 或 'additive'）。
  setTrackMask(track,bones=null,includeDescendants=true,blendMode='override') {
    this.control({op:'trackMask',track,bones,includeDescendants,blendMode});
  }
  //清除指定轨道的骨骼遮罩与叠加模式。
  clearTrackMask(track) { this.setTrackMask(track,null,false,'override'); }
  //覆盖单插槽双色染色暗部颜色，传 null 恢复。
  setSlotDarkColor(slot,color) { this.control({op:'slotDarkColor',slot,color:color??null}); }
  //按骨骼（默认连同全部后代）控制部位显隐。
  setBoneVisible(bone,visible,includeDescendants=true) {
    this.control({op:'boneVisible',bone,visible,includeDescendants});
  }
  //恢复全部骨骼可见。
  clearBoneVisibility() { this.control({op:'clearBoneVisibility'}); }
  //覆盖完整插槽绘制顺序，传 null 恢复动画/默认顺序。
  setDrawOrder(slots) { this.control({op:'drawOrder',slots:slots??null}); }
  //向指定插槽动态注入自定义尺寸矩形贴图附件，传 null 清除。
  setSlotCustomRegion(slot,region) { this.control({op:'slotCustomRegion',slot,region:region??null}); }
  //设置单根骨骼的运行时平滑限位瞄准，传 null 清除。
  setBoneAim(bone,aim=null) {
    this.control({
      op:'boneAim',bone,
      target:aim?.target??null,mix:aim?.mix??null,
      minAngle:aim?.minAngle??null,maxAngle:aim?.maxAngle??null,
      angleOffset:aim?.angleOffset??null,damping:aim?.damping??null,
    });
  }
  //清除单根骨骼的瞄准控制。
  clearBoneAim(bone) { this.setBoneAim(bone,null); }
  //向指定粒子插槽预约一次立即爆发。
  triggerParticleBurst(slot,count) { this.control({op:'particleBurst',slot,count}); }
  //覆盖指定插槽粒子发射倍率，传 null 恢复。
  setSlotParticleRate(slot,rateScale) { this.control({op:'slotParticleRate',slot,rateScale:rateScale??null}); }
  //覆盖指定插槽动态拖尾开关，传 null 恢复。
  setSlotTrailActive(slot,active) { this.control({op:'slotTrailActive',slot,active:active??null}); }
  //清空世界空间粒子池和/或拖尾残影。
  clearVfx(particles=true,trails=true) { this.control({op:'clearVfx',particles,trails}); }
  //配置物理开关、风力偏移、2D 风向角（度）与重力倍率。
  setPhysicsParams(params) { this.control({op:'physicsParams',...(params??{})}); }
  //单独设置物理模拟的 2D 风向角度（度）。
  setPhysicsWindAngle(angleDeg) { this.api.seric_instance_set_physics_wind_angle(this.instance,angleDeg); }
  //按名称或索引设置 2.5D 混合盘坐标（-1..1），传 null 归还给动画轨道。
  setBlendPad(pad,xy) { this.control({op:'blendPad',pad,xy:xy??null}); }
  //按名称或索引归还 2.5D 混合盘给动画轨道。
  clearBlendPad(pad) { this.setBlendPad(pad,null); }
  //设置内置状态机浮点参数。
  setStateMachineFloat(param,value) {
    const a=this.api, bytes=utf8(param+'\0'), ptr=a.seric_web_alloc(bytes.length);
    try { new Uint8Array(a.memory.buffer,ptr,bytes.length).set(bytes); return Boolean(a.seric_instance_sm_set_float(this.instance,ptr,value)); }
    finally { a.seric_web_free(ptr,bytes.length); }
  }
  //设置内置状态机布尔参数。
  setStateMachineBool(param,value) {
    const a=this.api, bytes=utf8(param+'\0'), ptr=a.seric_web_alloc(bytes.length);
    try { new Uint8Array(a.memory.buffer,ptr,bytes.length).set(bytes); return Boolean(a.seric_instance_sm_set_bool(this.instance,ptr,Boolean(value))); }
    finally { a.seric_web_free(ptr,bytes.length); }
  }
  //触发内置状态机命名 Trigger。
  fireStateMachineTrigger(trigger) {
    const a=this.api, bytes=utf8(trigger+'\0'), ptr=a.seric_web_alloc(bytes.length);
    try { new Uint8Array(a.memory.buffer,ptr,bytes.length).set(bytes); return Boolean(a.seric_instance_sm_fire_trigger(this.instance,ptr)); }
    finally { a.seric_web_free(ptr,bytes.length); }
  }
  //设置状态机水平朝向（<0 朝左、>0 朝右、0 取消覆盖）。
  setStateMachineFacing(facingX) { this.api.seric_instance_sm_set_facing(this.instance,facingX|0); this.frameDirty=true; }
  //重置状态机至默认入口状态。
  resetStateMachine() { const ok=Boolean(this.api.seric_instance_sm_reset(this.instance,this.handle)); if(ok) this.frameDirty=true; return ok; }
  //推进内置状态机一帧（应在使用同一 dt 调用 update 前执行）。
  stepStateMachine(dt) { const ok=Boolean(this.api.seric_instance_sm_step(this.instance,this.handle,dt)); if(ok) this.frameDirty=true; return ok; }
  //查询状态机当前激活状态名称。
  getStateMachineActiveState() {
    const a=this.api, len=a.seric_instance_sm_active_state(this.instance,this.handle,0,0);
    if (!len) return null;
    const ptr=a.seric_web_alloc(len+1);
    try {
      a.seric_instance_sm_active_state(this.instance,this.handle,ptr,len+1);
      return readUtf8(new Uint8Array(a.memory.buffer,ptr,len));
    } finally { a.seric_web_free(ptr,len+1); }
  }
  //查询最近一次构建几何的角色空间包围盒。
  getRenderBounds() {
    this.frame();
    const a=this.api, p=this.scratch;
    if (!a.seric_instance_bounds(this.instance,p,p+4,p+8,p+12)) return null;
    const [minX,minY,maxX,maxY]=new Float32Array(a.memory.buffer,p,4);
    return {minX,minY,maxX,maxY,width:maxX-minX,height:maxY-minY};
  }
  //一键完全复位实例状态（适合对象池复用）。
  resetInstance() {
    this.api.seric_instance_reset(this.instance,this.handle);
    this.highlightedSlot=null;
    this.time=0;
    this.frameDirty=true;
  }
  //在 mix 秒内平滑淡出清空指定轨道（不传或负值走默认混合表）。
  setEmptyTrack(track,mix=-1) { this.control({op:'setEmptyTrack',track,mix}); }
  //在当前轨道动作结束后平滑淡出清空该轨道。
  queueEmptyTrack(track,mix=-1,delay=0) { this.control({op:'queueEmpty',track,mix,delay}); }
  //设置实例默认动作过渡混合时长（秒）。
  setDefaultMix(duration) { command(this,{op:'defaultMix',duration},readUtf8); }
  //设置特定「源动作 -> 目标动作」的默认过渡时长，传 null 移除。
  setMixDuration(from,to,duration) { command(this,{op:'mixDuration',from,to,duration:duration??null},readUtf8); }
  //设置实例全局时间缩放倍率（0 为顿帧/冻结）。
  setTimeScale(scale) { command(this,{op:'timeScale',scale},readUtf8); }
  //设置整骨架全局 RGBA 乘色，传 null 恢复纯白不透明。
  setSkeletonColor(color) { this.control({op:'skeletonColor',color:color??null}); }
  //切换顶点颜色是否输出预乘 Alpha（PMA）。
  setPremultipliedAlpha(enabled) { this.api.seric_instance_set_premultiplied_alpha(this.instance,Boolean(enabled)); this.frameDirty=true; }
  //设置独立的整角色水平/垂直翻转开关。
  setFlip(x,y=false) { this.control({op:'flip',x:Boolean(x),y:Boolean(y)}); }
  //运行时直接设置 Slider 滑块约束进度（0..1，传 null 恢复）。
  setSliderValue(constraint,value) { this.control({op:'sliderValue',constraint,value:value??null}); }
  //向物理模拟注入绕指定角色空间原点的旋转惯性（度）。
  rotatePhysics(originX,originY,degrees) { return Boolean(this.api.seric_instance_rotate_physics(this.instance,originX,originY,degrees)); }
  //从任意皮肤借用单槽附件，skin 传 null 恢复。
  setSlotAttachmentFromSkin(slot,skin,attachment=null) { this.control({op:'slotAttachmentFromSkin',slot,skin:skin??null,attachment:attachment??null}); }
  //锁定指定插槽上序列帧附件的显示帧号，传 null 恢复自动轮播。
  setSlotSequenceFrame(slot,frame) { this.control({op:'slotSequenceFrame',slot,frame:frame??null}); }
  //设置插槽分段拆层点，传 null 清除。
  setRenderSeparators(slots) { this.control({op:'renderSeparators',slots:slots??null}); }
  //查询指定绘制批次所属的插槽拆层编号（从 0 起）。
  commandPart(index) { return this.api.seric_instance_command_part(this.instance,index); }
  //预览源骨架到当前骨架的自动映射表与估算身高比例。
  previewRetargetFrom(source) {
    const a=this.api, src=source?.handle;
    if (!src) throw new TypeError('源骨架实例无效');
    const reply=a.seric_skeleton_retarget_preview(src,this.handle);
    if (!reply) throw new Error(stringAt(a,a.seric_last_error(),readUtf8));
    try { return JSON.parse(stringAt(a,a.seric_reply_json(reply),readUtf8)); }
    finally { a.seric_reply_free(reply); }
  }
  //在运行时将源骨架中的动画重定向合并到当前角色的新骨架副本，并重建播放实例。
  retargetAnimationsFrom(source,options=null) {
    const a=this.api, src=source?.handle;
    if (!src) throw new TypeError('源骨架实例无效');
    const bytes=options?utf8(JSON.stringify(options)+'\0'):null;
    const ptr=bytes?a.seric_web_alloc(bytes.length):0;
    let merged=0;
    try {
      if (bytes) new Uint8Array(a.memory.buffer,ptr,bytes.length).set(bytes);
      merged=a.seric_skeleton_retarget_animations(src,this.handle,ptr);
      if (!merged) throw new Error(stringAt(a,a.seric_last_error(),readUtf8));
      const nextInst=a.seric_instance_create(merged);
      if (!nextInst) throw new Error(stringAt(a,a.seric_last_error(),readUtf8));
      const metaLen=a.seric_skeleton_meta_json(merged,0,0);
      if (!metaLen) { a.seric_instance_free(nextInst); throw new Error('读取 Seric 骨架元数据失败'); }
      const metaPtr=a.seric_web_alloc(metaLen+1);
      let meta;
      try {
        a.seric_skeleton_meta_json(merged,metaPtr,metaLen+1);
        meta=JSON.parse(readUtf8(new Uint8Array(a.memory.buffer,metaPtr,metaLen)));
      } finally { a.seric_web_free(metaPtr,metaLen+1); }
      a.seric_instance_free(this.instance);
      a.seric_skeleton_free(this.handle);
      this.handle=merged; merged=0;
      this.instance=nextInst;
      this.skeleton=meta;
      this.setAnimation(this.skeleton.animations.length?0:-1,this.looping);
      this.setSkins(this.activeSkins);
      this.frameDirty=true;
    } finally {
      if (merged) a.seric_skeleton_free(merged);
      if (ptr) a.seric_web_free(ptr,bytes.length);
    }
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

  //按插槽原名或编号绑定自定义材质 ID（0 恢复默认材质），非零值在下次构建批次时自动拆批。
  setSlotMaterial(slot, materialId = 0) {
    const index = typeof slot === 'string' ? this.findSlot(slot) : slot;
    if (!Number.isInteger(index) || index < 0) return false;
    if (!Number.isInteger(materialId) || materialId < 0 || materialId > 0xffffffff) {
      throw new RangeError('自定义材质编号无效');
    }
    if (!this.api.seric_instance_set_slot_material(this.instance, index, materialId)) return false;
    this.frameDirty = true;
    return true;
  }

  //清除全部插槽的自定义材质覆盖并恢复默认合批。
  clearSlotMaterials() {
    this.api.seric_instance_clear_slot_materials(this.instance);
    this.frameDirty = true;
  }

  //按运行时批次下标读取自定义材质 ID（0 表示默认材质）。
  commandMaterial(index) {
    return this.api.seric_instance_command_material(this.instance, index) >>> 0;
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
  slotShaders = new Map();
  slotShaderIds = new Map();
  nextSlotShaderId = 1;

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

  //为指定插槽绑定自定义 WebGL 着色器（传 null 恢复默认材质，同一对象复用于相邻插槽时自动合批）。
  setSlotShader(slot, shader) {
    if (shader == null) return this.setSlotMaterial(slot, 0);
    if (typeof shader !== 'object' || (!shader.fragmentSource && !shader.program)) {
      throw new TypeError('自定义插槽着色器需要提供 fragmentSource 或 program');
    }
    let id = this.slotShaderIds.get(shader);
    if (!id) {
      id = this.nextSlotShaderId++;
      this.slotShaderIds.set(shader, id);
      this.slotShaders.set(id, shader);
    }
    return this.setSlotMaterial(slot, id);
  }

  //清除全部插槽的自定义着色器覆盖并恢复默认合批。
  clearSlotShaders() {
    this.slotShaders.clear();
    this.slotShaderIds.clear();
    this.nextSlotShaderId = 1;
    this.renderer?.clearCustomPrograms();
    this.clearSlotMaterials();
  }

  //网页播放器把合图直接交给 WebGL，当帧即可使用。
  packAtlas(page,parts,rgba,maxSize=2048,padding=1) {
    const result=super.packAtlas(page,parts,rgba,maxSize,padding);
    this.setTextureImage(page,new ImageData(new Uint8ClampedArray(result.rgba.buffer),result.width,result.height));
    return result;
  }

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
    this.slotShaders?.clear();
    this.slotShaderIds?.clear();
    this.renderer = this.surface = null;
    super.dispose();
  }
}

const DEFAULT_VERT_SHADER = `#version 300 es
  layout(location=0) in vec2 position; layout(location=1) in vec2 uv; layout(location=2) in vec4 color;
  uniform vec2 size; uniform vec3 camera; out vec2 texUV; out vec4 light;
  void main(){ vec2 p=camera.xy+position*vec2(camera.z,-camera.z); gl_Position=vec4(p/size*vec2(2,-2)+vec2(-1,1),0,1); texUV=uv; light=color; }`;
const DEFAULT_FRAG_SHADER = `#version 300 es
  precision highp float; in vec2 texUV; in vec4 light; out vec4 rgba;
  uniform sampler2D tex; uniform vec3 dark;
  void main(){ vec4 t=texture(tex,texUV); rgba=vec4((t.rgb*light.rgb+(t.a-t.rgb)*dark)*light.a,t.a*light.a); }`;

// 编译 WebGL2 顶点与片元着色器并返回常用统一变量位置。
function compileShaderProgram(gl, vertSrc, fragSrc) {
  const program = gl.createProgram();
  for (const [type, src] of [[gl.VERTEX_SHADER, vertSrc], [gl.FRAGMENT_SHADER, fragSrc]]) {
    const shader = gl.createShader(type); gl.shaderSource(shader, src); gl.compileShader(shader);
    if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) {
      const msg = gl.getShaderInfoLog(shader);
      gl.deleteShader(shader);
      gl.deleteProgram(program);
      throw new Error(msg);
    }
    gl.attachShader(program, shader); gl.deleteShader(shader);
  }
  gl.linkProgram(program);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
    const msg = gl.getProgramInfoLog(program);
    gl.deleteProgram(program);
    throw new Error(msg);
  }
  return { program, uniforms: readProgramUniforms(gl, program), owned: true };
}

function readProgramUniforms(gl, program) {
  return {
    size: gl.getUniformLocation(program, 'size'),
    camera: gl.getUniformLocation(program, 'camera'),
    dark: gl.getUniformLocation(program, 'dark'),
    tex: gl.getUniformLocation(program, 'tex'),
    time: gl.getUniformLocation(program, 'u_time') ?? gl.getUniformLocation(program, 'time'),
  };
}

//每个预览画布拥有自己的纹理和缓冲，绘制顺序由原生运行时给出。
class SericWebRenderer {
  constructor(canvas) {
    const gl = canvas.getContext('webgl2', { alpha: true, premultipliedAlpha: true, depth: false });
    if (!gl) throw new Error('浏览器未提供 WebGL 2');
    this.canvas = canvas;
    this.gl = gl;
    this.textures = new Map();
    this.customPrograms = new Map();
    this.defaultProgram = compileShaderProgram(gl, DEFAULT_VERT_SHADER, DEFAULT_FRAG_SHADER);
    this.program = this.defaultProgram.program;
    this.uniforms = this.defaultProgram.uniforms;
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

  // 解析或按需编译插槽自定义着色器程序并缓存。
  resolveCustomProgram(spec) {
    const cached = this.customPrograms.get(spec);
    if (cached) return cached;
    const entry = spec.program
      ? { program: spec.program, uniforms: readProgramUniforms(this.gl, spec.program), owned: false }
      : compileShaderProgram(this.gl, spec.vertexSource ?? DEFAULT_VERT_SHADER, spec.fragmentSource);
    this.customPrograms.set(spec, entry);
    return entry;
  }

  // 释放由渲染器编译持有的自定义着色器程序。
  clearCustomPrograms() {
    const gl = this.gl;
    for (const entry of this.customPrograms.values()) {
      if (entry.owned) gl.deleteProgram(entry.program);
    }
    this.customPrograms.clear();
  }

  draw(player, x, y, zoom) {
    const gl = this.gl, canvas = this.canvas;
    const frame = player.frame();
    gl.viewport(0, 0, canvas.width, canvas.height);
    gl.clearColor(0, 0, 0, 0); gl.clear(gl.COLOR_BUFFER_BIT);
    gl.bindVertexArray(this.vao);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.vbo); gl.bufferData(gl.ARRAY_BUFFER, frame.vertices, gl.DYNAMIC_DRAW);
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, frame.indices, gl.DYNAMIC_DRAW);
    gl.enable(gl.BLEND); gl.activeTexture(gl.TEXTURE0);
    let activeProgram = null;
    for (let at=0; at<frame.commands.length; at+=4) {
      const cmdIndex = at / 4;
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
      const matId = player.commandMaterial(cmdIndex);
      const customSpec = matId ? player.slotShaders.get(matId) : null;
      const shaderEntry = customSpec ? this.resolveCustomProgram(customSpec) : this.defaultProgram;
      const u = shaderEntry.uniforms;
      if (activeProgram !== shaderEntry.program) {
        activeProgram = shaderEntry.program;
        gl.useProgram(activeProgram);
        if (u.tex !== null) gl.uniform1i(u.tex, 0);
        if (u.size !== null) gl.uniform2f(u.size, canvas.width, canvas.height);
        if (u.camera !== null) gl.uniform3f(u.camera, x, y, zoom);
        if (u.time !== null) gl.uniform1f(u.time, player.time);
      }
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, entry?.texture ?? this.white);
      const dark = player.commandDarkColor(cmdIndex);
      if (u.dark !== null) gl.uniform3fv(u.dark, dark);
      const effBlend = customSpec?.blend ?? blend;
      gl.blendFuncSeparate(effBlend === 2 ? gl.DST_COLOR : gl.ONE,
        effBlend === 1 ? gl.ONE : effBlend === 3 ? gl.ONE_MINUS_SRC_COLOR : gl.ONE_MINUS_SRC_ALPHA,
        effBlend ? gl.ZERO : gl.ONE_MINUS_DST_ALPHA, gl.ONE);
      if (customSpec?.bind) {
        customSpec.bind(gl, activeProgram, { time: player.time, blend: effBlend, textureId: id, dark, canvas, camera: [x, y, zoom], player });
      }
      gl.drawElements(gl.TRIANGLES, count, gl.UNSIGNED_INT, offset*4);
      if (customSpec?.bind) gl.activeTexture(gl.TEXTURE0);
    }
    gl.bindVertexArray(null);
  }

  dispose() {
    const gl=this.gl;
    this.clearCustomPrograms();
    for (const {texture} of this.textures.values()) gl.deleteTexture(texture);
    gl.deleteTexture(this.white);
    gl.deleteBuffer(this.vbo); gl.deleteBuffer(this.ebo); gl.deleteVertexArray(this.vao); gl.deleteProgram(this.program);
  }
}
//浏览器和 Creator 共用原生控制请求，像素单独传输。
function utf8(text) {
  if (typeof TextEncoder !== 'undefined') return new TextEncoder().encode(text);
  const bytes=[];
  for(const c of text) {
    const p=c.codePointAt(0);
    if(p<128) bytes.push(p);
    else if(p<2048) bytes.push(192|p>>6,128|p&63);
    else if(p<65536) bytes.push(224|p>>12,128|(p>>6)&63,128|p&63);
    else bytes.push(240|p>>18,128|(p>>12)&63,128|(p>>6)&63,128|p&63);
  }
  return Uint8Array.from(bytes);
}

//复制一份以零结尾的 UTF-8 原生字符串。
function stringAt(api, ptr, decode) {
  const memory=new Uint8Array(api.memory.buffer);
  return decode(memory.subarray(ptr,memory.indexOf(0,ptr)));
}

//读取完结果后即归还原生缓冲；调用者持有的像素不受 WASM 内存增长影响。
function command(pose, req, decode, rgba) {
  const a=pose.api, input=utf8(JSON.stringify(req)+'\0');
  const bytes=rgba?.byteLength ?? 0;
  const msg=a.seric_web_alloc(input.length), pixels=bytes?a.seric_web_alloc(bytes):0;
  let reply=0;
  try {
    new Uint8Array(a.memory.buffer,msg,input.length).set(input);
    if(bytes) new Uint8Array(a.memory.buffer,pixels,bytes).set(new Uint8Array(rgba.buffer,rgba.byteOffset,bytes));
    reply=a.seric_runtime_command(pose.instance,pose.handle,msg,pixels,bytes);
    if(!reply) throw new Error(stringAt(a,a.seric_last_error(),decode));
    const result=JSON.parse(stringAt(a,a.seric_reply_json(reply),decode));
    if(req.op==='packAtlas') {
      const ptr=a.seric_reply_pixels(reply,pose.scratch);
      const size=new Uint32Array(a.memory.buffer,pose.scratch,1)[0];
      result.rgba=new Uint8Array(a.memory.buffer,ptr,size).slice();
    }
    return result;
  } finally {
    if(reply) a.seric_reply_free(reply);
    if(pixels) a.seric_web_free(pixels,bytes);
    a.seric_web_free(msg,input.length);
  }
}
