import { _decorator, BufferAsset, Camera, CCObject, Component, EffectAsset, Material, Node, Texture2D, UITransform, Vec3, builtinResMgr, geometry, gfx, isValid } from 'cc';
import { EDITOR, PREVIEW } from 'cc/env';
import { SericBatch } from './SericBatch';
import { openSericSkeleton } from './seric-runtime.mjs';
import type { SericPose, SericAtlasPart } from './seric-runtime.mjs';

const { ccclass, property, requireComponent } = _decorator;
const editingScene = EDITOR && !PREVIEW;

//在 Creator 的 Canvas 下播放 Seric 骨架，节点变换由引擎负责。
@ccclass('SericSkeleton')
@_decorator.executeInEditMode
@requireComponent(UITransform)
export class SericSkeleton extends Component {
  @property(BufferAsset) skeletonAsset: BufferAsset | null = null;
  @property([Texture2D]) atlasTextures: Texture2D[] = [];
  @property(EffectAsset) sericEffect: EffectAsset | null = null;
  @property defaultAnimation = 0;
  @property looping = true;
  @property externalClock = false;
  private sampledSeconds = 0;
  //Creator Animation 的属性轨可用秒数驱动主轨道。
  @property get sampleSeconds() { return this.sampledSeconds; }
  set sampleSeconds(value: number) {
    this.sampledSeconds = value;
    if (this.externalClock) this.seek(value);
  }
  @property({type: [Node], visible: false}) boneNodes: Node[] = [];
  @property({type: [Node], visible: false}) slotNodes: Node[] = [];
  private mountOrigin = new Vec3();
  private mountAxisX = new Vec3();
  private mountAxisY = new Vec3();
  private previousPhysicsPosition = new Vec3();
  private physicsLocal = new Vec3();
  private importedMounts = false;
  private mounts = new Map<string, { node: Node; bone: number; slot: boolean; name: string }>();
  private pose: SericPose | null = null;
  private root: Node | null = null;
  private pages = new Map<number, Texture2D>();
  private generatedPages = new Set<number>();
  private materials = new Map<number, Material>();
  private customMaterials = new Map<number, Material>();
  private customMaterialIds = new Map<Material, number>();
  private nextCustomMaterialId = 1;
  private batches: SericBatch[] = [];

  //场景反序列化后，加载检查器中分配的资源。
  onLoad() {
    if (this.skeletonAsset) this.load(this.skeletonAsset);
  }

  //校验新骨架和图集后才替换当前角色，支持运行中换装载资源。
  load(asset: BufferAsset) {
    if (!this.sericEffect) throw new Error('SericSkeleton 需要绑定 Seric.effect');
    const next = openSericSkeleton(asset.buffer());
    const pages = new Map<number, Texture2D>();
    try {
      for (const [index, page] of (next.skeleton.textures ?? []).entries()) {
        const texture = this.atlasTextures[index];
        if (!texture) throw new Error('缺少 Seric 图集 ' + index + '：' + page.name);
        pages.set(page.id, texture);
      }
      if (next.skeleton.animations.length) next.setTrack(0, this.defaultAnimation, this.looping, 1, 0);
      if (this.externalClock) next.evaluate(this.sampledSeconds);
      else next.update(0);
    } catch (error) { next.dispose(); throw error; }
    this.clear();
    this.pose = next;
    this.node.getWorldPosition(this.previousPhysicsPosition);
    this.importedMounts = asset === this.skeletonAsset && this.boneNodes.length === next.skeleton.bones.length;
    for (const mount of this.mounts.values()) {
      mount.bone = this.mountBone(mount.name, mount.slot);
      mount.node.active = mount.bone >= 0;
    }
    this.pages = pages;
    this.root = new Node('Seric');
    if (editingScene) this.root.hideFlags = CCObject.Flags.DontSave | CCObject.Flags.HideInHierarchy;
    this.root.layer = this.node.layer;
    this.node.addChild(this.root);
    this.root.active = this.enabledInHierarchy;
    this.draw();
  }

  //按轨道播放动作，并可指定过渡秒数和权重。
  play(index: number, loop = true, mixSeconds = 0, track = 0, alpha = 1) {
    this.pose?.setTrack(track, index, loop, alpha, mixSeconds);
  }

  //皮肤按照传入顺序叠放。
  setSkins(indices: number[]) { this.pose?.setSkins(indices); this.draw(); }

  //按导出的名称控制动作和多层换装。
  playAnimation(name: string, loop = true, mix = 0.2, track = 0, alpha = 1) {
    return this.pose?.playAnimation(name, loop, mix, track, alpha) ?? false;
  }
  //名称不匹配时保留当前装扮。
  setSkinNames(names: string[]) {
    if (!this.pose?.setSkinNames(names)) return false;
    this.draw();
    return true;
  }
  //脚本通过实例直接查询轨道、排队或控制骨骼、约束与插槽。
  get runtime() { return this.pose; }

  //绑定游戏自己提供的图集，宿主持有纹理的生命周期。
  setRuntimePage(page: number, texture: Texture2D) {
    if (this.generatedPages.delete(page)) this.pages.get(page)?.destroy();
    this.pages.set(page, texture);
  }

  //生成的纹理在角色卸载或同页重打包时释放。
  packAtlas(page: number, parts: SericAtlasPart[], rgba: Uint8Array, maxSize = 2048, padding = 1) {
    if (!this.pose) throw new Error('角色尚未加载');
    const result = this.pose.packAtlas(page, parts, rgba, maxSize, padding);
    const texture = new Texture2D();
    texture.reset({width: result.width, height: result.height, format: Texture2D.PixelFormat.RGBA8888});
    texture.uploadData(result.rgba);
    this.setRuntimePage(page, texture);
    this.generatedPages.add(page);
    this.draw();
    return result;
  }

  //枚举导入时的原始名称、父子关系、动作时长和图集。
  get skeleton() { return this.pose?.skeleton ?? null; }
  //取得插槽挂点，紧凑预制体仅为请求过的名称创建节点。
  findSlot(name: string) { return this.findMount(name, true); }
  //取得可直接挂接游戏物件的骨骼节点。
  findBone(name: string) { return this.findMount(name, false); }
  //按导出名称解析实际驱动挂点的骨骼。
  private mountBone(name: string, slot: boolean) {
    if (!this.pose) return -1;
    return slot ? this.pose.skeleton.slots[this.pose.findSlot(name)]?.bone_index ?? -1
      : this.pose.skeleton.bones.findIndex(b => b.name === name);
  }
  //完整预制体复用原节点，紧凑预制体将挂点直接放到角色下面。
  private findMount(name: string, slot: boolean): Node | null {
    const bone = this.mountBone(name, slot);
    if (bone < 0) return null;
    if (this.importedMounts) return slot ? this.slotNodes[this.pose!.findSlot(name)] : this.boneNodes[bone];
    const key = (slot ? 'Slot · ' : 'Bone · ') + name;
    const existing = this.mounts.get(key);
    if (existing && isValid(existing.node, true)) return existing.node;
    const node = new Node(key);
    node.layer = this.node.layer;
    this.node.addChild(node);
    this.mounts.set(key, { node, bone, slot, name });
    this.syncFollower(node, bone);
    return node;
  }
  //Creator 节点可表示位移、旋转和有符号缩放，完整斜切可从 getBoneTransform 读取。
  private syncFollower(node: Node, bone: number) {
    const m = this.pose!.getBoneTransform(bone)!;
    let { x, y, a, b, c, d } = m;
    if (node.parent && node.parent !== this.node) {
      const parent = node.parent, root = this.node.worldMatrix;
      const p = this.mountOrigin.set(x, y, 0), vx = this.mountAxisX.set(x+a, y+c, 0), vy = this.mountAxisY.set(x+b, y+d, 0);
      parent.inverseTransformPoint(p, Vec3.transformMat4(p, p, root));
      parent.inverseTransformPoint(vx, Vec3.transformMat4(vx, vx, root));
      parent.inverseTransformPoint(vy, Vec3.transformMat4(vy, vy, root));
      x = p.x; y = p.y; a = vx.x-x; c = vx.y-y; b = vy.x-x; d = vy.y-y;
    }
    const sx = Math.hypot(a, c);
    node.setPosition(x, y, 0);
    node.angle = (sx ? Math.atan2(c, a) : Math.atan2(-b, d)) * 180 / Math.PI;
    node.setScale(sx, sx ? (a*d-b*c)/sx : Math.hypot(b, d), 1);
  }
  //读取蒙皮骨骼的两个基向量，包含镜像和斜切。
  getBoneTransform(bone: number | string) { return this.pose?.getBoneTransform(bone) ?? null; }

  //用角色坐标求父子间的相对位置和角度，挂点与网格同帧更新。
  private syncMounts(pose: SericPose) {
    for (const [key, mount] of this.mounts) {
      if (!isValid(mount.node, true)) this.mounts.delete(key);
      else if (mount.bone >= 0) this.syncFollower(mount.node, mount.bone);
    }
    if (!this.importedMounts) return;
    for (const index of pose.skeleton.update_order) this.syncFollower(this.boneNodes[index], index);
  }

  //跳转到指定时间并立即刷新网格。
  seek(seconds: number) {
    this.node.getWorldPosition(this.previousPhysicsPosition);
    this.pose?.evaluate(seconds);
    this.draw();
  }

  //返回骨架求值后的挂点，坐标位于角色节点的局部空间。
  getPoint(slot: number) { return this.pose?.getPointWorld(slot) ?? null; }

  //输入点应先转换到角色节点的局部空间。
  hitTest(slot: number, x: number, y: number) { return this.pose?.hitTestBoundingBox(slot, x, y) ?? false; }

  //查找角色局部坐标下可见的图块，重叠部件从上到下排列。
  pickSlots(x: number, y: number) { return this.pose?.pickSlots(x, y) ?? []; }
  //使用实际渲染该 Canvas 的相机和输入事件 getLocation() 的屏幕像素。
  pickAtScreen(camera: Camera, x: number, y: number) {
    const ray = new geometry.Ray();
    camera.screenPointToRay(x, y, ray);
    const start = this.node.inverseTransformPoint(new Vec3(), ray.o);
    const next = this.node.inverseTransformPoint(new Vec3(), Vec3.add(new Vec3(), ray.o, ray.d));
    const dz = next.z - start.z;
    if (Math.abs(dz) < 1e-7) return [];
    const t = -start.z / dz;
    return t < 0 ? [] : this.pickSlots(start.x + (next.x-start.x)*t, start.y + (next.y-start.y)*t);
  }
  //突出部件并立即刷新画面。传 null 清除，前后两次名称相同时不重复派发事件。
  highlightSlot(name: string | null) {
    if (!this.pose) return false;
    const previous = this.pose.highlightedSlot;
    if (!this.pose.highlightSlot(name)) return false;
    this.draw();
    if (previous !== name) this.node.emit('seric-slot-selected', name);
    return true;
  }
  //读取当前高亮部件的原名。
  get highlightedSlot() { return this.pose?.highlightedSlot ?? null; }
  //为指定插槽替换自定义材质（传 null 恢复默认合批），同一材质复用于相邻插槽时自动合批。
  setSlotMaterial(slot: string | number, material: Material | null) {
    if (!this.pose) return false;
    let id = 0;
    if (material) {
      id = this.customMaterialIds.get(material) ?? 0;
      if (!id) {
        id = this.nextCustomMaterialId++;
        this.customMaterialIds.set(material, id);
        this.customMaterials.set(id, material);
      }
    }
    if (!this.pose.setSlotMaterial(slot, id)) return false;
    this.draw();
    return true;
  }
  //清除全部插槽的自定义材质覆盖并恢复默认合批。
  clearSlotMaterials() {
    this.customMaterials.clear();
    this.customMaterialIds.clear();
    this.nextCustomMaterialId = 1;
    if (!this.pose) return;
    this.pose.clearSlotMaterials();
    this.draw();
  }
  //清除一条动画轨道。
  clearTrack(track: number) { this.pose?.clearTrack(track); }
  //配置角色物理驱动。
  setPhysics(enabled: boolean, wind = 0, gravity = 1) { this.pose?.setPhysics(enabled, wind, gravity); }
  //提交额外的骨架像素位移，右和上为正。
  translatePhysics(dx: number, dy: number) { return this.pose?.translatePhysics(dx, dy) ?? false; }
  //瞬移后从当前位置重新开始积分。
  resetPhysics() {
    this.node.getWorldPosition(this.previousPhysicsPosition);
    this.pose?.resetPhysics();
  }

  //先提交画面，再向游戏脚本分发本帧事件。
  update(dt: number) {
    if (editingScene) return;
    const pose = this.pose;
    if (!pose) return;
    const position = this.node.worldPosition;
    if (!this.externalClock && dt > 0 && !Vec3.strictEquals(position, this.previousPhysicsPosition)) {
      //旧原点在当前节点平面中的坐标即反向位移。
      this.node.inverseTransformPoint(this.physicsLocal, this.previousPhysicsPosition);
      pose.translatePhysics(-this.physicsLocal.x, -this.physicsLocal.y);
    }
    this.previousPhysicsPosition.set(position);
    if (this.externalClock) return;
    pose.update(dt);
    if (pose !== this.pose) return;
    this.draw();
    for (const event of pose.playbackEvents()) {
      this.node.emit('seric-playback', event);
      if (event.marker) this.node.emit('seric-event', event.marker.name);
    }
  }

  //按原始绘制顺序重用子节点，蒙皮和裁剪后的网格来自同一套求解器。
  private draw() {
    if (!this.pose || !this.root) return;
    if (!editingScene) this.syncMounts(this.pose);
    const frame = this.pose.frame();
    const white = builtinResMgr.get<Texture2D>('white-texture');
    let used = 0;
    for (let at = 0; at < frame.commands.length; at += 4) {
      const id = frame.commands[at], blend = frame.commands[at + 1], count = frame.commands[at + 3];
      if (!count) continue;
      const page = id === 0 ? white : this.pages.get(id);
      if (!page) throw new Error('绘制批次引用了未绑定的图集 ' + id);
      const cmdIndex = at / 4;
      const matId = this.pose.commandMaterial(cmdIndex);
      const baseMaterial = (matId && this.customMaterials.get(matId)) || this.materialFor(blend);
      const batch = this.batches[used] ?? (this.batches[used] = new SericBatch(this.root, used));
      batch.update(frame, frame.commands[at + 2], count, baseMaterial, page, this.pose.commandDarkColor(cmdIndex));
      used++;
    }
    for (let i = used; i < this.batches.length; i++) this.batches[i].node.active = false;
  }

  //四种混合状态与原生及网页播放器沿用相同的预乘透明度公式。
  private materialFor(blend: number) {
    const existing = this.materials.get(blend);
    if (existing) return existing;
    const f = gfx.BlendFactor;
    const mat = new Material();
    mat.initialize({ effectAsset: this.sericEffect, states: { blendState: { targets: [{
      blend: true, blendSrc: blend === 2 ? f.DST_COLOR : f.ONE,
      blendDst: blend === 1 ? f.ONE : blend === 3 ? f.ONE_MINUS_SRC_COLOR : f.ONE_MINUS_SRC_ALPHA,
      blendSrcAlpha: blend ? f.ZERO : f.ONE, blendDstAlpha: blend ? f.ONE : f.ONE_MINUS_SRC_ALPHA,
    }] } } });
    this.materials.set(blend, mat);
    return mat;
  }

  //显隐跟随组件，重新启用时继续当前动画。
  onEnable() {
    this.node.getWorldPosition(this.previousPhysicsPosition);
    if (this.root) this.root.active = true;
  }
  //组件被禁用时一并隐藏它创建的网格。
  onDisable() { if (this.root) this.root.active = false; }
  //卸载场景时释放动态资源。
  onDestroy() {
    this.clear();
    for (const mount of this.mounts.values()) if (isValid(mount.node, true)) mount.node.destroy();
    this.mounts.clear();
  }

  //骨架、批次网格和材质均由当前组件持有。
  private clear() {
    this.pose?.dispose();
    this.pose = null;
    for (const batch of this.batches) batch.dispose();
    this.batches = [];
    if (this.root && isValid(this.root, true)) this.root.destroy();
    this.root = null;
    for (const mat of this.materials.values()) mat.destroy();
    this.materials.clear();
    this.customMaterials.clear();
    this.customMaterialIds.clear();
    this.nextCustomMaterialId = 1;
    for (const page of this.generatedPages) this.pages.get(page)?.destroy();
    this.generatedPages.clear();
    this.pages.clear();
  }
}
