const { createHash } = require('node:crypto');

//用骨骼和插槽的原名构成稳定标识，重导入时保留实例挂接关系。
function fileId(key) {
  return createHash('sha256').update(key).digest().subarray(0, 16).toString('base64').slice(0, 22);
}

//生成 Creator 3.8 原生可实例化的预制体，纹理和脚本以工程自己的 UUID 绑定。
exports.makePrefab = function makePrefab(stem, data, script, binary, effect, pages, fullHierarchy) {
  const ref = i => ({ __id__: i });
  const asset = (id, type) => ({ __uuid__: id, __expectedType__: type });
  const rows = [{ __type__: 'cc.Prefab', _name: stem, data: ref(1), optimizationPolicy: 0 }];
  const append = obj => (rows.push(obj) - 1);
  //挂接层级位于 UI_2D，与角色在 Canvas 中的网格保持同一层。
  function node(name, parent, key, setup) {
    const row = { __type__: 'cc.Node', _name: name, _parent: parent === null ? null : ref(parent),
      _active: true, _children: [], _components: [], _layer: 33554432 };
    const i = append(row);
    row._prefab = ref(append({ __type__: 'cc.PrefabInfo', root: ref(1), asset: ref(0), fileId: fileId(key) }));
    if (parent !== null) rows[parent]._children.push(ref(i));
    if (setup) {
      const half = (setup.rotation + (setup.shear_x || 0)) * Math.PI / 360;
      row._lpos = { __type__: 'cc.Vec3', x: setup.x, y: setup.y, z: 0 };
      row._lrot = { __type__: 'cc.Quat', x: 0, y: 0, z: Math.sin(half), w: Math.cos(half) };
    }
    return i;
  }
  const root = node(stem, null, 'root');
  const bones = [], slots = [];
  if (fullHierarchy) {
    const holder = node('Bones', root, 'holder');
    for (const i of data.update_order) {
      const b = data.bones[i];
      bones[i] = node(b.name, b.parent == null ? holder : bones[b.parent], 'bone/' + b.name, b.setup);
    }
    for (const slot of data.slots)
      slots.push(node('Slot · ' + slot.name, bones[slot.bone_index], 'slot/' + slot.name));
  }
  //两个组件的 fileId 与同一角色的层级节点一样跨重导入稳定。
  function component(type, fields) {
    const info = ref(append({ __type__: 'cc.CompPrefabInfo', fileId: fileId('component/' + type) }));
    rows[root]._components.push(ref(append({ __type__: type, node: ref(root), _enabled: true, __prefab: info, ...fields })));
  }
  component('cc.UITransform', {});
  component(script, { skeletonAsset: asset(binary, 'cc.BufferAsset'), sericEffect: asset(effect, 'cc.EffectAsset'),
    atlasTextures: pages.map(id => asset(id, 'cc.Texture2D')), boneNodes: bones.map(ref), slotNodes: slots.map(ref),
    defaultAnimation: 0, looping: true });
  return JSON.stringify(rows, null, 2);
};
