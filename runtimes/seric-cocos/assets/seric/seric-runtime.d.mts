//各几何数组是当前求值结果的视图，在下一次推进或底层内存增长前使用。
export interface SericFrame {
  vertices: Float32Array;
  indices: Uint32Array;
  commands: Uint32Array;
}

//游戏组件从共享求解器获取角色状态和当前绘制批次。
export interface SericPose {
  readonly skeleton: {
    bones: { name: string; parent: number | null }[];
    slots: { name: string; bone_index: number }[];
    update_order: number[];
    animations: { name: string; duration: number }[];
    skins: { name: string }[];
    textures?: { id: number; name: string }[];
  };
  setTrack(track: number, index: number, loop: boolean, alpha: number, mix: number): void;
  setSkins(indices: number[]): void;
  playAnimation(name: string, looping?: boolean, mixDuration?: number, track?: number, alpha?: number): boolean;
  setSkinNames(names: string[]): boolean;
  findSlot(name: string): number;
  readonly highlightedSlot: string | null;
  pickSlots(x: number, y: number): string[];
  highlightSlot(name: string | null): boolean;
  clearTrack(track: number): void;
  setPhysics(enabled: boolean, wind?: number, gravity?: number): void;
  resetPhysics(): void;
  getBoneTransform(bone: string | number): { a: number; b: number; c: number; d: number; x: number; y: number } | null;
  update(dt: number): void;
  evaluate(time: number): void;
  events(): string[];
  frame(): SericFrame;
  commandDarkColor(index: number): Float32Array;
  getPointWorld(slot: number): { x: number; y: number; rotationDeg: number } | null;
  hitTestBoundingBox(slot: number, x: number, y: number): boolean;
  dispose(): void;
}

export function openSericSkeleton(srb: ArrayBuffer | Uint8Array): SericPose;
