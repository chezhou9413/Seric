import { SericWebPlayer } from './player.js';
export { SericWebPlayer };
export type { SericSkeletonData, SericId, SericVector, SericRect, SericTrackOptions, SericTrackState, SericPlaybackEvent, SericAtlasPart, SericPackedAtlas, SericSlotShader, SericSlotShaderContext } from './player.js';

//textureBase 相对于骨架文件定位，适用于工程包中单独的 runtime 和 assets 目录。
export function loadSericPlayer(url: string | URL, options?: {
  wasm?: WebAssembly.Module | BufferSource | string | URL;
  textureBase?: string | URL;
}): Promise<SericWebPlayer>;
