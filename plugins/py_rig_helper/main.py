# 丝线 Python 示例插件：骨架资产结构体检与骨骼水平镜像
import json
import sys


def respond(ok: bool, message: str, skeleton=None):
    payload = {"ok": ok, "message": message}
    if skeleton is not None:
        payload["skeleton"] = skeleton
    print(json.dumps(payload, ensure_ascii=False))


def main():
    req = json.load(sys.stdin)
    skel = req["skeleton"]
    action = req.get("action_id", "")

    if action == "audit_rig":
        bones = skel.get("bones", [])
        slots = skel.get("slots", [])
        anims = skel.get("animations", [])
        constraints = skel.get("constraints", [])

        mesh_count = sum(
            1
            for s in slots
            if isinstance(s.get("attachment"), dict) and "Mesh" in s["attachment"]
        )
        key_count = 0
        for anim in anims:
            for tr in anim.get("bone_tracks", []):
                key_count += (
                    len(tr.get("translate", []))
                    + len(tr.get("rotate", []))
                    + len(tr.get("scale", []))
                    + len(tr.get("shear", []))
                )

        summary = (
            f"Python 体检「{skel.get('name', 'unnamed')}」: "
            f"{len(bones)} 骨骼 / {len(slots)} 插槽 ({mesh_count} 网格) / "
            f"{len(constraints)} 约束 / {len(anims)} 动画 ({key_count} 骨骼关键帧)"
        )
        respond(True, summary)
    elif action == "mirror_bone_pose":
        bones = skel.get("bones", [])
        if not bones:
            respond(False, "当前骨架无可用骨骼")
            return
        idx = min(int(req.get("selected_bone", 0)), len(bones) - 1)
        bone = bones[idx]
        bone["setup"]["x"] = -float(bone["setup"].get("x", 0.0))
        bone["setup"]["rotation"] = -float(bone["setup"].get("rotation", 0.0))
        respond(True, f"Python 已水平镜像骨骼「{bone['name']}」的装配 X 与旋转", skel)
    else:
        respond(False, f"未知动作: {action}")


if __name__ == "__main__":
    main()
