//各几何数组是当前求值结果的视图，在下一次推进或底层内存增长前使用。
export interface SericFrame {
  vertices: Float32Array;
  indices: Uint32Array;
  commands: Uint32Array;
}

//游戏组件从共享求解器获取角色状态和当前绘制批次。
//轨道时间以秒计，角度以度计，UV 原点在左上角。
export type SericId = string | number;
export type SericVector = [number, number];
export type SericRect = [number, number, number, number];
export interface SericTrackOptions { speed?: number; time?: number; alpha?: number; start?: number; end?: number; looping?: boolean; }
export interface SericTrackState extends Required<SericTrackOptions> { track: number; entry: number; animation: number; queued: number; mixTime: number; mixDuration: number; }
export interface SericPlaybackEvent {
  kind: 'start' | 'interrupt' | 'event' | 'complete' | 'end' | 'dispose';
  track: number; animation: number; entry: number; time: number;
  marker?: {name: string; time: number; int_value: number; float_value: number; string_value: string};
}
export interface SericAtlasPart { slot: SericId; attachment: string; width: number; height: number; sourceUv?: SericRect; }
export interface SericPackedAtlas {
  page: number; width: number; height: number; rgba: Uint8Array;
  regions: {x: number; y: number; width: number; height: number; uv: SericRect}[];
}

export interface SericPose {
  onPlaybackEvent?: (event: SericPlaybackEvent) => void;
  queueAnimation(animation: SericId, track?: number, looping?: boolean, delay?: number, mix?: number, alpha?: number): void;
  getQueue(track?: number): {animation: number; looping: boolean; alpha: number; mix: number; delay: number}[];
  clearQueue(track?: number): void;
  sampleTrack(track: number, animation: number, seconds: number, alpha?: number): void;
  getTrack(track?: number): SericTrackState | null;
  setTrackOptions(track: number, options: SericTrackOptions): void;
  playbackEvents(): SericPlaybackEvent[];
  setBoneTarget(bone: SericId, position?: SericVector | null, rotation?: number | null): void;
  setBoneChannels(bone: SericId, scale?: SericVector | null, shear?: SericVector | null): void;
  setConstraintMix(constraint: SericId, mix?: number | null): void;
  setSlotTint(slot: SericId, color?: SericRect | null): void;
  setSlotAttachment(slot: SericId, attachment: string | null): void;
  remapAttachment(slot: SericId, attachment: string, page: number | null, uv?: SericRect, sourceUv?: SericRect): void;
  packAtlas(page: number, parts: SericAtlasPart[], rgba: Uint8Array, maxSize?: number, padding?: number): SericPackedAtlas;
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
  translatePhysics(dx: number, dy: number): boolean;
  getBoneTransform(bone: string | number): { a: number; b: number; c: number; d: number; x: number; y: number } | null;
  update(dt: number): void;
  evaluate(time: number): void;
  events(): string[];
  frame(): SericFrame;
  commandDarkColor(index: number): Float32Array;
  setSlotMaterial(slot: SericId, materialId?: number): boolean;
  clearSlotMaterials(): void;
  commandMaterial(index: number): number;
  getPointWorld(slot: number): { x: number; y: number; rotationDeg: number } | null;
  hitTestBoundingBox(slot: number, x: number, y: number): boolean;
  dispose(): void;
}

export function openSericSkeleton(srb: ArrayBuffer | Uint8Array): SericPose;
