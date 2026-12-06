//播放使用的完整骨架 JSON 来自 Seric 工程或导出器。
export interface SericSkeletonData {
  name: string;
  bones: { name: string; parent: number | null; [key: string]: unknown }[];
  slots: { name: string; bone_index: number; [key: string]: unknown }[];
  skins: { name: string; [key: string]: unknown }[];
  animations: { name: string; duration: number; [key: string]: unknown }[];
  textures?: { id: number; name: string; path: string; width: number; height: number }[];
  [key: string]: unknown;
}

export class SericWebPlayer {
  private constructor();
  static create(skeleton: SericSkeletonData | ArrayBuffer | ArrayBufferView, moduleOrBytes?: WebAssembly.Module | BufferSource | string | URL): Promise<SericWebPlayer>;
  readonly skeleton: SericSkeletonData;
  readonly activeSkins: number[];
  time: number;
  animIndex: number;
  looping: boolean;
  setAnimation(index: number, looping?: boolean): void;
  setTrack(track: number, index: number, looping?: boolean, alpha?: number, mixDuration?: number): void;
  setSkins(indices: number[]): void;
  playAnimation(name: string, looping?: boolean, mixDuration?: number, track?: number, alpha?: number): boolean;
  setSkinNames(names: string[]): boolean;
  findSlot(name: string): number;
  readonly highlightedSlot: string | null;
  getSlotTransform(name: string): ReturnType<SericWebPlayer['getBoneTransform']>;
  pickSlots(x: number, y: number): string[];
  highlightSlot(name: string | null): boolean;
  pickAtClient(canvas: HTMLCanvasElement, clientX: number, clientY: number): string[];
  bindSlotPicking(canvas: HTMLCanvasElement, onSelect?: (name: string | null, hits: string[]) => void): () => void;
  clearTrack(track: number): void;
  setPhysics(enabled: boolean, wind?: number, gravity?: number): void;
  resetPhysics(): void;
  getBoneTransform(bone: string | number): { a: number; b: number; c: number; d: number; x: number; y: number } | null;
  evaluate(time: number): void;
  update(dt: number): void;
  frame(): { vertices: Float32Array; indices: Uint32Array; commands: Uint32Array };
  commandDarkColor(index: number): Float32Array;
  events(): string[];
  setTextureImage(id: number, image: HTMLImageElement | ImageBitmap): void;
  getPointWorld(slot: number): { x: number; y: number; rotationDeg: number } | null;
  getBoundingBoxWorld(slot: number): Float32Array | null;
  hitTestBoundingBox(slot: number, x: number, y: number): boolean;
  render(canvas: HTMLCanvasElement, originX: number, originY: number, scale?: number): void;
  renderCanvas2D(ctx: CanvasRenderingContext2D, originX: number, originY: number, scale?: number): void;
  dispose(): void;
}
