const path = require('node:path');
module.paths.push(path.join(Editor.App.path, 'node_modules'));

//只在编辑器收到面板操作时定位角色，无需在游戏循环中遍历场景。
function findActor(uuid) {
  const { director } = require('cc');
  const scene = director.getScene();
  const nodes = scene ? [scene] : [];
  while (nodes.length) {
    const node = nodes.pop();
    if (node.uuid === uuid) {
      for (let parent = node; parent; parent = parent.parent) {
        const actor = parent.getComponent('SericSkeleton');
        if (actor) return actor;
      }
      break;
    }
    nodes.push(...node.children);
  }
  return null;
}

exports.methods = {
  //跨进程只传资源与角色的 UUID。
  actorInfo(uuid) {
    const actor = findActor(uuid);
    return actor?.skeletonAsset ? { asset:actor.skeletonAsset.uuid, node:actor.node.uuid } : null;
  },
  //同步预览姿态及选图，高亮仅存在编辑器内存中。
  showPart(uuid, name, animation, seconds) {
    const actor = findActor(uuid);
    if (!actor?.skeleton) return null;
    if (animation) actor.playAnimation(animation, true, 0);
    actor.seek(seconds);
    actor.highlightSlot(name);
    const i = actor.skeleton.slots.findIndex(s => s.name === name);
    return actor.slotNodes[i]?.uuid ?? actor.node.uuid;
  },
  //面板离开角色时恢复组件的默认姿态和图像。
  clearPreview(uuid) {
    const actor = findActor(uuid);
    if (!actor?.skeleton) return;
    actor.play(actor.defaultAnimation, actor.looping, 0);
    actor.seek(0);
    actor.highlightSlot(null);
  },
};
exports.load = function () {};
exports.unload = function () {};
