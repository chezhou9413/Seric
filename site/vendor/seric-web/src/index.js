import { SericWebPlayer } from './player.js';
export { SericWebPlayer };

//从静态站点读取原生骨架并按纹理 ID 绑定各张图集。
export async function loadSericPlayer(url, { wasm, textureBase } = {}) {
  const source = new URL(url, document.baseURI);
  const response = await fetch(source);
  if (!response.ok) throw new Error('读取骨架失败 ' + response.status + ' ' + source.href);
  const location = new URL(response.url || source.href);
  const bytes = new Uint8Array(await response.arrayBuffer());
  const binary = location.pathname.toLowerCase().endsWith('.srb')
    || (bytes[0] === 83 && bytes[1] === 82 && bytes[2] === 66 && bytes[3] === 0);
  const skeleton = binary ? bytes : JSON.parse(new TextDecoder().decode(bytes));
  const player = await SericWebPlayer.create(skeleton, wasm);
  try {
    const base = new URL(textureBase ?? '.', location);
    const images = await Promise.all((player.skeleton.textures ?? []).map(async page => {
      const path = new URL(page.path.replace(/\\/g, '/'), base);
      const image = new Image();
      image.crossOrigin = 'anonymous';
      await new Promise((resolve, reject) => {
        image.onload = resolve;
        image.onerror = () => reject(new Error('读取图集失败 ' + path.href));
        image.src = path.href;
      });
      return [page.id, image];
    }));
    for (const [id, image] of images) player.setTextureImage(id, image);
    return player;
  } catch (error) {
    player.dispose();
    throw error;
  }
}
