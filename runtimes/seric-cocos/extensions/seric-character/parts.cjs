const fs = require('node:fs/promises');
const path = require('node:path');
const { pathToFileURL } = require('node:url');

//通过 Creator 的场景脚本接口操作当前编辑实例。
const scene = (method, ...args) => Editor.Message.request('scene', 'execute-scene-script',
  { name:'seric-character', method, args });

//面板中选择的实际图像和时间也可以显示在当前场景角色上。
async function syncScene(panel, locate = false) {
  if (!panel.sceneId || !panel.actor) return;
  const a = panel.actor;
  const id = await scene('showPart', panel.sceneId, a.highlightedSlot, a.skeleton.animations[a.animIndex]?.name ?? '', a.time);
  if (locate && id) Editor.Selection.select('node', id);
}

//从导入的预制体或原始角色包读取真实图集，面板和游戏共用同一份求解内核。
async function openActor(panel, file, token) {
  const root = path.dirname(file);
  const fromImport = path.extname(file).toLowerCase() !== '.srb';
  if (fromImport) file = path.join(root, path.parse(file).name + '.bin');
  const modulePath = path.join(Editor.Project.path, 'assets/seric/seric-runtime.mjs');
  const { openSericPreview } = await import(pathToFileURL(modulePath).href);
  const actor = openSericPreview(await fs.readFile(file));
  try {
    const loaded = await Promise.allSettled((actor.skeleton.textures || []).map(async page => {
      const relative = fromImport ? page.id + path.extname(page.path) : page.path.replaceAll('\\', '/');
      if (path.isAbsolute(relative) || relative.split('/').includes('..')) throw new Error('请打开使用相对图集路径的引擎角色包');
      const bytes = await fs.readFile(path.join(root, relative));
      const image = await createImageBitmap(new Blob([bytes]), { premultiplyAlpha:'premultiply' });
      actor.setTextureImage(page.id, image);
    }));
    const failed = loaded.find(item => item.status === 'rejected');
    if (failed) throw failed.reason;
  } catch (err) { release(actor); throw err; }
  if (panel.generation !== token) { release(actor); return; }
  release(panel.actor);
  panel.actor = actor;
  panel.$.status.textContent = path.basename(file);
  panel.$.actions.replaceChildren(...actor.skeleton.animations.map(a => new Option(a.name)));
  panel.$.names.replaceChildren(...actor.skeleton.slots.map(s => new Option(s.name)));
  panel.$.slot.value = '';
  panel.$.layers.replaceChildren();
  actor.bindSlotPicking(panel.$.canvas, (name, hits) => {
    panel.$.slot.value = name ?? '';
    panel.$.layers.replaceChildren(...hits.map(s => new Option(s)));
    panel.$.layers.value = name ?? '';
    draw(panel);
    syncScene(panel).catch(e => panel.$.status.textContent = e.message);
  });
  const vertices = actor.frame().vertices;
  let l = Infinity, r = -Infinity, t = -Infinity, b = Infinity;
  for (let i = 0; i < vertices.length; i += 8) {
    l = Math.min(l, vertices[i]); r = Math.max(r, vertices[i]);
    b = Math.min(b, vertices[i+1]); t = Math.max(t, vertices[i+1]);
  }
  panel.bounds = vertices.length ? [l,r,b,t] : [-1,1,-1,1];
  draw(panel);
}

//随面板尺寸调整像素密度，将当前角色放入画布。
function draw(panel) {
  if (!panel.actor || !panel.bounds) return;
  const c = panel.$.canvas, d = window.devicePixelRatio || 1;
  const w = Math.max(1, Math.round(c.clientWidth*d)), h = Math.max(1, Math.round(c.clientHeight*d));
  if (c.width !== w) c.width = w;
  if (c.height !== h) c.height = h;
  const [l,r,b,t] = panel.bounds, z = .92*Math.min(w/Math.max(1,r-l), h/Math.max(1,t-b));
  panel.actor.render(c, (w-(r+l)*z)/2, (h+(t+b)*z)/2, z);
}

//面板持有的位图及显存随角色一起释放。
function release(actor) {
  if (!actor) return;
  for (const bitmap of actor.images.values()) bitmap.close();
  actor.dispose();
}

//Creator 的可停靠预览，编辑时可以逐帧选图并查看遮挡处的图层。
module.exports = Editor.Panel.define({
  template: `<header><button id="open">打开角色包…</button><button id="asset">打开选中资源</button><button id="scene">打开场景角色</button><span id="status"></span></header>
    <canvas></canvas><footer><label>动作 <select id="actions"></select></label>
    <label>时间 <input type="range" id="time" min="0" max="1" step=".001" value="0"></label>
    <label>部件 <input id="slot" list="parts" placeholder="搜索插槽或点图"><datalist id="parts"></datalist></label>
    <label>重叠 <select id="layers"></select></label><button id="locate" disabled>在层级中定位</button><button id="clear">清除选择</button></footer>`,
  style: `:host{display:flex;flex-direction:column;min-height:0}header,footer{display:flex;align-items:center;gap:6px;padding:6px;flex-wrap:wrap}
    canvas{flex:1;width:100%;height:0;min-height:80px;background:#292c31;touch-action:none}label{display:inline-flex;gap:4px;align-items:center}span{overflow-wrap:anywhere}`,
  $: { canvas:'canvas', open:'#open', asset:'#asset', status:'#status', slot:'#slot', names:'#parts',
    layers:'#layers', actions:'#actions', time:'#time', clear:'#clear', scene:'#scene', locate:'#locate' },
  ready() {
    this.generation = 0;
    const load = async (file, node = null) => {
      const token = ++this.generation;
      try {
        if (this.sceneId) await scene('clearPreview', this.sceneId);
        if (token !== this.generation) return;
        this.sceneId = null;
        this.$.locate.disabled = true;
        await openActor(this, file, token);
        if (token !== this.generation) return;
        this.$.time.value = '0';
        this.sceneId = node;
        this.$.locate.disabled = !node;
      }
      catch (e) { if (token === this.generation) this.$.status.textContent = e.message; }
    };
    this.$.open.onclick = async () => {
      const result = await Editor.Dialog.select({ properties:['openFile'], filters:[{name:'Seric',extensions:['srb']}] });
      if (!result.canceled && result.filePaths[0]) await load(result.filePaths[0]);
    };
    this.$.asset.onclick = async () => {
      const [id] = Editor.Selection.getSelected('asset');
      const file = id && await Editor.Message.request('asset-db','query-path',id);
      if (file && /\.(prefab|bin)$/i.test(file)) await load(file);
      else this.$.status.textContent = '请在资源面板选择已导入的角色预制体或骨架二进制';
    };
    const sync = (locate = false) => syncScene(this, locate).catch(e => this.$.status.textContent = e.message);
    this.$.scene.onclick = async () => {
      try {
        const [id] = Editor.Selection.getSelected('node');
        const info = id && await scene('actorInfo', id);
        if (!info) { this.$.status.textContent = '请在层级面板选择角色或其子节点'; return; }
        await load(await Editor.Message.request('asset-db','query-path',info.asset), info.node);
      } catch (e) { this.$.status.textContent = e.message; }
    };
    this.$.locate.onclick = () => sync(true);
    this.$.actions.onchange = () => { this.actor.setAnimation(this.$.actions.selectedIndex); this.$.time.value = '0'; draw(this); sync(); };
    this.$.time.oninput = () => {
      if (!this.actor) return;
      this.actor.evaluate(Number(this.$.time.value)*(this.actor.skeleton.animations[this.actor.animIndex]?.duration ?? 0)); draw(this);
    };
    this.$.time.onchange = () => sync();
    const select = name => {
      if (!this.actor) return;
      if (this.actor.highlightSlot(name || null)) { this.$.slot.value = name; this.$.layers.value = name; draw(this); sync(); }
      else this.$.status.textContent = '找不到插槽 ' + name;
    };
    this.$.slot.onchange = () => select(this.$.slot.value);
    this.$.layers.onchange = () => select(this.$.layers.value);
    this.$.clear.onclick = () => select('');
    this.observer = new ResizeObserver(() => draw(this)); this.observer.observe(this.$.canvas);
  },
  async close() {
    this.generation++; this.observer.disconnect(); release(this.actor); this.actor = null;
    if (this.sceneId) await scene('clearPreview', this.sceneId);
  },
});
