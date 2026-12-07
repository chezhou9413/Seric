import { loadSericPlayer } from '../vendor/seric-web/src/index.js';

const wasmUrl = new URL('../vendor/seric-web/seric_ffi.wasm', import.meta.url);
let modulePromise;

//同一页面的角色共用已编译模块，每个角色持有独立的播放实例。
async function compileModule() {
  const response = await fetch(wasmUrl);
  if (!response.ok) throw new Error(`无法加载 WASM (${response.status})`);
  return WebAssembly.compile(await response.arrayBuffer());
}

//全部角色就绪后一起交给舞台，加载失败时释放同批已创建的实例。
export async function loadDemoActors(actors) {
  modulePromise ??= compileModule().catch(error => {
    modulePromise = undefined;
    throw error;
  });
  const wasm = await modulePromise;
  const results = await Promise.allSettled(actors.map(actor => loadSericPlayer(actor.url, { wasm })));
  const failed = results.find(result => result.status === 'rejected');
  if (failed) {
    for (const result of results) {
      if (result.status === 'fulfilled') result.value.dispose();
    }
    throw failed.reason;
  }
  return results.map(result => result.value);
}
