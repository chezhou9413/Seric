import { Material, Mesh, MeshRenderer, Node, Texture2D, UIMeshRenderer, Vec3, Vec4, isValid, utils } from 'cc';
import type { SericFrame } from './seric-runtime.mjs';

//一个绘制批次对应一个 Canvas 子节点，保留骨架给出的前后顺序。
export class SericBatch {
  readonly node: Node;
  private readonly renderer: MeshRenderer;
  private mesh: Mesh | null = null;
  private positions = new Float32Array(0);
  private uvs = new Float32Array(0);
  private colors = new Float32Array(0);
  private indices: Uint16Array | Uint32Array = new Uint16Array(0);
  private readonly min = new Vec3();
  private readonly max = new Vec3();
  private readonly dark = new Vec4();
  private page: Texture2D | null = null;
  private base: Material | null = null;

  //节点在角色下按创建顺序提交给 Creator 的 UI 渲染队列。
  constructor(parent: Node, index: number) {
    this.node = new Node('Seric ' + index);
    this.node.layer = parent.layer;
    parent.addChild(this.node);
    this.renderer = this.node.addComponent(MeshRenderer);
    this.node.addComponent(UIMeshRenderer);
  }

  //重排本批次的局部索引，只有容量或索引位宽变化时才重建网格。
  update(frame: SericFrame, offset: number, count: number, base: Material, page: Texture2D, tint: Float32Array) {
    this.node.active = true;
    let lo = frame.indices[offset], hi = lo;
    for (let i = offset + 1; i < offset + count; i++) {
      const index = frame.indices[i];
      lo = Math.min(lo, index);
      hi = Math.max(hi, index);
    }
    const vertices = hi - lo + 1;
    const wide = vertices > 65536;
    const resize = !this.mesh || vertices > this.positions.length / 3 || count > this.indices.length
      || (wide && this.indices instanceof Uint16Array);
    if (resize) {
      const v = Math.max(vertices, this.positions.length / 3);
      this.positions = new Float32Array(v * 3);
      this.uvs = new Float32Array(v * 2);
      this.colors = new Float32Array(v * 4);
      const capacity = Math.max(count, this.indices.length);
      this.indices = wide || this.indices instanceof Uint32Array ? new Uint32Array(capacity) : new Uint16Array(capacity);
    }
    this.min.set(Infinity, Infinity, 0);
    this.max.set(-Infinity, -Infinity, 0);
    const data = frame.vertices;
    for (let j = 0; j < vertices; j++) {
      const at = (lo + j) * 8, x = data[at], y = data[at + 1];
      this.positions[j * 3] = x;
      this.positions[j * 3 + 1] = y;
      this.uvs[j * 2] = data[at + 2];
      this.uvs[j * 2 + 1] = data[at + 3];
      for (let c = 0; c < 4; c++) this.colors[j * 4 + c] = data[at + 4 + c];
      this.min.x = Math.min(this.min.x, x); this.min.y = Math.min(this.min.y, y);
      this.max.x = Math.max(this.max.x, x); this.max.y = Math.max(this.max.y, y);
    }
    for (let i = 0; i < count; i++) this.indices[i] = frame.indices[offset + i] - lo;
    const geometry = {
      positions: this.positions.subarray(0, vertices * 3), colors: this.colors.subarray(0, vertices * 4),
      uvs: this.uvs.subarray(0, vertices * 2), minPos: this.min, maxPos: this.max,
      indices16: this.indices instanceof Uint16Array ? this.indices.subarray(0, count) : undefined,
      indices32: this.indices instanceof Uint32Array ? this.indices.subarray(0, count) : undefined,
    };
    if (resize) {
      const previous = this.mesh;
      this.mesh = utils.MeshUtils.createDynamicMesh(0, geometry, undefined, {
        maxSubMeshes: 1, maxSubMeshVertices: this.positions.length / 3, maxSubMeshIndices: this.indices.length,
      });
      this.renderer.mesh = this.mesh;
      previous?.destroy();
    } else {
      this.mesh!.updateSubMesh(0, geometry);
    }
    this.renderer.onGeometryChanged();
    this.setMaterial(base, page, tint);
  }

  //每个子节点保留自己的图集和暗部色，混合状态从角色共用的基础材质继承。
  private setMaterial(base: Material, page: Texture2D, tint: Float32Array) {
    const changed = this.base !== base;
    if (changed) {
      this.renderer.setSharedMaterial(base, 0);
      this.base = base;
    }
    const material = this.renderer.getMaterialInstance(0)!;
    if (changed || this.page !== page) {
      material.setProperty('mainTexture', page);
      this.page = page;
    }
    if (changed || this.dark.x !== tint[0] || this.dark.y !== tint[1] || this.dark.z !== tint[2]) {
      this.dark.set(tint[0], tint[1], tint[2], 0);
      material.setProperty('darkColor', this.dark);
    }
  }

  //网格由组件动态创建，随角色一起释放。
  dispose() {
    if (isValid(this.node, true)) {
      this.node.active = false;
      this.node.destroy();
    }
    this.mesh?.destroy();
  }
}
