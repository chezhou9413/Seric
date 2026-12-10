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

//轨道时间以秒计，角度以度计，UV 原点在左上角。
export type SericId = string | number;
export type SericVector = [number, number];
export type SericRect = [number, number, number, number];
export interface SericTrackOptions {
  speed?: number; time?: number; alpha?: number; start?: number; end?: number; looping?: boolean;
  holdPrevious?: boolean; eventThreshold?: number; attachmentThreshold?: number; drawOrderThreshold?: number; shortestRotation?: boolean;
}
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
export interface SericBoneProportion {
  offset?: SericVector; rotation?: number; scale?: SericVector; lengthScale?: number; motionScale?: SericVector;
}
export interface SericSlotTransform { offset?: SericVector; rotation?: number; scale?: SericVector; }
export interface SericRigProportions {
  scale?: SericVector | null;
  bones?: (SericBoneProportion & { bone: SericId })[];
  slots?: (SericSlotTransform & { slot: SericId })[];
  clearExisting?: boolean;
}
export interface SericRetargetBoneMap { source: SericId; target: SericId; flipRotation?: boolean; }
export interface SericRetargetOptions {
  animations?: SericId[]; autoMap?: boolean; boneMap?: SericRetargetBoneMap[];
  scaleRootTranslation?: boolean; customScale?: number; transferScaleShear?: boolean;
  copyEvents?: boolean; nameSuffix?: string; overwrite?: boolean;
}
export interface SericRetargetPreview {
  heightRatio: number;
  pairs: { sourceIndex: number; sourceName: string; targetIndex: number; targetName: string; role: string | null; flipRotation: boolean }[];
}
export type SericTrackBlendMode = 'override' | 'additive';
export interface SericRuntimeRegion {
  textureId: number; width: number; height: number;
  uv?: SericRect; x?: number; y?: number; rotation?: number; color?: SericRect;
}
export interface SericBoneAim {
  target: SericVector; mix?: number; minAngle?: number; maxAngle?: number; angleOffset?: number; damping?: number;
}
export interface SericPhysicsParams { enabled?: boolean; wind?: number; windAngle?: number; gravity?: number; }
export interface SericBounds { minX: number; minY: number; maxX: number; maxY: number; width: number; height: number; }
export interface SericSlotShaderContext {
  time: number;
  blend: number;
  textureId: number;
  dark: Float32Array;
  canvas: HTMLCanvasElement;
  camera: [number, number, number];
  player: SericWebPlayer;
}
export interface SericSlotShader {
  fragmentSource?: string;
  vertexSource?: string;
  program?: WebGLProgram;
  blend?: number;
  bind?: (gl: WebGL2RenderingContext, program: WebGLProgram, context: SericSlotShaderContext) => void;
}

export class SericWebPlayer {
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
  setRigScale(scale: SericVector | null): void;
  setBoneProportion(bone: SericId, proportion?: SericBoneProportion | null): void;
  setSlotTransform(slot: SericId, transform?: SericSlotTransform | null): void;
  setProportions(proportions: SericRigProportions): void;
  clearProportions(): void;
  setTrackMask(track: number, bones?: SericId[] | null, includeDescendants?: boolean, blendMode?: SericTrackBlendMode): void;
  clearTrackMask(track: number): void;
  setSlotDarkColor(slot: SericId, color: [number, number, number] | SericRect | null): void;
  setBoneVisible(bone: SericId, visible: boolean, includeDescendants?: boolean): void;
  clearBoneVisibility(): void;
  setDrawOrder(slots: SericId[] | null): void;
  setSlotCustomRegion(slot: SericId, region: SericRuntimeRegion | null): void;
  setBoneAim(bone: SericId, aim: SericBoneAim | null): void;
  clearBoneAim(bone: SericId): void;
  triggerParticleBurst(slot: SericId, count: number): void;
  setSlotParticleRate(slot: SericId, rateScale: number | null): void;
  setSlotTrailActive(slot: SericId, active: boolean | null): void;
  clearVfx(particles?: boolean, trails?: boolean): void;
  setPhysicsParams(params: SericPhysicsParams): void;
  setPhysicsWindAngle(angleDeg: number): void;
  setBlendPad(pad: SericId, xy: SericVector | null): void;
  clearBlendPad(pad: SericId): void;
  setStateMachineFloat(param: string, value: number): boolean;
  setStateMachineBool(param: string, value: boolean): boolean;
  fireStateMachineTrigger(trigger: string): boolean;
  setStateMachineFacing(facingX: number): void;
  resetStateMachine(): boolean;
  stepStateMachine(dt: number): boolean;
  getStateMachineActiveState(): string | null;
  getRenderBounds(): SericBounds | null;
  resetInstance(): void;
  setEmptyTrack(track: number, mix?: number): void;
  queueEmptyTrack(track: number, mix?: number, delay?: number): void;
  setDefaultMix(duration: number): void;
  setMixDuration(from: SericId, to: SericId, duration: number | null): void;
  setTimeScale(scale: number): void;
  setSkeletonColor(color: SericRect | null): void;
  setPremultipliedAlpha(enabled: boolean): void;
  setFlip(x: boolean, y?: boolean): void;
  setSliderValue(constraint: SericId, value: number | null): void;
  rotatePhysics(originX: number, originY: number, degrees: number): boolean;
  setSlotAttachmentFromSkin(slot: SericId, skin: SericId | null, attachment?: string | null): void;
  setSlotSequenceFrame(slot: SericId, frame: number | null): void;
  setRenderSeparators(slots: SericId[] | null): void;
  commandPart(index: number): number;
  previewRetargetFrom(source: SericWebPlayer): SericRetargetPreview;
  retargetAnimationsFrom(source: SericWebPlayer, options?: SericRetargetOptions | null): void;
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
  translatePhysics(dx: number, dy: number): boolean;
  getBoneTransform(bone: string | number): { a: number; b: number; c: number; d: number; x: number; y: number } | null;
  evaluate(time: number): void;
  update(dt: number): void;
  frame(): { vertices: Float32Array; indices: Uint32Array; commands: Uint32Array };
  commandDarkColor(index: number): Float32Array;
  setSlotMaterial(slot: SericId, materialId?: number): boolean;
  clearSlotMaterials(): void;
  commandMaterial(index: number): number;
  setSlotShader(slot: SericId, shader: SericSlotShader | null): boolean;
  clearSlotShaders(): void;
  events(): string[];
  setTextureImage(id: number, image: TexImageSource): void;
  getPointWorld(slot: number): { x: number; y: number; rotationDeg: number } | null;
  getBoundingBoxWorld(slot: number): Float32Array | null;
  hitTestBoundingBox(slot: number, x: number, y: number): boolean;
  render(canvas: HTMLCanvasElement, originX: number, originY: number, scale?: number): void;
  renderCanvas2D(ctx: CanvasRenderingContext2D, originX: number, originY: number, scale?: number): void;
  dispose(): void;
}
