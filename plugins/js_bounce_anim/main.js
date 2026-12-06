// 丝线 JavaScript 示例插件：生成挤压拉伸跳动动画与清理空轨道
const fs = require("fs");

const req = JSON.parse(fs.readFileSync(0, "utf8"));
const skel = req.skeleton;

const EASE_OUT = { Bezier: { cx1: 0.16, cy1: 1.0, cx2: 0.3, cy2: 1.0 } };
const EASE_IN_OUT = { Bezier: { cx1: 0.42, cy1: 0.0, cx2: 0.58, cy2: 1.0 } };

if (req.action_id === "add_bounce") {
  const boneIdx = Math.min(req.selected_bone || 0, Math.max(0, skel.bones.length - 1));
  const bone = skel.bones[boneIdx];
  if (!bone) {
    output({ ok: false, message: "当前骨架没有可用骨骼" });
  } else {
    const anim = {
      name: "js_bounce",
      duration: 0.8,
      bone_tracks: [
        {
          bone_index: boneIdx,
          translate: [
            { time: 0.0, x: 0.0, y: 0.0, curve: EASE_IN_OUT },
            { time: 0.14, x: 0.0, y: -10.0, curve: EASE_OUT },
            { time: 0.42, x: 0.0, y: 42.0, curve: EASE_IN_OUT },
            { time: 0.68, x: 0.0, y: -6.0, curve: EASE_IN_OUT },
            { time: 0.8, x: 0.0, y: 0.0, curve: "Linear" }
          ],
          rotate: [],
          scale: [
            { time: 0.0, x: 1.0, y: 1.0, curve: EASE_IN_OUT },
            { time: 0.14, x: 1.14, y: 0.86, curve: EASE_OUT },
            { time: 0.42, x: 0.92, y: 1.1, curve: EASE_IN_OUT },
            { time: 0.68, x: 1.08, y: 0.92, curve: EASE_IN_OUT },
            { time: 0.8, x: 1.0, y: 1.0, curve: "Linear" }
          ],
          shear: []
        }
      ],
      slot_tracks: [],
      deform_tracks: [],
      ik_tracks: [],
      draw_order: [],
      events: []
    };

    const existing = skel.animations.findIndex((a) => a.name === anim.name);
    if (existing >= 0) {
      skel.animations[existing] = anim;
    } else {
      skel.animations.push(anim);
    }

    output({
      ok: true,
      message: `JS 插件已为骨骼「${bone.name}」生成弹性跳动动画 js_bounce (0.8s)`,
      skeleton: skel
    });
  }
} else if (req.action_id === "clean_empty_tracks") {
  let removed = 0;
  for (const anim of skel.animations) {
    const before = anim.bone_tracks.length;
    anim.bone_tracks = anim.bone_tracks.filter(
      (t) =>
        (t.translate && t.translate.length > 0) ||
        (t.rotate && t.rotate.length > 0) ||
        (t.scale && t.scale.length > 0) ||
        (t.shear && t.shear.length > 0)
    );
    removed += before - anim.bone_tracks.length;
  }
  output({
    ok: true,
    message: removed > 0 ? `已清理 ${removed} 条空骨骼轨道` : "未发现空骨骼轨道，无需清理",
    skeleton: removed > 0 ? skel : null
  });
} else {
  output({ ok: false, message: `未知动作: ${req.action_id}` });
}

function output(obj) {
  process.stdout.write(JSON.stringify(obj));
}
