const fs = require('node:fs/promises');
const path = require('node:path');
const zlib = require('node:zlib');
const { makePrefab } = require('./prefab.cjs');

//计算与 Rust 侧一致的 32 位 FNV-1a 校验和。
function fnv1a32(view) {
  let hash = 2166136261;
  for (const byte of view) hash = Math.imul(hash ^ byte, 16777619) >>> 0;
  return hash;
}

//验证 SRB 的长度和校验和，然后解压提取生成层级与图集引用所需的元数据。
function readSkeleton(bytes) {
  if (bytes.length < 20 || bytes.readUInt32LE(0) !== 0x425253)
    throw new Error('需要丝线导出的 SRB 角色。');
  const metaLen = bytes.readUInt32LE(4);
  const bodyLen = bytes.readUInt32LE(16);
  const total = metaLen + bodyLen;
  if (total > bytes.length - 20) throw new Error('SRB 文件被截断。');
  const payload = bytes.subarray(20, 20 + total);
  if (fnv1a32(payload) !== bytes.readUInt32LE(8)) throw new Error('SRB 校验和不匹配。');
  const metaRaw = zlib.inflateSync(bytes.subarray(20, 20 + metaLen));
  return JSON.parse(metaRaw.toString('utf8'));
}

//通过资源数据库创建或更新导入资产，原有 UUID 随 .meta 保留。
async function writeAsset(url, content) {
  const db = (msg, ...args) => Editor.Message.request('asset-db', msg, ...args);
  const existing = await db('query-asset-info', url);
  if (content === null && existing) return existing;
  const info = await db('create-asset', url, content, { overwrite: !!existing });
  if (!info) throw new Error('Creator 无法写入 ' + url);
  return info;
}

//读取丝线角色目录，引用图集的纹理子资源并生成带挂接点的预制体。
async function importCharacter(fullHierarchy) {
  const pick = await Editor.Dialog.select({ title: '导入丝线角色', properties: ['openFile'],
    filters: [{ name: 'Seric 骨架', extensions: ['srb'] }] });
  if (pick.canceled || !pick.filePaths.length) return;
  const source = pick.filePaths[0], bytes = await fs.readFile(source);
  const data = readSkeleton(bytes), stem = path.basename(source, path.extname(source));
  const root = path.dirname(source);
  const pages = await Promise.all(data.textures.map(async t => {
    const relative = t.path.replace(/\\/g, '/');
    if (path.isAbsolute(relative) || relative.split('/').includes('..') || relative.includes(':'))
      throw new Error('请从丝线导出“引擎角色包”，需要相对图集路径：' + relative);
    return { name: String(t.id) + path.extname(relative), bytes: await fs.readFile(path.join(root, relative)) };
  }));
  const sdk = 'db://assets/seric/';
  const info = url => Editor.Message.request('asset-db', 'query-asset-info', url);
  const script = await info(sdk + 'SericSkeleton.ts'), fx = await info(sdk + 'Seric.effect');
  if (!script || !fx) throw new Error('请先将运行时的 assets/seric 复制到 Creator 工程。');
  const folder = 'db://assets/SericCharacters';
  const dest = folder + '/' + stem;
  await writeAsset(folder, null);
  await writeAsset(dest, null);
  const textures = [];
  for (const page of pages) {
    const image = await writeAsset(dest + '/' + page.name, page.bytes);
    const loaded = await info(image.uuid);
    const tex = Object.values(loaded.subAssets || {}).find(s => s.type === 'cc.Texture2D' || s.importer === 'texture');
    if (!tex) throw new Error('请把图片导入为含 Texture2D 的资源：' + image.url);
    textures.push(tex.uuid);
  }
  const bin = await writeAsset(dest + '/' + stem + '.bin', bytes);
  if (!fullHierarchy) {
    const old = await info(dest + '/' + stem + '.prefab');
    if (old) {
      const file = await Editor.Message.request('asset-db', 'query-path', old.uuid);
      const rows = JSON.parse(await fs.readFile(file, 'utf8'));
      fullHierarchy = rows.some(row => row.boneNodes?.length > 0);
    }
  }
  const prefab = makePrefab(stem, data, Editor.Utils.UUID.compressUUID(script.uuid, false), bin.uuid, fx.uuid, textures, fullHierarchy);
  const result = await writeAsset(dest + '/' + stem + '.prefab', prefab);
  Editor.Selection.select('asset', result.uuid);
  console.info('Seric 已导入 ' + result.url);
}

exports.methods = {
  importCharacter: () => importCharacter(false),
  importFullCharacter: () => importCharacter(true),
  openParts: () => Editor.Panel.open('seric-character'),
};
exports.load = function () {};
exports.unload = function () {};
